//! What needs the director: waiting decisions, failed checks, and files blocked from sale.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::theme::Theme;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::decision::Decision;

use crate::ids;
use crate::models::project::{NeedsYou, ProjectModel, blocker_words};
use crate::words;

#[derive(IntoElement)]
pub struct NeedsYouView {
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
                    let id = ids::check(checks.len());
                    checks.push(card(
                        id,
                        place,
                        sentence(&check.problem),
                        words::CHECK_ACTION,
                        &theme,
                    ));
                }
                NeedsYou::Blocked(asset) => {
                    let Some(reason) = &asset.reason else {
                        continue;
                    };
                    let (why, action) = blocker_words(reason);
                    blocked.push(card(
                        ids::blocked(&asset.media),
                        asset.media.to_string(),
                        why,
                        action,
                        &theme,
                    ));
                }
            }
        }
        let mut page = div()
            .id("needs-you")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_6()
            .child(div().text_xl().child(words::NEEDS_YOU_SCREEN));
        if decisions.is_empty() && checks.is_empty() && blocked.is_empty() {
            return page.child(
                div()
                    .id(ids::NOTHING_NEEDS_YOU)
                    .role(Role::Status)
                    .test_support()
                    .aria_label(words::NOTHING_NEEDS_YOU)
                    .child(words::NOTHING_NEEDS_YOU),
            );
        }
        for (title, items) in [
            (words::DECISIONS, decisions),
            (words::FILES_TO_FIX, checks),
            (words::BLOCKED_FROM_SALE, blocked),
        ] {
            if !items.is_empty() {
                page = page.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .children(items),
                );
            }
        }
        page
    }
}

fn frame(id: String, label: String, theme: &Theme) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
}

/// A problem in plain words, and one suggested action.
fn card(id: String, title: String, why: String, action: &'static str, theme: &Theme) -> AnyElement {
    let label = format!("{title}: {why}");
    frame(id, title, theme)
        .role(Role::Group)
        .test_support()
        .aria_label(label)
        .aria_description(action)
        .child(why)
        .child(
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(action),
        )
        .into_any_element()
}

fn decision_card(decision: &Decision, theme: &Theme) -> AnyElement {
    let options = decision.options.iter().map(|option| {
        let recommended = decision.recommendation.as_deref() == Some(option.label.as_str());
        let mut row = div()
            .flex()
            .flex_col()
            .p_2()
            .rounded_md()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(option.label.clone()),
                    )
                    .children(recommended.then(|| {
                        div()
                            .px_2()
                            .rounded_md()
                            .text_sm()
                            .bg(theme.accent)
                            .text_color(theme.accent_foreground)
                            .child(words::RECOMMENDED)
                    })),
            )
            .child(div().text_sm().child(option.description.clone()));
        if recommended {
            row = row.border_1().border_color(theme.primary);
        }
        row
    });
    frame(ids::decision(decision.id), decision.title.clone(), theme)
        .role(Role::Group)
        .test_support()
        .aria_label(decision.title.clone())
        .child(
            TextView::markdown(
                SharedString::from(format!("{}-context", ids::decision(decision.id))),
                decision.body.clone(),
            )
            .style(TextViewStyle::default().heading_font_size(|_, _| px(16.))),
        )
        .children(options)
        .child(
            div().flex().child(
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
