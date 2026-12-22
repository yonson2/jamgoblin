//! `ProjectModel::web_build` and `AppState::play`.

use std::path::Path;
use std::rc::Rc;

use gpui_kit::{AppContext as _, TestAppContext};
use jg_app::app_settings::AppSettings;
use jg_app::clock::AnimationClock;
use jg_app::models::AppState;
use jg_app::models::project::ProjectModel;
use jg_app::service_client::{ClientEvent, DataSource, LocalFuture};
use jg_protocol::jg_domain::common::{ProjectId, RelPath};
use jg_protocol::jg_domain::event::EventLine;
use jg_protocol::jg_domain::snapshot::LogRef;
use jg_protocol::{PushEvent, WebBuild};

struct NoSource;

impl DataSource for NoSource {
    fn read_blob(&self, _: &ProjectId, _: &RelPath) -> LocalFuture<Result<Vec<u8>, String>> {
        Box::pin(async { Err("no files".to_owned()) })
    }

    fn read_log(
        &self,
        _: &ProjectId,
        _: &LogRef,
        _: u32,
        _: u32,
    ) -> LocalFuture<Result<Vec<EventLine>, String>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[gpui_kit::test]
fn a_ready_build_plays_in_the_browser(cx: &mut TestAppContext) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/new-project")
        .canonicalize()
        .unwrap();
    let id = ProjectId::from_canonical_path(&root.to_string_lossy());
    let model = ProjectModel::from_snapshot(id.clone(), jg_store::load_project(&root).unwrap());
    let state = cx.new(|cx| {
        let mut state = AppState::new(
            AnimationClock::pinned(0),
            AppSettings::default(),
            Rc::new(NoSource),
        );
        state.set_project(model, cx);
        state
    });
    let push = |cx: &mut TestAppContext, project: &ProjectId, build: &WebBuild| {
        let event = PushEvent::WebBuild {
            project: project.clone(),
            build: build.clone(),
        };
        state.update(cx, |state, cx| {
            state.on_event(ClientEvent::Push(Box::new(event)), cx);
        });
    };
    let build = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let project = state.read(cx).project.clone().unwrap();
            project.read(cx).web_build.clone()
        })
    };
    let play = |cx: &mut TestAppContext| {
        state.update(cx, AppState::play);
        cx.opened_url()
    };

    let export = tempfile::tempdir().unwrap();
    let ready = WebBuild::Ready {
        folder: export.path().to_path_buf(),
        run: None,
    };
    push(cx, &ProjectId::from_canonical_path("/other"), &ready);
    assert_eq!(build(cx), None);
    assert_eq!(play(cx), None);

    push(cx, &id, &WebBuild::Building { line: None });
    assert_eq!(play(cx), None);

    push(cx, &id, &ready);
    assert_eq!(build(cx), Some(ready));
    let url = play(cx).unwrap();
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    assert_eq!(play(cx), Some(url), "one server for one build");

    state.update(cx, |state, cx| {
        state.on_event(ClientEvent::Reconnecting, cx);
    });
    assert_eq!(build(cx), None);
}
