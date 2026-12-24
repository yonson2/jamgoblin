//! Task files: `.jamgoblin/tasks/NNNN-slug.md`, whatever the status.

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
pub use crate::common::TaskId;
use crate::common::{
    Date, Entry, ItemRef, RelPath, TomlWriter, date_from_toml, field_error, format_date,
    parse_markdown,
};
use crate::decision::{Decision, DecisionStatus};
use crate::frontmatter;
use crate::note::NoteId;
use crate::review::ReviewPoint;

word_enum!(TaskStatus {
    Open = "open",
    Active = "active",
    Done = "done",
});

word_enum!(
    /// Audio covers music, sound effects and voice. Qa is the second-opinion desk.
    Department {
        Producer = "producer",
        Art = "art",
        Audio = "audio",
        Story = "story",
        Code = "code",
        Qa = "qa",
    }
);

/// The board column, derived from the status and the dependencies. Never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Ready,
    Blocked,
    Active,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub status: TaskStatus,
    pub department: Department,
    pub milestone: String,
    pub depends_on: Vec<ItemRef>,
    pub reviews: Vec<ReviewPoint>,
    /// The name of the thing in the game that the task changes. Its goblin stands there.
    pub thing: Option<String>,
    /// The director's note that the task answers.
    pub note: Option<NoteId>,
    pub created: Date,
    pub updated: Date,
    pub body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTask {
    id: TaskId,
    title: String,
    status: TaskStatus,
    department: Department,
    milestone: String,
    #[serde(default)]
    depends_on: Vec<ItemRef>,
    #[serde(default)]
    reviews: Vec<ReviewPoint>,
    thing: Option<String>,
    note: Option<NoteId>,
    created: toml::value::Datetime,
    updated: toml::value::Datetime,
}

pub fn parse_task(path: &RelPath, text: &str) -> Result<Task, CheckFailure> {
    let (raw, body): (RawTask, String) = parse_markdown(path, text)?;
    Ok(Task {
        id: raw.id,
        title: raw.title,
        status: raw.status,
        department: raw.department,
        milestone: raw.milestone,
        depends_on: raw.depends_on,
        reviews: raw.reviews,
        thing: raw.thing,
        note: raw.note,
        created: date_from_toml(&raw.created).map_err(|e| field_error(path, "created", e))?,
        updated: date_from_toml(&raw.updated).map_err(|e| field_error(path, "updated", e))?,
        body,
    })
}

pub fn write_task(task: &Task) -> String {
    let header = TomlWriter::default()
        .str("id", &task.id.to_string())
        .str("title", &task.title)
        .str("status", task.status.as_str())
        .str("department", task.department.as_str())
        .str("milestone", &task.milestone)
        .list("depends_on", &task.depends_on)
        .list("reviews", &task.reviews)
        .opt_str("thing", task.thing.as_deref())
        .opt_str("note", task.note.as_ref().map(NoteId::as_str))
        .raw("created", format_date(task.created))
        .raw("updated", format_date(task.updated))
        .finish();
    frontmatter::join(&header, &task.body)
}

/// True when the item exists and is done (a task) or decided (a decision).
pub fn is_finished(item: ItemRef, tasks: &[Entry<Task>], decisions: &[Entry<Decision>]) -> bool {
    match item {
        ItemRef::Task(id) => tasks
            .iter()
            .filter_map(|entry| entry.ok())
            .any(|task| task.id == id && task.status == TaskStatus::Done),
        ItemRef::Decision(id) => decisions
            .iter()
            .filter_map(|entry| entry.ok())
            .any(|decision| decision.id == id && decision.status() == DecisionStatus::Decided),
    }
}

/// True when `task` would wait for itself if it depended on `items`: no worker could ever start it.
pub fn waits_for_itself(task: TaskId, items: &[ItemRef], tasks: &[Entry<Task>]) -> bool {
    let mut seen = Vec::new();
    let mut next = items.to_vec();
    while let Some(item) = next.pop() {
        let ItemRef::Task(id) = item else { continue };
        if id == task {
            return true;
        }
        if !seen.contains(&id) {
            seen.push(id);
            let found = tasks.iter().filter_map(Entry::ok).find(|t| t.id == id);
            next.extend(found.into_iter().flat_map(|task| &task.depends_on));
        }
    }
    false
}

pub fn board_column(task: &Task, tasks: &[Entry<Task>], decisions: &[Entry<Decision>]) -> Column {
    match task.status {
        TaskStatus::Active => Column::Active,
        TaskStatus::Done => Column::Done,
        TaskStatus::Open
            if task
                .depends_on
                .iter()
                .all(|&item| is_finished(item, tasks, decisions)) =>
        {
            Column::Ready
        }
        TaskStatus::Open => Column::Blocked,
    }
}
