//! The Play screen: the game, its versions as jars, and the notes with Pec.

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, TestSupportExt as _, Window, div, px,
};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::common::{ProjectId, RunId};
use jg_protocol::jg_domain::event::Role as RunRole;
use jg_protocol::jg_domain::snapshot::{RunState, RunSummary};
use jg_protocol::jg_domain::task::Column;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{ProjectModel, short_title};
use crate::models::stage::{StageModel, Version};
use crate::theme::{FONT, Look};
use crate::views::Screen;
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
    /// The version on the stage at the last render.
    version: Option<Version>,
    stage: Entity<StageView>,
    notes: Entity<NotesView>,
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
            let version = model.read(cx).version();
            if view.version.as_ref() != version {
                view.version = version.cloned();
                cx.notify();
            }
        })
        .detach();
        let game = cx.new(|cx| StageView::new(state.clone(), model.clone(), window, cx));
        let notes = cx
            .new(|cx| NotesView::new(state.clone(), project.clone(), bindings.clone(), window, cx));
        Self {
            project,
            state,
            bindings,
            model,
            version: None,
            stage: game,
            notes,
        }
    }

    /// The director goes to another screen.
    pub fn pause(&self, cx: &mut App) {
        self.model.update(cx, StageModel::pause);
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
}

/// The versions that are done, what a goblin makes now, and what comes next. `on_stage` is the
/// newest run of the program on the stage.
pub fn jars(project: &ProjectModel, on_stage: Option<Option<&RunId>>) -> Vec<Jar> {
    let name = |run: &RunSummary| {
        let task = project.tasks().find(|task| Some(task.id) == run.task)?;
        Some(short_title(run.department, &task.title))
    };
    // A game with a card started empty: the demo of the template is not a version of it.
    let demo = project.card().is_none().then(|| Jar {
        name: words::FIRST_VERSION.to_owned(),
        fill: Fill::Full,
        number: Some(1),
        in_play: on_stage == Some(None),
    });
    let first = if demo.is_some() { 2 } else { 1 };
    let mut jars: Vec<Jar> = demo.into_iter().collect();
    let done = project.done_runs().into_iter().zip(first..);
    jars.extend(done.filter_map(|(run, number)| {
        Some(Jar {
            name: name(run)?,
            fill: Fill::Full,
            number: Some(number),
            in_play: on_stage == Some(Some(&run.run)),
        })
    }));
    let old = jars.len().saturating_sub(DONE_JARS);
    jars.drain(..old);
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
            }),
    );
    jars
}

fn versions(jars: Vec<Jar>, look: &Look) -> Div {
    div()
        .relative()
        .flex_none()
        .h(px(116.))
        .child(shelf(18., false, look).absolute().left_0().top(px(62.)))
        .child(
            div()
                .absolute()
                .inset_0()
                .px(px(20.))
                .flex()
                .gap(px(10.))
                .children(jars.into_iter().enumerate().map(|(index, jar)| {
                    div()
                        .id(SharedString::from(ids::version(index)))
                        .role(Role::ListItem)
                        .test_support()
                        .aria_label(jar.name.clone())
                        .flex_1()
                        .min_w_0()
                        .max_w(px(128.))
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
                        .child(version_jar(jar.fill, jar.number, jar.in_play, JAR, look))
                        .child(div().w_full().line_clamp(2).child(jar.name))
                })),
        )
}

impl Render for PlayView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        let project = project.read(cx);
        // With no game on the stage, the lid shows the version that Play starts.
        let newest = match &project.play_build {
            Some(PlayBuild::Ready { run, .. }) => Some(run.as_ref()),
            _ => None,
        };
        let on_stage = self
            .version
            .as_ref()
            .map_or(newest, |version| Some(version.run.as_ref()));
        // The stage of the first minutes shows what comes.
        let versions = (!project.is_first()).then(|| versions(jars(project, on_stage), &look));
        let name = project.title().to_owned();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(look.wall)
            .text_color(look.text)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .child(self.bar(name, &look, cx))
            .child(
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
                            .child(div().flex_1().min_h_0().child(self.stage.clone()))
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
