//! Agent tools, game tools and accessibility. First run shares the setup controls.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, theme::Theme};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::ids;
use crate::models::AppState;
use crate::models::tools::{API_KEYS, KNOWN, ToolsModel};
use crate::views::parts::{CONTENT_WIDTH, Tone, banner, card, chip, page, section_title};
use crate::words;
use jg_protocol::toolchain::{InstallStep, Part, PartState, StepState, ToolchainStatus};

/// The agent tools and their state. With `details`, also the versions and the API key row.
pub fn tool_list(tools: &ToolsModel, details: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // With no tool at all, installing one is the only next step, so its buttons are filled.
    let missing = tools.none_found();
    let row = |runtime: &str, name: &str, maker: &str, label: String, first: bool| {
        div()
            .id(SharedString::from(ids::tool(runtime)))
            .role(Role::ListItem)
            .test_support()
            .aria_label(label)
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_2p5()
            .when(!first, |row| {
                row.border_t_1().border_color(theme.border.opacity(0.6))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(maker.to_owned()),
                    ),
            )
    };
    let mut list = card(theme).flex().flex_col();
    for (index, known) in KNOWN.iter().enumerate() {
        let status = tools.status_text(known.runtime);
        let label = format!("{}: {status}", known.name);
        let tool = tools.get(known.runtime);
        let state: AnyElement = match tool {
            None => chip(words::CHECKING, Tone::Neutral, theme).into_any_element(),
            Some(tool) if tool.installed => div()
                .flex()
                .items_center()
                .gap_2()
                .child(chip(words::INSTALLED, Tone::Good, theme))
                .children(tool.version.clone().filter(|_| details).map(|version| {
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(version)
                }))
                .into_any_element(),
            Some(_) => {
                let url = known.install;
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(chip(words::NOT_INSTALLED, Tone::Warning, theme))
                    .child(
                        Button::new(SharedString::from(format!("install-{}", known.runtime)))
                            .when(missing, ButtonVariants::primary)
                            .icon(IconName::ExternalLink)
                            .label(words::HOW_TO_INSTALL)
                            .on_click(move |_, _, cx| cx.open_url(url)),
                    )
                    .into_any_element()
            }
        };
        list =
            list.child(row(known.runtime, known.name, known.maker, label, index == 0).child(state));
    }
    if !details {
        return list.into_any_element();
    }
    list.child(
        row(
            API_KEYS,
            words::API_KEYS,
            words::ANY_PROVIDER,
            format!("{}: {}", words::API_KEYS, words::LATER_VERSION),
            false,
        )
        .text_color(theme.muted_foreground)
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(words::LATER_VERSION),
        ),
    )
    .into_any_element()
}

#[derive(IntoElement)]
pub struct SettingsView {
    pub state: Entity<AppState>,
}

impl RenderOnce for SettingsView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let setup = build_tools(&self.state, true, window, cx);
        let app = self.state.read(cx);
        let reduce = app.settings.reduce_motion;
        let missing = app.tools.none_found();
        let paused = app
            .project
            .as_ref()
            .map(|project| project.read(cx))
            .filter(|p| p.open_asks().is_empty())
            .and_then(|p| p.paused_summary(app.clock.offset()));
        let tools = tool_list(&app.tools, true, cx);
        let state = self.state.clone();
        page("settings", words::SETTINGS)
            .child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::AGENT_TOOLS, &theme))
                    .when(missing, |section| {
                        section.child(banner(
                            Tone::Warning,
                            IconName::TriangleAlert,
                            words::NO_AGENT_TOOL,
                            Some(words::NEEDS_AGENT_TOOL.to_owned()),
                            &theme,
                        ))
                    })
                    .children(paused.map(|(title, body)| {
                        banner(Tone::Neutral, IconName::Clock, title, Some(body), &theme)
                    }))
                    .child(tools),
            )
            .child(setup)
            .child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_title(words::ACCESSIBILITY, &theme))
                    .child(
                        card(&theme)
                            .px_4()
                            .py_3()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(words::REDUCE_MOTION),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(words::REDUCE_MOTION_HINT),
                                    ),
                            )
                            .child(
                                Switch::new(ids::REDUCE_MOTION)
                                    .checked(reduce)
                                    .accessibility_label(words::REDUCE_MOTION)
                                    .on_click(move |checked, _, cx| {
                                        let checked = *checked;
                                        state.update(cx, |state, cx| {
                                            state.set_reduce_motion(checked, cx);
                                        });
                                    }),
                            ),
                    ),
            )
    }
}

