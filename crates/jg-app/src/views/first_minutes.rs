//! The stage before the first version: what the goblins make, and what comes.

use gpui_kit::{
    App, Div, Entity, FontWeight, InteractiveElement as _, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div,
    prelude::FluentBuilder as _, px,
};
use jg_protocol::jg_domain::snapshot::RunState;
use jg_protocol::jg_domain::task::{Department, Task, TaskStatus};

use crate::ids;
use crate::models::AppState;
use crate::models::project::{ProjectModel, short_title};
use crate::theme::{INK, Look};
use crate::views::Screen;
use crate::views::kit::motion::{Turns, breathe, enter, fade};
use crate::views::kit::{Ink, InkButton, Pose, Voice, crew, crew_at_work, icon, tag, title};
use crate::words;

const ROW: f32 = 66.;
/// How many tasks the row shows.
const COMING: usize = 3;

/// What stands around the phone: `phone` shows the place of the game, with nothing to play.
pub fn stage(
    phone: Div,
    project: &ProjectModel,
    state: &Entity<AppState>,
    work: Option<(Department, String)>,
    ms: Option<u64>,
    look: &Look,
    cx: &App,
) -> Div {
    let goblin = work.map(|(who, what)| {
        let goblin = div()
            .max_w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.))
            .child(tag(what.clone(), Voice::Goblin, Some(60.), look).max_w_full())
            .child(crew_at_work(who, 200., false, ms));
        enter(SharedString::from(what), 1, goblin)
    });
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(20.))
        .px(px(22.))
        .py(px(18.))
        .border_3()
        .border_dashed()
        .border_color(look.dash)
        .rounded(px(24.))
        .bg(look.wall_2)
        .child(pec(project, state, look, cx))
        .child(phone)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .children(goblin),
        )
}

/// Pec says what happens now, and what the director must do for it.
fn pec(project: &ProjectModel, state: &Entity<AppState>, look: &Look, cx: &App) -> Div {
    let app = state.read(cx);
    let tools = &app.toolchain;
    let needs_tools = tools.status.as_ref().is_some_and(|status| !status.ready());
    let installing = tools.installing();
    let planned = !project.first_tasks().is_empty();
    let silent = !planned && !project.producer_is_working() && !app.just_asked();
    let waits = app.waits(cx) > 0;
    let heading = if needs_tools {
        words::NEEDS_TOOLS
    } else if silent {
        words::PEC_IS_SILENT
    } else if waits {
        words::PEC_WAITS
    } else if planned {
        words::FIRST_COMES
    } else {
        words::PEC_PLANS
    };
    let text = if needs_tools {
        words::NEEDS_TOOLS_TEXT
    } else if silent {
        ""
    } else if waits {
        words::PEC_WAITS_TEXT
    } else if planned {
        words::FIRST_PART
    } else {
        words::PEC_PLANS_TEXT
    };
    let pose = if needs_tools || silent || waits {
        Pose::PecAsk
    } else {
        Pose::PecPoint
    };
    let (tools, again) = (state.clone(), state.clone());
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .justify_between()
        .child(
            div()
                .id(ids::STAGE_MESSAGE)
                .role(Role::Group)
                .test_support()
                .aria_label(heading)
                .flex()
                .flex_col()
                .items_start()
                .gap(px(10.))
                .child(Turns::new("heading", heading, |text| title(text, 25.)))
                .child(Turns::new("text", text, {
                    let soft = look.soft;
                    move |text| div().text_color(soft).child(text)
                }))
                .when(needs_tools && !installing, |said| {
                    said.child(
                        InkButton::new(ids::GET_TOOLS, words::GET_TOOLS)
                            .icon(Ink::Gear)
                            .jam()
                            .on_click(move |_, _, cx| {
                                tools.update(cx, |state, cx| state.show(Screen::Settings, cx));
                            }),
                    )
                })
                .when(silent && !needs_tools, |said| {
                    said.child(
                        InkButton::new(ids::STAGE_AGAIN, words::TRY_AGAIN)
                            .icon(Ink::Loop)
                            .jam()
                            .on_click(move |_, _, cx| {
                                again.update(cx, |state, cx| {
                                    state.send_chat(words::MAKE_IT.to_owned(), cx);
                                });
                            }),
                    )
                }),
        )
        .child(div().flex().child(fade(
            SharedString::from(format!("{pose:?}")),
            0,
            div().map(|place| {
                // A wide screen leaves less room beside it.
                let height = if project.is_wide() { 180. } else { 210. };
                let pec = crew(pose, height, false);
                if project.producer_is_working() {
                    place.child(breathe("pec", pec))
                } else {
                    place.child(pec)
                }
            }),
        )))
}

/// The tasks of the first version.
pub fn coming(project: &ProjectModel, ms: Option<u64>, look: &Look) -> Div {
    let state = |task: &Task| project.task_run(task).map(|run| run.summary.state);
    let mut later = [words::NEXT_VERSION].into_iter();
    div().flex_none().h(px(ROW)).flex().gap(px(12.)).children(
        project
            .first_tasks()
            .into_iter()
            .take(COMING)
            .enumerate()
            .map(|(index, task)| {
                let state = state(task);
                let done = state == Some(RunState::Done) || task.status == TaskStatus::Done;
                let works = matches!(
                    state,
                    Some(RunState::Working | RunState::Waiting | RunState::Paused)
                );
                let name = short_title(task.department, &task.title);
                let when = if done {
                    words::IS_DONE
                } else if works {
                    words::NOW
                } else {
                    later.next().unwrap_or(words::THEN_VERSION)
                };
                let chip = div()
                    .id(SharedString::from(ids::coming(index)))
                    .role(Role::ListItem)
                    .test_support()
                    .aria_label(name.clone())
                    .flex_1()
                    .min_w_0()
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .border(px(2.5))
                    .rounded(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .map(|chip| {
                        if done {
                            chip.border_color(look.line)
                                .bg(look.mint)
                                .text_color(INK)
                                .child(icon(Ink::Check, 22., INK))
                        } else if works {
                            chip.border_color(look.line)
                                .bg(look.panel)
                                .child(crew_at_work(task.department, 40., false, ms))
                        } else {
                            chip.border_dashed()
                                .border_color(look.dash)
                                .text_color(look.soft)
                        }
                    })
                    .child(
                        div()
                            .min_w_0()
                            .line_height(px(18.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .when(!done, |when| when.text_color(look.soft))
                                    .child(when),
                            )
                            .child(div().line_clamp(2).child(name.clone())),
                    );
                enter(SharedString::from(format!("{name} {when}")), 1, chip)
            }),
    )
}
