//! The tasks board: Ready, Blocked, Active and Done, each a virtual list.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::v_virtual_list;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Role, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, size,
};
use jg_protocol::jg_domain::common::TaskId;
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::snapshot::RunState;
use jg_protocol::jg_domain::task::Column;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{COLUMNS, NeedsYou, column_word, run_state_word, verdict_line};
use crate::views::parts::{
    CONTENT_WIDTH, Tone, card, chip, count_pill, empty_state, open_button, page_title, run_tone,
    section_title, verdict_tone,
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
    /// `None` for a task file the studio cannot read.
    id: Option<TaskId>,
    title: String,
    department: &'static str,
    column: Column,
    waits_for: Option<String>,
    verdict: Option<Verdict>,
    problems: usize,
    /// The latest run's state in words, for active tasks.
    run: Option<(String, Tone)>,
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
        if let Some(waits) = &self.waits_for {
            let text = waits.chars().count() + words::WAITS_FOR.len() + 2;
            #[allow(clippy::cast_precision_loss)]
            let lines = (text as f32 * 6.5 / (width - 26.)).ceil().clamp(1., 2.);
            height += 4. + lines * META_LINE;
        }
        if let Some((text, _)) = self.status() {
            #[allow(clippy::cast_precision_loss)]
            let lines = (text.chars().count() as f32 * 6.5 / (width - 40.))
                .ceil()
                .clamp(1., 2.);
            height += 4. + lines * META_LINE;
        }
        if self.verdict.is_some() {
            height += 8. + 2. * META_LINE + 8. + 32.;
        }
        height
    }

    /// A run state worth a line: not the plain "Working" that the Active column already says.
    fn status(&self) -> Option<&(String, Tone)> {
        self.run.as_ref().filter(|(_, tone)| {
            self.id.is_none()
                || (self.column == Column::Active
                    && self.verdict.is_none()
                    && !matches!(tone, Tone::Good | Tone::Done))
        })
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
        let mut body = card(theme)
            .id(SharedString::from(
                card_data
                    .id
                    .map_or_else(|| ids::broken_task(index), ids::task),
            ))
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
                    .text_xs()
                    .line_height(px(META_LINE))
                    .text_color(theme.muted_foreground)
                    .child(card_data.department),
            )
            .children(card_data.status().map(|(text, tone)| {
                chip(text.clone(), *tone, theme)
                    .text_xs()
                    .line_height(px(META_LINE))
            }));
        if let Some(waits) = &card_data.waits_for {
            body = body.child(
                div()
                    .text_xs()
                    .line_height(px(META_LINE))
                    .line_clamp(2)
                    .child(chip(
                        format!("{} {waits}", words::WAITS_FOR),
                        Tone::Warning,
                        theme,
                    )),
            );
        }
        if let (Some(verdict), Some(id)) = (card_data.verdict, card_data.id) {
            let tone = verdict_tone(verdict);
            body = body
                .child(
                    chip(verdict_line(verdict, card_data.problems), tone, theme)
                        .mt_1()
                        .text_xs()
                        .line_height(px(META_LINE)),
                )
                .child(
                    // Approving happens in Needs you; the card leads there.
                    div().mt_1().flex().child(
                        open_button(
                            ids::approve(id),
                            words::OPEN_NEEDS_YOU,
                            Screen::NeedsYou,
                            &self.state,
                        )
                        .w_full(),
                    ),
                );
        }
        div().pb(px(GAP)).child(body).into_any_element()
    }
}

impl Render for TasksView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let offset = self.state.read(cx).clock.offset();
        let mut decision_waits = false;
        let mut paused = None;
        if let Some(project) = self.state.read(cx).project.clone() {
            let project = project.read(cx);
            // A pause holds the whole studio, so it is one line under the title, not one per card.
            paused = project.paused_summary(offset).map(|(title, _)| title);
            decision_waits = project
                .needs_you()
                .iter()
                .any(|item| matches!(item, NeedsYou::Decision(_)));
            for (slot, column) in COLUMNS.iter().enumerate() {
                self.columns[slot] = project
                    .column(*column)
                    .into_iter()
                    .map(|task| Card {
                        id: Some(task.id),
                        title: task.title.clone(),
                        department: department_name(task.department),
                        column: *column,
                        waits_for: (*column == Column::Blocked)
                            .then(|| project.waits_for(task).join(", "))
                            .filter(|waits| !waits.is_empty()),
                        verdict: project.verdict(task.id),
                        problems: project.findings(task.id).len(),
                        run: project
                            .task_run(task)
                            .filter(|run| run.summary.state != RunState::Paused)
                            .map(|run| {
                                let state = run.summary.state;
                                (run_state_word(state).to_owned(), run_tone(Some(state)))
                            }),
                    })
                    .collect();
                if *column == Column::Blocked {
                    self.columns[slot].extend(project.broken_tasks().into_iter().map(|title| {
                        Card {
                            id: None,
                            title,
                            department: words::DEPARTMENT_UNKNOWN,
                            column: Column::Blocked,
                            waits_for: None,
                            verdict: None,
                            problems: 0,
                            run: Some((words::TASK_UNREADABLE.to_owned(), Tone::Warning)),
                        }
                    }));
                }
            }
        }
        let theme = cx.theme().clone();
        let no_tool = self.state.read(cx).tools.none_found();
        let title = div()
            .px(px(PAD_X))
            .pt_6()
            .flex()
            .items_center()
            .gap_4()
            .child(page_title(words::TASKS))
            .children(paused.map(|line| {
                chip(line, Tone::Warning, &theme)
                    .id("tasks-paused")
                    .text_color(theme.muted_foreground)
            }))
            .when(no_tool, |title| {
                title
                    .child(
                        chip(words::NO_TOOL_NO_WORK, Tone::Warning, &theme)
                            .id("tasks-no-tool")
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        open_button(
                            "tasks-open-settings",
                            words::OPEN_SETTINGS,
                            Screen::Settings,
                            &self.state,
                        )
                        .ghost()
                        .small(),
                    )
            });
        if self.columns.iter().all(Vec::is_empty) {
            return div().size_full().flex().flex_col().child(title).child(
                div().flex_1().pt_6().flex().child(if decision_waits {
                    empty_state(
                        "tasks-empty",
                        words::NO_TASKS,
                        words::NO_TASKS_DECIDE_TEXT,
                        IconName::SquareKanban,
                        Some(open_button(
                            "tasks-open-needs-you",
                            words::OPEN_NEEDS_YOU,
                            Screen::NeedsYou,
                            &self.state,
                        )),
                        &theme,
                    )
                    .into_any_element()
                } else {
                    empty_state(
                        "tasks-empty",
                        words::NO_TASKS,
                        words::NO_TASKS_TEXT,
                        IconName::SquareKanban,
                        Some(open_button(
                            "tasks-open-chat",
                            words::OPEN_CHAT,
                            Screen::Chat,
                            &self.state,
                        )),
                        &theme,
                    )
                    .into_any_element()
                }),
            );
        }
        let board_width =
            (f32::from(window.viewport_size().width) - crate::views::nav::WIDTH - 2. * PAD_X)
                .min(CONTENT_WIDTH)
                - 3. * BOARD_GAP;
        let column_width = board_width / 4.;
        let view = cx.entity();
        let mut board = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .max_w(px(CONTENT_WIDTH + 2. * PAD_X))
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
            .gap_6()
            .child(title)
            .child(board)
    }
}
