//! Welcome, local tool checks and the game title and parent folder.

use super::director::Controls;
use super::settings::{build_tools, tool_list};
use crate::views::parts::{Tone, banner, section_title};
use crate::{ids, models::AppState, words};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, theme::Theme};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, PathPromptOptions, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, img,
    prelude::FluentBuilder as _, px,
};
use std::{path::PathBuf, sync::LazyLock};

pub(super) fn pec(size: f32, theme: &Theme) -> Div {
    static PEC: LazyLock<std::sync::Arc<gpui_kit::RenderImage>> = LazyLock::new(|| {
        crate::studio::sprites::decode("producer/idle/00.png").expect("Pec's idle pose")
    });
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(if theme.mode.is_dark() {
            theme.foreground
        } else {
            theme.secondary
        })
        .child(img(PEC.clone()).size(px(size)))
}

#[derive(IntoElement)]
pub struct FirstRunView {
    pub state: Entity<AppState>,
    pub controls: Controls,
}

struct Draft {
    editing: bool,
    title: Entity<InputState>,
    folder: Entity<InputState>,
}

impl Draft {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |placeholder| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe(&input, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            input
        };
        Self {
            editing: false,
            title: field(words::TITLE_EXAMPLE),
            folder: field(words::FOLDER_HINT),
        }
    }

    fn choose(window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(words::CHOOSE_FOLDER.into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.first()
            {
                let _ = view.update_in(cx, |draft, window, cx| {
                    draft.folder.update(cx, |input, cx| {
                        input.set_value(path.display().to_string(), window, cx);
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn form(&self, draft: Entity<Self>, controls: Controls, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let name = self.title.read(cx).value().trim().to_owned();
        let parent = PathBuf::from(self.folder.read(cx).value().trim());
        let error = validation(&name, &parent);
        let valid = error.is_none() && !name.is_empty() && parent.is_absolute();
        let picker = draft.clone();
        let unavailable = controls.create.is_none();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div().flex().child(
                    Button::new(ids::BACK_TO_SETUP)
                        .ghost()
                        .icon(IconName::ChevronLeft)
                        .label(words::BACK_SETUP)
                        .on_click(move |_, _, cx| {
                            draft.update(cx, |form, cx| {
                                form.editing = false;
                                cx.notify();
                            });
                        }),
                ),
            )
            .child(super::parts::page_title(words::MAKE_NEW_GAME))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(words::GAME_SETUP),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::GAME_TITLE, theme))
                    .child(
                        Input::new(&self.title)
                            .id(ids::GAME_TITLE)
                            .accessibility_id(ids::GAME_TITLE)
                            .aria_label(words::GAME_TITLE),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::GAME_FOLDER, theme))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.folder)
                                        .id(ids::GAME_FOLDER)
                                        .accessibility_id(ids::GAME_FOLDER)
                                        .aria_label(words::GAME_FOLDER),
                                ),
                            )
                            .child(
                                Button::new(ids::CHOOSE_FOLDER)
                                    .label(words::CHOOSE_FOLDER)
                                    .on_click(move |_, window, cx| {
                                        picker.update(cx, |_, cx| Self::choose(window, cx));
                                    }),
                            ),
                    ),
            )
            .children(error.map(|text| div().text_color(theme.danger).child(text)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Button::new(ids::CREATE_GAME)
                            .primary()
                            .label(words::CREATE_GAME)
                            .disabled(!valid || unavailable)
                            .when(unavailable, |b| b.tooltip(words::CANNOT_CREATE))
                            .on_click(move |_, _, cx| {
                                if valid && let Some(create) = &controls.create {
                                    create((name.clone(), parent.clone()), cx);
                                }
                            }),
                    )
                    .children(unavailable.then(|| {
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(words::CANNOT_CREATE)
                    })),
            )
            .into_any_element()
    }
}

