//! Behind the scenes: every job of the goblins, and the whole conversation of one of them.

use std::collections::HashSet;

use gpui_kit::base::Button;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FollowMode, FontWeight,
    InteractiveElement as _, IntoElement, ListAlignment, ListState, ParentElement as _, Render,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
    div, list, px,
};
use jg_protocol::jg_domain::common::{DateTime, RunId};
use jg_protocol::jg_domain::event::Role as RunRole;
use jg_protocol::jg_domain::snapshot::{LogRef, RunState, RunSummary};
use jg_protocol::jg_domain::task::Department;

use crate::models::AppState;
use crate::models::log::{Did, Step};
use crate::models::project::{ProjectModel, clock_time, short_title};
use crate::theme::Look;
use crate::views::bar::bar;
use crate::views::director::{Bindings, Controls};
use crate::views::kit::motion::{Instant, enter, fade, part, pulse};
use crate::views::kit::{
    Ink, InkButton, Pose, card, crew, crew_at_work, face, icon, note, pick_card, pick_line, room,
    seam, soft_edge, title,
};
use crate::views::{Screen, department_name};
use crate::{ids, words};

const SIDE: f32 = 24.;
/// The width of the director's words.
const NOTE: f32 = 340.;
/// The conversation draws this much more than the director sees.
const MORE: f32 = 400.;
/// A new line comes softly in this time. An old one that scrolls in is just there.
const NEW: std::time::Duration = std::time::Duration::from_millis(600);

/// One row of the conversation.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// What Pec asked for.
    Brief(String),
    Step(Step),
    /// The goblin works, and says this.
    Now(String),
}

pub struct GoblinsView {
    state: Entity<AppState>,
    bindings: Bindings,
    list: ListState,
    rows: Vec<Row>,
    shown: Option<LogRef>,
    /// Something changed since the rows were made.
    stale: bool,
    /// The steps that show their command and answer.
    open: HashSet<String>,
    /// The rows from here came at this time.
    new: Option<(usize, Instant)>,
}

