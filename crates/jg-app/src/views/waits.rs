//! What stands still until the director does something: goblins that ask, are stuck, sleep or rest,
//! and files that Pec must repair.

use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, div, px,
};
use jg_protocol::jg_domain::event::{AskAnswer, AskKind, Outcome, Role as RunRole};
use jg_protocol::jg_domain::snapshot::{RunState, RunSummary};

use super::Screen;
use super::department_name;
use super::director::{Controls, WebBuild};
use super::kit::{Ink, InkButton, say};
use super::notes::spoken;
use crate::models::AppState;
use crate::models::project::{NeedsYou, ProjectModel, clock_time, short_title};
use crate::theme::Look;
use crate::{ids, words};

/// How much of a log a note shows.
const LOG_LINES: usize = 4;

/// All of it, the most important last: that is where the director looks.
pub fn waits(
    project: &ProjectModel,
    state: &Entity<AppState>,
    controls: &Controls,
    look: &Look,
    cx: &App,
) -> Vec<Div> {
    let app = state.read(cx);
    let mut waits = Vec::new();
    waits.extend(approvals(project, look));
    waits.extend(broken_files(project, controls, look));
    if let WebBuild::Failed(reason) = &controls.build {
        let state = state.clone();
        let again = InkButton::new(ids::BUILD_WEB_AGAIN, words::TRY_AGAIN)
            .icon(Ink::Loop)
            .on_click(move |_, _, cx| {
                let build = state.update(cx, |state, cx| state.build_web(cx));
                build.detach();
            });
        let text = format!("**{}**", words::NO_WEB_VERSION);
        waits.push(item(ids::NO_WEB_VERSION, &text, reason, vec![again], look));
    }
    if app.tools.none_found() {
        let state = state.clone();
        let show = InkButton::new(ids::SHOW_ME, words::SHOW_ME)
            .icon(Ink::Gear)
            .jam()
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| state.show(Screen::Settings, cx));
            });
        let text = format!("**{}** {}", words::NOBODY_THINKS, words::NEEDS_ONE_TOOL);
        waits.push(item(ids::NEEDS_AGENT_TOOL, &text, "", vec![show], look));
    } else if app.tools.rests {
        let state = state.clone();
        let wake = InkButton::new(ids::WAKE, words::LET_THEM_WORK)
            .icon(Ink::Play)
            .jam()
            .on_click(move |_, _, cx| state.update(cx, |state, cx| state.rest(false, cx)));
        let text = format!("**{}** {}", words::THEY_REST, words::THEY_REST_TEXT);
        waits.push(item(ids::ASLEEP, &text, "", vec![wake], look));
    } else {
        let offset = app.clock.offset();
        waits.extend(asleep(project, controls, offset, look));
    }
    for (run, reason) in &controls.failed_checks {
        waits.extend(
            project
                .run(run)
                .map(|run| stuck(&run.summary, reason, project, controls, look)),
        );
    }
    let asks = project.open_asks().into_iter();
    waits.extend(asks.map(|run| say(ask(&run.summary, controls, look), look)));
    waits
}

/// Pec's words, what a tool said, and what the director can do.
fn item(id: &str, text: &str, log: &str, buttons: Vec<InkButton>, look: &Look) -> Div {
    let mut words = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(spoken(id, "agent", text, false));
    if !log.is_empty() {
        words = words.child(
            div()
                .text_size(px(13.))
                .line_height(px(17.))
                .text_color(look.soft)
                .line_clamp(LOG_LINES)
                .child(log.to_owned()),
        );
    }
    if !buttons.is_empty() {
        let row = div().flex().flex_wrap().gap(px(10.));
        words = words.child(row.children(buttons));
    }
    say(words, look)
}

/// The name of what the run makes.
fn makes(run: &RunSummary, project: &ProjectModel) -> Option<String> {
    let task = project.tasks().find(|task| Some(task.id) == run.task)?;
    Some(short_title(run.department, &task.title))
}

/// A goblin at work, which the director can stop.
pub(super) fn works(
    run: &RunSummary,
    project: &ProjectModel,
    state: &Entity<AppState>,
    controls: &Controls,
    look: &Look,
) -> Option<Div> {
    if !matches!(run.state, RunState::Working | RunState::Waiting) {
        return None;
    }
    let text = format!("**{}.** {}", makes(run, project)?, words::GOBLIN_WORKS);
    let stop = controls.stop.clone().map(|stop| {
        let id = run.run.clone();
        InkButton::new(ids::STOP_WORK, words::STOP_IT)
            .icon(Ink::Pause)
            .on_click(move |_, _, cx| stop(id.clone(), cx))
    });
    let (state, log) = (state.clone(), run.cursor.log.clone());
    let see = InkButton::new(ids::SEE_WORK, words::SEE_WORK)
        .icon(Ink::Eye)
        .on_click(move |_, _, cx| {
            let log = Some(log.clone());
            state.update(cx, |state, cx| state.show_job(log, cx));
        });
    let buttons = [see].into_iter().chain(stop).collect();
    Some(item(ids::WORK, &text, "", buttons, look))
}

fn leave_out(run: &RunSummary, controls: &Controls) -> Option<InkButton> {
    let (leave_out, task) = (controls.leave_out.clone()?, run.task?);
    let button = InkButton::new(ids::LEAVE_OUT, words::LEAVE_OUT);
    Some(button.on_click(move |_, _, cx| leave_out(task, cx)))
}

