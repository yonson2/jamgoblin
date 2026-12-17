//! Demo mode: plays a project's run and chat logs again, at their recorded pace divided by `speed`.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use jg_domain::common::{ProjectId, RelPath};
use jg_domain::event::{Event, EventLine, parse_line, split_message};
use jg_domain::snapshot::{LogRef, ProjectSnapshot};
use jg_protocol::PushEvent;
use tokio::time::{Instant, sleep, sleep_until};

use crate::projects::LoadedProject;

const PIECE_CHARS: usize = 24;
const PIECE_GAP: Duration = Duration::from_millis(40);
const LOOP_GAP: Duration = Duration::from_secs(5);

struct Item {
    name: String,
    log: LogRef,
    index: u32,
    line: EventLine,
}

pub async fn run(project: Arc<LoadedProject>, speed: f64) {
    let root = project.root.clone();
    let snapshot = project.full_snapshot();
    let items = match tokio::task::spawn_blocking(move || collect(&root, &snapshot)).await {
        Ok(items) => items,
        Err(error) => {
            tracing::error!(%error, "replay could not read the logs");
            return;
        }
    };
    let Some(start_ts) = items.first().map(|item| item.line.ts) else {
        tracing::info!(project = project.id.as_str(), "nothing to replay");
        return;
    };
    let send = |event: PushEvent| {
        let _ = project.events.send(event);
    };
    loop {
        let start = Instant::now();
        for item in &items {
            let offset = (item.line.ts - start_ts).unsigned_abs();
            sleep_until(start + offset.div_f64(speed)).await;
            if let Event::Message { text, .. } = &item.line.event {
                for piece in split_message(text, PIECE_CHARS) {
                    let delta = EventLine {
                        event: Event::TextDelta { text: piece },
                        ..item.line.clone()
                    };
                    send(push(&project.id, item, None, delta));
                    sleep(PIECE_GAP.div_f64(speed)).await;
                }
            }
            send(push(&project.id, item, Some(item.index), item.line.clone()));
        }
        sleep(LOOP_GAP.div_f64(speed)).await;
        send(PushEvent::ReplayRestart {
            project: project.id.clone(),
        });
        send(project.client_snapshot());
    }
}

fn push(project: &ProjectId, item: &Item, index: Option<u32>, line: EventLine) -> PushEvent {
    PushEvent::RunEvent {
        project: project.clone(),
        log: item.log.clone(),
        index,
        line,
    }
}

/// Every parsed line of every run and chat log, in replay order: by `ts`, then log name, then index.
fn collect(root: &Path, snapshot: &ProjectSnapshot) -> Vec<Item> {
    let mut logs: Vec<&LogRef> = Vec::new();
    let all = snapshot.runs.iter().map(|run| &run.cursor.log);
    for log in all.chain(snapshot.chat.iter().map(|cursor| &cursor.log)) {
        if !logs.contains(&log) {
            logs.push(log);
        }
    }
    let mut items = Vec::new();
    for log in logs {
        let Some(path) = jg_store::log_path(root, log) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let rel_path = RelPath::new(name.as_str());
        for (text, index) in text.lines().zip(0u32..) {
            if let Ok(line) = parse_line(&rel_path, index + 1, text) {
                items.push(Item {
                    name: name.clone(),
                    log: log.clone(),
                    index,
                    line,
                });
            }
        }
    }
    items.sort_by(|a, b| (a.line.ts, &a.name, a.index).cmp(&(b.line.ts, &b.name, b.index)));
    items
}
