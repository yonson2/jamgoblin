//! View inputs for the M2 handoff. Bind callbacks to the current project on each render.
//! An absent callback disables submission. Run and request state always comes from the model.
use std::rc::Rc;

use gpui_kit::{App, Entity};
use jg_protocol::jg_domain::common::{DecisionId, RunId, TaskId};
use jg_protocol::jg_domain::event::AskAnswer;
use jg_protocol::jg_domain::task::Department;
use time::UtcOffset;

use crate::models::AppState;
use crate::models::project::{CharacterState, DepartmentStatus, ProjectModel, StatusFlag};
use crate::words;

pub type Bindings = Rc<dyn Fn(&Entity<AppState>, &App) -> Controls>;
pub type Submit<T> = Rc<dyn Fn(T, &mut App)>;

#[derive(Default)]
pub struct Controls {
    pub send: Option<Submit<String>>,
    pub decide: Option<Submit<(DecisionId, String)>>,
    pub answer: Option<Submit<(RunId, String, AskAnswer)>>,
    pub stop: Option<Submit<RunId>>,
    pub resume: Option<Submit<RunId>>,
    /// The game goes on without the task.
    pub leave_out: Option<Submit<TaskId>>,
    /// Only checks that failed again after the automatic retry, with the service output.
    pub failed_checks: Vec<(RunId, String)>,
    pub build: WebBuild,
    pub play: Option<Submit<()>>,
}

#[derive(Default)]
pub enum WebBuild {
    #[default]
    Unavailable,
    Building,
    Ready(Option<RunId>),
    Failed(String),
}

impl Controls {
    pub fn attention(&self, state: &AppState, cx: &App) -> (usize, Option<String>) {
        let count = state.needs_you_count(cx);
        let Some(project) = &state.project else {
            return (count, state.needs_you_text(cx));
        };
        let asks = project.read(cx).open_asks();
        let total = count + asks.len() + self.failed_checks.len();
        let text = match asks.first() {
            None if total == 1 && !self.failed_checks.is_empty() => {
                Some(words::CHECK_FAILED_AGAIN.to_owned())
            }
            None if self.failed_checks.is_empty() => state.needs_you_text(cx),
            Some(run) if total == 1 => Some(format!(
                "{} · {}",
                super::department_name(run.summary.department),
                words::REQUEST
            )),
            _ => Some(format!("{total} {}", words::ITEMS_WAITING)),
        };
        (total, text)
    }

    pub fn status(
        &self,
        project: &ProjectModel,
        department: Department,
        offset: UtcOffset,
    ) -> DepartmentStatus {
        if project
            .department_runs(department)
            .any(|run| run.summary.ask.is_some())
        {
            return DepartmentStatus {
                character: CharacterState::Waiting,
                line: format!("{}: {}", words::NEEDS_YOU, words::REQUEST),
                flag: StatusFlag::NeedsYou,
            };
        }
        if self.failed_checks.iter().any(|(id, _)| {
            project
                .run(id)
                .is_some_and(|r| r.summary.department == department)
        }) {
            return DepartmentStatus {
                character: CharacterState::Waiting,
                line: words::CHECK_FAILED_AGAIN.to_owned(),
                flag: StatusFlag::NeedsYou,
            };
        }
        project.department_status(department, offset)
    }
}
