//! The tasks board: Ready, Blocked, Active and Done, each a virtual list.

use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::v_virtual_list;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Role, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px, size,
};
use jg_protocol::jg_domain::common::TaskId;
use jg_protocol::jg_domain::review::Verdict;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{COLUMNS, column_word, verdict_word};
use crate::views::department_name;
use crate::words;

const CARD: f32 = 76.;
const CARD_WITH_REVIEW: f32 = 144.;
const GAP: f32 = 8.;

fn card_height(card: &Card) -> f32 {
    if card.verdict.is_some() {
        CARD_WITH_REVIEW
    } else {
        CARD
    }
}

struct Card {
    id: TaskId,
    title: String,
    department: &'static str,
    column: &'static str,
    verdict: Option<Verdict>,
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
        let card = &self.columns[column][index];
        let mut body = div()
            .id(SharedString::from(ids::task(card.id)))
            .role(Role::ListItem)
            .test_support()
            .aria_label(format!("{}: {}", card.title, card.column))
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.secondary)
            .h(px(card_height(card)))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(card.title.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(card.department),
            );
        if let Some(verdict) = card.verdict {
            body = body
                .child(div().text_sm().child(verdict_word(verdict)))
                .child(
                    div().flex().child(
                        Button::new(SharedString::from(ids::approve(card.id)))
                            .primary()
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                        column: column_word(*column),
                        verdict: project.verdict(task.id),
                    })
                    .collect();
            }
        }
        let view = cx.entity();
        let mut board = div().flex_1().min_h_0().flex().gap_4();
        for (slot, column) in COLUMNS.iter().enumerate() {
            let name = column_word(*column);
            let sizes: Vec<Size<Pixels>> = self.columns[slot]
                .iter()
                .map(|card| size(px(1.), px(card_height(card) + GAP)))
                .collect();
            let count = sizes.len();
            board = board.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .id(SharedString::from(ids::column(&name.to_lowercase())))
                            .role(Role::Heading)
                            .test_support()
                            .aria_label(format!("{name}: {count}"))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{name} ({count})")),
                    )
                    .child(
                        v_virtual_list(
                            view.clone(),
                            SharedString::from(format!("list-{}", name.to_lowercase())),
                            Rc::new(sizes),
                            move |this, range, _, cx| {
                                range.map(|index| this.card(slot, index, cx)).collect()
                            },
                        )
                        .flex_1(),
                    ),
            );
        }
        div()
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_xl().child(words::TASKS))
            .child(board)
    }
}