impl RenderOnce for FirstRunView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let width = f32::from(window.viewport_size().width);
        let wide = width >= 780.;
        let intro = (width * 0.32).min(320.);
        let draft = window.use_state(cx, Draft::new);
        let setup = build_tools(&self.state, false, window, cx);
        let tools = &self.state.read(cx).tools;
        let missing = tools.none_found();
        let installed = tools.tools.iter().any(|tool| tool.installed);
        let panel = if draft.read(cx).editing {
            draft.read(cx).form(draft.clone(), self.controls, cx)
        } else {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(section_title(words::AGENT_TOOLS_HERE, &theme))
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(words::AGENT_TOOLS_TEXT),
                )
                .when(missing, |s| {
                    s.child(
                        banner(
                            Tone::Warning,
                            IconName::TriangleAlert,
                            words::NO_AGENT_TOOL,
                            Some(words::NEEDS_AGENT_TOOL.to_owned()),
                            &theme,
                        )
                        .id(ids::NEEDS_AGENT_TOOL)
                        .role(Role::Alert)
                        .test_support()
                        .aria_label(words::NEEDS_AGENT_TOOL),
                    )
                })
                .child(tool_list(tools, false, cx))
                .child(setup)
                .child(
                    div().flex().child(
                        Button::new(ids::MAKE_NEW_GAME)
                            .primary()
                            .label(words::MAKE_NEW_GAME)
                            .when(!installed, |b| b.tooltip(words::NEEDS_AGENTS))
                            .disabled(!installed)
                            .on_click(move |_, _, cx| {
                                draft.update(cx, |draft, cx| {
                                    draft.editing = true;
                                    cx.notify();
                                });
                            }),
                    ),
                )
                .into_any_element()
        };
        let welcome = welcome(intro, wide, window, cx);
        div()
            .id(ids::FIRST_RUN)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .p_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(900.))
                    .flex_none()
                    .my_auto()
                    .flex()
                    .gap_6()
                    .when(wide, |d| d.gap_8().items_center())
                    .when(!wide, gpui_kit::Styled::flex_col)
                    .child(welcome)
                    .child(
                        div()
                            .min_w_0()
                            .when(wide, gpui_kit::Styled::flex_1)
                            .child(panel),
                    ),
            )
    }
}

fn validation(name: &str, parent: &std::path::Path) -> Option<&'static str> {
    if name == "." || name == ".." || name.contains(['/', '\\']) {
        Some(words::INVALID_TITLE)
    } else if !parent.as_os_str().is_empty() && !parent.is_absolute() {
        Some(words::INVALID_FOLDER)
    } else {
        None
    }
}

// Use the Studio camera and idle anchors for the welcome illustration.
fn studio_preview(width: f32, window: &mut Window, cx: &mut App) -> Div {
    use crate::studio::sprites::{Manifest, SpriteStore};
    let scene = window.use_state(cx, |_, _| SpriteStore::new(Manifest::load()));
    let dark = cx.theme().mode.is_dark();
    scene.update(cx, |store, _| {
        let scale = width / f32::from(store.manifest.room.width);
        let mut room = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(f32::from(store.manifest.room.height) * scale))
            .overflow_hidden()
            .rounded(px(18.))
            .children(
                store
                    .room(dark, window)
                    .iter()
                    .map(|layer| img(layer.clone()).absolute().size_full().rounded(px(18.))),
            );
        for spec in store.manifest.character.clone() {
            if let Some(idle) = spec.loop_spec(crate::models::project::CharacterState::Idle)
                && let Some(frame) = store.frame(&spec.id, idle, 0, window)
            {
                let [x, y] = spec.anchor.map(|v| v * scale);
                let size = spec.display_size * scale;
                room = room
                    .child(
                        img(store.shadow.clone())
                            .absolute()
                            .left(px(x - 42. * scale))
                            .top(px(y - 33. * scale))
                            .w(px(84. * scale))
                            .h(px(34. * scale)),
                    )
                    .child(
                        img(frame)
                            .absolute()
                            .left(px(x - size / 2.))
                            .top(px(y - size))
                            .size(px(size)),
                    );
            }
        }
        room
    })
}

fn welcome(intro: f32, wide: bool, window: &mut Window, cx: &mut App) -> Div {
    let theme = cx.theme().clone();
    div()
        .flex()
        .flex_col()
        .gap_3()
        .when(wide, |d| {
            d.w(px(intro))
                .flex_none()
                .child(studio_preview(intro, window, cx))
        })
        .when(!wide, |d| d.child(pec(72., &theme)))
        .child(
            div()
                .text_size(px(30.))
                .line_height(px(36.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(words::WELCOME),
        )
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .text_color(theme.muted_foreground)
                .child(words::WELCOME_TEXT),
        )
}
