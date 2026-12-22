//! Connects the view controls to the model's actions.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{App, Entity};
use jg_protocol::WebBuild as Build;
use jg_protocol::jg_domain::common::{DecisionId, RunId};
use jg_protocol::jg_domain::event::AskAnswer;

use crate::models::{AppState, Connection};
use crate::views::director::{Controls, Submit, WebBuild};

pub fn controls(state: &Entity<AppState>, cx: &App) -> Controls {
    let app = state.read(cx);
    let create_state = state.clone();
    let create: Submit<(String, PathBuf)> = Rc::new(move |(title, parent), cx| {
        create_state.update(cx, |state, cx| state.create_project(title, parent, cx));
    });
    let play_state = state.clone();
    let play: Submit<()> = Rc::new(move |(), cx| play_state.update(cx, AppState::play));
    let send_state = state.clone();
    let send: Submit<String> =
        Rc::new(move |text, cx| send_state.update(cx, |state, cx| state.send_chat(text, cx)));
    let decide_state = state.clone();
    let decide: Submit<(DecisionId, String)> = Rc::new(move |(id, choice), cx| {
        decide_state.update(cx, |state, cx| state.decide(id, choice, cx));
    });
    let answer_state = state.clone();
    let answer: Submit<(RunId, String, AskAnswer)> = Rc::new(move |(run, ask, answer), cx| {
        answer_state.update(cx, |state, cx| state.answer_ask(run, ask, answer, cx));
    });
    let stop_state = state.clone();
    let stop: Submit<RunId> =
        Rc::new(move |run, cx| stop_state.update(cx, |state, cx| state.stop_run(run, cx)));
    let resume_state = state.clone();
    let resume: Submit<RunId> =
        Rc::new(move |run, cx| resume_state.update(cx, |state, cx| state.resume_run(run, cx)));
    let connected = app.connection == Connection::Connected && app.project.is_some();
    let build = app
        .project
        .as_ref()
        .and_then(|project| project.read(cx).web_build.clone());
    Controls {
        create: (!app.creating).then_some(create),
        play: Some(play),
        send: (connected && !app.tools.none_found()).then_some(send),
        decide: connected.then_some(decide),
        answer: connected.then_some(answer),
        stop: connected.then_some(stop),
        resume: connected.then_some(resume),
        failed_checks: app
            .project
            .as_ref()
            .map_or_else(Vec::new, |project| project.read(cx).failed_runs()),
        build: match build {
            None => WebBuild::Unavailable,
            Some(Build::Building { .. }) => WebBuild::Building,
            Some(Build::Ready { run, .. }) => WebBuild::Ready(run),
            Some(Build::Failed { reason }) => WebBuild::Failed(reason),
        },
    }
}
