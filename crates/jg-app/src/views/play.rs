//! The Play screen: the game, its versions as jars, and the notes with Pec.

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::common::ProjectId;
use jg_protocol::jg_domain::event::Role as RunRole;
use jg_protocol::jg_domain::snapshot::{RunState, RunSummary};
use jg_protocol::jg_domain::task::Column;
use jg_protocol::jg_domain::version::VersionState;

use crate::ids;
use crate::models::AppState;
use crate::models::compare::CompareModel;
use crate::models::project::{ProjectModel, short_title, version_title};
use crate::models::stage::{Program, StageModel};
use crate::theme::{FONT, Look};
use crate::views::Screen;
use crate::views::away::AwayView;
use crate::views::compare::CompareView;
use crate::views::director::{Bindings, WebBuild};
use crate::views::kit::{Fill, Ink, InkButton, shelf, title, version_jar};
use crate::views::notes::NotesView;
use crate::views::stage::StageView;
use crate::words;

/// The jars of what is done, and of what comes.
const DONE_JARS: usize = 4;
const NEXT_JARS: usize = 2;
const JAR: f32 = 50.;

pub struct PlayView {
    pub project: ProjectId,
    state: Entity<AppState>,
    bindings: Bindings,
    model: Entity<StageModel>,
    /// The program on the stage at the last render.
    program: Option<Program>,
    stage: Entity<StageView>,
    notes: Entity<NotesView>,
    compare: Option<Entity<CompareView>>,
    away: Option<Entity<AwayView>>,
    /// The director comes from another screen.
    arrives: bool,
    /// The newest version when the director was here last.
    seen: u32,
    sound: bool,
}

/// What the director wants to do with a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// See it beside the one before it.
    See(u32),
    Keep(u32),
    /// Go to the one before it.
    GoBack(u32),
    /// Play this version.
    Try(u32),
    /// Play the game as it is now.
    Play,
    Close,
}

impl PlayView {
    pub fn new(
        state: Entity<AppState>,
        project: ProjectId,
        bindings: Bindings,
        sound: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let model = cx.new(|_| StageModel::new(sound));
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        // Not at each picture: only the lid of the version in play is on this view.
        cx.observe(&model, |view, model, cx| {
            let program = model.read(cx).program();
            if view.program.as_ref() != program {
                view.program = program.cloned();
                cx.notify();
            }
        })
        .detach();
        let game = cx.new(|cx| StageView::new(state.clone(), model.clone(), window, cx));
        let notes = cx
            .new(|cx| NotesView::new(state.clone(), project.clone(), bindings.clone(), window, cx));
        cx.subscribe(&notes, |view, _, choice, cx| view.on_choice(*choice, cx))
            .detach();
        Self {
            project,
            state,
            bindings,
            model,
            program: None,
            stage: game,
            notes,
            compare: None,
            away: None,
            arrives: true,
            seen: 0,
            sound,
        }
    }

    /// The director goes to another screen.
    pub fn pause(&mut self, cx: &mut App) {
        self.arrives = true;
        self.model.update(cx, StageModel::pause);
        if let Some(compare) = &self.compare {
            compare.clone().update(cx, |compare, cx| compare.pause(cx));
        }
    }

    /// Shows what came while the director was on another screen.
    fn arrive(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.state.read(cx).project.clone() else {
            return;
        };
        let project = project.read(cx);
        let newest = project.versions().last().map_or(0, |v| v.number);
        let seen = std::mem::replace(&mut self.seen, newest);
        if !std::mem::take(&mut self.arrives) {
            return;
        }
        let new = project.new_versions().into_iter().map(|v| v.number);
        let new: Vec<u32> = new.filter(|number| *number > seen).collect();
        if !new.is_empty() {
            let state = self.state.clone();
            state.update(cx, |state, cx| state.played(cx));
            let away = cx.new(|cx| AwayView::new(state, new, cx));
            cx.subscribe(&away, |view, _, choice, cx| view.on_choice(*choice, cx))
                .detach();
            self.away = Some(away);
        }
    }

    fn on_choice(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let compares = self.compare.is_some();
        match choice {
            Choice::See(number) => self.compare(number, cx),
            Choice::Keep(number) => {
                self.state
                    .update(cx, |state, cx| state.keep_version(number, cx));
                self.close(cx);
                if compares && self.away.is_none() {
                    self.play_newest(cx);
                }
            }
            Choice::GoBack(number) => {
                let state = self.state.read(cx).project.as_ref();
                let version = state.and_then(|project| project.read(cx).version(number)?.before);
                self.close(cx);
                if let Some(before) = version {
                    let plays = self.away.is_none();
                    self.stage
                        .update(cx, |stage, cx| stage.go_to(before, plays, cx));
                }
            }
            Choice::Try(number) => {
                self.away = None;
                self.take_jar(number, cx);
            }
            Choice::Play => {
                self.away = None;
                self.close(cx);
                self.play_newest(cx);
            }
            Choice::Close => self.close(cx),
        }
        cx.notify();
    }