#[derive(Default)]
struct Setup {
    pending: bool,
    error: Option<String>,
}

impl Setup {
    fn submit(view: &Entity<Self>, state: &Entity<AppState>, install: Option<bool>, cx: &mut App) {
        view.update(cx, |setup, cx| {
            if setup.pending {
                return;
            }
            setup.pending = true;
            setup.error = None;
            cx.notify();
            let command = state.update(cx, |state, cx| match install {
                Some(accepted) => state.install_toolchain(accepted, cx),
                None => state.check_toolchain(cx),
            });
            cx.spawn(async move |view, cx| {
                let result = command.await;
                let _ = view.update(cx, |setup, cx| {
                    setup.pending = false;
                    setup.error = result.err();
                    cx.notify();
                });
            })
            .detach();
        });
    }
}

pub(super) fn build_tools(
    state: &Entity<AppState>,
    details: bool,
    window: &mut Window,
    cx: &mut App,
) -> gpui_kit::Div {
    let setup = window.use_state(cx, |_, _| Setup::default());
    let theme = cx.theme();
    let model = &state.read(cx).toolchain;
    let checking = ToolchainStatus::default();
    let tools = model.status.as_ref().unwrap_or(&checking);
    let mut list = card(theme).flex().flex_col().px_4().py_2().gap_2();
    for (part, name) in [
        (Part::Git, words::GIT),
        (Part::Linker, words::LINKER),
        (Part::Rust, words::RUST),
        (Part::Sandbox, words::SANDBOX),
    ] {
        let status = tools.get(part);
        if part == Part::Sandbox && status.is_none() && !cfg!(target_os = "linux") {
            if details && !tools.parts.is_empty() {
                list = list.child(div().text_xs().text_color(theme.muted_foreground).child(
                    if cfg!(target_os = "macos") {
                        words::PROTECTED
                    } else {
                        words::UNPROTECTED
                    },
                ));
            }
            continue;
        }
        let (text, tone) = match status.map(|s| s.state) {
            None => (words::CHECKING, Tone::Neutral),
            Some(PartState::Ready) if part == Part::Sandbox => (words::PROTECTED, Tone::Good),
            Some(PartState::Ready) => (words::INSTALLED, Tone::Good),
            Some(PartState::Missing) => (words::NOT_INSTALLED, Tone::Warning),
            Some(PartState::Blocked) => (words::BLOCKED_TOOL, Tone::Danger),
            Some(PartState::Outdated) => (words::OUTDATED, Tone::Warning),
        };
        let version = status.and_then(|s| s.version.clone()).filter(|_| details);
        list = list
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().font_weight(FontWeight::MEDIUM).child(name))
                    .children(version.map(|value| {
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(value)
                    }))
                    .child(chip(text, tone, theme)),
            )
            .children(status.and_then(|s| s.detail.clone()).map(|text| {
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(text)
            }));
    }
    if let Some(command) = tools.linux_packages_command.clone()
        && tools
            .get(Part::Linker)
            .is_some_and(|s| s.state != PartState::Ready)
    {
        list = list.child(linux_command(command, theme));
    }
    if !tools.parts.is_empty() {
        list = list.child(install_line(state, &setup, tools, cx));
    }
    let mut heading = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(section_title(words::BUILD_TOOLS, theme));
    if details && !tools.parts.is_empty() {
        let sizes = words::disk_usage(tools.toolchain_bytes, tools.builds_bytes);
        heading = heading.child(
            div()
                .id(ids::DISK_USAGE)
                .role(Role::Status)
                .test_support()
                .aria_label(sizes.clone())
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(sizes),
        );
    }
    div()
        .max_w(px(CONTENT_WIDTH))
        .flex()
        .flex_col()
        .gap_2()
        .child(heading)
        .child(list)
}

