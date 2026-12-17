//! What needs the director: waiting decisions, failed checks, and files blocked from sale.

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};
use jg_protocol::jg_domain::decision::Decision;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{NeedsYou, ProjectModel, blocker_words};
use crate::views::Screen;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, card, counted_title, empty_state, file_name, folder, open_button, page,
    pill,
};
use crate::words;

#[derive(IntoElement)]
pub struct NeedsYouView {
    pub state: Entity<AppState>,
    pub project: Entity<ProjectModel>,
}

impl RenderOnce for NeedsYouView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let (mut decisions, mut checks, mut blocked) = (Vec::new(), Vec::new(), Vec::new());
        for item in project.needs_you() {
            match item {
                NeedsYou::Decision(decision) => decisions.push(decision_card(decision, &theme)),
                NeedsYou::Check(check) => {
                    let place = match check.line {
                        Some(line) => format!("{} ({} {line})", check.file, words::LINE),
                        None => check.file.to_string(),
                    };
                    let (title, effect) = project.check_words(check);
                    let id = ids::check(checks.len());
                    checks.push(
                        problem_card(
                            id,
                            format!("{place}: {}", sentence(&check.problem)),
                            div().child(title),
                            effect.to_owned(),
                            words::CHECK_ACTION,
                            Tone::Warning,
                            &theme,
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(format!("{place} · {}", check.problem)),
                        )
                        .into_any_element(),
                    );
                }
                NeedsYou::Blocked(asset) => {
                    let Some(reason) = &asset.reason else {
                        continue;
                    };
                    let (why, action) = blocker_words(reason);
                    blocked.push(
                        problem_card(
                            ids::blocked(&asset.media),
                            format!("{}: {why}", asset.media),
                            div()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(file_name(&asset.media))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::NORMAL)
                                        .text_color(theme.muted_foreground)
                                        .child(folder(&asset.media)),
                                ),
                            format!("{why}."),
                            action,
                            Tone::Danger,
                            &theme,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        let mut page = page("needs-you", words::NEEDS_YOU_SCREEN);
        if decisions.is_empty() && checks.is_empty() && blocked.is_empty() {
            return page.child(empty_state(
                ids::NOTHING_NEEDS_YOU,
                words::NOTHING_NEEDS_YOU,
                words::NOTHING_NEEDS_YOU_TEXT,
                IconName::Inbox,
                Some(open_button(
                    "needs-you-open-studio",
                    words::OPEN_STUDIO,
                    Screen::Studio,
                    &self.state,
                )),
                &theme,
            ));
        }
        for (title, items) in [
            (words::DECISIONS, decisions),
            (words::FILES_TO_FIX, checks),
            (words::BLOCKED_FROM_SALE, blocked),
        ] {
            if !items.is_empty() {
                page = page.child(
                    div()
                        .max_w(px(CONTENT_WIDTH))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(counted_title(title, items.len(), &theme))
                        .children(items),
                );
            }
        }
        page
    }
}

/// A card with a coloured left edge.
fn edged(id: String, tone: Tone, theme: &Theme) -> gpui_kit::Stateful<Div> {
    card(theme)
        .id(SharedString::from(id))
        .relative()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap_1()
        .pl_5()
        .pr_4()
        .py_3()
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(4.))
                .rounded_l_lg()
                .bg(tone.color(theme)),
        )
}

/// A problem in plain words, and one suggested action.
fn problem_card(
    id: String,
    label: String,
    title: Div,
    why: String,
    action: &'static str,
    tone: Tone,
    theme: &Theme,
) -> impl gpui_kit::ParentElement + IntoElement {
    edged(id, tone, theme)
        .role(Role::Group)
        .test_support()
        .aria_label(label)
        .aria_description(action)
        .child(title.font_weight(FontWeight::SEMIBOLD))
        .child(why)
        .child(
            div()
                .flex()
                .gap_1()
                .text_color(theme.muted_foreground)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{}:", words::NEXT)),
                )
                .child(action),
        )
}

fn radio(on: bool, theme: &Theme) -> Div {
    div()
        .flex_none()
        .mt(px(2.))
        .size(px(16.))
        .rounded_full()
        .border_1()
        .border_color(if on { theme.primary } else { theme.border })
        .flex()
        .items_center()
        .justify_center()
        .when(on, |radio| {
            radio.child(div().size(px(8.)).rounded_full().bg(theme.primary))
        })
}

fn decision_card(decision: &Decision, theme: &Theme) -> AnyElement {
    let options = decision.options.iter().map(|option| {
        let recommended = decision.recommendation.as_deref() == Some(option.label.as_str());
        div()
            .flex()
            .gap_3()
            .px_3()
            .py_2p5()
            .rounded_md()
            .border_1()
            .border_color(if recommended {
                theme.primary
            } else {
                theme.border
            })
            .when(recommended, |row| row.bg(theme.primary.opacity(0.06)))
            .child(radio(recommended, theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(option.label.clone()),
                            )
                            .children(
                                recommended.then(|| pill(words::RECOMMENDED, Tone::Good, theme)),
                            ),
                    )
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(option.description.clone()),
                    ),
            )
    });
    edged(ids::decision(decision.id), Tone::Good, theme)
        .gap_3()
        .role(Role::Group)
        .test_support()
        .aria_label(decision.title.clone())
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child(decision.title.clone()),
        )
        .child(
            div().text_color(theme.muted_foreground).child(
                TextView::markdown(
                    SharedString::from(format!("{}-context", ids::decision(decision.id))),
                    decision.body.clone(),
                )
                .style(TextViewStyle::default().heading_font_size(|_, _| px(13.))),
            ),
        )
        .child(div().flex().flex_col().gap_2().children(options))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(words::NEEDS_AGENTS),
                )
                .child(
                    Button::new(SharedString::from(ids::decide(decision.id)))
                        .primary()
                        .label(words::DECIDE)
                        .tooltip(words::NEEDS_AGENTS)
                        .disabled(true),
                ),
        )
        .into_any_element()
}

/// The problem with a capital first letter.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
