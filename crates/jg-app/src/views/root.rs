//! The window root: the sidebar, the current screen, the banners and the error screens.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};

use crate::audio::{Audio, AudioStatus};
use crate::models::project::ProjectModel;
use crate::models::{AppState, Connection, ErrorScreen};
use crate::studio::StudioView;
use crate::theme::{FONT, Look};
use crate::views::Screen;
use crate::views::assets::AssetsView;
use crate::views::chat::ChatView;
use crate::views::department::DepartmentView;
use crate::views::director::{Bindings, Controls};
use crate::views::game_parts::PartsView;
use crate::views::kit::{Ink, InkButton, Pose, card, crew, face, room};
use crate::views::nav::Nav;
use crate::views::needs_you::NeedsYouView;
use crate::views::new_game::NewGameView;
use crate::views::play::PlayView;
use crate::views::rights::RightsView;
use crate::views::settings::SettingsView;
use crate::views::shelf::ShelfView;
use crate::views::tasks::TasksView;
use crate::{ids, words};

pub struct RootView {
    pub state: Entity<AppState>,
    pub audio: Audio,
    pub bindings: Bindings,
    shelf: Option<Entity<ShelfView>>,
    new_game: Option<Entity<NewGameView>>,
    /// It stays while its project is open, so the game waits for the director.
    play: Option<Entity<PlayView>>,
    studio: Option<Entity<StudioView>>,
    chat: Option<Entity<ChatView>>,
    tasks: Option<Entity<TasksView>>,
    assets: Option<Entity<AssetsView>>,
    parts: Option<Entity<PartsView>>,
    settings: Option<Entity<SettingsView>>,
}

impl RootView {
    pub fn new(state: Entity<AppState>, audio: Audio, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            audio,
            bindings: std::rc::Rc::new(|_, _| Controls::default()),
            shelf: None,
            new_game: None,
            play: None,
            studio: None,
            chat: None,
            tasks: None,
            assets: None,
            parts: None,
            settings: None,
        }
    }

    /// Lets go of what `screen` does not show.
    fn leave(
        &mut self,
        screen: Screen,
        project: &Entity<ProjectModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .play
            .as_ref()
            .is_some_and(|play| play.read(cx).project != project.read(cx).id)
        {
            self.play = None;
        }
        if screen != Screen::Play
            && let Some(play) = &self.play
        {
            play.clone().update(cx, |play, cx| play.pause(cx));
        }
        if screen != Screen::Studio {
            // The studio decodes its frames only while it is shown.
            self.studio = None;
        }
        if self
            .chat
            .as_ref()
            .is_some_and(|chat| chat.read(cx).project != project.read(cx).id)
        {
            self.chat = None;
        }
        if screen != Screen::Tasks {
            self.tasks = None;
        }
        if screen != Screen::Assets
            && let Some(assets) = self.assets.take()
        {
            assets.update(cx, |assets, _| assets.release(window));
            self.audio.stop();
        }
        self.leave_parts(screen, window, cx);
    }

    fn leave_parts(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        if screen != Screen::Parts
            && let Some(parts) = self.parts.take()
        {
            parts.update(cx, |parts, _| parts.release(window));
        }
    }

    fn screen(
        &mut self,
        screen: Screen,
        project: &Entity<ProjectModel>,
        controls: Controls,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.leave(screen, project, window, cx);
        match screen {
            Screen::Shelf | Screen::NewGame | Screen::Settings => {
                unreachable!("they need no game")
            }
            Screen::Parts => {
                let (state, audio) = (self.state.clone(), self.audio.clone());
                let bindings = self.bindings.clone();
                self.parts
                    .get_or_insert_with(|| cx.new(|cx| PartsView::new(state, audio, bindings, cx)))
                    .clone()
                    .into_any_element()
            }
            Screen::Play => {
                let state = self.state.clone();
                self.play
                    .get_or_insert_with(|| {
                        cx.new(|cx| {
                            PlayView::new(
                                state,
                                project.read(cx).id.clone(),
                                self.bindings.clone(),
                                self.audio.status() == AudioStatus::Ready,
                                window,
                                cx,
                            )
                        })
                    })
                    .clone()
                    .into_any_element()
            }
            Screen::Studio => {
                let state = self.state.clone();
                self.studio
                    .get_or_insert_with(|| {
                        cx.new(|cx| StudioView::new(state, self.bindings.clone(), cx))
                    })
                    .clone()
                    .into_any_element()
            }
            Screen::Chat => {
                let state = self.state.clone();
                self.chat
                    .get_or_insert_with(|| {
                        cx.new(|cx| {
                            ChatView::new(
                                state,
                                project.read(cx).id.clone(),
                                self.bindings.clone(),
                                window,
                                cx,
                            )
                        })
                    })
                    .clone()
                    .into_any_element()
            }
            Screen::Tasks => {
                let state = self.state.clone();
                self.tasks
                    .get_or_insert_with(|| cx.new(|cx| TasksView::new(state, cx)))
                    .clone()
                    .into_any_element()
            }
            Screen::Assets => {
                let (state, audio) = (self.state.clone(), self.audio.clone());
                self.assets
                    .get_or_insert_with(|| cx.new(|cx| AssetsView::new(state, audio, cx)))
                    .clone()
                    .into_any_element()
            }
            Screen::Rights => RightsView {
                state: self.state.clone(),
                project: project.clone(),
            }
            .into_any_element(),
            Screen::NeedsYou => NeedsYouView {
                controls,
                state: self.state.clone(),
                project: project.clone(),
            }
            .into_any_element(),
            Screen::Department(department) => DepartmentView {
                controls,
                state: self.state.clone(),
                project: project.clone(),
                department,
                offset: self.state.read(cx).clock.offset(),
            }
            .into_any_element(),
        }
    }
}

