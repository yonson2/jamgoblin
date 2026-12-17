//! Review records: `.jamgoblin/reviews/NNNN/NN-<role>.md`.

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
use crate::common::{RelPath, TaskId, TomlWriter, parse_markdown};
use crate::frontmatter;

word_enum!(ReviewPoint {
    Pitch = "pitch",
    Task = "task",
    MilestoneStart = "milestone_start",
    MilestoneEnd = "milestone_end",
    Style = "style",
});

word_enum!(Verdict {
    Pass = "pass",
    Findings = "findings",
    Blocked = "blocked",
});

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub task: TaskId,
    pub point: ReviewPoint,
    pub reviewer_role: String,
    pub runtime: String,
    pub model: String,
    pub verdict: Verdict,
    pub body: String,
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
        body,
    })
}

pub fn write_review(review: &Review) -> String {
    let header = TomlWriter::default()
        .str("task", &review.task.to_string())
        .str("point", review.point.as_str())
        .str("reviewer_role", &review.reviewer_role)
        .str("runtime", &review.runtime)
        .str("model", &review.model)
        .str("verdict", review.verdict.as_str())
        .finish();
    frontmatter::join(&header, &review.body)
}
