//! The `jg` tools: how an agent changes the game's tasks and decisions. An agent never writes these
//! files itself. Each call is checked here, then the service writes the file in the main checkout.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use jg_domain::card::{CardLine, GAME_CARD, GameCard, MAX_COLOURS, write_card};
use jg_domain::common::{Date, DecisionId, Entry, ItemRef, RelPath, RunId, TaskId};
use jg_domain::decision::{
    Decision, DecisionKind, DecisionOption, DecisionStatus, parse_decision, write_decision,
};
use jg_domain::event::Role;
use jg_domain::note::NoteId;
use jg_domain::review::Finding;
use jg_domain::snapshot::ProjectSnapshot;
use jg_domain::task::{Department, Task, TaskStatus, waits_for_itself, write_task};
use jg_protocol::{ReplyBody, ReplyResult, Tool};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::sync::mpsc;

use crate::git::{Repo, work_message};
use crate::new_game::slug;
use crate::notes;
use crate::projects::{LoadedProject, rejected};
use crate::recorder::Secrets;

const MAX_TITLE: usize = 80;
const LOG: &str = "## Work log";
/// The start of the entry in the log that `close_task` writes.
pub const DONE: &str = "Done: ";

/// The run that a tool call acts for. A call can only touch this run's project and task.
pub struct Run {
    pub project: Arc<LoadedProject>,
    pub role: Role,
    /// A worker's task.
    pub task: Option<TaskId>,
    pub work_folder: Option<WorkFolder>,
    pub secrets: Arc<Secrets>,
    pub requests: mpsc::UnboundedSender<Request>,
}

/// Where a worker works, and what its commits say.
pub struct WorkFolder {
    pub path: PathBuf,
    /// The department and the task.
    pub label: String,
    pub run: RunId,
}

/// What the owner of the run must act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// The run pauses until the director allows or denies one path.
    WriteAccess { path: RelPath, reason: String },
    /// The run needs a decision, so its task waits.
    Question { text: String },
    /// The worker is finished. The service's own check decides if the work goes into the game.
    TaskClosed,
    /// What the reviewer found, and what it did not look at.
    Review {
        findings: Vec<Finding>,
        not_checked: String,
    },
}

/// The tools of a run, with their JSON schemas. A draft has only its card, so the producer has no
/// way to offer a second game.
pub fn list(role: Role, draft: bool) -> Vec<Tool> {
    if draft {
        vec![describe_game()]
    } else {
        of_role(role)
    }
}

fn describe_game() -> Tool {
    let line = |line: CardLine, about: &str| json!({ "type": "string", "maxLength": line.max(), "description": about });
    let mut tool = tool(
        "describe_game",
        "Writes the card of the game, as you understood the idea. The director sees it at once. \
         Give the whole card each time.",
        &[],
        &json!({
            "name": line(CardLine::Name, "The name of the game"),
            "you_are": line(CardLine::YouAre, "Who the player is"),
            "you_do": line(CardLine::YouDo, "What the player does, with the touch or the key"),
            "you_win": line(CardLine::YouWin, "What makes it go well, and what ends it"),
            "it_feels": line(CardLine::ItFeels, "The mood and the look"),
            "you_play_it": line(CardLine::YouPlayIt, "How, not where: the director chose the places"),
            "colours": {
                "type": "array",
                "items": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" },
                "maxItems": MAX_COLOURS,
                "description": "The colours of the game's world, from dark to light",
            },
        }),
    );
    let lines = CardLine::ALL.map(CardLine::as_str);
    tool.input_schema["required"] = json!([lines.as_slice(), &["colours"]].concat());
    tool
}

