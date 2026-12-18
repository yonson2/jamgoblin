//! What needs the director: waiting decisions, failed checks, and files blocked from sale.

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::Icon;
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
use crate::models::project::{
    NeedsYou, ProjectModel, blocker_words, kind, record_id, verdict_line,
};
use crate::views::Screen;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, card, counted_title, empty_state, file_name, folder, open_button, page,
    pill, verdict_tone,
};
use crate::words;

/// Problems shown on an approval card before "+N more".
const MAX_FINDINGS: usize = 3;

#[derive(IntoElement)]
pub struct NeedsYouView {
    pub state: Entity<AppState>,
    pub project: Entity<ProjectModel>,
}

impl RenderOnce for NeedsYouView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let no_tool = self.state.read(cx).tools.none_found();
        let project = self.project.read(cx);
        let mut sections: [(&str, Vec<AnyElement>); 5] = [
            (words::AGENT_TOOL, Vec::new()),
            (words::DECISIONS, Vec::new()),
            (words::APPROVALS, Vec::new()),
            (words::FIX_SECTION, Vec::new()),
            (words::BLOCKED_FROM_SALE, Vec::new()),
        ];
        if no_tool {
            sections[0].1.push(
                problem_card(
                    ids::NEEDS_AGENT_TOOL.to_owned(),
                    words::NO_AGENT_TOOL.to_owned(),
                    IconName::TriangleAlert,
                    div().child(words::NO_AGENT_TOOL),
                    words::WORK_CANNOT_START.to_owned(),
                    (Tone::Warning, Some(words::INSTALL_TOOL_NEXT)),
                    &theme,
                )
                .child(footer(
                    Some(words::INSTALL_TOOL_NEXT),
                    Some(open_button(
                        "needs-you-open-settings",
                        words::OPEN_SETTINGS,
                        Screen::Settings,
                        &self.state,
                    )),
                    &theme,
                ))
                .into_any_element(),
            );
        }
        for item in project.needs_you() {
            match item {
                NeedsYou::Decision(decision) => sections[1].1.push(decision_card(decision, &theme)),
                NeedsYou::Approval(task) => {
                    let verdict = project.verdict(task.id);
                    let tone = verdict.map_or(Tone::Neutral, verdict_tone);
                    let findings = project.findings(task.id);
                    let verdict =
                        verdict.map_or_else(String::new, |v| verdict_line(v, findings.len()));
                    let more = findings.len().saturating_sub(MAX_FINDINGS);
                    sections[2].1.push(
                        problem_card(
                            ids::approval(task.id),
                            format!("{}: {}", task.title, verdict),
                            if tone == Tone::Good {
                                IconName::CircleCheck
                            } else {
                                IconName::ListChecks
                            },
                            div().child(task.title.clone()),
                            format!("{verdict}."),
                            // A file to approve is good news unless the second opinion failed it.
                            (
                                if tone == Tone::Danger {
                                    tone
                                } else {
                                    Tone::Good
                                },
                                Some(words::APPROVE_NEXT),
                            ),
                            &theme,
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .py_1()
                                .text_sm()
                                .children(findings.iter().take(MAX_FINDINGS).enumerate().map(
                                    |(index, finding)| {
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w(px(16.))
                                                    .flex_none()
                                                    .text_color(theme.muted_foreground)
                                                    .child(format!("{}.", index + 1)),
                                            )
                                            .child(div().flex_1().min_w_0().child(finding.clone()))
                                    },
                                ))
                                .when(more > 0, |list| {
                                    list.child(
                                        div()
                                            .pl(px(24.))
                                            .text_color(theme.muted_foreground)
                                            .child(format!("+{more} {}", words::MORE)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .mt_1()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(open_button(
                                    format!("approval-open-{}", task.id),
                                    words::OPEN_TASKS,
                                    Screen::Tasks,
                                    &self.state,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_right()
                                        .text_color(theme.muted_foreground)
                                        .child(words::NEEDS_AGENTS),
                                )
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "approval-approve-{}",
                                        task.id
                                    )))
                                    .primary()
                                    .label(words::APPROVE)
                                    .tooltip(words::NEEDS_AGENTS)
                                    .disabled(true),
                                ),
                        )
                        .into_any_element(),
                    );
                }
                NeedsYou::Check(check) => {
                    let place = match check.line {
                        Some(line) => format!("{} ({} {line})", check.file, words::LINE),
                        None => check.file.to_string(),
                    };
                    let (_, effect) = project.check_words(check);
                    let path = check.file.as_str();
                    let (label, action) = if path.starts_with(".jamgoblin/rights/") {
                        (record_id(path).to_owned(), words::CHECK_ACTION_RECORD)
                    } else if path.starts_with(".jamgoblin/tasks/") {
                        (
                            sentence(kind(&NeedsYou::Check(check))[0]),
                            words::CHECK_ACTION_TASK,
                        )
                    } else if path.starts_with(".jamgoblin/") {
                        (
                            sentence(kind(&NeedsYou::Check(check))[0]),
                            words::CHECK_ACTION,
                        )
                    } else {
                        (folder(&check.file), words::CHECK_ACTION)
                    };
                    let title = div()
                        .flex()
                        .items_baseline()
                        .gap_2()
                        .child(project.needs_you_name(&NeedsYou::Check(check)))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(theme.muted_foreground)
                                .child(label),
                        );
                    let id = ids::check(sections[3].1.len());
                    sections[3].1.push(
                        problem_card(
                            id.clone(),
                            format!("{place}: {}", sentence(&check.problem)),
                            IconName::TriangleAlert,
                            title,
                            effect.to_owned(),
                            (Tone::Warning, Some(action)),
                            &theme,
                        )
                        .child(footer(
                            Some(action),
                            check_screen(check.file.as_str()).map(|(label, to)| {
                                open_button(format!("{id}-open"), label, to, &self.state)
                            }),
                            &theme,
                        ))
                        .into_any_element(),
                    );
                }
                NeedsYou::Blocked(asset) => {
                    let Some(reason) = &asset.reason else {
                        continue;
                    };
                    let (why, action) = blocker_words(reason);
                    let id = ids::blocked(&asset.media);
                    sections[4].1.push(
                        problem_card(
                            id.clone(),
                            format!("{}: {why}", asset.media),
                            IconName::Lock,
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
                            (Tone::Danger, Some(action)),
                            &theme,
                        )
                        .child(footer(
                            Some(action),
                            Some(open_button(
                                format!("{id}-open"),
                                words::OPEN_USAGE_RIGHTS,
                                Screen::Rights,
                                &self.state,
                            )),
                            &theme,
                        ))
                        .into_any_element(),
                    );
                }
            }
        }
        let mut page = page("needs-you", words::NEEDS_YOU_SCREEN);
        if sections.iter().all(|(_, items)| items.is_empty()) {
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
        for (title, items) in sections {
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

/// A card with a tone icon beside its text.
fn problem_card(
    id: String,
    label: String,
    icon: IconName,
    title: Div,
    why: String,
    (tone, description): (Tone, Option<&'static str>),
    theme: &Theme,
) -> impl gpui_kit::ParentElement + IntoElement {
    let card = card(theme)
        .id(SharedString::from(id))
        .role(Role::Group)
        .test_support()
        .aria_label(label);
    let card = match description {
        Some(description) => card.aria_description(description),
        None => card,
    };
    card.relative()
        .flex()
        .flex_col()
        .gap_1()
        .pl(px(44.))
        .pr_4()
        .py_3()
        .child(
            div()
                .absolute()
                .left(px(16.))
                .top(px(14.))
                .child(Icon::new(icon).size(px(16.)).text_color(tone.color(theme))),
        )
        .child(title.font_weight(FontWeight::SEMIBOLD))
        .child(why)
}

/// The next step in words, and a button for it.
fn footer(next: Option<&'static str>, button: Option<Button>, theme: &Theme) -> Div {
    div()
        .mt_1()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(theme.muted_foreground)
                .children(next.map(|next| format!("{}: {next}.", words::NEXT))),
        )
        .children(button)
}

/// Where the director can see the file of a failed check.
fn check_screen(path: &str) -> Option<(&'static str, Screen)> {
    if path.starts_with(".jamgoblin/tasks/") {
        Some((words::OPEN_TASKS, Screen::Tasks))
    } else if path.starts_with(".jamgoblin/rights/") {
        Some((words::OPEN_USAGE_RIGHTS, Screen::Rights))
    } else if path.starts_with(".jamgoblin/") {
        None
    } else {
        Some((words::OPEN_ASSETS, Screen::Assets))
    }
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

#[allow(clippy::too_many_lines, reason = "one element tree")]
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
    // The same grid as the problem cards: the icon in a column of its own.
    card(theme)
        .id(SharedString::from(ids::decision(decision.id)))
        .relative()
        .flex()
        .flex_col()
        .pl(px(44.))
        .pr_4()
        .py_3()
        .gap_2()
        .role(Role::Group)
        .test_support()
        .aria_label(decision.title.clone())
        .child(
            div().absolute().left(px(16.)).top(px(14.)).child(
                Icon::new(IconName::Signpost)
                    .size(px(16.))
                    .text_color(theme.primary),
            ),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(decision.title.clone()),
        )
        .child(
            div().text_color(theme.muted_foreground).child(
                TextView::markdown(
                    SharedString::from(format!("{}-context", ids::decision(decision.id))),
                    context(&decision.body),
                )
                .style(TextViewStyle::default().heading_font_size(|_, _| px(13.))),
            ),
        )
        .child(div().flex().flex_col().gap_2().children(options))
        .when(decision.recommendation.is_none(), |card| {
            card.child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(words::NO_RECOMMENDATION),
            )
        })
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

/// The decision's body without a leading "Context" heading: the card already says what it is.
fn context(body: &str) -> String {
    let body = body.trim_start();
    body.strip_prefix("## Context")
        .map_or(body, str::trim_start)
        .to_owned()
}

/// The problem with a capital first letter.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
