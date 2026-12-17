//! The tasks board: Ready, Blocked, Active and Done, each a virtual list.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::v_virtual_list;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Role, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, size,
};
use jg_protocol::jg_domain::common::TaskId;
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::task::Column;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{COLUMNS, column_word, verdict_word};
use crate::views::parts::{
    Tone, card, chip, count_pill, empty_state, open_button, page_title, section_title,
};
use crate::views::{Screen, department_name};
use crate::words;

const GAP: f32 = 8.;
const BOARD_GAP: f32 = 16.;
const PAD_X: f32 = 32.;
/// One line of 14-point title text, and of 12-point meta text.
const TITLE_LINE: f32 = 20.;
const META_LINE: f32 = 16.;
/// About how wide one title character is, for the line estimate.
const CHAR_WIDTH: f32 = 7.6;

struct Card {
    id: TaskId,
    title: String,
    department: &'static str,
    column: Column,
    waits_for: Option<String>,
    verdict: Option<Verdict>,
}

impl Card {
    /// The card's height: the virtual list needs it before layout.
    fn height(&self, width: f32) -> f32 {
        let per_line = ((width - 26.) / CHAR_WIDTH).max(8.);
        #[allow(clippy::cast_precision_loss)]
        let lines = (self.title.chars().count() as f32 / per_line)
            .ceil()
            .clamp(1., 2.);
        let mut height = 26. + lines * TITLE_LINE + 4. + META_LINE;
        if self.waits_for.is_some() {
            height += 4. + META_LINE;
        }
        if self.verdict.is_some() {
            height += 8. + META_LINE + 8. + 24.;
        }
        height
    }
}

pub struct TasksView {
    state: Entity<AppState>,
    columns: [Vec<Card>; 4],
}

impl TasksView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            columns: Default::default(),
        }
    }

    fn card(&self, column: usize, index: usize, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let card_data = &self.columns[column][index];
        let word = column_word(card_data.column);
        let state = match card_data.column {
            Column::Active => Some(chip(words::WORKING, Tone::Good, theme).into_any_element()),
            Column::Done => Some(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(Icon::new(IconName::Check).size(px(12.)))
                    .child(words::DONE)
                    .into_any_element(),
            ),
            _ => None,
        };
        let mut body = card(theme)
            .id(SharedString::from(ids::task(card_data.id)))
            .role(Role::ListItem)
            .test_support()
            .aria_label(format!("{}: {word}", card_data.title))
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_3()
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(TITLE_LINE))
                    .line_clamp(2)
                    .when(card_data.column == Column::Done, |title| {
                        title.text_color(theme.muted_foreground)
                    })
                    .child(card_data.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .line_height(px(META_LINE))
                    .text_color(theme.muted_foreground)
                    .child(card_data.department)
                    .children(state),
            );
        if card_data.column == Column::Blocked {
            body = body.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .rounded_l_lg()
                    .bg(Tone::Warning.color(theme)),
            );
        }
        if let Some(waits) = &card_data.waits_for {
            body = body.child(
                div()
                    .text_xs()
                    .line_height(px(META_LINE))
                    .truncate()
                    .child(format!("{}: {waits}", words::WAITS_FOR)),
            );
        }
        if let Some(verdict) = card_data.verdict {
            let tone = match verdict {
                Verdict::Pass => Tone::Good,
                Verdict::Findings => Tone::Warning,
                Verdict::Blocked => Tone::Danger,
            };
            body = body
                .child(
                    chip(verdict_word(verdict), tone, theme)
                        .mt_1()
                        .text_xs()
                        .line_height(px(META_LINE)),
                )
                .child(
                    div().mt_1().child(
                        Button::new(SharedString::from(ids::approve(card_data.id)))
                            .primary()
                            .small()
                            .w_full()
                            .label(words::APPROVE)
                            .tooltip(words::NEEDS_AGENTS)
                            .disabled(true),
                    ),
                );
        }
        div().pb(px(GAP)).child(body).into_any_element()
    }
}

impl Render for TasksView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(project) = self.state.read(cx).project.clone() {
            let project = project.read(cx);
            for (slot, column) in COLUMNS.iter().enumerate() {
                self.columns[slot] = project
                    .column(*column)
                    .into_iter()
                    .map(|task| Card {
                        id: task.id,
                        title: task.title.clone(),
                        department: department_name(task.department),
                        column: *column,
                        waits_for: (*column == Column::Blocked)
                            .then(|| project.waits_for(task).join(", "))
                            .filter(|waits| !waits.is_empty()),
                        verdict: project.verdict(task.id),
                    })
                    .collect();
            }
        }
        let theme = cx.theme().clone();
        let title = div().px(px(PAD_X)).pt_6().child(page_title(words::TASKS));
        if self.columns.iter().all(Vec::is_empty) {
            return div().size_full().flex().flex_col().child(title).child(
                div().flex_1().flex().child(empty_state(
                    "tasks-empty",
                    words::NO_TASKS,
                    words::NO_TASKS_TEXT,
                    IconName::SquareKanban,
                    Some(open_button(
                        "tasks-open-needs-you",
                        words::OPEN_NEEDS_YOU,
                        Screen::NeedsYou,
                        &self.state,
                    )),
                    &theme,
                )),
            );
        }
        let board_width = f32::from(window.viewport_size().width)
            - crate::views::nav::WIDTH
            - 2. * PAD_X
            - 3. * BOARD_GAP;
        let column_width = board_width / 4.;
        let view = cx.entity();
        let mut board = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .gap(px(BOARD_GAP))
            .px(px(PAD_X))
            .pb_6();
        for (slot, column) in COLUMNS.iter().enumerate() {
            let name = column_word(*column);
            let sizes: Vec<Size<Pixels>> = self.columns[slot]
                .iter()
                .map(|card| size(px(1.), px(card.height(column_width) + GAP)))
                .collect();
            let count = sizes.len();
            let list = if count == 0 {
                div()
                    .h(px(64.))
                    .rounded_lg()
                    .border_1()
                    .border_dashed()
                    .border_color(theme.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(words::NO_COLUMN_TASKS)
                    .into_any_element()
            } else {
                v_virtual_list(
                    view.clone(),
                    SharedString::from(format!("list-{}", name.to_lowercase())),
                    Rc::new(sizes),
                    move |this, range, _, cx| {
                        range.map(|index| this.card(slot, index, cx)).collect()
                    },
                )
                .flex_1()
                .min_w_0()
                .into_any_element()
            };
            board = board.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .id(SharedString::from(ids::column(&name.to_lowercase())))
                            .role(Role::Heading)
                            .test_support()
                            .aria_label(format!("{name}: {count}"))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(section_title(name, &theme))
                            .child(count_pill(count, &theme)),
                    )
                    .child(list),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(title)
            .child(board)
    }
}