#[expect(clippy::too_many_lines, reason = "a table of tools")]
fn of_role(role: Role) -> Vec<Tool> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let departments = json!({
        "type": "string",
        "enum": ["producer", "art", "audio", "story", "code", "qa"],
    });
    let depends_on = json!({
        "type": "array",
        "items": { "type": "string", "pattern": "^(task|decision):[0-9]{4,}$" },
        "description": "What must be finished first, for example \"task:0002\" or \"decision:0001\"",
    });
    let task = text("The task number, for example \"0002\"");
    let title = text("At most 80 characters");
    let body = text("Markdown with the sections Goal and Check");
    let milestone = text("For example \"First playable\"");
    let thing = text("The name of the thing in the game that changes, for example \"Knight\"");
    let note = text("The director's note that the task answers, for example \"n-0a1b2c3d4e5f\"");

    let create_task = tool(
        "create_task",
        "Makes a task. A task is one change that one worker can finish in one session.",
        &["title", "department", "milestone", "body"],
        &json!({
            "title": title, "department": departments, "milestone": milestone, "body": body,
            "depends_on": depends_on, "thing": thing, "note": note,
        }),
    );
    match role {
        Role::Producer => vec![
            create_task,
            tool(
                "update_task",
                "Changes a task that no worker has started. Give only the fields that change.",
                &["task"],
                &json!({
                    "task": task, "title": title, "department": departments,
                    "milestone": milestone, "body": body, "depends_on": depends_on,
                    "thing": thing, "note": note,
                }),
            ),
            tool(
                "close_task",
                "Closes a task that is not needed any more.",
                &["task", "reason"],
                &json!({ "task": task, "reason": text("Why it is not needed") }),
            ),
            tool(
                "propose_decision",
                "Asks the director to choose. With `decision`, it replaces a question that still \
                 waits. Only the director can decide.",
                &["title", "kind", "context", "options"],
                &json!({
                    "decision": text("The number of a waiting decision, for example \"0001\""),
                    "title": title,
                    "kind": { "type": "string", "enum": ["taste", "scope", "money", "shipping"] },
                    "context": text("Markdown: what the choice changes, in plain words"),
                    "options": {
                        "type": "array",
                        "minItems": 2,
                        "maxItems": 4,
                        "items": {
                            "type": "object",
                            "required": ["label", "description"],
                            "additionalProperties": false,
                            "properties": {
                                "label": text("A few words"),
                                "description": text("What it means and what it costs"),
                                "choice": text("The value of GAME_CHOICE that plays this option, for example \"jump-on-it\""),
                            },
                        },
                    },
                    "recommendation": text("The label of the option that you recommend"),
                    "after": text("The number of the task that puts every choice in the game. The director is asked when it is done"),
                }),
            ),
        ],
        Role::Worker => vec![
            create_task,
            tool(
                "update_task",
                "Writes a note in your task: what you did, what you chose and why, what you did \
                 not check.",
                &["note"],
                &json!({ "note": text("Markdown"), "thing": thing }),
            ),
            tool(
                "checkpoint",
                "Saves your work so far. Call it when a part works.",
                &["message"],
                &json!({ "message": text("What changed, in one line") }),
            ),
            tool(
                "report_check",
                "Writes the result of one check in your task.",
                &["check", "passed"],
                &json!({
                    "check": text("What you checked, and how"),
                    "passed": { "type": "boolean" },
                    "output": text("The part of the output that shows the failure"),
                }),
            ),
            tool(
                "request_director",
                "Asks for something that you cannot do or decide. `write_access` asks for one path \
                 outside your folder, and your session stops until the answer. `question` asks for \
                 a decision: stop the part that depends on it.",
                &["kind", "reason"],
                &json!({
                    "kind": { "type": "string", "enum": ["question", "write_access"] },
                    "reason": text("What you need and why, in plain words"),
                    "path": text("write_access: the full path"),
                }),
            ),
            tool(
                "close_task",
                "Says that your task is done. Jam Goblin then runs its own check.",
                &["summary"],
                &json!({ "summary": text("What the player gets, in one or two short sentences. The director reads \
                    it on the card of the new version") }),
            ),
        ],
        Role::Reviewer => vec![tool(
            "record_review",
            "Records your review. Call it one time, at the end. No findings is an empty list.",
            &["findings", "not_checked"],
            &json!({
                "findings": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["weight", "text"],
                        "additionalProperties": false,
                        "properties": {
                            "weight": { "type": "string", "enum": ["must", "could"] },
                            "text": text("What goes wrong, where, and how you know it"),
                        },
                    },
                },
                "not_checked": text("What you did not look at"),
            }),
        )],
    }
}

fn tool(name: &str, description: &str, required: &[&str], properties: &Value) -> Tool {
    Tool {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: json!({
            "type": "object",
            "required": required,
            "additionalProperties": false,
            "properties": properties,
        }),
    }
}

