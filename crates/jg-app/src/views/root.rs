//! The window root: the sidebar, the current screen, the banners and the error screens.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div,
};

use crate::audio::{Audio, AudioStatus};
use crate::models::project::ProjectModel;
use crate::models::{AppState, Connection, ErrorScreen};
use crate::studio::StudioView;
use crate::views::Screen;
use crate::views::assets::AssetsView;
use crate::views::chat::ChatView;
use crate::views::department::DepartmentView;
use crate::views::director::{Bindings, Controls};
use crate::views::first_run::FirstRunView;
use crate::views::kit::{Ink, InkButton};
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
            Screen::Shelf | Screen::NewGame => unreachable!("they need no game"),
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
            Screen::Settings => SettingsView {
                state: self.state.clone(),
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
        has_game: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if screen != Screen::Shelf {
            self.shelf = None;
        }
        if screen != Screen::NewGame {
            self.new_game = None;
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
            Screen::Settings if !has_game => {
                let back = InkButton::new(ids::TO_SHELF, words::YOUR_GAMES)
                    .icon_only(Ink::Shelf)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| state.show(Screen::Shelf, cx));
                    });
                let settings = SettingsView {
                    state: self.state.clone(),
                };
                let page = div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(div().flex_none().px_6().pt_4().child(back))
                    .child(div().flex_1().min_h_0().child(settings));
                Some(page.into_any_element())
            }
            _ => None,
        }
    }
}

fn message_screen(text: &'static str, action: &'static str) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_4()
        .items_center()
        .justify_center()
        .child(div().max_w_96().text_center().child(text))
        .child(Button::new("error-action").primary().label(action))
        .into_any_element()
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let root = div()
            .size_full()
            .flex()
            .text_sm()
            .bg(theme.background)
            .text_color(theme.foreground);
        let state = self.state.read(cx);
        if let Some(error) = state.error {
            return root.child(match error {
                ErrorScreen::DamagedInstall => {
                    message_screen(words::DAMAGED_INSTALL, words::REINSTALL)
                }
                ErrorScreen::NewerFormat => message_screen(words::NEWER_FORMAT, words::UPDATE),
            });
        }
        let (screen, notice) = (state.screen, state.notice.clone());
        let (project, first_run) = (state.game().cloned(), state.first_run);
        let connection = state.connection;
        if let Some(home) = self.home(screen, project.is_some(), window, cx) {
            if let Some(play) = &self.play {
                play.clone().update(cx, |play, cx| play.pause(cx));
            }
            return root.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .children(notice.map(|notice| banner(notice, &theme)))
                    .child(div().flex_1().min_h_0().child(home)),
            );
        }
        let state = self.state.read(cx);
        let Some(project) = project else {
            if first_run {
                let mut main = div().size_full().flex().flex_col();
                if let Some(notice) = notice {
                    main = main.child(banner(notice, &theme));
                }
                return root.child(main.child(div().flex_1().min_h_0().child(FirstRunView {
                    state: self.state.clone(),
                })));
            }
            let text = match connection {
                Connection::Reconnecting => words::RECONNECTING,
                _ => words::CONNECTING,
            };
            return root.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(text),
            );
        };
        let reconnecting = connection == Connection::Reconnecting;
        let title = project.read(cx).title().to_owned();
        let controls = (self.bindings)(&self.state, cx);
        let (needs_you, _) = controls.attention(state, cx);
        let mut main = div().flex_1().h_full().flex().flex_col().min_w_0();
        if reconnecting {
            main = main.child(banner(words::RECONNECTING.to_owned(), &theme));
        }
        if let Some(notice) = notice {
            main = main.child(banner(notice, &theme));
        }
        let content = self.screen(screen, &project, controls, window, cx);
        root.when(screen != Screen::Play, |root| {
            root.child(Nav {
                state: self.state.clone(),
                current: screen,
                needs_you,
                title: title.into(),
            })
        })
        .child(main.child(div().flex_1().min_h_0().child(content)))
    }
}

fn banner(text: String, theme: &gpui_kit::component::theme::Theme) -> impl IntoElement {
    div()
        .w_full()
        .px_4()
        .py_2()
        .bg(theme.warning)
        .text_color(theme.warning_foreground)
        .child(text)
}