impl GoblinsView {
    pub fn new(state: Entity<AppState>, bindings: Bindings, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |view, _, cx| {
            view.stale = true;
            cx.notify();
        })
        .detach();
        Self {
            state,
            bindings,
            list: ListState::new(0, ListAlignment::Top, px(MORE)),
            rows: Vec::new(),
            shown: None,
            stale: true,
            open: HashSet::new(),
            new: None,
        }
    }

    /// Makes the rows again, and tells the list which ones changed.
    fn read(&mut self, project: &ProjectModel, cx: &mut Context<Self>) {
        let Some(open) = project.open_log.as_ref().filter(|open| open.loaded) else {
            return;
        };
        let offset = self.state.read(cx).clock.offset();
        let run = project.job(&open.log);
        let brief = run.and_then(|run| project.tasks().find(|task| Some(task.id) == run.task));
        let brief = brief.map(|task| {
            let asked = task.body.split("## Work log").next().unwrap_or_default();
            Row::Brief(asked.trim().to_owned())
        });
        let works = run.is_some_and(|run| run.state == RunState::Working);
        let mut rows: Vec<Row> = brief.into_iter().collect();
        rows.extend(open.steps(offset).into_iter().map(Row::Step));
        // The dot of an open step already says that the goblin works.
        let busy = matches!(rows.last(), Some(Row::Step(Step::Did(did))) if did.answer.is_none());
        if works && (!busy || !open.streaming.is_empty()) {
            rows.push(Row::Now(open.streaming.clone()));
        }
        if self.shown.as_ref() != Some(&open.log) {
            self.shown = Some(open.log.clone());
            self.list.reset(rows.len());
            self.list.set_follow_mode(if works {
                FollowMode::Tail
            } else {
                FollowMode::Normal
            });
            self.open.clear();
            self.new = None;
        } else if rows != self.rows {
            let same = rows.iter().zip(&self.rows).take_while(|(a, b)| a == b);
            let same = same.count();
            self.list.splice(same..self.rows.len(), rows.len() - same);
            if rows.len() > self.rows.len() {
                self.new = Some((same, cx.background_executor().now()));
            }
        }
        self.rows = rows;
    }

    fn row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let look = Look::of(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let state = self.state.read(cx);
        let offset = state.clock.offset();
        let run = state.project.as_ref().and_then(|project| {
            let project = project.read(cx);
            project.job(self.shown.as_ref()?).cloned()
        });
        let who = run.map_or(Department::Producer, |run| run.department);
        let time = |at: DateTime| clock_time(at, offset);
        let id = ids::step(index);
        let drawn = match row {
            Row::Brief(text) => brief(&id, text, &look),
            Row::Now(text) => now(&id, text, who, &look),
            Row::Step(Step::Said {
                by_director: true,
                text,
                ..
            }) => {
                let words = markdown(&id, text, false);
                let note = note(words, None, &look).w(px(NOTE));
                div().flex().flex_col().child(note)
            }
            Row::Step(Step::Said { text, .. }) => says(markdown(&id, text, false), who, &look),
            Row::Step(Step::Did(did)) => self.did(&id, index, did, &time(did.at), &look, cx),
            Row::Step(Step::Mark { text, at }) => mark(text, &time(*at), &look),
        };
        let gap = match row {
            Row::Step(Step::Did(_)) => 1.,
            _ => 9.,
        };
        let drawn = drawn.w_full().px(px(20.)).py(px(gap));
        let now = cx.background_executor().now();
        let new = self
            .new
            .is_some_and(|(from, at)| index >= from && now.duration_since(at) < NEW);
        if new && !matches!(row, Row::Now(_)) {
            div()
                .child(enter(SharedString::from(format!("new-{id}")), 0, drawn))
                .into_any_element()
        } else {
            drawn.into_any_element()
        }
    }

    /// One thing that the goblin did. A click shows the command and what came back.
    fn did(
        &self,
        id: &str,
        index: usize,
        did: &Did,
        time: &str,
        look: &Look,
        cx: &Context<Self>,
    ) -> Div {
        let open = self.open.contains(&did.call);
        let (verb, ink) = verb(&did.tool);
        let failed = matches!(did.answer, Some((false, _)));
        let mark = div().flex_none().w(px(20.)).flex().justify_center();
        let mark = if failed {
            mark.child(icon(Ink::Close, 17., look.jam_text))
        } else if did.answer.is_none() {
            let dot = div().size(px(10.)).rounded_full().bg(look.mint);
            mark.child(pulse(SharedString::from(format!("{id}-dot")), 0, dot))
        } else {
            mark.child(icon(ink, 17., look.soft))
        };
        let (field, call) = (look.field, did.call.clone());
        let line = Button::new(SharedString::from(id.to_owned()))
            .accessibility_label(format!("{verb} {}", did.summary))
            .w_full()
            .flex()
            .items_center()
            .gap(px(9.))
            .px(px(8.))
            .py(px(5.))
            .rounded(px(11.))
            .text_left()
            .text_size(px(14.))
            .line_height(px(20.))
            .cursor_pointer()
            .hover(move |style| style.bg(field))
            .on_click(cx.listener(move |view, _, _, cx| {
                if !view.open.remove(&call) {
                    view.open.insert(call.clone());
                }
                view.list.pause_following_tail();
                view.list.remeasure_items(index..index + 1);
                cx.notify();
            }))
            .child(mark)
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .when(failed, |verb| verb.text_color(look.jam_text))
                    .child(verb),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(did.summary.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(look.soft)
                    .child(time.to_owned()),
            );
        let row = div().child(line);
        if !open {
            return row;
        }
        let mono = cx.theme().mono_font_family.clone();
        let paper = |text: &str| {
            div()
                .px(px(13.))
                .py(px(9.))
                .font_family(mono.clone())
                .text_size(px(12.5))
                .line_height(px(18.))
                .child(text.to_owned())
        };
        let answer = did.answer.as_ref().map(|(_, text)| text.as_str());
        let answer = match answer {
            None => words::NO_ANSWER_YET,
            Some("") => words::NO_WORDS_BACK,
            Some(text) => text,
        };
        let detail = did.detail.as_deref().unwrap_or(&did.summary);
        row.child(fade(
            SharedString::from(format!("{id}-more")),
            0,
            div()
                .id(SharedString::from(ids::step_detail(index)))
                .role(Role::Group)
                .test_support()
                .aria_label(format!("{detail}\n{answer}"))
                .mt(px(3.))
                .mb(px(8.))
                .ml(px(37.))
                .border(px(2.))
                .border_color(look.line)
                .rounded(px(13.))
                .bg(look.field)
                .overflow_hidden()
                .child(paper(detail))
                .child(seam(look))
                .child(paper(answer).text_color(look.soft)),
        ))
    }

    /// Every job, the newest first.
    fn jobs(&self, project: &ProjectModel, look: &Look) -> Div {
        let shown = project.open_log.as_ref().map(|open| &open.log);
        let jobs = project.jobs().into_iter().enumerate().map(|(index, run)| {
            let log = run.cursor.log.clone();
            let picked = shown == Some(&log);
            let name = job_name(run, project);
            let line = match run.role {
                RunRole::Reviewer => format!("{} · {}", words::SECOND_OPINION, job_line(run)),
                _ => job_line(run),
            };
            let label = format!("{name}. {line}");
            let state = self.state.clone();
            let words = div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .text_size(px(15.))
                        .line_height(px(19.))
                        .line_clamp(2)
                        .child(name),
                )
                .child(pick_line(line, picked, look));
            let inside = div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(11.))
                .child(
                    div()
                        .flex_none()
                        .w(px(38.))
                        .flex()
                        .justify_center()
                        .child(crew(pose(run.department), 44., false)),
                )
                .child(words);
            let job = pick_card(ids::job(index), inside, label, picked, look)
                .w_full()
                .on_click(move |_, _, cx| {
                    let log = log.clone();
                    state.update(cx, |state, cx| state.show_job(Some(log), cx));
                });
            let id = SharedString::from(format!("job-of-{:?}", run.cursor.log));
            // Room for the shadow of the card.
            enter(
                id,
                u8::try_from(index.min(8)).unwrap_or(0),
                div().child(job),
            )
        });
        div().flex().flex_col().gap(px(12.)).children(jobs)
    }

    /// Who does the job that the director looks at, with what, and for how long.
    fn head(
        &self,
        run: &RunSummary,
        project: &ProjectModel,
        controls: &Controls,
        look: &Look,
        cx: &App,
    ) -> Div {
        let clock = &self.state.read(cx).clock;
        let works = run.state == RunState::Working;
        let ms = (works && !cx.reduce_motion()).then(|| clock.ms());
        let goblin = if run.department == Department::Producer {
            crew(Pose::PecSit, 62., false)
        } else {
            crew_at_work(run.department, 58., false, ms)
        };
        let stop = controls
            .stop
            .clone()
            .filter(|_| works && matches!(run.cursor.log, LogRef::Run(_)));
        // To stop a second opinion is to stop the work that waits for it.
        let mut runs = project.runs.iter().map(|run| &run.summary);
        let work = runs.find(|other| {
            other.role == RunRole::Worker
                && other.task == run.task
                && other.state == RunState::Working
        });
        let id = work.unwrap_or(run).run.clone();
        let stop = stop.map(|stop| {
            InkButton::new(ids::STOP_WORK, words::STOP_IT)
                .icon(Ink::Pause)
                .on_click(move |_, _, cx| stop(RunId::clone(&id), cx))
        });
        let with = [who(run.department), run.model.as_str(), &job_line(run)]
            .into_iter()
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(20.))
            .py(px(12.))
            .child(
                div()
                    .flex_none()
                    .w(px(54.))
                    .flex()
                    .justify_center()
                    .child(goblin),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        title(job_name(run, project), 21.)
                            .line_height(px(27.))
                            .truncate(),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(look.soft)
                            .child(with),
                    ),
            )
            .children(stop)
    }
}