impl RootView {
    /// The screens that need no open game.
    fn home(
        &mut self,
        screen: Screen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if screen != Screen::Shelf {
            self.shelf = None;
        }
        if screen != Screen::NewGame {
            self.new_game = None;
        }
        if screen != Screen::Settings {
            self.settings = None;
        }
        let state = self.state.clone();
        match screen {
            Screen::Shelf => {
                let view = &mut self.shelf;
                let view = view.get_or_insert_with(|| cx.new(|cx| ShelfView::new(state, cx)));
                Some(view.clone().into_any_element())
            }
            Screen::NewGame => {
                let view = &mut self.new_game;
                let view =
                    view.get_or_insert_with(|| cx.new(|cx| NewGameView::new(state, window, cx)));
                Some(view.clone().into_any_element())
            }
            Screen::Settings => {
                let view = &mut self.settings;
                let view = view.get_or_insert_with(|| cx.new(|cx| SettingsView::new(state, cx)));
                Some(view.clone().into_any_element())
            }
            _ => None,
        }
    }
}

impl RootView {
    /// What the app says over any screen, on a card that hides nothing important.
    fn notice(&self, look: &Look, cx: &Context<Self>) -> Option<Div> {
        let state = self.state.read(cx);
        let lost = state.connection == Connection::Reconnecting;
        let text = if lost {
            words::RECONNECTING.to_owned()
        } else {
            state.notice.clone()?
        };
        let close = InkButton::new(ids::NOTICE_CLOSE, words::CLOSE)
            .icon_only(Ink::Close)
            .quiet()
            .on_click(cx.listener(|view, _, _, cx| {
                view.state.update(cx, |state, cx| {
                    state.notice = None;
                    cx.notify();
                });
            }));
        let words = div()
            .id(ids::NOTICE)
            .role(Role::Alert)
            .test_support()
            .aria_label(text.clone())
            .flex_1()
            .min_w_0()
            .line_clamp(4)
            .child(text);
        let paper = card(look)
            .occlude()
            .max_w(px(560.))
            .min_h(px(62.))
            .pl(px(10.))
            .pr(px(if lost { 20. } else { 8. }))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(12.))
            .font_family(FONT)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_weight(FontWeight::BOLD)
            .child(face(look))
            .child(words)
            .when(!lost, |paper| paper.child(close));
        let place = div().absolute().top(px(12.)).left_0().right_0();
        Some(place.flex().justify_center().px(px(24.)).child(paper))
    }
}

/// Pec waits with the director for the service, or says why the app cannot start.
fn alone(text: &'static str, pose: Pose, look: &Look) -> Div {
    room(look)
        .items_center()
        .justify_center()
        .gap(px(14.))
        .child(crew(pose, 190., false))
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(18.))
                .line_height(px(25.))
                .child(text),
        )
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let look = Look::of(cx);
        let root = div()
            .relative()
            .size_full()
            .flex()
            .text_sm()
            .bg(theme.background)
            .text_color(theme.foreground);
        let state = self.state.read(cx);
        if let Some(error) = state.error {
            return root.child(match error {
                ErrorScreen::DamagedInstall => alone(words::DAMAGED_INSTALL, Pose::PecStuck, &look),
                ErrorScreen::NewerFormat => alone(words::NEWER_FORMAT, Pose::PecStuck, &look),
            });
        }
        let screen = state.screen;
        let project = state.game().cloned();
        let notice = self.notice(&look, cx);
        if let Some(home) = self.home(screen, window, cx) {
            if let Some(play) = &self.play {
                play.clone().update(cx, |play, cx| play.pause(cx));
            }
            self.leave_parts(screen, window, cx);
            return root.child(div().size_full().child(home)).children(notice);
        }
        let Some(project) = project else {
            let waits = alone(words::CONNECTING, Pose::PecSit, &look);
            return root.child(waits).children(notice);
        };
        let title = project.read(cx).title().to_owned();
        let controls = (self.bindings)(&self.state, cx);
        let (needs_you, _) = controls.attention(self.state.read(cx), cx);
        let content = self.screen(screen, &project, controls, window, cx);
        root.when(!matches!(screen, Screen::Play | Screen::Parts), |root| {
            root.child(Nav {
                state: self.state.clone(),
                current: screen,
                needs_you,
                title: title.into(),
            })
        })
        .child(div().flex_1().h_full().min_w_0().child(content))
        .children(notice)
    }
}
