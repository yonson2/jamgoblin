//! `CompareModel` with two fake games of `jg-stage`, in the run sandbox where this computer has one.
//! There is no window and no sound.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use jg_app::app_settings::AppSettings;
use jg_app::clock::AnimationClock;
use jg_app::models::AppState;
use jg_app::models::compare::{CompareModel, Source, Status};
use jg_app::models::project::ProjectModel;
use jg_app::service_client::{DataSource, LocalFuture};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::common::{Entry, ProjectId, RelPath, TaskId};
use jg_protocol::jg_domain::event::EventLine;
use jg_protocol::jg_domain::note::take_path;
use jg_protocol::jg_domain::snapshot::LogRef;
use jg_protocol::jg_domain::version::{Version, VersionState, version_path};
use jg_stage::{Phase, Take};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// Has the take of the note `n-1`.
struct Notes(Take);

impl DataSource for Notes {
    fn read_blob(&self, _: &ProjectId, path: &RelPath) -> LocalFuture<Result<Vec<u8>, String>> {
        let found = *path == take_path(&"n-1".parse().unwrap());
        let json = serde_json::to_vec(&self.0).unwrap();
        Box::pin(async move { found.then_some(json).ok_or_else(|| "no file".to_owned()) })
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

fn can_play() -> bool {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let status = runtime.block_on(jg_sandbox::check());
    matches!(
        status,
        jg_sandbox::Status::Ready | jg_sandbox::Status::NotSandboxed
    )
}

/// The game with its versions. The task of version 5 answers the note and changes the square.
fn state(cx: &mut TestAppContext, program: &Path, take: Take) -> Entity<AppState> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/studio-busy");
    let id = ProjectId::from_canonical_path("/game");
    let snapshot = jg_store::load_project(&root).unwrap();
    let mut project = ProjectModel::from_snapshot(id, snapshot);
    let version = |(number, task, before): (u32, u32, _)| Version {
        number,
        name: "Glide".to_owned(),
        what: None,
        task: Some(TaskId(task)),
        run: None,
        tree: number.to_string(),
        before,
        state: VersionState::New,
        made: time::OffsetDateTime::UNIX_EPOCH,
        decided: None,
    };
    let versions = [(3, 6, None), (5, 4, Some(3)), (6, 3, Some(5))].map(version);
    project.snapshot.versions = versions
        .map(|version| Entry {
            path: version_path(version.number),
            parsed: Ok(version),
        })
        .to_vec();
    for task in &mut project.snapshot.tasks {
        if let Ok(task) = &mut task.parsed
            && task.id.0 == 4
        {
            task.note = Some("n-1".parse().unwrap());
            task.thing = Some("Square".to_owned());
        }
    }
    for number in [3, 5, 6] {
        let build = PlayBuild::Ready {
            program: program.to_owned(),
            denied: Vec::new(),
            version: Some(number),
        };
        project.old_builds.insert(number, build);
    }
    cx.new(|cx| {
        let settings = AppSettings::default();
        let source = Rc::new(Notes(take));
        let mut state = AppState::new(AnimationClock::pinned(0), settings, source);
        state.set_project(project, cx);
        state
    })
}

fn wait(
    cx: &mut TestAppContext,
    model: &Entity<CompareModel>,
    done: impl Fn(&CompareModel) -> bool,
) {
    let start = Instant::now();
    let mut now = start;
    while !cx.update(|cx| done(model.read(cx))) {
        assert!(start.elapsed() < Duration::from_secs(20), "it takes long");
        now += FRAME;
        model.update(cx, |model, _| model.tick(now));
        std::thread::sleep(Duration::from_millis(2));
        cx.run_until_parked();
    }
}

fn fake_game() -> PathBuf {
    let name = format!("examples/jg-fake-game{}", std::env::consts::EXE_SUFFIX);
    Path::new(env!("CARGO_BIN_EXE_jamgoblin")).with_file_name(name)
}

#[gpui_kit::test]
fn both_versions_get_the_touches_of_the_note(cx: &mut TestAppContext) {
    if !can_play() {
        return;
    }
    cx.executor().allow_parking();
    // The director stopped the game at step 300, after they moved the square at step 200.
    let mut take = Take::new(7, (390, 844));
    take.steps = 200;
    take.touch(Phase::Down, 300, 100);
    take.steps = 300;
    let state = state(cx, &fake_game(), take.clone());
    let model = cx.new(|cx| CompareModel::new(state.clone(), (3, 5), None, false, cx));
    wait(cx, &model, |model| *model.status() == Status::Plays);
    cx.update(|cx| {
        let model = model.read(cx);
        let part = model.part().unwrap();
        assert_eq!(
            (part.from, part.to, part.source),
            (60, 360, Source::Director)
        );
        assert_eq!(model.size(), take.size);
        assert_eq!((model.before().version, model.now().version), (3, 5));
    });

    model.update(cx, CompareModel::pause);
    let old = cx.update(|cx| model.read(cx).now().picture.as_ref().unwrap().id);
    model.update(cx, |model, _| model.tick(Instant::now() + FRAME * 9));
    cx.run_until_parked();
    cx.update(|cx| {
        let picture = model.read(cx).now().picture.as_ref();
        assert_eq!(picture.unwrap().id, old, "it stands still");
    });
    model.update(cx, CompareModel::play);

    // The programs are the same, so the ways are too. Both games stand still at the end.
    wait(cx, &model, |model| *model.status() == Status::Done);
    let ends = |model: &CompareModel| {
        let (before, now) = (model.before(), model.now());
        assert!(!before.over && !now.over);
        assert_eq!(before.trail, now.trail);
        assert_eq!(now.trail.last().unwrap().0, 300 + 10, "at the finger");
        now.trail.len()
    };
    let steps = cx.update(|cx| ends(model.read(cx)));
    assert!(steps > 40, "{steps} pictures");

    model.update(cx, CompareModel::again);
    wait(cx, &model, |model| *model.status() == Status::Done);
    cx.update(|cx| ends(model.read(cx)));

    // This version answers no note, and the director did not play. A run ends after 600 steps.
    let mut long = Take::new(7, (390, 844));
    long.steps = 590;
    for (last, source, over) in [
        (None, Source::Nobody, false),
        (Some(long), Source::Director, true),
    ] {
        let model = cx.new(|cx| CompareModel::new(state.clone(), (5, 6), last, false, cx));
        wait(cx, &model, |model| *model.status() == Status::Done);
        cx.update(|cx| {
            let model = model.read(cx);
            assert_eq!(model.part().unwrap().source, source);
            assert_eq!((model.before().over, model.now().over), (over, over));
            assert!(model.now().picture.is_some(), "the last picture stays");
        });
    }
}

#[gpui_kit::test]
fn a_program_that_does_not_come_has_a_reason(cx: &mut TestAppContext) {
    let gone = fake_game().with_file_name("no-game");
    let state = state(cx, &gone, Take::new(7, (390, 844)));
    let model = cx.new(|cx| CompareModel::new(state, (3, 5), None, false, cx));
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(matches!(model.read(cx).status(), Status::Failed(_)));
    });
}
