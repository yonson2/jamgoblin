//! One department: its status line, its tasks, its runs (with streamed text) and its files.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::TextView;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div,
};
use jg_protocol::jg_domain::task::Department;
use time::UtcOffset;

use crate::ids;
use crate::models::project::{ProjectModel, badge_word, column_word, run_state_word};
use crate::views::department_name;
use crate::words;

#[derive(IntoElement)]
pub struct DepartmentView {
    pub project: Entity<ProjectModel>,
    pub department: Department,
    pub offset: UtcOffset,
}

impl RenderOnce for DepartmentView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let project = self.project.read(cx);
        let department = self.department;
        let status = project.department_status(department, self.offset);

        let tasks: Vec<AnyElement> = project
            .department_tasks(department)
            .map(|task| {
                let column = column_word(project.task_column(task));
                row(
                    ids::task(task.id),
                    format!("{}: {column}", task.title),
                    task.title.clone(),
                    column,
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
                let state = run_state_word(run.summary.state);
                div()
                    .id(SharedString::from(id.clone()))
                    .role(Role::Group)
                    .test_support()
                    .aria_label(format!("{title}: {state}"))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{state} · {}", run.summary.model)),
                            ),
                    )
                    .child(
                        TextView::markdown(
                            SharedString::from(format!("{id}-text")),
                            run.markdown(),
                        )
                        .stream_fade(true),
                    )
                    .into_any_element()
            })
            .collect();

        let assets: Vec<AnyElement> = project
            .department_assets(department)
            .map(|asset| {
                let badge = badge_word(asset.badge);
                row(
                    ids::asset(&asset.media),
                    format!("{}: {badge}", asset.media),
                    asset.media.to_string(),
                    badge,
                )
            })
            .collect();

        div()
            .id("department")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_xl().child(department_name(department)))
            .child(
                div()
                    .id("department-status")
                    .role(Role::Status)
                    .test_support()
                    .aria_label(status.line.clone())
                    .text_color(theme.muted_foreground)
                    .child(status.line),
            )
            .child(section(words::TASKS, words::NO_TASKS, tasks))
            .child(section(words::RUNS, words::NO_RUNS, runs))
            .child(section(words::ASSETS, words::NO_ASSETS, assets))
    }
}

fn section(title: &'static str, empty: &'static str, items: Vec<AnyElement>) -> impl IntoElement {
    let mut list = div().flex().flex_col().gap_2();
    if items.is_empty() {
        list = list.child(div().text_sm().child(empty));
    }
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(list.children(items))
}

fn row(id: String, label: String, name: String, value: &'static str) -> AnyElement {
    div()
        .id(SharedString::from(id))
        .role(Role::ListItem)
        .test_support()
        .aria_label(label)
        .flex()
        .justify_between()
        .gap_4()
        .child(name)
        .child(div().text_sm().child(value))
        .into_any_element()
}
