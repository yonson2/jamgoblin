//! Settings: who thinks for the goblins, the tools that build the game, and how the app looks and
//! sounds.

use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    Task, TestSupportExt as _, Window, div, px,
};
use jg_protocol::Login;
use jg_protocol::toolchain::{InstallStep, Part, PartState, StepState, ToolchainStatus};

use crate::app_settings::{AppSettings, Light};
use crate::models::AppState;
use crate::models::toolchain::ToolchainModel;
use crate::models::tools::{KNOWN, Known, ToolsModel};
use crate::theme::Look;
use crate::views::kit::motion::part;
use crate::views::kit::{
    Ink, InkButton, Pose, card, choice, choices, crew, pick_card, pick_line, room, seam, soft_edge,
    title, top_bar,
};
use crate::{ids, words};

const SIDE: f32 = 48.;
/// Pec looks over the edge of a window that is at least this high.
const HIGH: f32 = 760.;
const PEC: f32 = 180.;

pub struct SettingsView {
    state: Entity<AppState>,
    /// Why the agent tool did not change.
    tool_error: Option<String>,
    /// A command about the game tools waits for the service.
    waits: bool,
    tools_error: Option<String>,
    scroll: ScrollHandle,
}

/// What a click on an agent tool does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Nothing,
    Install,
    LogIn,
    Use,
}

fn next(tools: &ToolsModel, runtime: &str) -> (Next, &'static str) {
    let uses = tools.uses.as_deref() == Some(runtime);
    match (tools.get(runtime), tools.login(runtime)) {
        (None, _) => (Next::Nothing, words::CHECKING),
        (Some(tool), _) if !tool.installed => (Next::Install, words::NOT_HERE),
        (_, Some(Login::Out)) => (Next::LogIn, words::LOG_IN_TO_USE),
        (_, Some(Login::Waiting)) => (Next::LogIn, words::FINISH_LOGIN),
        _ if uses => (Next::Nothing, words::IN_USE),
        _ => (Next::Use, words::READY_TO_USE),
    }
}