fn linux_command(command: String, theme: &Theme) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(words::LINUX_HELP),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(div().flex_1().min_w_0().text_xs().child(command.clone()))
                .child(
                    Button::new(ids::COPY_COMMAND)
                        .label(words::COPY_COMMAND)
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                command.clone(),
                            ));
                        }),
                ),
        )
}

fn install_status(
    model: &crate::models::toolchain::ToolchainModel,
    tools: &ToolchainStatus,
    setup: &Setup,
) -> (String, bool) {
    let ready = tools.ready();
    let missing = |part| tools.get(part).is_some_and(|s| s.state != PartState::Ready);
    let can_install = missing(Part::Linker) || missing(Part::Rust);
    let pending = setup.pending;
    let running = model.installing();
    let progress = model.steps.iter().rev().find(|p| match p.state {
        StepState::Running => running,
        StepState::Failed { .. } => {
            !running
                && match p.step {
                    InstallStep::Linker => missing(Part::Linker),
                    InstallStep::Download | InstallStep::Rust => missing(Part::Rust),
                }
        }
        StepState::Done => false,
    });
    let error = setup.error.clone();
    let failed =
        error.is_some() || progress.is_some_and(|p| matches!(p.state, StepState::Failed { .. }));
    let text = error.unwrap_or_else(|| match progress {
        Some(p) => {
            if let StepState::Failed { reason } = &p.state {
                return reason.clone();
            }
            let title = match p.step {
                InstallStep::Linker => words::TOOL_LINKER,
                InstallStep::Download => words::TOOL_DOWNLOAD,
                InstallStep::Rust => words::TOOL_RUST,
            };
            p.line
                .as_ref()
                .map_or_else(|| title.to_owned(), |line| format!("{title} · {line}"))
        }
        None if running => words::INSTALLING.into(),
        None if pending => words::CHECKING.into(),
        None if ready => words::TOOLS_READY.into(),
        None if can_install => words::INSTALL_HINT.into(),
        None => words::CHECK_MANUALLY.into(),
    });
    (text, failed)
}

fn install_line(
    state: &Entity<AppState>,
    setup: &Entity<Setup>,
    tools: &ToolchainStatus,
    cx: &App,
) -> gpui_kit::Div {
    let theme = cx.theme();
    let model = &state.read(cx).toolchain;
    let (text, failed) = install_status(model, tools, setup.read(cx));
    let missing = |part| tools.get(part).is_some_and(|s| s.state != PartState::Ready);
    let can_install = missing(Part::Linker) || missing(Part::Rust);
    let licence = cfg!(windows) && missing(Part::Linker);
    let pending = setup.read(cx).pending;
    let running = model.installing();
    let check = setup.clone();
    let check_state = state.clone();
    let install = setup.clone();
    let install_state = state.clone();
    let row = div()
        .pt_2()
        .border_t_1()
        .border_color(theme.border)
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .id(ids::INSTALL_STATUS)
                .role(if failed { Role::Alert } else { Role::Status })
                .test_support()
                .aria_label(text.clone())
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(if failed {
                    theme.danger
                } else if running {
                    theme.primary
                } else {
                    theme.muted_foreground
                })
                .child(text),
        )
        .when(!running, |row| {
            row.child(
                Button::new(ids::CHECK_TOOLS)
                    .label(words::CHECK_TOOLS)
                    .disabled(pending)
                    .on_click(move |_, _, cx| Setup::submit(&check, &check_state, None, cx)),
            )
            .when(can_install, |row| {
                row.child(
                    Button::new(ids::INSTALL)
                        .label(if licence {
                            words::ACCEPT_INSTALL
                        } else if failed {
                            words::RETRY_INSTALL
                        } else {
                            words::INSTALL
                        })
                        .disabled(pending)
                        .on_click(move |_, _, cx| {
                            Setup::submit(&install, &install_state, Some(licence), cx);
                        }),
                )
            })
        });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .when(licence && !running, |block| {
            block.child(
                div().flex().child(
                    Button::new(ids::LICENCE)
                        .icon(IconName::ExternalLink)
                        .label(words::BUILD_LICENCE)
                        .on_click(|_, _, cx| {
                            cx.open_url("https://visualstudio.microsoft.com/license-terms/");
                        }),
                ),
            )
        })
        .child(row)
}
