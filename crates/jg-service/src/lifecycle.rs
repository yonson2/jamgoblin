//! What keeps the service open: connected apps, and work that runs. New worker runs start only
//! while an app is connected. So an old service after an update takes no new work, finishes its
//! run, and exits.

use std::fs::{self, File};
use std::path::Path;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use jg_domain::common::DateTime;
use time::OffsetDateTime;
use tokio::sync::watch;

use crate::{Service, agents};

#[derive(Clone, Copy, Debug, Default)]
pub struct Presence {
    apps: usize,
    /// Runs, chat turns, builds and installs.
    work: usize,
    /// The director quit the app: every run pauses. A new app ends this.
    quitting: bool,
}

pub enum Guard {
    App(Arc<Service>),
    Work(Arc<Service>),
}

impl Drop for Guard {
    fn drop(&mut self) {
        match self {
            Self::App(service) => service.presence.send_modify(|p| p.apps -= 1),
            Self::Work(service) => service.presence.send_modify(|p| p.work -= 1),
        }
    }
}

impl Service {
    /// Counts one connected app until the guard drops.
    pub fn app(self: &Arc<Self>) -> Guard {
        self.presence.send_modify(|presence| {
            presence.apps += 1;
            presence.quitting = false;
        });
        Guard::App(Arc::clone(self))
    }

    /// Keeps the service open until the guard drops.
    pub fn work(self: &Arc<Self>) -> Guard {
        self.presence.send_modify(|presence| presence.work += 1);
        Guard::Work(Arc::clone(self))
    }

    /// Pauses every run. The service exits when they have stopped and the app has gone. While
    /// another app is connected, the runs go on for it.
    pub fn pause_all(&self) {
        self.presence
            .send_modify(|presence| presence.quitting = presence.apps == 1);
    }

    /// Whether new work can start.
    pub fn takes_work(&self) -> bool {
        let presence = self.presence.borrow();
        presence.apps > 0 && !presence.quitting
    }

    /// Returns when the director quits the app.
    pub async fn quit(&self) {
        let mut presence = self.presence.subscribe();
        if presence
            .wait_for(|presence| presence.quitting)
            .await
            .is_err()
        {
            std::future::pending::<()>().await;
        }
    }

    /// Returns when the director quits the app, or lets the goblins rest.
    pub async fn halt(&self) {
        let mut pushes = self.pushes.subscribe();
        let rest = async {
            while !self.agents.rests() {
                agents::until_changed(&mut pushes).await;
            }
        };
        tokio::select! {
            () = self.quit() => {}
            () = rest => {}
        }
    }

    /// The end of the subscription's limit, while it lasts. No run starts before it.
    pub fn limited_until(&self) -> Option<DateTime> {
        let until = *self.limit.lock().unwrap_or_else(PoisonError::into_inner);
        until.filter(|until| *until > OffsetDateTime::now_utc())
    }

    pub fn set_limit(&self, until: Option<DateTime>) {
        *self.limit.lock().unwrap_or_else(PoisonError::into_inner) = until;
    }
}

/// Returns when no app is connected and nothing runs: after `after`, or at once when the director
/// quit the app.
pub async fn idle_exit(mut presence: watch::Receiver<Presence>, after: Duration) {
    let idle = |presence: &Presence| presence.apps == 0 && presence.work == 0;
    loop {
        let quitting = match presence.wait_for(idle).await {
            Ok(presence) => presence.quitting,
            Err(_) => return,
        };
        let wait = if quitting { Duration::ZERO } else { after };
        tokio::select! {
            () = tokio::time::sleep(wait) => return,
            changed = presence.wait_for(|presence| !idle(presence)) => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// In the folder of a build, held by the service that runs from it.
const IN_USE: &str = "in-use.lock";

/// When this service runs from the folder of its build in `versions`, holds that folder and
/// deletes the others that no service runs from. The folder is free again when the file drops.
pub fn hold_version(program: &Path, versions: &Path) -> Option<File> {
    let versions = versions.canonicalize().ok()?;
    let own = program.canonicalize().ok()?.parent()?.to_path_buf();
    if own.parent() != Some(&versions) {
        return None;
    }
    let lock = File::create(own.join(IN_USE)).ok()?;
    lock.try_lock_shared().ok()?;
    for folder in fs::read_dir(&versions).ok()?.flatten() {
        let folder = folder.path();
        // A folder with no lock file is a new build that starts now.
        let Ok(other) = File::open(folder.join(IN_USE)) else {
            continue;
        };
        if folder != own && other.try_lock().is_ok() {
            // Windows does not delete an open file.
            drop(other);
            if let Err(error) = fs::remove_dir_all(&folder) {
                tracing::warn!(folder = %folder.display(), %error, "cannot delete an old version");
            }
        }
    }
    Some(lock)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_version_goes_when_no_service_runs_from_it() {
        let home = tempfile::tempdir().unwrap();
        let versions = home.path().join("versions");
        let program = |version: &str| {
            let folder = versions.join(version);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("jamgoblind"), "").unwrap();
            folder.join("jamgoblind")
        };
        let (one, two, three) = (program("1"), program("2"), program("3"));
        assert!(hold_version(&home.path().join("jamgoblind"), &versions).is_none());

        let first = hold_version(&one, &versions).unwrap();
        let second = hold_version(&two, &versions).unwrap();
        assert!(one.is_file(), "the old service still runs");
        assert!(three.is_file(), "it has not started yet");
        drop(first);
        drop(second);
        // A program that another test starts now holds the lock too, for an instant.
        let deleted = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            let _second = hold_version(&two, &versions).unwrap();
            !one.exists()
        });
        assert!(deleted);
        assert!(two.is_file() && three.is_file());
    }
}
