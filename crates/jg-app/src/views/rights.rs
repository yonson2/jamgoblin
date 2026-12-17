//! Usage rights: every media file of the game, with its sources, plan, evidence and badge.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};
use jg_protocol::jg_domain::asset::{AssetEntry, Commercial};
use jg_protocol::jg_domain::common::Entry;

use crate::ids;
use crate::models::project::{ProjectModel, badge_word};
use crate::words;

/// Column widths, in points; the file column takes the rest. Evidence goes on a second line.
const SOURCES: f32 = 180.;
const PLAN: f32 = 140.;
const CAN_SELL: f32 = 110.;
const STATUS: f32 = 200.;

#[derive(IntoElement)]
pub struct RightsView {
    pub project: Entity<ProjectModel>,
}

fn row(cells: [String; 5]) -> gpui_kit::Div {
    let [file, sources, plan, can_sell, status] = cells;
    div()
        .flex()
        .gap_3()
        .child(div().flex_1().min_w_0().truncate().child(file))
        .child(div().w(px(SOURCES)).flex_none().truncate().child(sources))
        .child(div().w(px(PLAN)).flex_none().child(plan))
        .child(div().w(px(CAN_SELL)).flex_none().child(can_sell))
        .child(div().w(px(STATUS)).flex_none().child(status))
}

fn file_row(asset: &AssetEntry, border: Hsla, muted: Hsla) -> AnyElement {
    let record = asset.rights.as_ref().and_then(Entry::ok);
    let badge = badge_word(asset.badge);
    let sources = record
        .filter(|record| !record.sources.is_empty())
        .map_or_else(
            || words::NONE.to_owned(),
            |record| {
                record
                    .sources
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        );
    let (plan, can_sell, evidence) = match record {
        Some(record) => (
            record.plan.clone(),
            match record.commercial {
                Commercial::Yes => words::YES,
                Commercial::No => words::NO,
                Commercial::Unknown => words::UNKNOWN,
            },
            record.evidence.clone(),
        ),
        None => (
            words::NONE.to_owned(),
            words::UNKNOWN,
            words::NO_RECORD.to_owned(),
        ),
    };
    div()
        .id(SharedString::from(ids::rights(&asset.media)))
        .role(Role::Row)
        .test_support()
        .aria_label(format!("{}: {badge}", asset.media))
        .flex()
        .flex_col()
        .gap_1()
        .py_2()
        .border_t_1()
        .border_color(border)
        .child(row([
            asset.media.to_string(),
            sources,
            plan,
            can_sell.to_owned(),
            badge.to_owned(),
        ]))
        .child(
            div()
                .text_sm()
                .text_color(muted)
                .child(format!("{}: {evidence}", words::EVIDENCE)),
        )
        .into_any_element()
}

impl RenderOnce for RightsView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let summary = project.rights_summary();
        let blocked = summary != words::READY_TO_SELL;
        let rows: Vec<AnyElement> = project
            .game_files()
            .map(|asset| file_row(asset, theme.border, theme.muted_foreground))
            .collect();
        let mut page = div()
            .id("rights")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_xl().child(words::USAGE_RIGHTS))
            .child(
                div().flex().child(
                    div()
                        .id(ids::RIGHTS_SUMMARY)
                        .role(Role::Status)
                        .test_support()
                        .aria_label(summary.clone())
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(if blocked { theme.danger } else { theme.success })
                        .text_color(if blocked {
                            theme.danger_foreground
                        } else {
                            theme.success_foreground
                        })
                        .child(summary),
                ),
            );
        if rows.is_empty() {
            return page.child(words::NO_GAME_FILES);
        }
        page = page.child(
            div()
                .flex()
                .flex_col()
                .child(
                    row([
                        words::FILE,
                        words::SOURCES,
                        words::PLAN,
                        words::CAN_BE_SOLD,
                        words::STATUS,
                    ]
                    .map(str::to_owned))
                    .pb_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground),
                )
                .children(rows),
        );
        page
    }
}