/// Runs one call (blocking). A refusal tells the agent what to do.
pub fn call(run: &Run, tool: &str, args: Value) -> ReplyResult {
    let result = match (run.role, tool) {
        (_, "describe_game") if run.project.draft => run.describe_game(args),
        _ if run.project.draft => Err("there is no game yet: describe it first".to_owned()),
        (Role::Producer | Role::Worker, "create_task") => run.create_task(args),
        (Role::Producer, "update_task") => run.change_task(args),
        (Role::Producer, "close_task") => run.drop_task(args),
        (Role::Producer, "propose_decision") => run.propose_decision(args),
        (Role::Worker, "update_task") => run.note(args),
        (Role::Worker, "checkpoint") => run.checkpoint(args),
        (Role::Worker, "report_check") => run.report_check(args),
        (Role::Worker, "request_director") => run.request_director(args),
        (Role::Worker, "close_task") => run.finish_task(args),
        (Role::Reviewer, "record_review") => run.record_review(args),
        _ => Err(format!("there is no tool \"{tool}\" for this role")),
    };
    match result {
        Ok(text) => ReplyResult::Ok(ReplyBody::Text { text }),
        Err(reason) => rejected(reason),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateTask {
    title: String,
    department: Department,
    milestone: String,
    body: String,
    #[serde(default)]
    depends_on: Vec<ItemRef>,
    thing: Option<String>,
    note: Option<NoteId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeTask {
    task: TaskId,
    title: Option<String>,
    department: Option<Department>,
    milestone: Option<String>,
    body: Option<String>,
    depends_on: Option<Vec<ItemRef>>,
    thing: Option<String>,
    note: Option<NoteId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DropTask {
    task: TaskId,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposeDecision {
    decision: Option<DecisionId>,
    title: String,
    kind: DecisionKind,
    context: String,
    options: Vec<DecisionOption>,
    recommendation: Option<String>,
    after: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    note: String,
    thing: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    message: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportCheck {
    check: String,
    passed: bool,
    output: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestDirector {
    kind: RequestKind,
    reason: String,
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RequestKind {
    Question,
    WriteAccess,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FinishTask {
    summary: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordReview {
    findings: Vec<Finding>,
    not_checked: String,
}

type Answer = Result<String, String>;

impl Run {
    /// Removes keys from every text, then reads the arguments: these files go into git.
    fn args<T: DeserializeOwned>(&self, mut args: Value) -> Result<T, String> {
        self.secrets.scrub_value(&mut args);
        serde_json::from_value(args).map_err(|error| format!("the arguments are wrong: {error}"))
    }

    fn describe_game(&self, args: Value) -> Answer {
        let card = self.args::<GameCard>(args)?.tidy()?;
        self.project.write_item(|_| {
            let answer = "The director sees the card now.".to_owned();
            Ok((RelPath::new(GAME_CARD), write_card(&card), answer))
        })
    }

    fn create_task(&self, args: Value) -> Answer {
        let args: CreateTask = self.args(args)?;
        let title = one_line("title", &args.title)?;
        let milestone = one_line("milestone", &args.milestone)?;
        let today = today();
        self.project.write_item(|snapshot| {
            exist(&args.depends_on, snapshot)?;
            let pointed = self.pointed(args.note.as_ref(), snapshot)?;
            let id = TaskId(next_number(&snapshot.tasks));
            let task = Task {
                id,
                title,
                status: TaskStatus::Open,
                department: args.department,
                milestone,
                depends_on: args.depends_on,
                reviews: Vec::new(),
                thing: args.thing.as_deref().and_then(notes::thing).or(pointed),
                note: args.note,
                created: today,
                updated: today,
                body: markdown(&args.body),
            };
            let path = format!(".jamgoblin/tasks/{id}-{}.md", slug(&task.title));
            let answer = format!("Made task {id}, \"{}\".", task.title);
            Ok((RelPath::new(path), write_task(&task), answer))
        })
    }

    /// The thing that the director points at in a note.
    fn pointed(
        &self,
        note: Option<&NoteId>,
        snapshot: &ProjectSnapshot,
    ) -> Result<Option<String>, String> {
        let Some(id) = note else { return Ok(None) };
        let (_, note) = notes::find(&self.project.root, snapshot, id)
            .ok_or_else(|| format!("there is no note \"{id}\""))?;
        Ok(note.point.thing)
    }

    fn change_task(&self, args: Value) -> Answer {
        let args: ChangeTask = self.args(args)?;
        self.edit_task(args.task, |task, snapshot| {
            if task.status != TaskStatus::Open {
                return Err(format!(
                    "task {} is {}: make a new task for more work",
                    task.id,
                    task.status.as_str()
                ));
            }
            if let Some(title) = &args.title {
                task.title = one_line("title", title)?;
            }
            if let Some(milestone) = &args.milestone {
                task.milestone = one_line("milestone", milestone)?;
            }
            if let Some(department) = args.department {
                task.department = department;
            }
            if let Some(body) = &args.body {
                task.body = markdown(body);
            }
            if let Some(note) = args.note {
                task.thing = self.pointed(Some(&note), snapshot)?;
                task.note = Some(note);
            }
            if let Some(thing) = &args.thing {
                task.thing = notes::thing(thing);
            }
            if let Some(depends_on) = args.depends_on {
                exist(&depends_on, snapshot)?;
                if waits_for_itself(task.id, &depends_on, &snapshot.tasks) {
                    return Err(format!("then task {} waits for itself", task.id));
                }
                task.depends_on = depends_on;
            }
            Ok(format!("Changed task {}.", task.id))
        })
    }

    fn drop_task(&self, args: Value) -> Answer {
        let args: DropTask = self.args(args)?;
        self.edit_task(args.task, |task, _| {
            if task.status != TaskStatus::Open {
                return Err(format!("task {} is {}", task.id, task.status.as_str()));
            }
            log(
                &mut task.body,
                &format!("Closed, not needed: {}", args.reason),
            );
            task.status = TaskStatus::Done;
            Ok(format!("Closed task {}.", task.id))
        })
    }

    fn propose_decision(&self, args: Value) -> Answer {
        let args: ProposeDecision = self.args(args)?;
        let title = one_line("title", &args.title)?;
        if !(2..=4).contains(&args.options.len()) {
            return Err("give two to four options".to_owned());
        }
        for (index, option) in args.options.iter().enumerate() {
            one_line("option label", &option.label)?;
            if args.options[..index]
                .iter()
                .any(|o| o.label == option.label)
            {
                return Err(format!("two options have the label \"{}\"", option.label));
            }
        }
        self.project.write_item(|snapshot| {
            if let Some(after) = args.after
                && find(&snapshot.tasks, |task| task.id == after).is_none()
            {
                return Err(format!("there is no task {after}"));
            }
            let (id, path) = match args.decision {
                None => {
                    let id = DecisionId(next_number(&snapshot.decisions));
                    let path = format!(".jamgoblin/decisions/{id}-{}.md", slug(&title));
                    (id, RelPath::new(path))
                }
                Some(id) => {
                    let (path, decision) = find(&snapshot.decisions, |decision| decision.id == id)
                        .ok_or_else(|| format!("there is no decision {id}"))?;
                    if decision.status() == DecisionStatus::Decided {
                        return Err(format!("the director already decided {id}"));
                    }
                    (id, path.clone())
                }
            };
            let text = write_decision(&Decision {
                id,
                title,
                kind: args.kind,
                options: args.options,
                recommendation: args.recommendation,
                after: args.after,
                decided_at: None,
                choice: None,
                body: format!("## Context\n\n{}", markdown(&args.context)),
            });
            // The parser holds the rules for a decision, for example a recommendation that exists.
            parse_decision(&path, &text).map_err(|failure| failure.problem)?;
            Ok((path, text, format!("Asked the director: decision {id}.")))
        })
    }

    fn note(&self, args: Value) -> Answer {
        let args: Note = self.args(args)?;
        self.edit_task(self.task.ok_or("this run has no task")?, |task, _| {
            log(&mut task.body, &args.note);
            if let Some(thing) = &args.thing {
                task.thing = notes::thing(thing);
            }
            Ok("Written in the task.".to_owned())
        })
    }

    fn report_check(&self, args: Value) -> Answer {
        let args: ReportCheck = self.args(args)?;
        let result = if args.passed { "passed" } else { "failed" };
        let mut line = format!("Check {result}: {}", args.check);
        if let Some(output) = args.output {
            let _ = write!(line, "\n\n```\n{}\n```", output.replace("```", "'''"));
        }
        self.log_in_task(&line)?;
        Ok("Written in the task.".to_owned())
    }

    fn checkpoint(&self, args: Value) -> Answer {
        let args: Checkpoint = self.args(args)?;
        let folder = self.work_folder.as_ref().ok_or("there is no work folder")?;
        let saved = Repo::open(&self.project.root)
            .and_then(|repo| repo.work_folder(&folder.path))
            .and_then(|git| {
                let message = work_message(&folder.label, &args.message, folder.run.as_str());
                git.checkpoint(&message)
            })
            .map_err(|error| format!("cannot save: {error:#}"))?;
        Ok(match saved {
            Some(_) => "Saved.".to_owned(),
            None => "Nothing changed since the last checkpoint.".to_owned(),
        })
    }

    fn request_director(&self, args: Value) -> Answer {
        let args: RequestDirector = self.args(args)?;
        let reason = args.reason.trim().to_owned();
        if reason.is_empty() {
            return Err("say what you need and why".to_owned());
        }
        let (request, answer) = match args.kind {
            RequestKind::Question => (
                Request::Question { text: reason },
                "Asked. Do not guess the answer: stop the part that depends on it.",
            ),
            RequestKind::WriteAccess => {
                let path = args.path.ok_or("`write_access` needs a path")?;
                if !std::path::Path::new(&path).is_absolute() {
                    return Err("give the full path".to_owned());
                }
                // The run sandbox opens only a path that exists.
                if !std::path::Path::new(&path).exists() {
                    return Err(format!("{path} does not exist: ask for its folder"));
                }
                let path = RelPath::new(path);
                (
                    Request::WriteAccess { path, reason },
                    "Asked. Your session stops now, and starts again with the answer.",
                )
            }
        };
        self.send(request)?;
        Ok(answer.to_owned())
    }

    fn finish_task(&self, args: Value) -> Answer {
        let args: FinishTask = self.args(args)?;
        self.log_in_task(&format!("{DONE}{}", args.summary))?;
        self.send(Request::TaskClosed)?;
        Ok("Closed. End your turn: Jam Goblin checks the work now.".to_owned())
    }

    fn record_review(&self, args: Value) -> Answer {
        let mut args: RecordReview = self.args(args)?;
        for finding in &mut args.findings {
            finding.text = finding.text.trim().to_owned();
            if finding.text.is_empty() {
                return Err("say what goes wrong in each finding".to_owned());
            }
        }
        self.send(Request::Review {
            findings: args.findings,
            not_checked: args.not_checked.trim().to_owned(),
        })?;
        Ok("The review is recorded. End your turn.".to_owned())
    }

    fn send(&self, request: Request) -> Result<(), String> {
        self.requests
            .send(request)
            .map_err(|_| "the run has ended".to_owned())
    }

    fn log_in_task(&self, text: &str) -> Answer {
        let id = self.task.ok_or("this run has no task")?;
        self.edit_task(id, |task, _| {
            log(&mut task.body, text);
            Ok(String::new())
        })
    }

    fn edit_task(
        &self,
        id: TaskId,
        edit: impl FnOnce(&mut Task, &ProjectSnapshot) -> Answer,
    ) -> Answer {
        self.project.write_item(|snapshot| {
            let (path, task) = find(&snapshot.tasks, |task| task.id == id)
                .ok_or_else(|| format!("there is no task {id}"))?;
            let mut task = task.clone();
            let answer = edit(&mut task, snapshot)?;
            task.updated = today();
            Ok((path.clone(), write_task(&task), answer))
        })
    }
}

/// The service moves a task along. A task that has the status already stays as it is.
pub fn set_status(project: &LoadedProject, id: TaskId, status: TaskStatus) -> Result<(), String> {
    project
        .write_item(|snapshot| {
            let (path, task) = find(&snapshot.tasks, |task| task.id == id)
                .ok_or_else(|| format!("there is no task {id}"))?;
            let mut task = task.clone();
            if task.status != status {
                task.status = status;
                task.updated = today();
            }
            Ok((path.clone(), write_task(&task), String::new()))
        })
        .map(drop)
}

/// The director does not want a task that is not done. Returns its title.
pub fn leave_out(project: &LoadedProject, id: TaskId) -> Result<String, String> {
    project.write_item(|snapshot| {
        let (path, task) = find(&snapshot.tasks, |task| task.id == id)
            .ok_or_else(|| format!("there is no task {id}"))?;
        if task.status == TaskStatus::Done {
            return Err("this is done already".to_owned());
        }
        let mut task = task.clone();
        task.status = TaskStatus::Done;
        task.updated = today();
        log(&mut task.body, "The director left it out.");
        Ok((path.clone(), write_task(&task), task.title.clone()))
    })
}

/// Makes an open decision from a worker's question. The task is open again, and waits for it.
pub fn ask_question(
    project: &LoadedProject,
    task: TaskId,
    question: &str,
) -> Result<DecisionId, String> {
    let mut made = None;
    project.write_item(|snapshot| {
        let id = DecisionId(next_number(&snapshot.decisions));
        made = Some(id);
        let first = question.lines().next().unwrap_or_default().trim();
        let mut title: String = first.chars().take(MAX_TITLE).collect();
        if title.len() < first.len() {
            title.pop();
            title.push('…');
        }
        let path = format!(".jamgoblin/decisions/{id}-{}.md", slug(&title));
        let text = write_decision(&Decision {
            id,
            title,
            kind: DecisionKind::Scope,
            options: Vec::new(),
            recommendation: None,
            after: None,
            decided_at: None,
            choice: None,
            body: format!("## Context\n\nTask {task} asks:\n\n{}", markdown(question)),
        });
        Ok((RelPath::new(path), text, String::new()))
    })?;
    let decision = made.ok_or("no decision was made")?;
    project.write_item(|snapshot| {
        let (path, task) = find(&snapshot.tasks, |item| item.id == task)
            .ok_or_else(|| format!("there is no task {task}"))?;
        let mut task = task.clone();
        task.status = TaskStatus::Open;
        task.depends_on.push(ItemRef::Decision(decision));
        task.updated = today();
        Ok((path.clone(), write_task(&task), String::new()))
    })?;
    Ok(decision)
}

fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

pub fn find<T>(entries: &[Entry<T>], is_it: impl Fn(&T) -> bool) -> Option<(&RelPath, &T)> {
    entries
        .iter()
        .find_map(|entry| Some((&entry.path, entry.ok().filter(|item| is_it(item))?)))
}

/// One more than the highest number in a file name, so a broken file keeps its number.
fn next_number<T>(entries: &[Entry<T>]) -> u32 {
    let number = |entry: &Entry<T>| {
        entry
            .path
            .file_name()
            .split('-')
            .next()?
            .parse::<u32>()
            .ok()
    };
    entries.iter().filter_map(number).max().unwrap_or(0) + 1
}

fn exist(items: &[ItemRef], snapshot: &ProjectSnapshot) -> Result<(), String> {
    for item in items {
        let exists = match *item {
            ItemRef::Task(id) => find(&snapshot.tasks, |task| task.id == id).is_some(),
            ItemRef::Decision(id) => {
                find(&snapshot.decisions, |decision| decision.id == id).is_some()
            }
        };
        if !exists {
            return Err(format!("{item} does not exist"));
        }
    }
    Ok(())
}

fn one_line(field: &str, text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() || text.contains('\n') || text.chars().count() > MAX_TITLE {
        return Err(format!(
            "the {field} must be one line of 1 to {MAX_TITLE} characters"
        ));
    }
    Ok(text.to_owned())
}

/// Ends with one newline.
fn markdown(text: &str) -> String {
    format!("{}\n", text.trim())
}

/// Adds one entry to the log at the end of a task.
fn log(body: &mut String, text: &str) {
    if !body.contains(LOG) {
        *body = format!("{}\n\n{LOG}\n", body.trim_end());
    }
    let text = text.trim().replace('\n', "\n  ");
    let _ = write!(body, "\n- {text}\n");
}

#[cfg(test)]
pub mod tests {
    use tempfile::TempDir;

    use jg_domain::review::Weight;

    use super::*;
    use crate::projects::Projects;

    pub struct Rig {
        _home: TempDir,
        pub run: Run,
        pub requests: mpsc::UnboundedReceiver<Request>,
    }

    /// A run in a new game. A worker gets task 0001.
    pub async fn rig(role: Role) -> Rig {
        let home = tempfile::tempdir().unwrap();
        let root = crate::new_game::tests::moss_knight(home.path());
        let projects = Projects::new(None, home.path().join("data"));
        let ReplyResult::Ok(ReplyBody::Opened { project }) = projects.open(root).await else {
            panic!("the game did not open");
        };
        let (requests, received) = mpsc::unbounded_channel();
        let mut run = Run {
            project: projects.get(&project).unwrap(),
            role: Role::Producer,
            task: None,
            work_folder: None,
            secrets: Arc::new(Secrets::new(["pixellab-0123456789".to_owned()])),
            requests,
        };
        if role == Role::Reviewer {
            run.role = role;
        }
        if role == Role::Worker {
            ok(
                &run,
                "create_task",
                json_task("Core loop", &["decision:0001"]),
            );
            run.role = role;
            run.task = Some(TaskId(1));
            let folder = home.path().join("data/work");
            std::fs::create_dir_all(home.path().join("data")).unwrap();
            let repo = Repo::open(&run.project.root).unwrap();
            let git = repo.work_folder(&folder).unwrap();
            git.start_task("task/0001-r-1").unwrap();
            run.work_folder = Some(WorkFolder {
                path: folder,
                label: "Code 0001".to_owned(),
                run: "r-1".parse().unwrap(),
            });
        }
        Rig {
            _home: home,
            run,
            requests: received,
        }
    }

    fn json_task(title: &str, depends_on: &[&str]) -> Value {
        json!({
            "title": title, "department": "code", "milestone": "First playable",
            "body": "## Goal\n\nThe knight jumps.", "depends_on": depends_on,
        })
    }

    fn ok(run: &Run, tool: &str, args: Value) -> String {
        match call(run, tool, args) {
            ReplyResult::Ok(ReplyBody::Text { text }) => text,
            other => panic!("{tool}: {other:?}"),
        }
    }

    fn refused(run: &Run, tool: &str, args: Value) -> String {
        match call(run, tool, args) {
            ReplyResult::Rejected { reason } => reason,
            other => panic!("{tool}: {other:?}"),
        }
    }

    fn task(run: &Run, id: u32) -> Task {
        let snapshot = run.project.full_snapshot();
        assert_eq!(snapshot.checks, []);
        let (_, task) = find(&snapshot.tasks, |task| task.id == TaskId(id)).unwrap();
        task.clone()
    }

    #[tokio::test]
    async fn the_producer_plans_the_work() {
        let rig = rig(Role::Producer).await;
        let run = &rig.run;
        let answer = ok(
            run,
            "create_task",
            json_task("Core loop", &["decision:0001"]),
        );
        assert_eq!(answer, "Made task 0001, \"Core loop\".");
        ok(
            run,
            "create_task",
            json_task("Title screen", &["task:0001"]),
        );
        let file = run
            .project
            .root
            .join(".jamgoblin/tasks/0002-title-screen.md");
        assert!(file.is_file());

        let missing = refused(run, "create_task", json_task("Sound", &["task:0009"]));
        assert_eq!(missing, "task:0009 does not exist");
        let turn = json!({ "task": "0001", "depends_on": ["task:0002"] });
        assert!(refused(run, "update_task", turn).contains("waits for itself"));
        refused(run, "create_task", json_task("two\nlines", &[]));
        refused(run, "create_task", json!({ "title": "No body" }));

        ok(
            run,
            "update_task",
            json!({ "task": "0002", "title": "Titles", "department": "art" }),
        );
        let changed = task(run, 2);
        assert_eq!(
            (changed.title.as_str(), changed.department),
            ("Titles", Department::Art)
        );
        assert_eq!(changed.body, "## Goal\n\nThe knight jumps.\n");

        ok(
            run,
            "close_task",
            json!({ "task": "0002", "reason": "The game has no titles" }),
        );
        assert_eq!(task(run, 2).status, TaskStatus::Done);
        assert!(refused(run, "update_task", json!({ "task": "0002" })).contains("is done"));
        for tool in ["checkpoint", "request_director", "decide"] {
            assert!(refused(run, tool, json!({})).contains("no tool"));
        }
    }

    #[tokio::test]
    async fn a_task_answers_a_note() {
        let rig = rig(Role::Producer).await;
        let run = &rig.run;
        let root = &run.project.root;
        let note = notes::save(root, notes::tests::new_note("Knight")).unwrap();
        let said = jg_domain::event::EventLine {
            v: 0,
            ts: OffsetDateTime::now_utc(),
            run: "c-1".parse().unwrap(),
            seq: 1,
            event: jg_domain::event::Event::Message {
                role: "director".into(),
                text: "The cape opens too late".into(),
                note: Some(note.clone()),
            },
        };
        let day = root.join(".jamgoblin/chat/2026-12-24.jsonl");
        jg_store::append(&day, &said).unwrap();

        let with = |note: &str| {
            let mut args = json_task("The cape", &[]);
            args["note"] = note.into();
            args
        };
        ok(run, "create_task", with(note.id.as_str()));
        let made = task(run, 1);
        assert_eq!(made.thing.as_deref(), Some("Knight"));
        assert_eq!(made.note, Some(note.id));
        assert_eq!(
            refused(run, "create_task", with("n-9")),
            "there is no note \"n-9\""
        );
        ok(
            run,
            "update_task",
            json!({ "task": "0001", "thing": "Cape\n" }),
        );
        assert_eq!(task(run, 1).thing.as_deref(), Some("Cape"));
        let text = crate::worker::instructions(
            Role::Worker,
            root,
            &task(run, 1),
            &run.project.full_snapshot(),
        );
        assert!(text.contains("The cape opens too late\n\nThe director points at \"Knight\""));
    }

    #[tokio::test]
    async fn only_the_director_decides() {
        let rig = rig(Role::Producer).await;
        let run = &rig.run;
        let ask = |options: &[&str], recommendation: &str| {
            let options: Vec<Value> = options
                .iter()
                .map(|label| json!({ "label": label, "description": "One week of work" }))
                .collect();
            json!({
                "decision": "0001", "title": "The tower", "kind": "taste",
                "context": "A knight made of moss climbs a tower.",
                "options": options, "recommendation": recommendation,
            })
        };
        ok(
            run,
            "propose_decision",
            ask(&["Make it", "Change it"], "Make it"),
        );
        let snapshot = run.project.full_snapshot();
        assert_eq!(snapshot.decisions.len(), 1);
        let decision = snapshot.decisions[0].ok().unwrap();
        assert_eq!(decision.status(), DecisionStatus::Waiting);
        assert_eq!(decision.options.len(), 2);

        refused(run, "propose_decision", ask(&["Make it"], "Make it"));
        refused(run, "propose_decision", ask(&["A", "A"], "A"));
        refused(run, "propose_decision", ask(&["A", "B"], "C"));
        let mut chosen = ask(&["A", "B"], "A");
        chosen["choice"] = json!("A");
        assert!(refused(run, "propose_decision", chosen).contains("choice"));

        let (path, decision) = find(&snapshot.decisions, |_| true).unwrap();
        let decided = Decision {
            choice: Some("Make it".into()),
            decided_at: Some(OffsetDateTime::UNIX_EPOCH),
            ..decision.clone()
        };
        jg_store::write_file(&run.project.root, path, &write_decision(&decided)).unwrap();
        let late = refused(run, "propose_decision", ask(&["A", "B"], "A"));
        assert!(late.contains("already decided"), "{late}");
    }

    #[tokio::test]
    async fn a_worker_works_only_on_its_task() {
        let mut rig = rig(Role::Worker).await;
        let run = &rig.run;
        let folder = run.work_folder.as_ref().unwrap().path.clone();
        std::fs::write(folder.join("game/notes.txt"), "It jumps").unwrap();
        assert_eq!(
            ok(run, "checkpoint", json!({ "message": "Jump" })),
            "Saved."
        );
        let again = ok(run, "checkpoint", json!({ "message": "Jump" }));
        assert!(again.starts_with("Nothing changed"));
        assert!(!run.project.root.join("game/notes.txt").exists());

        ok(
            run,
            "update_task",
            json!({ "note": "Used pixellab-0123456789\nfor the knight", "thing": "Knight" }),
        );
        assert_eq!(task(run, 1).thing.as_deref(), Some("Knight"));
        let failed = json!({ "check": "cargo test", "passed": false, "output": "1 failed" });
        ok(run, "report_check", failed);
        refused(
            run,
            "update_task",
            json!({ "task": "0001", "title": "Mine" }),
        );
        refused(run, "propose_decision", json!({}));

        let fonts = tempfile::tempdir().unwrap();
        let fonts = fonts.path().to_str().unwrap();
        let need =
            |path: &str| json!({ "kind": "write_access", "reason": "The font", "path": path });
        ok(run, "request_director", need(fonts));
        refused(run, "request_director", need(&format!("{fonts}/none")));
        refused(
            run,
            "request_director",
            json!({ "kind": "write_access", "reason": "x" }),
        );
        refused(
            run,
            "request_director",
            json!({ "kind": "question", "reason": " " }),
        );
        ok(
            run,
            "request_director",
            json!({ "kind": "question", "reason": "How high?" }),
        );
        ok(run, "close_task", json!({ "summary": "The knight jumps" }));

        let done = task(run, 1);
        assert_eq!(
            done.status,
            TaskStatus::Open,
            "the service closes it after the merge"
        );
        assert_eq!(
            done.body,
            "## Goal\n\nThe knight jumps.\n\n## Work log\n\n- Used [removed]\n  for the knight\n\n\
             - Check failed: cargo test\n  \n  ```\n  1 failed\n  ```\n\n- Done: The knight jumps\n"
        );
        let access = Request::WriteAccess {
            path: RelPath::new(fonts),
            reason: "The font".into(),
        };
        let question = Request::Question {
            text: "How high?".into(),
        };
        for expected in [access, question, Request::TaskClosed] {
            assert_eq!(rig.requests.try_recv(), Ok(expected));
        }
    }

    #[tokio::test]
    async fn a_reviewer_only_records_what_it_found() {
        let mut rig = rig(Role::Reviewer).await;
        let run = &rig.run;
        for tool in ["create_task", "update_task", "close_task", "checkpoint"] {
            assert!(refused(run, tool, json!({})).contains("no tool"));
        }
        let found = |weight: &str, text: &str| json!({ "findings": [{ "weight": weight, "text": text }], "not_checked": " The boss " });
        refused(run, "record_review", found("maybe", "It falls"));
        refused(run, "record_review", found("must", " "));
        ok(run, "record_review", found("must", " It falls\n"));
        let review = Request::Review {
            findings: vec![Finding {
                weight: Weight::Must,
                text: "It falls".into(),
            }],
            not_checked: "The boss".into(),
        };
        assert_eq!(rig.requests.try_recv(), Ok(review));
    }

    #[tokio::test]
    async fn an_idea_gives_one_card_and_nothing_else() {
        let home = tempfile::tempdir().unwrap();
        let projects = Projects::new(None, home.path().to_path_buf());
        let root = crate::new_game::draft(&projects.drafts(), Vec::new()).unwrap();
        let ReplyResult::Ok(ReplyBody::Opened { project }) = projects.open(root).await else {
            panic!("the draft did not open");
        };
        let run = Run {
            project: projects.get(&project).unwrap(),
            role: Role::Producer,
            task: None,
            work_folder: None,
            secrets: Arc::new(Secrets::new([])),
            requests: mpsc::unbounded_channel().0,
        };
        let names: Vec<_> = list(run.role, true).into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["describe_game"]);
        for tool in ["propose_decision", "create_task"] {
            refused(&run, tool, json_task("Core loop", &[]));
        }

        for name in ["Moss Knight", "Fern Knight"] {
            let card = crate::new_game::tests::card(name);
            ok(&run, "describe_game", serde_json::to_value(&card).unwrap());
            let snapshot = run.project.full_snapshot();
            assert_eq!(snapshot.card.unwrap().ok(), Some(&card));
        }
        let mut long = serde_json::to_value(crate::new_game::tests::card("Moss")).unwrap();
        long["you_do"] = json!("x".repeat(200));
        assert!(refused(&run, "describe_game", long).contains("you_do"));
    }

    /// The pack tells the agents about the tools, and the service has them.
    #[test]
    fn the_process_pack_names_the_same_tools() {
        let pack = include_str!("../../../templates/process/pack.toml");
        for (role, draft, name) in [
            (Role::Producer, true, "idea"),
            (Role::Producer, false, "producer"),
            (Role::Worker, false, "worker"),
            (Role::Reviewer, false, "reviewer"),
        ] {
            let section = format!("[roles.{name}]");
            let (_, section) = pack.split_once(&section).unwrap();
            let (_, tools) = section.split_once("tools = [").unwrap();
            let (tools, _) = tools.split_once(']').unwrap();
            let mut named: Vec<&str> = tools
                .split(',')
                .map(|tool| tool.trim().trim_matches('"'))
                .filter(|tool| !tool.is_empty())
                .collect();
            named.sort_unstable();
            let mut tools: Vec<String> = list(role, draft)
                .into_iter()
                .map(|tool| tool.name)
                .collect();
            tools.sort_unstable();
            assert_eq!(named, tools, "{name}");
        }
    }
}
