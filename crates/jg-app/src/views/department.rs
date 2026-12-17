//! One department: its status, its tasks, its runs (with streamed text) and its files.

use std::fmt::Write as _;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::text::TextView;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};
use jg_protocol::jg_domain::asset::AssetEntry;
use jg_protocol::jg_domain::event::Role as RunRole;
use jg_protocol::jg_domain::snapshot::RunState;
use jg_protocol::jg_domain::task::{Column, Department};
use time::UtcOffset;

use crate::ids;
use crate::models::AppState;
use crate::models::project::{
    ProjectModel, blocker_words, clock_time, column_word, kind, run_state_word, short_title,
    verdict_line,
};
use crate::views::parts::{
    CONTENT_WIDTH, Tone, asset_badge, card, chip, column_tone, counted_title, dot, empty_state,
    file_name, folder, open_button, page_title, pill, run_tone, status_tone, verdict_tone,
};
use crate::views::{Screen, department_name};
use crate::words;

#[derive(IntoElement)]
pub struct DepartmentView {
    pub state: Entity<AppState>,
    pub project: Entity<ProjectModel>,
    pub department: Department,
    pub offset: UtcOffset,
}

impl RenderOnce for DepartmentView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let department = self.department;
        let status = project.department_status(department, self.offset);
        let tone = status_tone(&status, project.department_state(department));
        let needs: Vec<AnyElement> = project
            .department_needs_you(department)
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let name = project.needs_you_name(item);
                let what = sentence(kind(item)[0]);
                row(
                    format!("department-needs-you-{index}"),
                    format!("{name}: {what}"),
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(dot(Tone::Danger, &theme))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name)),
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(what),
                )
            })
            .collect();

        let tasks: Vec<AnyElement> = project
            .department_tasks(department)
            .map(|task| {
                let column = project.task_column(task);
                let word = column_word(column);
                let verdict = project
                    .verdict(task.id)
                    .filter(|_| column == Column::Active);
                let (shown, tone) = if let Some(verdict) = verdict {
                    (
                        verdict_line(verdict, project.findings(task.id).len()),
                        verdict_tone(verdict),
                    )
                } else {
                    match (column, project.task_run(task)) {
                        (Column::Active, Some(run)) => match (run.summary.state, run.summary.until)
                        {
                            (RunState::Paused, Some(until)) => (
                                format!(
                                    "{} {}",
                                    words::PAUSED_UNTIL,
                                    clock_time(until, self.offset)
                                ),
                                Tone::Warning,
                            ),
                            (state, _) => (run_state_word(state).to_owned(), run_tone(Some(state))),
                        },
                        _ => (word.to_owned(), column_tone(column)),
                    }
                };
                let waits = (column == Column::Blocked)
                    .then(|| project.waits_for(task).join(", "))
                    .filter(|waits| !waits.is_empty());
                row(
                    ids::task(task.id),
                    format!("{}: {word}", task.title),
                    div()
                        .flex()
                        .flex_col()
                        .child(task.title.clone())
                        .children(waits.map(|waits| {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} {waits}", words::WAITS_FOR))
                        })),
                    chip(shown, tone, &theme).text_color(theme.muted_foreground),
                )
            })
            .collect();

        let mut runs: Vec<_> = project.department_runs(department).collect();
        runs.sort_by_key(|run| std::cmp::Reverse(run.summary.started));
        let runs: Vec<AnyElement> = runs
            .into_iter()
            .map(|run| {
                let id = ids::run(&run.summary.run);
                let title = project.task_title(run);
                let review = run.summary.task.is_some()
                    && (run.summary.role == RunRole::Reviewer
                        || run.summary.department == Department::Qa);
                let shown = if review {
                    short_title(Department::Qa, &title)
                } else {
                    title.clone()
                };
                let state = run_state_word(run.summary.state);
                let mut text = run.markdown();
                if run.summary.state == RunState::Paused {
                    if let Some(until) = run.summary.until {
                        let _ = write!(
                            text,
                            "{} {}. ",
                            words::PAUSED_UNTIL,
                            clock_time(until, self.offset)
                        );
                    }
                    if let Some(reason) = &run.summary.reason {
                        let _ = write!(text, "{}. ", reason.trim_end_matches('.'));
                    }
                    text.push_str(words::STARTS_AGAIN);
                }
                card(&theme)
                    .id(SharedString::from(id.clone()))
                    .role(Role::Group)
                    .test_support()
                    .aria_label(format!("{title}: {state}"))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .children(
                                review.then(|| pill(words::SECOND_OPINION, Tone::Neutral, &theme)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(shown),
                            )
                            .child(chip(state, run_tone(Some(run.summary.state)), &theme))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(clock_time(run.summary.started, self.offset)),
                            ),
                    )
                    .child(
                        TextView::markdown(SharedString::from(format!("{id}-text")), text)
                            .stream_fade(true),
                    )
                    .into_any_element()
            })
            .collect();

        let mut files: Vec<&AssetEntry> = project.department_assets(department).collect();
        files.sort_by_key(|asset| !asset.media.is_in("game"));
        let assets: Vec<AnyElement> = files
            .into_iter()
            .map(|asset| {
                let to_fix = project
                    .snapshot
                    .checks
                    .iter()
                    .any(|check| check.file == asset.media);
                let (badge, tone) = asset_badge(asset, to_fix);
                row(
                    ids::asset(&asset.media),
                    format!("{}: {badge}", asset.media),
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(file_name(&asset.media))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(folder(&asset.media)),
                                ),
                        )
                        .children(asset.reason.as_ref().map(|reason| {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{}.", blocker_words(reason).0))
                        })),
                    pill(badge, tone, &theme),
                )
            })
            .collect();

        let state = self.state.clone();
        let header = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().flex().child(
                    Button::new("department-back")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronLeft)
                        .label(words::STUDIO)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |state, cx| state.show(Screen::Studio, cx));
                        }),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(page_title(department_name(department)))
                    .child(
                        chip(status.line.clone(), tone, &theme)
                            .id("department-status")
                            .role(Role::Status)
                            .test_support()
                            .aria_label(status.line)
                            .text_color(theme.muted_foreground),
                    ),
            );
        let page = div()
            .id("department")
            .size_full()
            .overflow_y_scroll()
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .gap_6()
            .child(header);
        let count_needs = needs.len();
        let page = if needs.is_empty() {
            page
        } else {
            let count = needs.len();
            page.child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(counted_title(words::NEEDS_YOU, count, &theme))
                            .child(open_button(
                                "department-open-needs-you",
                                words::OPEN_NEEDS_YOU,
                                Screen::NeedsYou,
                                &self.state,
                            )),
                    )
                    .child(card(&theme).flex().flex_col().children(
                        needs.into_iter().enumerate().map(|(index, item)| {
                            div()
                                .when(index > 0, |row| {
                                    row.border_t_1().border_color(theme.border.opacity(0.6))
                                })
                                .child(item)
                        }),
                    )),
            )
        };
        if count_needs == 0 && tasks.is_empty() && runs.is_empty() && assets.is_empty() {
            return page.child(empty_state(
                "department-empty",
                words::NO_WORK,
                match department {
                    Department::Producer if project.tasks().next().is_some() => {
                        words::NO_WORK_TEXT_PRODUCER_PLANNED
                    }
                    Department::Producer => words::NO_WORK_TEXT_PRODUCER,
                    Department::Qa => words::NO_WORK_TEXT_QA,
                    _ => words::NO_WORK_TEXT,
                },
                IconName::Inbox,
                Some(open_button(
                    "department-open-chat",
                    words::OPEN_CHAT,
                    Screen::Chat,
                    &self.state,
                )),
                &theme,
            ));
        }
        let mut empty = Vec::new();
        let mut page = page;
        for (title, items, in_card) in [
            (words::TASKS, tasks, true),
            (words::RUNS, runs, false),
            (words::ASSETS, assets, true),
        ] {
            if items.is_empty() {
                empty.push(title.to_lowercase());
            } else {
                page = page.child(section(title, items, in_card, &theme));
            }
        }
        page.when(!empty.is_empty(), |page| {
            page.child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} {} {}.",
                        words::NO,
                        empty.join(&format!(" {} ", words::OR)),
                        words::YET
                    )),
            )
        })
    }
}

/// A titled list. Rows sit in one card; runs are cards of their own.
fn section(
    title: &'static str,
    items: Vec<AnyElement>,
    in_card: bool,
    theme: &Theme,
) -> impl IntoElement {
    let count = items.len();
    let body = if in_card {
        card(theme)
            .flex()
            .flex_col()
            .children(items.into_iter().enumerate().map(|(index, item)| {
                div()
                    .when(index > 0, |row| {
                        row.border_t_1().border_color(theme.border.opacity(0.6))
                    })
                    .child(item)
            }))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(items)
            .into_any_element()
    };
    div()
        .max_w(px(CONTENT_WIDTH))
        .flex()
        .flex_col()
        .gap_2()
        .child(counted_title(title, count, theme))
        .child(body)
}

fn row(id: String, label: String, name: impl IntoElement, value: impl IntoElement) -> AnyElement {
    div()
        .id(SharedString::from(id))
        .role(Role::ListItem)
        .test_support()
        .aria_label(label)
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .px_4()
        .py_2p5()
        .child(name)
        .child(value)
        .into_any_element()
}

/// A kind word with a capital first letter: "Task to approve".
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
