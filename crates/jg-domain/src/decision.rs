//! Decision files: `.jamgoblin/decisions/NNNN-slug.md`.

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
pub use crate::common::DecisionId;
use crate::common::{
    DateTime, RelPath, TomlWriter, datetime_from_toml, field_error, format_datetime, parse_markdown,
};
use crate::frontmatter;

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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub id: DecisionId,
    pub title: String,
    pub kind: DecisionKind,
    pub options: Vec<DecisionOption>,
    pub recommendation: Option<String>,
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
    Ok(decision)
}

pub fn write_decision(decision: &Decision) -> String {
    let mut header = TomlWriter::default();
    header
        .str("id", &decision.id.to_string())
        .str("title", &decision.title)
        .str("kind", decision.kind.as_str())
        .opt_str("recommendation", decision.recommendation.as_deref());
    if let Some(at) = decision.decided_at {
        header.raw("decided_at", format_datetime(at));
    }
    header.opt_str("choice", decision.choice.as_deref());
    for option in &decision.options {
        header
            .line("")
            .line("[[options]]")
            .str("label", &option.label)
            .str("description", &option.description);
    }
    frontmatter::join(&header.finish(), &decision.body)
}
