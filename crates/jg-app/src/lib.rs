pub mod audio;

use audio::{Audio, AudioMode};
use gpui_kit::component::label::Label;
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, TaskExt as _,
    Window, WindowOptions, div,
};

#[derive(Clone, Copy, Debug)]
pub struct AppConfig {
    pub audio: AudioMode,
}

struct MainWindow {
    _audio: Audio,
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(Label::new("Jam Goblin"))
    }
}

pub fn run(config: AppConfig) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let audio = Audio::new(config.audio);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| MainWindow { _audio: audio })
            })
            .detach_and_log_err(cx);
        });
}
