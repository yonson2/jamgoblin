//! Watches a project folder. Each burst of changes gives one reload and one new snapshot.

use std::path::Path;
use std::sync::Weak;
use std::time::Duration;

use jg_domain::common::RelPath;
use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};

use crate::projects::LoadedProject;
use crate::recorder::OwnWrites;

pub type Watcher = Debouncer<notify::RecommendedWatcher, RecommendedCache>;

const BURST: Duration = Duration::from_millis(150);

pub fn start(project: Weak<LoadedProject>, root: &Path, own_writes: OwnWrites) -> Option<Watcher> {
    let root_path = root.to_path_buf();
    // Changes in `.git`, in build output, and the service's own writes never reload the project.
    let ignored = move |path: &Path| {
        path.strip_prefix(&root_path).is_ok_and(|relative| {
            relative.starts_with(".git")
                || jg_store::is_build_output(&RelPath::new(relative.to_string_lossy()))
        }) || own_writes.is_own(path)
    };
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
            .any(|path| !ignored(path));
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