/// The name of a job: what the task makes, or the day of a chat.
fn job_name(run: &RunSummary, project: &ProjectModel) -> String {
    let task = project.tasks().find(|task| Some(task.id) == run.task);
    match (&run.cursor.log, task) {
        (LogRef::Chat(_), _) => words::CHAT_WITH_YOU.to_owned(),
        (_, Some(task)) => short_title(run.department, &task.title),
        _ => department_name(run.department).to_owned(),
    }
}

fn job_line(run: &RunSummary) -> String {
    let state = match run.state {
        RunState::Working => words::WORKS_NOW,
        RunState::Waiting => words::WAITS_NOW,
        RunState::Paused => words::STANDS_STILL,
        RunState::Failed => words::DID_NOT_WORK,
        RunState::Cancelled => words::YOU_STOPPED_IT,
        RunState::Done => words::IS_DONE,
    };
    if let LogRef::Chat(day) = run.cursor.log {
        return format!("{} {}", day.day(), day.month());
    }
    let minutes = run.ended.map(|ended| (ended - run.started).whole_minutes());
    match minutes {
        Some(minutes @ 1..) => format!("{state} · {minutes} min"),
        _ => state.to_owned(),
    }
}

fn who(department: Department) -> &'static str {
    match department {
        Department::Producer => words::PEC,
        other => department_name(other),
    }
}

