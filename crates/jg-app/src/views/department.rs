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
    NeedsYou, ProjectModel, blocker_words, clock_time, column_word, kind_label, run_state_word,
    short_title, verdict_line,
};
use crate::models::run::RunModel;
use crate::views::parts::{
    CONTENT_WIDTH, Tone, asset_badge, banner, card, chip, column_tone, counted_title, dot,
    empty_state, file_name, open_button, page_title, pill, run_tone, status_tone, verdict_tone,
};
use crate::views::{Screen, department_name};
use crate::words;

/// Problems from a second opinion shown under a task; Needs you has the rest.
const MAX_FINDINGS: usize = 3;
/// Talks with the director shown on the Producer page; Chat has them all.
const MAX_TALKS: usize = 3;
/// One height with or without a button, so the first card does not move between departments.
const SECTION_HEADER: f32 = 32.;

#[derive(IntoElement)]
pub struct DepartmentView {
    pub controls: super::director::Controls,
    pub state: Entity<AppState>,
    pub project: Entity<ProjectModel>,
    pub department: Department,
    pub offset: UtcOffset,
}

impl DepartmentView {
    fn run_action(&self, run: &RunModel) -> Option<AnyElement> {
        use gpui_kit::component::Disableable as _;
        let summary = &run.summary;
        if summary.ask.is_some() {
            return Some(
                open_button(
                    format!("review-{}", summary.run),
                    words::REQUEST,
                    Screen::NeedsYou,
                    &self.state,
                )
                .into_any_element(),
            );
        }
        if let super::director::WebBuild::Ready(Some(build)) = &self.controls.build
            && build == &summary.run
            && summary.state == RunState::Done
        {
            let play = self.controls.play.clone();
            return Some(
                Button::new(ids::PLAY_WEB)
                    .icon(IconName::Play)
                    .label(words::PLAY_WEB)
                    .disabled(play.is_none())
                    .on_click(move |_, _, cx| {
                        if let Some(action) = &play {
                            action((), cx);
                        }
                    })
                    .into_any_element(),
            );
        }
        if summary.role != RunRole::Worker {
            return None;
        }
        let (key, label, action) = match summary.state {
            RunState::Working => ("stop", words::STOP, self.controls.stop.clone()),
            RunState::Paused => ("resume", words::RESUME, self.controls.resume.clone()),
            _ => return None,
        };
        let run = summary.run.clone();
        Some(
            div()
                .flex()
                .child(
                    Button::new(SharedString::from(format!("{key}-{run}")))
                        .label(label)
                        .disabled(action.is_none())
                        .when(action.is_none(), |button| {
                            button.tooltip(words::NEEDS_AGENTS)
                        })
                        .on_click(move |_, _, cx| {
                            if let Some(submit) = &action {
                                submit(run.clone(), cx);
                            }
                        }),
                )
                .into_any_element(),
        )
    }
}

impl RenderOnce for DepartmentView {
    #[allow(clippy::too_many_lines, reason = "one element tree")]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let department = self.department;
        let status = self.controls.status(project, department, self.offset);
        let tone = status_tone(&status, project.department_state(department));
        let task_to_fix = project
            .department_needs_you(department)
            .iter()
            .any(|item| kind_label(item) == words::TASK_TO_FIX);
        let needs: Vec<AnyElement> = project
            .department_needs_you(department)
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let name = project.needs_you_name(item);
                let what = kind_label(item);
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

