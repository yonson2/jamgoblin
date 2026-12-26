//! While you were away: what the goblins changed since the director was here, one card for each
//! version.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Corners, Div, Entity, EventEmitter, FontWeight, Image, ImageFormat, ImageSource,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::version::{Version, VersionState, version_picture};

use crate::ids;
use crate::models::AppState;
use crate::models::project::{ProjectModel, version_title};
use crate::theme::Look;
use crate::views::kit::motion::{enter, fade};
use crate::views::kit::{
    Ink, InkButton, Pose, card, crew, crew_at_work, framed, game_look, icon, title,
};
use crate::views::play::Choice;
use crate::words;

const SIDE: f32 = 48.;
const PICTURE: f32 = 170.;
const GOBLIN: f32 = 96.;
/// The cards beside each other.
const ROW: usize = 3;

pub struct AwayView {
    state: Entity<AppState>,
    /// The numbers of the versions.
    versions: Vec<u32>,
    pictures: HashMap<u32, Arc<Image>>,
    /// The game's own picture at the last look for pictures. A new one can come with new pictures.
    looked: Option<String>,
}

impl EventEmitter<Choice> for AwayView {}

impl AwayView {
    pub fn new(state: Entity<AppState>, versions: Vec<u32>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |view, _, cx| {
            view.load_pictures(cx);
            cx.notify();
        })
        .detach();
        let mut view = Self {
            state,
            versions,
            pictures: HashMap::new(),
            looked: None,
        };
        view.load_pictures(cx);
        view
    }

    fn load_pictures(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(project) = &state.project else {
            return;
        };
        let project = project.read(cx);
        let revision = project.game_preview().map(|(_, revision)| revision);
        let revision = revision.unwrap_or_default();
        if self.looked.as_ref() == Some(&revision) {
            return;
        }
        self.looked = Some(revision);
        for number in self.versions.clone() {
            if self.pictures.contains_key(&number) {
                continue;
            }
            let bytes = state
                .source
                .read_blob(&project.id, &version_picture(number));
            cx.spawn(async move |this, cx| {
                let Ok(bytes) = bytes.await else { return };
                let picture = Arc::new(Image::from_bytes(ImageFormat::Png, bytes));
                let _ = this.update(cx, |view, cx| {
                    view.pictures.insert(number, picture);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn header(&self, project: &ProjectModel, look: &Look, cx: &Context<Self>) -> Div {
        let versions = self.versions.iter().filter_map(|n| project.version(*n));
        let open = versions.filter(|v| v.state == VersionState::New).count();
        let said = match open {
            0 => words::YOU_DECIDED.to_owned(),
            1 => words::ONE_IS_READY.to_owned(),
            count => format!("{count} {}", words::THINGS_ARE_READY),
        };
        let play = InkButton::new(ids::PLAY_THE_GAME, words::PLAY_THE_GAME)
            .icon(Ink::Play)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Choice::Play)));
        div()
            .flex_none()
            .h(px(132.))
            .px(px(SIDE))
            .flex()
            .items_end()
            .gap(px(24.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pb(px(24.))
                    .child(title(words::AWAY, 42.))
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(18.))
                            .line_height(px(24.))
                            .text_color(look.soft)
                            .child(said),
                    ),
            )
            .child(
                div()
                    .pb(px(28.))
                    .child(if open == 0 { play.jam() } else { play }),
            )
            // Pec stands on the edge of the floor.
            .child(div().flex_none().child(crew(Pose::PecCarry, 150., false)))
    }

    fn card(
        &self,
        version: &Version,
        project: &ProjectModel,
        look: &Look,
        cx: &Context<Self>,
    ) -> Div {
        let number = version.number;
        let round = px(21.);
        let corners = Corners {
            top_left: round,
            top_right: round,
            ..Corners::default()
        };
        let colours = project.card().map(|card| card.colours.as_slice());
        let place = || game_look(project.title(), colours.unwrap_or_default()).1;
        let picture = self.pictures.get(&number).cloned();
        let read = picture.is_some();
        let picture = picture.map_or_else(place, ImageSource::from);
        let task = project.tasks().find(|task| Some(task.id) == version.task);
        let goblin = task.map(|task| crew_at_work(task.department, GOBLIN, true, None));
        let id = |action: &str| SharedString::from(ids::away(action, number));
        let name = version_title(version);
        card(look)
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .h(px(PICTURE))
                    .border_b_3()
                    .border_color(look.line)
                    .child(fade(
                        if read { "picture" } else { "place" },
                        0,
                        framed(picture, corners),
                    ))
                    .child(
                        div().absolute().left(px(14.)).bottom(px(14.)).child(
                            InkButton::new(id("see"), words::SEE_WHAT_CHANGED)
                                .round(Ink::Play)
                                .on_click(
                                    cx.listener(move |_, _, _, cx| cx.emit(Choice::See(number))),
                                ),
                        ),
                    )
                    .children(
                        goblin
                            .map(|goblin| div().absolute().right(px(12.)).bottom_0().child(goblin)),
                    ),
            )
            .child(
                div()
                    .id(id("card"))
                    .role(Role::Group)
                    .test_support()
                    .aria_label(name.clone())
                    .flex_1()
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(title(name, 21.))
                    .children(
                        version
                            .what
                            .clone()
                            .map(|what| div().line_clamp(4).child(what)),
                    )
                    .children(project.second_opinion(version).map(|said| {
                        div()
                            .flex()
                            .gap(px(8.))
                            .text_size(px(14.))
                            .line_height(px(19.))
                            .text_color(look.soft)
                            .child(icon(Ink::Eye, 17., look.soft))
                            .child(div().flex_1().min_w_0().child(said))
                    }))
                    .child(div().flex_1())
                    .child(enter(
                        SharedString::from(format!("{:?}", version.state)),
                        0,
                        decision(version, project, look, cx),
                    )),
            )
    }

    /// What waits for the director's answer.
    fn waits(&self, look: &Look, cx: &Context<Self>) -> Option<Div> {
        let text = self.state.read(cx).waits_text(cx)?;
        Some(
            card(look)
                .flex_none()
                .mx(px(SIDE))
                .mb(px(20.))
                .h(px(72.))
                .bg(look.cloth)
                .flex()
                .items_center()
                .gap(px(16.))
                .pl(px(14.))
                .pr(px(18.))
                .child(
                    div()
                        .flex_none()
                        .mt(px(-30.))
                        .child(crew(Pose::PecAsk, 100., false)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(17.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(text),
                )
                .child(
                    InkButton::new(ids::SHOW_ME, words::SHOW_ME)
                        .icon(Ink::Eye)
                        .jam()
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Choice::Notes))),
                ),
        )
    }
}

