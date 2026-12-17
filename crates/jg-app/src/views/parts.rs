//! Parts every screen shares: the type scale, status chips, pills and empty states.

use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div,
    px,
};

use jg_protocol::jg_domain::asset::Badge;
use jg_protocol::jg_domain::common::RelPath;
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::snapshot::RunState;
use jg_protocol::jg_domain::task::Column;

use crate::models::AppState;
use crate::models::project::{DepartmentStatus, StatusFlag};
use crate::views::Screen;
use crate::words;

/// The width of text content: lists, tables and forms.
pub const CONTENT_WIDTH: f32 = 720.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warning,
    Danger,
    Neutral,
}

impl Tone {
    pub fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Good => theme.primary,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
            Self::Neutral => theme.muted_foreground,
        }
    }
}

/// A scrolling page with the page title on top.
pub fn page(id: &'static str, title: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .px_8()
        .py_6()
        .flex()
        .flex_col()
        .gap_6()
        .child(page_title(title))
}

pub fn page_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(22.))
        .line_height(px(28.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

pub fn section_title(title: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted_foreground)
        .child(title.into())
}

/// A section title with a count after it.
pub fn counted_title(title: &str, count: usize, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(section_title(title.to_owned(), theme))
        .child(count_pill(count, theme))
}

pub fn count_pill(count: usize, theme: &Theme) -> Div {
    div()
        .px_1p5()
        .rounded_full()
        .bg(theme.border.opacity(0.7))
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(count.to_string())
}

pub fn dot(tone: Tone, theme: &Theme) -> Div {
    div()
        .flex_none()
        .size(px(8.))
        .rounded_full()
        .bg(tone.color(theme))
}

/// A coloured dot, then a word.
pub fn chip(text: impl Into<SharedString>, tone: Tone, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(dot(tone, theme))
        .child(div().min_w(px(0.)).child(text.into()))
}

/// A small tinted label.
pub fn pill(text: impl Into<SharedString>, tone: Tone, theme: &Theme) -> Div {
    let color = tone.color(theme);
    div()
        .flex_none()
        .px_2()
        .rounded_full()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .bg(color.opacity(0.16))
        .border_1()
        .border_color(color.opacity(0.55))
        .child(text.into())
}

/// A card on the raised surface.
pub fn card(theme: &Theme) -> Div {
    div()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
}

/// A tinted strip with a coloured edge: a notice inside a screen.
pub fn notice(tone: Tone, theme: &Theme) -> Div {
    let color = tone.color(theme);
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(color.opacity(0.6))
        .bg(color.opacity(0.12))
}

/// The one line that says what waits for the director.
pub fn waiting_text(count: usize, first: Option<String>) -> String {
    if count > 1 {
        format!("{count} {}", words::THINGS_WAIT)
    } else {
        first.unwrap_or_else(|| words::INSTALL_AGENT_TOOL.to_owned())
    }
}

/// A button that opens another screen.
pub fn open_button(
    id: impl Into<SharedString>,
    label: &'static str,
    to: Screen,
    state: &Entity<AppState>,
) -> Button {
    let state = state.clone();
    Button::new(id.into())
        .outline()
        .label(label)
        .on_click(move |_, _, cx| state.update(cx, |state, cx| state.show(to, cx)))
}

/// A centred block: what is empty, what happens next, and maybe a way on.
pub fn empty_state(
    id: impl Into<SharedString>,
    title: &'static str,
    text: &'static str,
    icon: impl Into<Icon>,
    action: Option<Button>,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .id(id.into())
        .role(Role::Status)
        .test_support()
        .aria_label(title)
        .flex_1()
        .min_w_0()
        .pt(px(96.))
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .child(
            div()
                .size(px(48.))
                .mb_2()
                .rounded_full()
                .bg(theme.muted)
                .flex()
                .items_center()
                .justify_center()
                .child(icon.into().size(px(22.)).text_color(theme.muted_foreground)),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .max_w(px(360.))
                .text_center()
                .text_color(theme.muted_foreground)
                .child(text),
        )
        .children(action.map(|button| div().mt_2().child(button)))
}

pub fn badge_tone(badge: Badge) -> Tone {
    match badge {
        Badge::Sellable => Tone::Good,
        Badge::Unknown => Tone::Warning,
        Badge::Placeholder => Tone::Danger,
    }
}

pub fn column_tone(column: Column) -> Tone {
    match column {
        Column::Ready => Tone::Neutral,
        Column::Blocked => Tone::Warning,
        Column::Active | Column::Done => Tone::Good,
    }
}

pub fn verdict_tone(verdict: Verdict) -> Tone {
    match verdict {
        Verdict::Pass => Tone::Good,
        Verdict::Findings => Tone::Warning,
        Verdict::Blocked => Tone::Danger,
    }
}

/// How a department status reads: what needs the director first, then the run state.
pub fn status_tone(status: &DepartmentStatus, state: Option<RunState>) -> Tone {
    match status.flag {
        StatusFlag::NeedsYou => Tone::Danger,
        StatusFlag::Blocked => Tone::Warning,
        StatusFlag::None if status.line == words::IDLE => Tone::Neutral,
        StatusFlag::None => run_tone(state),
    }
}

/// How a department or run state reads.
pub fn run_tone(state: Option<RunState>) -> Tone {
    match state {
        Some(RunState::Waiting | RunState::Failed) => Tone::Danger,
        Some(RunState::Paused) => Tone::Warning,
        Some(RunState::Working | RunState::Done) => Tone::Good,
        Some(RunState::Cancelled) | None => Tone::Neutral,
    }
}

/// `game/sprites/hero.png` shows as `hero.png`.
pub fn file_name(path: &RelPath) -> String {
    path.as_str()
        .rsplit('/')
        .next()
        .unwrap_or(path.as_str())
        .to_owned()
}

/// The folder of a file, or nothing at the top.
pub fn folder(path: &RelPath) -> String {
    path.as_str()
        .rsplit_once('/')
        .map_or_else(String::new, |(folder, _)| folder.to_owned())
}