        let reviewed = project.tasks().filter(|task| {
            department == Department::Qa
                && task.department != Department::Qa
                && project.task_column(task) == Column::Active
                && project.verdict(task.id).is_some()
        });
        let tasks: Vec<AnyElement> = project
            .department_tasks(department)
            .chain(reviewed)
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
                    // The header and the run say until when; the row says only the state.
                    match (column, project.task_run(task)) {
                        (Column::Active, Some(run)) => (
                            run_state_word(run.summary.state).to_owned(),
                            run_tone(Some(run.summary.state)),
                        ),
                        _ => (word.to_owned(), column_tone(column)),
                    }
                };
                let waits = (column == Column::Blocked)
                    .then(|| project.waits_for(task).join(", "))
                    .filter(|waits| !waits.is_empty());
                let findings = if verdict.is_some() {
                    project.findings(task.id)
                } else {
                    Vec::new()
                };
                let line = row(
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
                );
                if findings.is_empty() {
                    return line;
                }
                // The findings use the full width of the card, under the title and its status.
                div()
                    .child(line)
                    .child(
                        div()
                            .px_4()
                            .pb_3()
                            .mt(px(-4.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .children(findings.into_iter().take(MAX_FINDINGS).enumerate().map(
                                |(index, finding)| {
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .w(px(16.))
                                                .flex_none()
                                                .child(format!("{}.", index + 1)),
                                        )
                                        .child(div().flex_1().min_w_0().child(finding))
                                },
                            )),
                    )
                    .into_any_element()
            })
            .collect();

        let mut runs: Vec<&RunModel> = project.department_runs(department).collect();
        runs.sort_by_key(|run| std::cmp::Reverse(run.summary.started));
        // Talks with the director have no task. They show in one card, oldest at the top.
        let (chats, runs): (Vec<&RunModel>, Vec<&RunModel>) = runs.into_iter().partition(|run| {
            run.summary.task.is_none()
                && run.summary.department == Department::Producer
                && run.summary.role != RunRole::Reviewer
        });
        let offset = self.offset;
        let run_text = |run: &RunModel, agent: Option<&str>| {
            let mut text = run.markdown_as(agent);
            if run.summary.state == RunState::Paused {
                if let Some(until) = run.summary.until {
                    let _ = write!(
                        text,
                        "{} {}. ",
                        words::PAUSED_UNTIL,
                        clock_time(until, offset)
                    );
                }
                if let Some(reason) = &run.summary.reason {
                    let _ = write!(text, "{}. ", reason.trim_end_matches('.'));
                }
                if run.summary.ask.is_none() && run.summary.until.is_some() {
                    text.push_str(words::STARTS_AGAIN);
                }
            }
            text
        };
        let mut cards: Vec<AnyElement> = Vec::new();
        if let Some(latest) = chats.first() {
            let state = latest.summary.state;
            let earlier = chats.len().saturating_sub(MAX_TALKS);
            cards.push(
                card(&theme)
                    .id("department-chat")
                    .role(Role::Group)
                    .test_support()
                    .aria_label(format!(
                        "{}: {}",
                        words::CHAT_WITH_YOU,
                        run_state_word(state)
                    ))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(words::CHAT_WITH_YOU),
                            )
                            .child(
                                chip(run_state_word(state), run_tone(Some(state)), &theme)
                                    .text_color(theme.muted_foreground),
                            ),
                    )
                    .when(earlier > 0, |card| {
                        let [one, many] = words::EARLIER_TALKS;
                        card.child(div().text_xs().text_color(theme.muted_foreground).child(
                            format!("{earlier} {}", if earlier == 1 { one } else { many }),
                        ))
                    })
                    .children(
                        chats
                            .iter()
                            .take(MAX_TALKS)
                            .rev()
                            .enumerate()
                            .map(|(index, run)| {
                                let id = ids::run(&run.summary.run);
                                div()
                                    .when(index > 0, |talk| {
                                        talk.pt_3()
                                            .border_t_1()
                                            .border_color(theme.border.opacity(0.6))
                                    })
                                    .flex()
                                    .items_start()
                                    .gap_4()
                                    .child(
                                        div().flex_1().min_w_0().child(
                                            TextView::markdown(
                                                SharedString::from(format!("{id}-text")),
                                                run_text(run, Some(words::PRODUCER)),
                                            )
                                            .stream_fade(true),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .pt(px(3.))
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(clock_time(run.summary.started, offset)),
                                    )
                            }),
                    )
                    .into_any_element(),
            );
        }
        cards.extend(runs.into_iter().map(|run| {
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
            let text = run_text(run, None);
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
                        .child(
                            chip(state, run_tone(Some(run.summary.state)), &theme)
                                .text_color(theme.muted_foreground),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "{} {}",
                                    words::STARTED,
                                    clock_time(run.summary.started, offset)
                                )),
                        )
                        .children(self.run_action(run)),
                )
                .child(
                    TextView::markdown(SharedString::from(format!("{id}-text")), text)
                        .stream_fade(true),
                )
                .into_any_element()
        }));
        let runs = cards;

        let (game, source): (Vec<&AssetEntry>, Vec<&AssetEntry>) = project
            .department_assets(department)
            .partition(|asset| asset.media.is_in("game"));
        let asset_count = game.len() + source.len();
        let mut assets: Vec<AnyElement> = Vec::new();
        for (group, files) in [(words::IN_THE_GAME, game), (words::SOURCE_FILES, source)] {
            if files.is_empty() {
                continue;
            }
            let to_fix = |asset: &AssetEntry| {
                project
                    .snapshot
                    .checks
                    .iter()
                    .any(|check| check.file == asset.media)
            };
            // Source files are not sold, so their records only matter once. Say it once.
            let source_note = files.iter().any(|asset| {
                !asset.media.is_in("game") && asset.reason.is_some() && !to_fix(asset)
            });
            assets.push(
                div()
                    .px_4()
                    .pt_2()
                    .pb_1()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(group),
                    )
                    .when(source_note, |header| {
                        header.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(words::SOURCE_NOTE),
                        )
                    })
                    .into_any_element(),
            );
            for asset in files {
                let to_fix = to_fix(asset);
                let (badge, tone) = asset_badge(asset, to_fix);
                // A source file needs no action unless a check failed on it.
                let note = asset
                    .reason
                    .as_ref()
                    .filter(|_| to_fix || asset.media.is_in("game"))
                    .map(|reason| {
                        if asset.media.is_in("game") {
                            format!("{}.", blocker_words(reason).0)
                        } else {
                            format!("{}. {}", blocker_words(reason).0, words::SOURCE_FIX_EFFECT)
                        }
                    });
                assets.push(row(
                    ids::asset(&asset.media),
                    format!("{}: {badge}", asset.media),
                    div()
                        .flex()
                        .flex_col()
                        .child(file_name(&asset.media))
                        .children(note.map(|note| {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(note)
                        })),
                    pill(badge, tone, &theme),
                ));
            }
        }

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
            .child(header)
            .when(self.state.read(cx).tools.none_found(), |page| {
                page.child(
                    banner(
                        Tone::Warning,
                        IconName::TriangleAlert,
                        words::NO_AGENT_TOOL,
                        Some(words::WORK_CANNOT_START.to_owned()),
                        &theme,
                    )
                    .max_w(px(CONTENT_WIDTH))
                    .child(open_button(
                        "department-open-settings",
                        words::OPEN_SETTINGS,
                        Screen::Settings,
                        &self.state,
                    )),
                )
            });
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
                            .h(px(SECTION_HEADER))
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
                    Department::Producer
                        if project.tasks().next().is_some()
                            || !project.snapshot.assets.is_empty() =>
                    {
                        words::NO_WORK_TEXT_PRODUCER_PLANNED
                    }
                    Department::Producer => words::NO_WORK_TEXT_PRODUCER,
                    Department::Qa => words::NO_WORK_TEXT_QA,
                    _ => words::NO_WORK_TEXT,
                },
                IconName::Users,
                // With no agent tool the producer cannot answer, so the banner's button is the step.
                (!self.state.read(cx).tools.none_found()).then(|| {
                    open_button(
                        "department-open-chat",
                        words::OPEN_CHAT,
                        Screen::Chat,
                        &self.state,
                    )
                }),
                &theme,
            ));
        }
        let mut empty = Vec::new();
        let mut page = page;
        let (task_count, run_count) = (tasks.len(), runs.len());
        // The second opinion's results wait for approval in Needs you.
        let approvals = department == Department::Qa
            && count_needs == 0
            && project
                .needs_you()
                .iter()
                .any(|item| matches!(item, NeedsYou::Approval(_)));
        for (title, items, count, in_card) in [
            (words::TASKS, tasks, task_count, true),
            (words::RUNS, runs, run_count, false),
            (words::ASSETS, assets, asset_count, true),
        ] {
            if items.is_empty() {
                // A task to fix shows in Needs you, so the page does not say there are no tasks.
                if !(task_to_fix && title == words::TASKS) {
                    empty.push(title.to_lowercase());
                }
            } else {
                let action = (approvals && title == words::TASKS).then(|| {
                    open_button(
                        "department-open-needs-you",
                        words::OPEN_NEEDS_YOU,
                        Screen::NeedsYou,
                        &self.state,
                    )
                    .into_any_element()
                });
                page = page.child(section(title, items, count, in_card, action, &theme));
            }
        }
        page.when(!empty.is_empty(), |page| {
            page.child(
                div()
                    .max_w(px(CONTENT_WIDTH))
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} {} {}.", words::NO, list(&empty), words::YET)),
            )
        })
    }
}

/// A titled list. Rows sit in one card; runs are cards of their own.
fn section(
    title: &'static str,
    items: Vec<AnyElement>,
    count: usize,
    in_card: bool,
    action: Option<AnyElement>,
    theme: &Theme,
) -> impl IntoElement {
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
        .child(
            div()
                .h(px(SECTION_HEADER))
                .flex()
                .items_center()
                .justify_between()
                .child(counted_title(title, count, theme))
                .children(action),
        )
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
        // The name wraps; the status keeps its one line.
        .child(div().flex_1().min_w_0().child(name))
        .child(div().flex_none().child(value))
        .into_any_element()
}

/// "tasks, runs or assets".
fn list(names: &[String]) -> String {
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {} {last}", rest.join(", "), words::OR),
        None => String::new(),
    }
}
