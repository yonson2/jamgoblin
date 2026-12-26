//! Who works now, and what waits for the director: the same words on each screen of a game.

use gpui_kit::{Div, FontWeight, ParentElement as _, Styled as _, div, px};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::event::Role as RunRole;
use time::OffsetDateTime;

use super::department_name;
use super::kit::motion::pulse;
use crate::clock::AnimationClock;
use crate::models::project::ProjectModel;
use crate::theme::Look;
use crate::words;

/// After this many minutes the time says nothing: the work stood still for a while.
const LONG: i64 = 180;

/// Who works on the game now, and how long. `None`: nobody.
pub fn works(project: &ProjectModel, clock: &AnimationClock) -> Option<String> {
    let Some(run) = project.at_work() else {
        let builds = matches!(project.play_build, Some(PlayBuild::Building { .. }));
        return builds.then(|| words::GAME_BUILDS.to_owned());
    };
    let who = match run.role {
        RunRole::Producer => format!("{} {}", words::PEC, words::WORKS),
        RunRole::Reviewer => words::SECOND_TRIES.to_owned(),
        RunRole::Worker => format!("{} {}", department_name(run.department), words::WORKS),
    };
    let minutes = (OffsetDateTime::now_utc() - run.started).whole_minutes();
    let long = (1..LONG).contains(&minutes) && !clock.is_pinned();
    let time = if long {
        format!(" · {minutes} min")
    } else {
        String::new()
    };
    Some(format!("{who}{time}"))
}

/// A dot that lives while somebody works, and who it is.
pub fn line(works: Option<String>, look: &Look) -> Div {
    let dot = div()
        .flex_none()
        .size(px(11.))
        .rounded_full()
        .border_2()
        .border_color(look.line);
    let row = div()
        .flex()
        .items_center()
        .gap(px(7.))
        .min_w_0()
        .text_size(px(14.))
        .line_height(px(18.))
        .text_color(look.soft)
        .font_weight(FontWeight::BOLD);
    match works {
        Some(works) => row
            .child(pulse("works", 0, dot.bg(look.mint)))
            .child(div().min_w_0().truncate().child(works)),
        None => row.child(dot).child(words::NOBODY_WORKS_NOW),
    }
}