fn stuck(
    run: &RunSummary,
    reason: &str,
    project: &ProjectModel,
    controls: &Controls,
    look: &Look,
) -> Div {
    let name = makes(run, project).unwrap_or_default();
    let text = format!("**{name}: {}** {}", words::STILL_BREAKS, words::STUCK_TEXT);
    let mut buttons = Vec::new();
    if let Some(resume) = controls.resume.clone() {
        let id = run.run.clone();
        buttons.push(
            InkButton::new(ids::TRY_WORK_AGAIN, words::TRY_AGAIN)
                .jam()
                .on_click(move |_, _, cx| resume(id.clone(), cx)),
        );
    }
    buttons.extend(leave_out(run, controls));
    item(ids::STUCK, &text, reason, buttons, look)
}

/// The agent tool has a limit, or the director stopped the work.
fn asleep(
    project: &ProjectModel,
    controls: &Controls,
    offset: time::UtcOffset,
    look: &Look,
) -> Option<Div> {
    let run = project.asleep()?;
    let stopped = run.outcome == Some(Outcome::Cancelled);
    let text = if stopped {
        let name = makes(run, project).unwrap_or_default();
        format!("**{} {name}.**", words::YOU_STOPPED)
    } else {
        let again = run.until.map_or_else(
            || words::START_AGAIN.to_owned(),
            |until| format!("{} {}.", words::START_AGAIN_AT, clock_time(until, offset)),
        );
        let reason = run.reason.as_deref().unwrap_or_default();
        let reason = reason.trim_end_matches('.');
        let end = if reason.is_empty() { "" } else { ". " };
        format!("**{}** {reason}{end}{again}", words::NOBODY_WORKS)
    };
    let start = controls
        .resume
        .clone()
        .filter(|_| run.role == RunRole::Worker);
    let start = start.map(|resume| {
        let id = run.run.clone();
        InkButton::new(ids::START_NOW, words::START_NOW)
            .icon(Ink::Play)
            .on_click(move |_, _, cx| resume(id.clone(), cx))
    });
    let leave = leave_out(run, controls).filter(|_| stopped);
    let buttons = start.into_iter().chain(leave).collect();
    Some(item(ids::ASLEEP, &text, "", buttons, look))
}

/// The files of the studio that nobody can read.
fn broken_files(project: &ProjectModel, controls: &Controls, look: &Look) -> Option<Div> {
    let items = project.needs_you();
    let mut lines = Vec::new();
    let mut names = Vec::new();
    for found in &items {
        if let NeedsYou::Check(check) = found {
            lines.push(format!("{}: {}", check.file, check.problem));
            names.push(project.needs_you_name(found));
        }
    }
    let text = match names.as_slice() {
        [] => return None,
        [one] => format!("**{one}.** {}", words::CANNOT_READ_IT),
        many => format!(
            "**{} {}** {}",
            many.len(),
            words::FILES_BROKEN,
            words::CANNOT_READ_THEM
        ),
    };
    let fix = controls.send.clone().map(|send| {
        let said = format!("{}\n\n- {}", words::REPAIR_THESE, lines.join("\n- "));
        InkButton::new(ids::REPAIR, words::REPAIR)
            .icon(Ink::Send)
            .on_click(move |_, _, cx| send(said.clone(), cx))
    });
    Some(item(
        ids::BROKEN_FILES,
        &text,
        "",
        fix.into_iter().collect(),
        look,
    ))
}

/// The second opinion on work that is not in the game yet.
fn approvals(project: &ProjectModel, look: &Look) -> Vec<Div> {
    let items = project.needs_you();
    let items = items.iter().filter_map(|item| match item {
        NeedsYou::Approval(task) => Some(*task),
        _ => None,
    });
    items
        .map(|task| {
            let findings = project.findings(task.id);
            let verdict = project
                .verdict(task.id)
                .map(|verdict| crate::models::project::verdict_line(verdict, findings.len()));
            let name = short_title(task.department, &task.title);
            let text = format!("**{name}.** {}.", verdict.unwrap_or_default());
            item(
                &ids::approval(task.id),
                &text,
                &findings.join(" "),
                Vec::new(),
                look,
            )
        })
        .collect()
}

fn ask_words(kind: AskKind) -> (&'static str, &'static str) {
    match kind {
        AskKind::WriteAccess => (words::WRITE_ACCESS, words::ACCESS_SCOPE),
        AskKind::NewDependencies => (words::NEW_DEPENDENCIES, words::CHANGE_SCOPE),
        AskKind::DeletedFiles => (words::DELETED_FILES, words::CHANGE_SCOPE),
    }
}

/// A goblin asks before it does something.
fn ask(run: &RunSummary, controls: &Controls, look: &Look) -> AnyElement {
    let Some(ask) = &run.ask else {
        return div().into_any_element();
    };
    let id = ids::request(&run.run);
    let (kind, scope) = ask_words(ask.kind);
    let button = |suffix: &str, label: &'static str, answer: AskAnswer| {
        let submit = controls.answer.clone();
        let request = (run.run.clone(), ask.ask.clone(), answer);
        InkButton::new(SharedString::from(format!("{id}-{suffix}")), label)
            .disabled(submit.is_none())
            .on_click(move |_, _, cx| {
                if let Some(submit) = &submit {
                    submit(request.clone(), cx);
                }
            })
    };
    let who = department_name(run.department);
    div()
        .id(SharedString::from(id.clone()))
        .role(Role::Group)
        .test_support()
        .aria_label(format!("{who} · {kind} · {}", ask.summary))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .child(
                    div()
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(format!("{who} · {kind}")),
                )
                .child(ask.summary.clone()),
        )
        .children(ask.paths.iter().map(|path| {
            div()
                .text_size(px(13.))
                .text_color(look.soft)
                .child(path.to_string())
        }))
        .child(div().text_size(px(13.)).text_color(look.soft).child(scope))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(10.))
                .child(button("allow", words::ALLOW_ONCE, AskAnswer::AllowOnce).mint())
                .child(button("deny", words::DENY, AskAnswer::Deny)),
        )
        .into_any_element()
}