    fn compare(&mut self, number: u32, cx: &mut Context<Self>) {
        let project = self.state.read(cx).project.clone();
        let before = project.and_then(|project| project.read(cx).version(number)?.before);
        let Some(before) = before else { return };
        self.model.update(cx, StageModel::pause);
        let last = self.model.read(cx).last_take().cloned();
        let (state, sound) = (self.state.clone(), self.sound);
        let model =
            cx.new(|cx| CompareModel::new(state.clone(), (before, number), last, sound, cx));
        let view = cx.new(|cx| CompareView::new(state, model, cx));
        cx.subscribe(&view, |view, _, choice, cx| view.on_choice(*choice, cx))
            .detach();
        self.compare = Some(view);
        self.notes
            .update(cx, |notes, cx| notes.compares(Some(number), cx));
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.compare = None;
        self.notes.update(cx, |notes, cx| notes.compares(None, cx));
    }

    /// Starts the game as it is now, when it is not on the stage.
    fn play_newest(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let project = self.state.read(cx).project.as_ref();
        let build = project.and_then(|project| project.read(cx).play_build.clone());
        if !model.is_live() || model.wanted().is_some() || model.newer(build.as_ref()) {
            self.stage.update(cx, |stage, cx| stage.play(None, cx));
        }
    }

    /// The director takes a jar from the shelf: its version plays.
    fn take_jar(&mut self, number: u32, cx: &mut Context<Self>) {
        self.close(cx);
        let on_stage = self.program.as_ref().and_then(|program| program.version);
        if on_stage != Some(number) || !self.model.read(cx).is_live() {
            let project = self.state.read(cx).project.as_ref();
            let current = project.and_then(|project| project.read(cx).current_version());
            // The demo of the template has no version.
            let is_old = current.is_some_and(|version| version.number != number);
            self.stage
                .update(cx, |stage, cx| stage.play(is_old.then_some(number), cx));
        }
        cx.notify();
    }

    fn bar(&self, name: String, look: &Look, cx: &App) -> Div {
        let go = |screen: Screen| {
            let state = self.state.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| state.show(screen, cx));
            }
        };
        let controls = (self.bindings)(&self.state, cx);
        let web = matches!(controls.build, WebBuild::Ready(_))
            .then_some(controls.play)
            .flatten();
        div()
            .flex_none()
            .h(px(70.))
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                InkButton::new(ids::TO_SHELF, words::YOUR_GAMES)
                    .icon_only(Ink::Shelf)
                    .on_click(go(Screen::Shelf)),
            )
            .child(
                title(name, 25.)
                    .line_height(px(34.))
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(4.))
                    .p(px(4.))
                    .rounded(px(16.))
                    .bg(look.wall_2)
                    .child(tab("tab-play", words::PLAY, true, look))
                    .child(
                        tab("tab-parts", words::PARTS, false, look).on_click(go(Screen::Assets)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .gap(px(14.))
                    .children(web.map(|play| {
                        InkButton::new(ids::STAGE_WEB, words::PLAY_WEB)
                            .icon(Ink::Share)
                            .on_click(move |_, _, cx| play((), cx))
                    }))
                    .child(
                        InkButton::new("play-settings", words::SETTINGS)
                            .icon_only(Ink::Gear)
                            .on_click(go(Screen::Settings)),
                    ),
            )
    }
}

fn tab(id: &'static str, label: &'static str, here: bool, look: &Look) -> Button {
    let focus = look.jam_text;
    Button::new(id)
        .accessibility_label(label)
        .h(px(38.))
        .px(px(18.))
        .rounded(px(13.))
        .border(px(2.5))
        .border_color(gpui_kit::transparent_black())
        .text_size(px(15.))
        .font_weight(FontWeight::BOLD)
        .text_color(look.text)
        .focus_visible(move |style| style.border_color(focus))
        .when(here, |tab| tab.bg(look.panel).border_color(look.line))
        .when(!here, gpui_kit::Styled::cursor_pointer)
        .child(label)
}

/// One jar on the shelf.
#[derive(Debug, PartialEq)]
pub struct Jar {
    pub name: String,
    pub fill: Fill,
    pub number: Option<u32>,
    pub in_play: bool,
    /// The director went back from it.
    pub left: bool,
}

