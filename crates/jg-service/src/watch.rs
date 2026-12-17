//! Watches a project folder. Each burst of changes gives one reload and one new snapshot.

use std::path::{Path, PathBuf};
use std::sync::Weak;
use std::time::Duration;

use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};

use crate::projects::LoadedProject;

pub type Watcher = Debouncer<notify::RecommendedWatcher, RecommendedCache>;

const BURST: Duration = Duration::from_millis(150);

/// Changes under these folders never reload the project.
const IGNORED: &[&str] = &[".git", "game/.godot"];

pub fn start(project: Weak<LoadedProject>, root: &Path) -> Option<Watcher> {
    let ignored: Vec<PathBuf> = IGNORED.iter().map(|dir| root.join(dir)).collect();
    let handler = move |result: DebounceEventResult| {
        let events = match result {
            Ok(events) => events,
            Err(errors) => {
                tracing::warn!(?errors, "watch errors");
                return;
            }
        };
        let relevant = events
            .iter()
            .flat_map(|event| &event.paths)
            .any(|path| !ignored.iter().any(|dir| path.starts_with(dir)));
        // The handler runs on the debouncer's thread, so the blocking reload is fine here.
        if relevant && let Some(project) = project.upgrade() {
            project.reload();
        }
    };
    let watcher = new_debouncer(BURST, None, handler).and_then(|mut debouncer| {
        debouncer.watch(root, RecursiveMode::Recursive)?;
        Ok(debouncer)
    });
    match watcher {
        Ok(watcher) => Some(watcher),
        Err(error) => {
            tracing::warn!(%error, root = %root.display(), "cannot watch the project");
            None
        }
    }
}