fn pose(department: Department) -> Pose {
    match department {
        Department::Producer => Pose::PecSit,
        other => Pose::at_work(other),
    }
}

/// What a tool does, in a word of the studio.
fn verb(tool: &str) -> (String, Ink) {
    let (word, ink) = match tool {
        "Bash" => (words::DID_COMMAND, Ink::Command),
        "Read" => (words::DID_LOOK, Ink::Eye),
        "Edit" | "Write" | "MultiEdit" => (words::DID_CHANGE, Ink::Pencil),
        "Grep" | "Glob" | "ToolSearch" => (words::DID_SEARCH, Ink::Search),
        "WebFetch" | "WebSearch" => (words::DID_WEB, Ink::Share),
        "checkpoint" => (words::DID_SAVE, Ink::Check),
        "report_check" => (words::DID_CHECK, Ink::Check),
        "create_task" => (words::DID_TASK, Ink::Plus),
        "update_task" => (words::DID_NOTE, Ink::Pencil),
        "propose_decision" | "request_director" => (words::DID_ASK, Ink::Eye),
        "close_task" => (words::DID_FINISH, Ink::Check),
        "review" | "record_review" => (words::SECOND_OPINION, Ink::Eye),
        "describe_game" => (words::DID_CARD, Ink::Pencil),
        other => {
            let mut word = other.replace('_', " ");
            if let Some(first) = word.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            return (word, Ink::Gear);
        }
    };
    (word.to_owned(), ink)
}

fn markdown(id: &str, text: &str, streams: bool) -> TextView {
    TextView::markdown(SharedString::from(format!("{id}-text")), text.to_owned())
        .stream_fade(streams)
}

fn says(words: impl IntoElement, who: Department, look: &Look) -> Div {
    let goblin = if who == Department::Producer {
        face(look)
    } else {
        let goblin = crew(Pose::at_work(who), 44., false);
        div()
            .flex_none()
            .w(px(42.))
            .flex()
            .justify_center()
            .child(goblin)
    };
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(goblin)
        .child(div().flex_1().min_w_0().pt(px(6.)).child(words))
}

