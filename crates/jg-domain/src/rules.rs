//! Checks across the files of a project, in memory. Reads nothing from disk.

use std::collections::BTreeMap;

use crate::asset::sidecar_path;
use crate::check::CheckFailure;
use crate::common::{Entry, ItemRef, ProjectData, RelPath};
use crate::task::{TaskStatus, is_finished};

/// Every failed check of a project: the files that do not parse, then the rules across files.
pub fn check(data: &ProjectData) -> Vec<CheckFailure> {
    let mut failures = Vec::new();
    failures.extend(parse_failures(std::slice::from_ref(&data.config)));
    failures.extend(parse_failures(&data.tasks));
    failures.extend(parse_failures(&data.decisions));
    failures.extend(parse_failures(&data.reviews));
    failures.extend(parse_failures(&data.sidecars));
    failures.extend(parse_failures(&data.rights));

    let task_ids = data
        .tasks
        .iter()
        .filter_map(|e| e.ok().map(|t| (t.id.0, &e.path)));
    duplicates(task_ids, "task", &mut failures);
    let decision_ids = data
        .decisions
        .iter()
        .filter_map(|e| e.ok().map(|d| (d.id.0, &e.path)));
    duplicates(decision_ids, "decision", &mut failures);

    for entry in &data.tasks {
        let Some(task) = entry.ok() else { continue };
        for &item in &task.depends_on {
            if !exists(item, data) {
                failures.push(CheckFailure::new(
                    &entry.path,
                    None,
                    format!("depends on {item}, which does not exist"),
                ));
            } else if task.status == TaskStatus::Active
                && !is_finished(item, &data.tasks, &data.decisions)
            {
                failures.push(CheckFailure::new(
                    &entry.path,
                    None,
                    format!("is active, but {item} is not finished yet"),
                ));
            }
        }
    }

    for media in data.files.keys() {
        let source_dir = media.is_in("art-src") || media.is_in("audio-src");
        let path = sidecar_path(media);
        if source_dir && !data.sidecars.iter().any(|entry| entry.path == path) {
            failures.push(CheckFailure::new(media, None, "has no sidecar file"));
        }
    }

    for entry in &data.rights {
        if let Some(record) = entry.ok()
            && !data.files.contains_key(&record.path)
        {
            failures.push(CheckFailure::new(
                &entry.path,
                None,
                format!(
                    "is the rights record of {}, which does not exist",
                    record.path
                ),
            ));
        }
    }

    failures.sort();
    failures
}

fn parse_failures<T>(entries: &[Entry<T>]) -> impl Iterator<Item = CheckFailure> + '_ {
    entries
        .iter()
        .filter_map(|entry| entry.parsed.as_ref().err().cloned())
}

fn duplicates<'a>(
    ids: impl Iterator<Item = (u32, &'a RelPath)>,
    what: &str,
    failures: &mut Vec<CheckFailure>,
) {
    let mut seen: BTreeMap<u32, &RelPath> = BTreeMap::new();
    for (id, path) in ids {
        if let Some(first) = seen.get(&id) {
            failures.push(CheckFailure::new(
                path,
                None,
                format!("uses {what} number {id:04}, which {first} already uses"),
            ));
        } else {
            seen.insert(id, path);
        }
    }
}

fn exists(item: ItemRef, data: &ProjectData) -> bool {
    match item {
        ItemRef::Task(id) => data.tasks.iter().filter_map(Entry::ok).any(|t| t.id == id),
        ItemRef::Decision(id) => data
            .decisions
            .iter()
            .filter_map(Entry::ok)
            .any(|d| d.id == id),
    }
}