impl SettingsView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            tool_error: None,
            waits: false,
            tools_error: None,
            scroll: ScrollHandle::new(),
        }
    }

    fn take_tool(&mut self, known: &'static Known, next: Next, cx: &mut Context<Self>) {
        self.tool_error = None;
        let answer = self.state.update(cx, |state, cx| match next {
            Next::LogIn => Some(state.log_in(known.runtime, cx)),
            Next::Use => Some(state.use_agent(known.runtime, cx)),
            Next::Nothing | Next::Install => None,
        });
        if next == Next::Install {
            cx.open_url(known.install);
        }
        if let Some(answer) = answer {
            cx.spawn(async move |this, cx| {
                let error = answer.await.err();
                let _ = this.update(cx, |view, cx| {
                    view.tool_error = error;
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// `ask` sends a command about the game tools.
    fn change_tools(
        &mut self,
        ask: impl FnOnce(&AppState, &mut Context<AppState>) -> Task<Result<(), String>>,
        cx: &mut Context<Self>,
    ) {
        if self.waits {
            return;
        }
        self.waits = true;
        self.tools_error = None;
        let answer = self.state.update(cx, |state, cx| ask(state, cx));
        cx.spawn(async move |this, cx| {
            let error = answer.await.err();
            let _ = this.update(cx, |view, cx| {
                view.waits = false;
                view.tools_error = error;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn agents(&self, look: &Look, cx: &Context<Self>) -> Div {
        let tools = &self.state.read(cx).tools;
        let cards = KNOWN.iter().map(|known| {
            let (next, line) = next(tools, known.runtime);
            let uses = line == words::IN_USE;
            let version = tools.get(known.runtime).and_then(|it| it.version.clone());
            let name = div()
                .w_full()
                .flex()
                .items_baseline()
                .justify_between()
                .child(title(known.name, 21.))
                .children(version.map(|version| pick_line(version, uses, look)));
            let label = format!("{}: {line}", known.name);
            pick_card(ids::tool(known.runtime), name, label, uses, look)
                .flex_1()
                .min_w(px(190.))
                .child(pick_line(line, uses, look))
                .on_click(cx.listener(move |view, _, _, cx| view.take_tool(known, next, cx)))
        });
        let state = self.state.clone();
        let work = move |rests: bool| {
            let state = state.clone();
            move |cx: &mut App| state.update(cx, |state, cx| state.rest(rests, cx))
        };
        paper(words::WHO_THINKS, look)
            .child(div().text_color(look.soft).child(words::WHO_THINKS_TEXT))
            .child(div().flex().flex_wrap().gap(px(14.)).children(cards))
            .when(tools.none_found(), |card| {
                card.child(
                    div()
                        .id(ids::NEEDS_AGENT_TOOL)
                        .role(Role::Alert)
                        .test_support()
                        .aria_label(words::NEEDS_AGENT_TOOL)
                        .font_weight(FontWeight::BOLD)
                        .text_color(look.jam_text)
                        .child(words::NEEDS_AGENT_TOOL),
                )
            })
            .children(
                self.tool_error
                    .clone()
                    .map(|error| said(ids::TOOL_ERROR, error, true, look)),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(look.soft)
                    .child(words::OTHER_TOOLS),
            )
            .child(seam(look))
            .child(setting(
                "work",
                words::GOBLINS_WORK_NOW,
                words::GOBLINS_WORK_TEXT,
                [
                    ("yes", words::YES, !tools.rests, Box::new(work(false))),
                    ("no", words::NO, tools.rests, Box::new(work(true))),
                ],
                look,
            ))
    }

    /// Rust and what it needs. The goblins build the game with it.
    fn game_tools(&self, look: &Look, cx: &Context<Self>) -> Div {
        let model = &self.state.read(cx).toolchain;
        let checking = ToolchainStatus::default();
        let tools = model.status.as_ref().unwrap_or(&checking);
        let missing = |part| tools.get(part).is_some_and(|s| s.state != PartState::Ready);
        let error = self.tools_error.as_deref();
        let (text, failed) = install_status(model, tools, error, self.waits);
        let can_install = missing(Part::Linker) || missing(Part::Rust);
        let licence = cfg!(windows) && missing(Part::Linker);
        let command = tools.linux_packages_command.clone();
        let command = command.filter(|_| missing(Part::Linker));
        let install = if licence {
            words::ACCEPT_INSTALL
        } else if failed {
            words::RETRY_INSTALL
        } else {
            words::INSTALL
        };
        paper(words::BUILD_TOOLS, look)
            .child(said(ids::INSTALL_STATUS, text, failed, look))
            .children(part_lines(tools, look))
            .children(command.map(|command| linux_command(command, look)))
            .when(!model.installing() && !tools.parts.is_empty(), |card| {
                card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(10.))
                        .when(can_install, |row| {
                            row.child(
                                InkButton::new(ids::INSTALL, install)
                                    .jam()
                                    .disabled(self.waits)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        let ask = |state: &AppState, cx: &mut Context<AppState>| {
                                            state.install_toolchain(licence, cx)
                                        };
                                        view.change_tools(ask, cx);
                                    })),
                            )
                        })
                        .child(
                            InkButton::new(ids::CHECK_TOOLS, words::CHECK_TOOLS)
                                .icon(Ink::Loop)
                                .disabled(self.waits)
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.change_tools(AppState::check_toolchain, cx);
                                })),
                        )
                        .when(licence, |row| {
                            row.child(
                                InkButton::new(ids::LICENCE, words::BUILD_LICENCE)
                                    .quiet()
                                    .on_click(|_, _, cx| {
                                        cx.open_url(
                                            "https://visualstudio.microsoft.com/license-terms/",
                                        );
                                    }),
                            )
                        }),
                )
            })
    }

    fn look_and_sound(&self, look: &Look, cx: &Context<Self>) -> Div {
        let settings = &self.state.read(cx).settings;
        let light = settings.light;
        let change = |change: fn(&mut AppSettings)| -> Box<dyn Fn(&mut App)> {
            let state = self.state.clone();
            Box::new(move |cx| state.update(cx, |state, cx| state.change_settings(change, cx)))
        };
        paper(words::LOOK_AND_SOUND, look)
            .child(seam(look))
            .child(setting(
                "light",
                words::LIGHT,
                words::LIGHT_TEXT,
                [
                    (
                        "day",
                        words::DAY,
                        light == Light::Day,
                        change(|s| s.light = Light::Day),
                    ),
                    (
                        "night",
                        words::NIGHT,
                        light == Light::Night,
                        change(|s| s.light = Light::Night),
                    ),
                    (
                        "computer",
                        words::LIKE_THE_COMPUTER,
                        light == Light::Computer,
                        change(|s| s.light = Light::Computer),
                    ),
                ],
                look,
            ))
            .child(seam(look))
            .child(setting(
                "sound",
                words::GAME_SOUND,
                words::GAME_SOUND_TEXT,
                [
                    (
                        "on",
                        words::ON,
                        !settings.quiet,
                        change(|s| s.quiet = false),
                    ),
                    (
                        "off",
                        words::OFF,
                        settings.quiet,
                        change(|s| s.quiet = true),
                    ),
                ],
                look,
            ))
            .child(seam(look))
            .child(setting(
                "goblins",
                words::GOBLINS_IN_GAME,
                words::GOBLINS_IN_GAME_TEXT,
                [
                    (
                        "show",
                        words::SHOW,
                        !settings.hides_goblins,
                        change(|s| s.hides_goblins = false),
                    ),
                    (
                        "hide",
                        words::HIDE,
                        settings.hides_goblins,
                        change(|s| s.hides_goblins = true),
                    ),
                ],
                look,
            ))
            .child(seam(look))
            .child(setting(
                "movement",
                words::MOVEMENT,
                words::MOVEMENT_TEXT,
                [
                    (
                        "full",
                        words::FULL,
                        !settings.reduce_motion,
                        change(|s| s.reduce_motion = false),
                    ),
                    (
                        "less",
                        words::LESS,
                        settings.reduce_motion,
                        change(|s| s.reduce_motion = true),
                    ),
                ],
                look,
            ))
    }
}

/// A card with its name.
fn paper(name: &'static str, look: &Look) -> Div {
    card(look)
        .flex_none()
        .px(px(28.))
        .pt(px(24.))
        .pb(px(26.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(title(name, 25.))
}

/// A line that changes while the director looks at it.
fn said(id: &'static str, text: String, failed: bool, look: &Look) -> impl IntoElement + use<> {
    div()
        .id(id)
        .role(if failed { Role::Alert } else { Role::Status })
        .test_support()
        .aria_label(text.clone())
        .text_color(if failed { look.jam_text } else { look.soft })
        .child(text)
}

/// The id and the word of a choice, whether it is in use, and what it does.
type Word = (&'static str, &'static str, bool, Box<dyn Fn(&mut App)>);

/// A setting: its name, what it does, and its words to pick.
fn setting<const N: usize>(
    id: &str,
    name: &'static str,
    text: &'static str,
    words: [Word; N],
    look: &Look,
) -> Div {
    let words = words.map(|(word, label, here, change)| -> Button {
        choice(ids::setting(id, word), label, here, look).on_click(move |_, _, cx| change(cx))
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .child(div().font_weight(FontWeight::EXTRA_BOLD).child(name))
                .child(div().text_color(look.soft).child(text)),
        )
        .child(choices(words, look))
}

/// The state of each game tool, when one of them is not ready, and how agents are kept in.
fn part_lines(tools: &ToolchainStatus, look: &Look) -> Vec<Div> {
    if tools.parts.is_empty() {
        return Vec::new();
    }
    let small = || {
        div()
            .text_size(px(14.))
            .line_height(px(18.))
            .text_color(look.soft)
    };
    let mut lines = Vec::new();
    for (part, name) in [
        (Part::Git, words::GIT),
        (Part::Linker, words::LINKER),
        (Part::Rust, words::RUST),
        (Part::Sandbox, words::SANDBOX),
    ] {
        let state = match tools.get(part).map(|status| status.state) {
            Some(PartState::Missing) => words::NOT_INSTALLED,
            Some(PartState::Blocked) => words::BLOCKED_TOOL,
            Some(PartState::Outdated) => words::OUTDATED,
            Some(PartState::Ready) | None => continue,
        };
        let detail = tools.get(part).and_then(|status| status.detail.clone());
        let detail = detail.map_or_else(String::new, |detail| format!(". {detail}"));
        lines.push(small().child(format!("{name}: {state}{detail}")));
    }
    let kept_in = match tools.get(Part::Sandbox).map(|status| status.state) {
        Some(PartState::Ready) => Some(words::PROTECTED),
        None if cfg!(target_os = "macos") => Some(words::PROTECTED),
        None if cfg!(windows) => Some(words::UNPROTECTED),
        Some(_) | None => None,
    };
    lines.extend(kept_in.map(|text| small().child(format!("{text}."))));
    let sizes = words::disk_usage(tools.toolchain_bytes, tools.builds_bytes);
    lines.push(
        small().child(
            div()
                .id(ids::DISK_USAGE)
                .role(Role::Status)
                .test_support()
                .aria_label(sizes.clone())
                .child(sizes),
        ),
    );
    lines
}

fn linux_command(command: String, look: &Look) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .child(div().text_color(look.soft).child(words::LINUX_HELP))
        .child(
            div()
                .w_full()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(look.wall_2)
                .text_size(px(13.))
                .child(command.clone()),
        )
        .child(
            InkButton::new(ids::COPY_COMMAND, words::COPY_COMMAND).on_click(move |_, _, cx| {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(command.clone()));
            }),
        )
}

/// What the game tools do now, and whether it is a problem.
fn install_status(
    model: &ToolchainModel,
    tools: &ToolchainStatus,
    error: Option<&str>,
    waits: bool,
) -> (String, bool) {
    if let Some(error) = error {
        return (error.to_owned(), true);
    }
    let missing = |part| tools.get(part).is_some_and(|s| s.state != PartState::Ready);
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
    let text = match progress {
        Some(progress) => {
            if let StepState::Failed { reason } = &progress.state {
                return (reason.clone(), true);
            }
            let step = match progress.step {
                InstallStep::Linker => words::TOOL_LINKER,
                InstallStep::Download => words::TOOL_DOWNLOAD,
                InstallStep::Rust => words::TOOL_RUST,
            };
            let line = progress.line.as_ref();
            return (
                line.map_or_else(|| step.to_owned(), |line| format!("{step} · {line}")),
                false,
            );
        }
        None if running => words::INSTALLING,
        None if waits || tools.parts.is_empty() => words::CHECKING,
        None if tools.ready() => words::TOOLS_READY,
        None if missing(Part::Linker) || missing(Part::Rust) => words::INSTALL_HINT,
        None => words::CHECK_MANUALLY,
    };
    (text.to_owned(), false)
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let high = f32::from(window.viewport_size().height) >= HIGH;
        let back = InkButton::new(ids::SETTINGS_BACK, words::BACK)
            .icon_only(Ink::Back)
            .on_click(cx.listener(|view, _, _, cx| {
                view.state.update(cx, AppState::go_back);
            }));
        let scrolled = self.scroll.offset().y < px(0.);
        let column = || div().flex_1().min_w_0().flex().flex_col().gap(px(28.));
        room(&look)
            .child(
                top_bar(window)
                    .child(back)
                    .child(title(words::SETTINGS, 25.).line_height(px(34.))),
            )
            .child(part(
                0,
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("settings")
                            .size_full()
                            .track_scroll(&self.scroll)
                            .overflow_y_scroll()
                            .px(px(SIDE))
                            .pt(px(6.))
                            .flex()
                            .gap(px(30.))
                            .child(
                                column()
                                    .child(self.agents(&look, cx))
                                    .child(self.game_tools(&look, cx))
                                    // Room under the last card.
                                    .child(div().flex_none().h(px(8.))),
                            )
                            .child(column().child(self.look_and_sound(&look, cx)).when(
                                high,
                                |column| {
                                    column.child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .items_end()
                                            .justify_end()
                                            .pr(px(56.))
                                            .child(crew(Pose::PecPeek, PEC, false)),
                                    )
                                },
                            )),
                    )
                    .when(scrolled, |settings| settings.child(soft_edge(look.wall))),
                cx,
            ))
    }
}