fn now(id: &str, text: &str, who: Department, look: &Look) -> Div {
    if !text.is_empty() {
        return says(markdown(id, text, true), who, look);
    }
    let dot = |order: u8| {
        let dot = div().size(px(9.)).rounded_full().bg(look.soft);
        pulse(SharedString::from(format!("{id}-{order}")), order, dot)
    };
    let dots = div().flex().gap(px(6.)).pt(px(9.));
    says(dots.children([0, 1, 2].map(dot)), who, look)
}

fn mark(text: &str, time: &str, look: &Look) -> Div {
    let line = || div().flex_1().h(px(2.)).bg(look.stitch);
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .text_size(px(14.))
        .line_height(px(19.))
        .text_color(look.soft)
        .child(line())
        .child(
            div()
                .max_w(px(420.))
                .line_clamp(6)
                .text_center()
                .font_weight(FontWeight::BOLD)
                .child(format!("{text} · {time}")),
        )
        .child(line())
}

fn brief(id: &str, text: &str, look: &Look) -> Div {
    div().child(
        div()
            .px(px(16.))
            .py(px(12.))
            .border(px(2.5))
            .border_color(look.line)
            .rounded(px(17.))
            .bg(look.cloth)
            .child(
                div()
                    .pb(px(6.))
                    .text_size(px(14.))
                    .text_color(look.soft)
                    .font_weight(FontWeight::BOLD)
                    .child(words::PEC_ASKED),
            )
            .child(markdown(id, text, false)),
    )
}

impl Render for GoblinsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let Some(project) = self.state.read(cx).project.clone() else {
            return div();
        };
        if std::mem::take(&mut self.stale) {
            let project = project.read(cx).clone();
            self.read(&project, cx);
        }
        let controls = (self.bindings)(&self.state, cx);
        let state = self.state.clone();
        let to_waits = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.show(Screen::Play, cx));
        };
        let here = Screen::Goblins;
        let bar = bar(&self.state, here, &controls, to_waits, &look, window, cx);
        let project = project.read(cx);
        let room = room(&look).child(bar);
        let run = project.open_log.as_ref();
        let Some(run) = run.and_then(|open| project.job(&open.log)) else {
            let empty = div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(crew(Pose::PecSit, 170., false))
                .child(title(words::NO_JOBS, 25.))
                .child(div().text_color(look.soft).child(words::NO_JOBS_TEXT));
            return room.child(part(0, empty, cx));
        };
        let wide = f32::from(window.viewport_size().width) >= 1150.;
        let jobs = div()
            .id(ids::JOBS)
            .role(Role::List)
            .flex_none()
            .w(px(if wide { 318. } else { 266. }))
            .h_full()
            .overflow_y_scroll()
            .pl(px(SIDE))
            .pr(px(4.))
            .pt(px(3.))
            .pb(px(24.))
            .child(self.jobs(project, &look));
        let top = self.list.logical_scroll_top();
        let scrolled = top.item_ix > 0 || top.offset_in_item > px(0.);
        let log = format!("log-{:?}", run.cursor.log);
        let rows = list(
            self.list.clone(),
            cx.processor(|view, index, _, cx| view.row(index, cx)),
        );
        let talk = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(fade(
                SharedString::from(log),
                0,
                div().size_full().child(rows.size_full()),
            ))
            .when(scrolled, |talk| talk.child(soft_edge(look.panel)));
        let paper = card(&look)
            .size_full()
            .flex()
            .flex_col()
            .child(self.head(run, project, &controls, &look, cx))
            .child(div().px(px(20.)).child(seam(&look)))
            .child(talk);
        let both = div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap(px(16.))
            .child(jobs)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pr(px(SIDE))
                    .pb(px(24.))
                    .child(paper),
            );
        room.child(part(0, both, cx))
    }
}
