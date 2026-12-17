//! Usage rights: every media file of the game, with its plan, badge, sources and evidence.

use gpui_kit::assets::IconName;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::asset::{AssetEntry, Badge};
use jg_protocol::jg_domain::common::Entry;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{ProjectModel, badge_word};
use crate::views::Screen;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, badge_tone, card, empty_state, file_name, folder, notice, open_button,
    page, pill,
};
use crate::words;

/// Column widths, in points; the file column takes the rest.
const PLAN: f32 = 150.;
const CAN_SELL: f32 = 120.;

#[derive(IntoElement)]
pub struct RightsView {
    pub state: Entity<AppState>,
    pub project: Entity<ProjectModel>,
}

fn row(file: impl IntoElement, plan: impl IntoElement, can_sell: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(div().flex_1().min_w_0().child(file))
        .child(div().w(px(PLAN)).flex_none().truncate().child(plan))
        .child(div().w(px(CAN_SELL)).flex_none().flex().child(can_sell))
}

fn file_row(asset: &AssetEntry, theme: &Theme) -> AnyElement {
    let record = asset.rights.as_ref().and_then(Entry::ok);
    let badge = badge_word(asset.badge);
    let (plan, mut evidence) = record.map_or_else(
        || (words::NONE.to_owned(), words::NO_RECORD.to_owned()),
        |record| (record.plan.clone(), record.evidence.clone()),
    );
    if let Some(record) = record.filter(|record| !record.sources.is_empty()) {
        let sources: Vec<String> = record.sources.iter().map(ToString::to_string).collect();
        evidence = format!("{} {}. {evidence}", words::SOURCES, sources.join(", "));
    }
    div()
        .id(SharedString::from(ids::rights(&asset.media)))
        .role(Role::Row)
        .test_support()
        .aria_label(format!("{}: {badge}", asset.media))
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .py_2p5()
        .border_t_1()
        .border_color(theme.border.opacity(0.6))
        .child(row(
            div()
                .flex()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(file_name(&asset.media)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(folder(&asset.media)),
                ),
            plan,
            pill(badge, badge_tone(asset.badge), theme),
        ))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(evidence),
        )
        .into_any_element()
}

/// Files that cannot be sold come first.
fn order(badge: Badge) -> u8 {
    match badge {
        Badge::Placeholder => 0,
        Badge::Unknown => 1,
        Badge::Sellable => 2,
    }
}

impl RenderOnce for RightsView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let summary = project.rights_summary();
        let mut files: Vec<&AssetEntry> = project.game_files().collect();
        files.sort_by_key(|asset| order(asset.badge));
        let page = page("rights", words::USAGE_RIGHTS);
        if files.is_empty() {
            return page.child(empty_state(
                ids::RIGHTS_SUMMARY,
                words::NO_GAME_FILES,
                words::NO_GAME_FILES_TEXT,
                IconName::ShieldCheck,
                None,
                &theme,
            ));
        }
        let blocked = summary != words::READY_TO_SELL;
        let banner = if blocked {
            notice(Tone::Danger, &theme)
                .child(Icon::new(IconName::Lock).size(px(16.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id(ids::RIGHTS_SUMMARY)
                                .role(Role::Status)
                                .test_support()
                                .aria_label(summary.clone())
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(summary),
                        )
                        .child(div().child(words::BLOCKED_TEXT)),
                )
                .child(open_button(
                    "rights-open-needs-you",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                ))
        } else {
            notice(Tone::Good, &theme)
                .child(Icon::new(IconName::CircleCheck).size(px(16.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id(ids::RIGHTS_SUMMARY)
                                .role(Role::Status)
                                .test_support()
                                .aria_label(summary.clone())
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(summary),
                        )
                        .child(div().child(words::READY_TEXT)),
                )
        };
        let rows: Vec<AnyElement> = files
            .into_iter()
            .map(|asset| file_row(asset, &theme))
            .collect();
        page.child(div().max_w(px(CONTENT_WIDTH)).child(banner))
            .child(
                card(&theme)
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .child(
                        row(words::FILE, words::PLAN, words::CAN_BE_SOLD)
                            .px_4()
                            .py_2()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground),
                    )
                    .children(rows),
            )
    }
}