/// What the director can do with the version, or did with it.
fn decision(version: &Version, project: &ProjectModel, look: &Look, cx: &Context<AwayView>) -> Div {
    let number = version.number;
    let decided = |ink: Ink, words: &'static str| {
        div()
            .h(px(44.))
            .flex()
            .items_center()
            .gap(px(8.))
            .font_weight(FontWeight::BOLD)
            .text_color(look.soft)
            .child(icon(ink, 22., look.soft))
            .child(words)
    };
    match version.state {
        VersionState::New => {}
        VersionState::Kept => return decided(Ink::Check, words::YOU_KEPT_IT),
        VersionState::Left => return decided(Ink::Undo, words::NOT_IN_THE_GAME),
    }
    let before = version.before;
    let also = before.map_or_else(Vec::new, |before| project.also_leave(before, number));
    let id = |action: &str| SharedString::from(ids::away(action, number));
    div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .when(!also.is_empty(), |decision| {
            let names: Vec<_> = also.into_iter().map(version_title).collect();
            decision.child(
                div()
                    .w_full()
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .text_color(look.soft)
                    .child(format!("{} {}", words::ALSO_LEAVE, names.join(", "))),
            )
        })
        .child(
            InkButton::new(id("keep"), words::KEEP_IT)
                .icon(Ink::Check)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::Keep(number)))),
        )
        .child(
            InkButton::new(id("back"), words::GO_BACK)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Choice::GoBack(number)))),
        )
}

impl Render for AwayView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let project = project.read(cx);
        let numbers = self.versions.iter().rev();
        let versions: Vec<&Version> = numbers.filter_map(|n| project.version(*n)).collect();
        let rows: Vec<Div> = versions
            .chunks(ROW)
            .map(|row| {
                let empty = ROW - row.len();
                div()
                    .flex_none()
                    .flex()
                    .gap(px(22.))
                    .children(row.iter().zip(1..).map(|(v, order)| {
                        let id = ("card", u64::from(v.number));
                        enter(id, order, self.card(v, project, &look, cx))
                    }))
                    .children((0..empty).map(|_| div().flex_1()))
            })
            .collect();
        let header = self.header(project, &look, cx);
        let waits = self.waits(&look, cx);
        div().size_full().flex().flex_col().child(header).child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .bg(look.wall_2)
                .border_t_3()
                .border_color(look.line)
                .child(
                    div()
                        .id(ids::AWAY)
                        .role(Role::List)
                        .test_support()
                        .aria_label(words::AWAY)
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(SIDE))
                        .py(px(24.))
                        .flex()
                        .flex_col()
                        .gap(px(22.))
                        .children(rows),
                )
                // Room for Pec's head over the card.
                .children(waits.map(|waits| waits.mt(px(26.)))),
        )
    }
}
