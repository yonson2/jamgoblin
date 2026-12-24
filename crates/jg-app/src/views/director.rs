//! What the views can do. Bind callbacks to the current project on each render.
//! An absent callback disables submission. Run and request state always comes from the model.
use std::rc::Rc;

use gpui_kit::{App, Entity};
use jg_protocol::jg_domain::common::{DecisionId, RunId, TaskId};
use jg_protocol::jg_domain::event::AskAnswer;

use crate::models::AppState;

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
