//! Usage rights: every media file of the game, with its plan, badge, sources and evidence.

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};
use jg_protocol::jg_domain::asset::{AssetEntry, export_blockers};
use jg_protocol::jg_domain::common::Entry;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{ProjectModel, badge_word, blocker_words, record_id};
use crate::views::Screen;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, badge_tone, banner, card, counted_title, empty_state, file_name, folder,
    open_button, page, pill,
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
    let tone = if asset.reason.is_some() {
        Tone::Danger
    } else {
        badge_tone(asset.badge)
    };
    let file = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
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
        )
        .children(
            asset
                .reason
                .as_ref()
                .map(|reason| format!("{}.", blocker_words(reason).0)),
        )
        // One line keeps rows short; the full text shows on hover.
        .child({
            let full = evidence.clone();
            div()
                .id(SharedString::from(format!(
                    "{}-evidence",
                    ids::rights(&asset.media)
                )))
                .text_xs()
                .text_color(theme.muted_foreground)
                .truncate()
                .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
                .child(evidence)
        });
    row(file, plan, pill(badge, tone, theme))
        .items_start()
        .id(SharedString::from(ids::rights(&asset.media)))
        .role(Role::Row)
        .test_support()
        .aria_label(format!("{}: {badge}", asset.media))
        .px_4()
        .py_2p5()
        .border_t_1()
        .border_color(theme.border.opacity(0.6))
        .into_any_element()
}

/// A group header inside the table.
fn group(title: &str, count: usize, theme: &Theme) -> Div {
    div()
        .px_4()
        .pt_3()
        .pb_1()
        .border_t_1()
        .border_color(theme.border.opacity(0.6))
        .child(counted_title(title, count, theme))
}

impl RenderOnce for RightsView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let summary = project.rights_summary();
        let blocked_files: Vec<&AssetEntry> = export_blockers(&project.snapshot.assets);
        let files: Vec<&AssetEntry> = project.game_files().collect();
        let records: Vec<&str> = project
            .snapshot
            .checks
            .iter()
            .map(|check| check.file.as_str())
            .filter(|path| path.starts_with(".jamgoblin/rights/"))
            .collect();
        let unreadable = records.len();
        let page = page("rights", words::USAGE_RIGHTS).when(unreadable > 0, |page| {
            page.child(
                banner(
                    Tone::Warning,
                    IconName::TriangleAlert,
                    format!(
                        "{unreadable} {}",
                        if unreadable == 1 {
                            words::RECORD_UNREADABLE
                        } else {
                            words::RECORDS_UNREADABLE
                        }
                    ),
                    Some(match records.as_slice() {
                        [one] => format!(
                            "{} {}. {}",
                            words::RECORD,
                            record_id(one),
                            words::RECORD_FILE_UNCHECKED
                        ),
                        _ => words::RECORDS_FILES_UNCHECKED.to_owned(),
                    }),
                    &theme,
                )
                .max_w(px(CONTENT_WIDTH))
                .child(open_button(
                    "rights-open-needs-you-records",
                    words::OPEN_NEEDS_YOU,
                    Screen::NeedsYou,
                    &self.state,
                )),
            )
        });
        if files.is_empty() {
            return page.child(empty_state(
                ids::RIGHTS_SUMMARY,
                words::NO_GAME_FILES,
                words::NO_GAME_FILES_TEXT,
                IconName::Shield,
                // Assets is empty too when the game has no files at all: files come from Chat.
                Some(if project.snapshot.assets.is_empty() {
                    open_button(
                        "rights-open-chat",
                        words::OPEN_CHAT,
                        Screen::Chat,
                        &self.state,
                    )
                } else {
                    open_button(
                        "rights-open-assets",
                        words::OPEN_ASSETS,
                        Screen::Assets,
                        &self.state,
                    )
                }),
                &theme,
            ));
        }
        let blocked = summary != words::READY_TO_SELL;
        let summary_banner = if blocked {
            banner(
                Tone::Danger,
                IconName::Lock,
                summary.clone(),
                Some(words::BLOCKED_TEXT.to_owned()),
                &theme,
            )
            .child(open_button(
                "rights-open-needs-you",
                words::OPEN_NEEDS_YOU,
                Screen::NeedsYou,
                &self.state,
            ))
        } else {
            banner(
                Tone::Good,
                IconName::CircleCheck,
                summary.clone(),
                Some(words::READY_TEXT.to_owned()),
                &theme,
            )
        }
        .id(ids::RIGHTS_SUMMARY)
        .role(Role::Status)
        .test_support()
        .aria_label(summary);
        let sellable: Vec<&AssetEntry> = files
            .into_iter()
            .filter(|asset| {
                !blocked_files
                    .iter()
                    .any(|blocked| blocked.media == asset.media)
            })
            .collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (title, group_files) in [
            (words::BLOCKED, blocked_files),
            (words::CAN_BE_SOLD, sellable),
        ] {
            if group_files.is_empty() {
                continue;
            }
            rows.push(group(title, group_files.len(), &theme).into_any_element());
            rows.extend(group_files.into_iter().map(|asset| file_row(asset, &theme)));
        }
        page.child(div().max_w(px(CONTENT_WIDTH)).child(summary_banner))
            .child(
                card(&theme)
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .child(
                        row(words::FILE, words::PLAN, words::SALE)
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
