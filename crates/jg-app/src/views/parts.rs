//! Parts every screen shares: the type scale, status chips, pills and empty states.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div,
    px,
};

use jg_protocol::jg_domain::asset::{AssetEntry, Badge};
use jg_protocol::jg_domain::common::RelPath;
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::snapshot::RunState;
use jg_protocol::jg_domain::task::Column;

use crate::models::AppState;
use crate::models::project::{DepartmentStatus, NeedsYou, ProjectModel, StatusFlag, badge_word};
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
    /// Finished: a check mark, not a dot, so it does not look like Working.
    Done,
}

impl Tone {
    pub fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Good => theme.primary,
            Self::Warning => theme.warning,
            Self::Danger => theme.danger,
            Self::Neutral | Self::Done => theme.muted_foreground,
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

/// A count; zero is an outline, so an empty column does not look like a full one.
pub fn count_pill(count: usize, theme: &Theme) -> Div {
    let pill = div().px_1p5().rounded_full().border_1();
    if count == 0 {
        pill.border_color(theme.border)
    } else {
        pill.border_color(theme.border.opacity(0.7))
            .bg(theme.border.opacity(0.7))
    }
    .text_xs()
    .text_color(theme.muted_foreground)
    .child(count.to_string())
}

/// A filled dot; a ring for Neutral (idle, ready); a check for Done.
pub fn dot(tone: Tone, theme: &Theme) -> Div {
    let color = tone.color(theme);
    match tone {
        Tone::Done => div()
            .flex_none()
            .size(px(10.))
            .flex()
            .items_center()
            .child(Icon::new(IconName::Check).size(px(10.)).text_color(color)),
        Tone::Neutral => div()
            .flex_none()
            .size(px(8.))
            .rounded_full()
            .border_1()
            .border_color(color),
        _ => div().flex_none().size(px(8.)).rounded_full().bg(color),
    }
}

/// A coloured dot, then a word.
pub fn chip(text: impl Into<SharedString>, tone: Tone, theme: &Theme) -> Div {
    div()
        .flex()
        .items_start()
        .gap_1p5()
        // A zero-width space gives the dot's box one line of height, so the dot sits on the first line.
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .child("\u{200b}")
                .child(dot(tone, theme)),
        )
        .child(div().min_w(px(0.)).child(text.into()))
}

/// A small tinted label.
pub fn pill(text: impl Into<SharedString>, tone: Tone, theme: &Theme) -> Div {
    let color = tone.color(theme);
    // Light amber is near the cream page, so its pill needs the full colour as its edge.
    let (fill, edge) = if tone == Tone::Warning && !theme.mode.is_dark() {
        (0.2, 1.)
    } else {
        (tint(tone, theme, 0.16, 0.3), tint(tone, theme, 0.55, 0.85))
    };
    let fill = if theme.mode.is_dark() && !matches!(tone, Tone::Neutral | Tone::Done) {
        gpui_kit::hsla(color.h, color.s * 0.5, 0.17, 1.)
    } else {
        color.opacity(fill)
    };
    div()
        .flex_none()
        .px_2()
        .rounded_full()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .bg(fill)
        .border_1()
        .border_color(color.opacity(edge))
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
    // A see-through tint turns olive on the green dark page, so dark fills are solid and dim.
    let fill = if theme.mode.is_dark() && !matches!(tone, Tone::Neutral | Tone::Done) {
        gpui_kit::hsla(color.h, color.s * 0.5, 0.17, 1.)
    } else {
        color.opacity(0.12)
    };
    // Light amber needs its full colour as an edge to be seen on the cream page.
    let edge = match tone {
        Tone::Warning if !theme.mode.is_dark() => 1.,
        _ => tint(tone, theme, 0.6, 0.85),
    };
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(color.opacity(edge))
        .bg(fill)
}

/// Tints are stronger on the dark page, or the colour of a state is lost. Grey stays light.
fn tint(tone: Tone, theme: &Theme, light: f32, dark: f32) -> f32 {
    if theme.mode.is_dark() && !matches!(tone, Tone::Neutral | Tone::Done) {
        dark
    } else {
        light
    }
}

/// A notice with a short title and an optional sentence under it. Add a button as a child.
pub fn banner(
    tone: Tone,
    icon: IconName,
    title: impl Into<SharedString>,
    body: Option<String>,
    theme: &Theme,
) -> Div {
    notice(tone, theme)
        .py_3()
        .items_start()
        .child(
            div()
                .flex_none()
                .mt(px(4.))
                .child(Icon::new(icon).size(px(16.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into()),
                )
                .children(body.map(|body| div().text_sm().child(body))),
        )
}

/// A button that opens another screen.
pub fn open_button(
    id: impl Into<SharedString>,
    label: &'static str,
    to: Screen,
    state: &Entity<AppState>,
) -> Button {
    let state = state.clone();
    // Centred in a banner whose text has two lines.
    Button::new(id.into())
        .self_center()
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
        Column::Active => Tone::Good,
        Column::Done => Tone::Done,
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
        Some(RunState::Working) => Tone::Good,
        Some(RunState::Done) => Tone::Done,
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

/// A file's badge and colour. A file Needs you lists is amber everywhere. Source files are not
/// sold, so they stay grey. Blocked game files are red.
pub fn asset_badge(asset: &AssetEntry, to_fix: bool) -> (&'static str, Tone) {
    if to_fix {
        (words::FILE_TO_FIX, Tone::Warning)
    } else if !asset.media.is_in("game") {
        (words::SOURCE_ONLY, Tone::Neutral)
    } else if asset.reason.is_some() {
        (badge_word(asset.badge), Tone::Danger)
    } else {
        (badge_word(asset.badge), badge_tone(asset.badge))
    }
}

/// The icon of what waits in Needs you: the kind's own icon when all items are of one kind.
pub fn needs_you_icon(project: Option<&ProjectModel>) -> IconName {
    let icon = |item: &NeedsYou<'_>| match item {
        NeedsYou::Decision(_) => IconName::Signpost,
        NeedsYou::Approval(_) => IconName::ListChecks,
        NeedsYou::Check(_) => IconName::TriangleAlert,
        NeedsYou::Blocked(_) => IconName::Lock,
    };
    project
        .and_then(|project| {
            let items = project.needs_you();
            let first = items.first()?;
            items
                .iter()
                .all(|item| std::mem::discriminant(item) == std::mem::discriminant(first))
                .then(|| icon(first))
        })
        .unwrap_or(IconName::Inbox)
}
