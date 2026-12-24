//! Decision files: `.jamgoblin/decisions/NNNN-slug.md`.

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
pub use crate::common::DecisionId;
use crate::common::Entry;
use crate::common::{
    DateTime, RelPath, TaskId, TomlWriter, datetime_from_toml, field_error, format_datetime,
    parse_markdown,
};
use crate::frontmatter;
use crate::task::{Task, TaskStatus};

const MAX_WAY: usize = 40;

word_enum!(DecisionKind {
    Taste = "taste",
    Scope = "scope",
    Money = "money",
    Shipping = "shipping",
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionStatus {
    Waiting,
    Decided,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionOption {
    pub label: String,
    pub description: String,
    /// The way that the game plays with this value of `GAME_CHOICE`, so the director can try it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub id: DecisionId,
    pub title: String,
    pub kind: DecisionKind,
    pub options: Vec<DecisionOption>,
    pub recommendation: Option<String>,
    /// The task that puts the ways to try in the game. The director is asked after it.
    pub after: Option<TaskId>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<DateTime>,
    pub choice: Option<String>,
    pub body: String,
}

impl Decision {
    /// A decision waits until `choice` is set.
    pub fn status(&self) -> DecisionStatus {
        if self.choice.is_some() {
            DecisionStatus::Decided
        } else {
            DecisionStatus::Waiting
        }
    }

    /// The director can answer it now: the ways to try are in the game.
    pub fn is_asked(&self, tasks: &[Entry<Task>]) -> bool {
        let made = |id| {
            let mut tasks = tasks.iter().filter_map(Entry::ok);
            tasks.all(|task| task.id != id || task.status == TaskStatus::Done)
        };
        self.status() == DecisionStatus::Waiting && self.after.is_none_or(made)
    }

    /// The options are ways to try in the game.
    pub fn is_tried(&self) -> bool {
        self.options.iter().any(|option| option.choice.is_some())
    }

    fn has_option(&self, label: &str) -> bool {
        self.options.iter().any(|option| option.label == label)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDecision {
    id: DecisionId,
    title: String,
    kind: DecisionKind,
    recommendation: Option<String>,
    after: Option<TaskId>,
    decided_at: Option<toml::value::Datetime>,
    choice: Option<String>,
    #[serde(default)]
    options: Vec<DecisionOption>,
}

pub fn parse_decision(path: &RelPath, text: &str) -> Result<Decision, CheckFailure> {
    let (raw, body): (RawDecision, String) = parse_markdown(path, text)?;
    let decided_at = raw
        .decided_at
        .as_ref()
        .map(datetime_from_toml)
        .transpose()
        .map_err(|e| field_error(path, "decided_at", e))?;
    let decision = Decision {
        id: raw.id,
        title: raw.title,
        kind: raw.kind,
        options: raw.options,
        recommendation: raw.recommendation,
        after: raw.after,
        decided_at,
        choice: raw.choice,
        body,
    };
    if decision.choice.is_some() != decision.decided_at.is_some() {
        return Err(field_error(
            path,
            "choice",
            "choice and decided_at must both be set, or both be empty",
        ));
    }
    if let Some(choice) = &decision.choice
        && !decision.has_option(choice)
    {
        return Err(field_error(
            path,
            "choice",
            format!("\"{choice}\" is not the label of an option"),
        ));
    }
    if let Some(recommendation) = &decision.recommendation
        && !decision.has_option(recommendation)
    {
        return Err(field_error(
            path,
            "recommendation",
            format!("\"{recommendation}\" is not the label of an option"),
        ));
    }
    check_ways(&decision.options).map_err(|problem| field_error(path, "options", problem))?;
    Ok(decision)
}

/// Every option can be tried, or none, and each one plays in its own way.
fn check_ways(options: &[DecisionOption]) -> Result<(), String> {
    let ways: Vec<&str> = options.iter().filter_map(|o| o.choice.as_deref()).collect();
    if !ways.is_empty() && ways.len() < options.len() {
        return Err("give every option a choice, or none of them".to_owned());
    }
    for (index, way) in ways.iter().enumerate() {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if way.is_empty() || way.len() > MAX_WAY || !way.chars().all(plain) {
            return Err(format!(
                "the choice \"{way}\" can have only a-z, 0-9 and \"-\", at most {MAX_WAY}"
            ));
        }
        if ways[..index].contains(way) {
            return Err(format!("two options have the choice \"{way}\""));
        }
    }
    Ok(())
}

pub fn write_decision(decision: &Decision) -> String {
    let mut header = TomlWriter::default();
    header
        .str("id", &decision.id.to_string())
        .str("title", &decision.title)
        .str("kind", decision.kind.as_str())
        .opt_str("recommendation", decision.recommendation.as_deref())
        .opt_str("after", decision.after.map(|id| id.to_string()).as_deref());
    if let Some(at) = decision.decided_at {
        header.raw("decided_at", format_datetime(at));
    }
    header.opt_str("choice", decision.choice.as_deref());
    for option in &decision.options {
        header
            .line("")
            .line("[[options]]")
            .str("label", &option.label)
            .str("description", &option.description)
            .opt_str("choice", option.choice.as_deref());
    }
    frontmatter::join(&header.finish(), &decision.body)
}
