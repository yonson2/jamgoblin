//! The window root: the current screen, the banners and the error screens.

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
};

use crate::audio::Audio;
use crate::models::{AppState, Connection, ErrorScreen};
use crate::words;

pub struct RootView {
    pub state: Entity<AppState>,
    pub audio: Audio,
}

impl RootView {
    pub fn new(state: Entity<AppState>, audio: Audio, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state, audio }
    }
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let body = if let Some(error) = state.error {
            let (text, action) = match error {
                ErrorScreen::DamagedInstall => (words::DAMAGED_INSTALL, words::REINSTALL),
                ErrorScreen::NewerFormat => (words::NEWER_FORMAT, words::UPDATE),
            };
            div()
                .flex()
                .flex_col()
                .gap_4()
                .items_center()
                .child(Label::new(text))
                .child(Button::new("error-action").label(action))
        } else if let Some(project) = &state.project {
            let project = project.read(cx);
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Label::new(project.title().to_owned()))
                .child(Label::new(format!(
                    "{}: {}",
                    words::NEEDS_YOU,
                    project.needs_you().len()
                )))
        } else {
            div().child(Label::new(match state.connection {
                Connection::Reconnecting => words::RECONNECTING,
                _ => words::CONNECTING,
            }))
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(body)
    }
}
