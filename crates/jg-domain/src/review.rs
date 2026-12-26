//! Review records: `.jamgoblin/reviews/NNNN/NN-<role>.md`.

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
use crate::common::{RelPath, TaskId, TomlWriter, parse_markdown};
use crate::frontmatter;
use crate::task::Task;

word_enum!(ReviewPoint {
    Pitch = "pitch",
    Task = "task",
    MilestoneStart = "milestone_start",
    MilestoneEnd = "milestone_end",
    Style = "style",
});

word_enum!(
    /// `Unfinished`: the reviewer could not finish, and the work went on without its opinion.
    Verdict {
        Pass = "pass",
        Findings = "findings",
        Unfinished = "unfinished",
    }
);

word_enum!(
    /// `Must`: the task is not done, or something is broken, so the worker repairs it. `Could`: Pec
    /// reads it when it plans.
    Weight {
        Must = "must",
        Could = "could",
    }
);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub weight: Weight,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub task: TaskId,
    pub point: ReviewPoint,
    pub reviewer_role: String,
    pub runtime: String,
    pub model: String,
    pub verdict: Verdict,
    pub findings: Vec<Finding>,
    pub body: String,
}

/// A planned task that changes the code of the game gets a second opinion. The director looks at
/// the answer to a note anyway, and pictures and sounds alone need none.
pub fn needs_review(task: &Task, changed: &[RelPath]) -> bool {
    let is_code = |path: &RelPath| path.is_in("game") && !path.is_in("game/assets");
    task.note.is_none() && changed.iter().any(is_code)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReview {
    task: TaskId,
    point: ReviewPoint,
    reviewer_role: String,
    runtime: String,
    model: String,
    verdict: Verdict,
    #[serde(default)]
    findings: Vec<Finding>,
}

pub fn parse_review(path: &RelPath, text: &str) -> Result<Review, CheckFailure> {
    let (raw, body): (RawReview, String) = parse_markdown(path, text)?;
    Ok(Review {
        task: raw.task,
        point: raw.point,
        reviewer_role: raw.reviewer_role,
        runtime: raw.runtime,
        model: raw.model,
        verdict: raw.verdict,
        findings: raw.findings,
        body,
    })
}

pub fn write_review(review: &Review) -> String {
    let mut header = TomlWriter::default();
    header
        .str("task", &review.task.to_string())
        .str("point", review.point.as_str())
        .str("reviewer_role", &review.reviewer_role)
        .str("runtime", &review.runtime)
        .str("model", &review.model)
        .str("verdict", review.verdict.as_str());
    for finding in &review.findings {
        header
            .line("")
            .line("[[findings]]")
            .str("weight", finding.weight.as_str())
            .str("text", &finding.text);
    }
    frontmatter::join(&header.finish(), &review.body)
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;
    use crate::task::{Department, TaskStatus};

    #[test]
    fn planned_code_gets_a_second_opinion() {
        let mut task = Task {
            id: TaskId(1),
            title: "Jump".into(),
            status: TaskStatus::Active,
            department: Department::Code,
            milestone: "M".into(),
            depends_on: Vec::new(),
            reviews: Vec::new(),
            thing: None,
            note: None,
            created: date!(2026 - 12 - 26),
            updated: date!(2026 - 12 - 26),
            body: String::new(),
        };
        let code = RelPath::new("game/src/knight.rs");
        let picture = RelPath::new("game/assets/knight.png");
        let source = RelPath::new("art-src/knight.png");
        assert!(!needs_review(&task, &[]));
        assert!(!needs_review(&task, &[picture.clone(), source]));
        assert!(needs_review(&task, &[picture, code.clone()]));
        task.note = Some("n-0a1b2c3d4e5f".parse().unwrap());
        assert!(!needs_review(&task, &[code]));
    }
}