/// The versions that are done, what a goblin makes now, and what comes next. `on_stage` is the
/// number of the version on the stage.
pub fn jars(project: &ProjectModel, on_stage: Option<u32>) -> Vec<Jar> {
    let name = |run: &RunSummary| {
        let task = project.tasks().find(|task| Some(task.id) == run.task)?;
        Some(short_title(run.department, &task.title))
    };
    let versions = project.versions();
    // The game in play is always on the shelf.
    let last = versions.len().saturating_sub(DONE_JARS);
    let current = project.current_version().map(|version| version.number);
    let here = versions.iter().position(|v| Some(v.number) == current);
    let first = here.map_or(last, |here| here.min(last));
    let done = versions.iter().skip(first).take(DONE_JARS);
    let mut jars: Vec<Jar> = done
        .map(|version| Jar {
            name: version_title(version),
            fill: Fill::Full,
            number: Some(version.number),
            in_play: on_stage == Some(version.number),
            left: version.state == VersionState::Left,
        })
        .collect();
    // A game with a card started empty: the demo of the template is not a version of it.
    if versions.is_empty() && project.card().is_none() {
        jars.push(Jar {
            name: words::FIRST_VERSION.to_owned(),
            fill: Fill::Full,
            number: Some(1),
            in_play: true,
            left: false,
        });
    }
    let active = project
        .runs
        .iter()
        .map(|run| &run.summary)
        .filter(|run| {
            run.role == RunRole::Worker
                && matches!(
                    run.state,
                    RunState::Working | RunState::Waiting | RunState::Paused
                )
        })
        .filter_map(name);
    jars.extend(active.map(|name| Jar {
        name,
        fill: Fill::Part(0.5),
        number: None,
        in_play: false,
        left: false,
    }));
    let next = project.column(Column::Ready);
    let words = [words::NEXT_VERSION, words::THEN_VERSION];
    jars.extend(
        next.iter()
            .zip(words)
            .take(NEXT_JARS)
            .map(|(task, word)| Jar {
                name: format!("{word}: {}", short_title(task.department, &task.title)),
                fill: Fill::Empty,
                number: None,
                in_play: false,
                left: false,
            }),
    );
    jars
}

fn versions(jars: Vec<Jar>, look: &Look, cx: &Context<PlayView>) -> Div {
    let jar = |(index, jar): (usize, Jar)| {
        let id = SharedString::from(ids::version(index));
        let focus = look.jam_text;
        let look_of = |element: Div| {
            element
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(20.))
                .text_center()
                .text_size(px(13.))
                .line_height(px(16.))
                .text_color(if jar.in_play { look.text } else { look.soft })
                .font_weight(if jar.in_play {
                    FontWeight::EXTRA_BOLD
                } else {
                    FontWeight::SEMIBOLD
                })
                .when(jar.left && !jar.in_play, |jar| jar.opacity(0.5))
                .child(version_jar(jar.fill, jar.number, jar.in_play, JAR, look))
                .child(div().w_full().line_clamp(2).child(jar.name.clone()))
        };
        let place = div().flex_1().min_w_0().max_w(px(128.));
        match jar.number {
            Some(number) => place.child(
                Button::new(id)
                    .accessibility_label(jar.name.clone())
                    .rounded(px(12.))
                    .border_2()
                    .mx(px(-4.))
                    .border_color(gpui_kit::transparent_black())
                    .focus_visible(move |style| style.border_color(focus))
                    .cursor_pointer()
                    .on_click(cx.listener(move |view, _, _, cx| view.take_jar(number, cx)))
                    .child(look_of(div())),
            ),
            None => place.child(
                div()
                    .id(id)
                    .role(Role::ListItem)
                    .test_support()
                    .aria_label(jar.name.clone())
                    .border_2()
                    .mx(px(-4.))
                    .border_color(gpui_kit::transparent_black())
                    .child(look_of(div())),
            ),
        }
    };
    div()
        .relative()
        .flex_none()
        .h(px(116.))
        .child(shelf(18., false, look).absolute().left_0().top(px(62.)))
        .child(
            div()
                .absolute()
                .top(px(-2.))
                .left_0()
                .right_0()
                .px(px(20.))
                .flex()
                .items_start()
                .gap(px(10.))
                .children(jars.into_iter().enumerate().map(jar)),
        )
}

impl Render for PlayView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.arrive(cx);
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let project = project.read(cx);
        // With no game on the stage, the lid shows the version that Play starts.
        let current = project.current_version().map(|version| version.number);
        let on_stage = self.program.as_ref().map_or(current, |it| it.version);
        // The stage of the first minutes shows what comes.
        let jars = (!project.is_first()).then(|| jars(project, on_stage));
        let name = project.title().to_owned();
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(look.wall)
            .text_color(look.text)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .child(self.bar(name, &look, cx));
        if let Some(away) = self.away.as_ref().filter(|_| self.compare.is_none()) {
            return page.child(div().flex_1().min_h_0().child(away.clone()));
        }
        let stage = match &self.compare {
            Some(compare) => compare.clone().into_any_element(),
            None => self.stage.clone().into_any_element(),
        };
        let versions = jars.map(|jars| versions(jars, &look, cx));
        page.child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(24.))
                .px(px(24.))
                .pb(px(22.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(div().flex_1().min_h_0().child(stage))
                        .children(versions),
                )
                .child(
                    div().flex_none().w(px(340.)).h_full().child(
                        self.notes
                            .clone()
                            .cached(StyleRefinement::default().size_full()),
                    ),
                ),
        )
    }
}
