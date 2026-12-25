//! `StageModel` with the fake game of `jg-stage`, in the run sandbox where this computer has one.
//! There is no window and no sound.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use jg_app::models::stage::{Problem, StageModel, Status};
use jg_protocol::PlayBuild;
use jg_stage::Phase;

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

fn fake_game() -> PathBuf {
    let name = format!("examples/jg-fake-game{}", std::env::consts::EXE_SUFFIX);
    Path::new(env!("CARGO_BIN_EXE_jamgoblin")).with_file_name(name)
}

fn ready(program: PathBuf) -> PlayBuild {
    PlayBuild::Ready {
        program,
        denied: Vec::new(),
        version: None,
    }
}

/// The game runs on real threads, so the test waits for real time.
fn wait(
    cx: &mut TestAppContext,
    stage: &Entity<StageModel>,
    what: &str,
    done: impl Fn(&StageModel) -> bool,
) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if cx.update(|cx| done(stage.read(cx))) {
            return;
        }
        let status = cx.update(|cx| stage.read(cx).status().clone());
        let stopped = matches!(status, Status::Stopped(..));
        let in_time = start.elapsed() < Duration::from_secs(20);
        assert!(!stopped && in_time, "{what}: {status:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Plays frames until the run has this many steps.
fn play_to(cx: &mut TestAppContext, stage: &Entity<StageModel>, now: &mut Instant, step: u32) {
    while cx.update(|cx| stage.read(cx).step()) < step {
        *now += FRAME;
        let before = cx.update(|cx| stage.read(cx).picture().map(|picture| picture.id));
        stage.update(cx, |stage, _| stage.tick(*now));
        wait(cx, stage, "a picture", |stage| {
            stage.picture().map(|picture| picture.id) != before
        });
    }
}

/// False where the sandbox does not work: then no game can start.
fn can_play() -> bool {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let status = runtime.block_on(jg_sandbox::check());
    let works = matches!(
        status,
        jg_sandbox::Status::Ready | jg_sandbox::Status::NotSandboxed
    );
    assert!(
        works || std::env::var_os("JG_SANDBOX_REQUIRED").is_none(),
        "{status:?}"
    );
    works
}

#[gpui_kit::test]
fn the_director_plays_jumps_back_and_plays_on(cx: &mut TestAppContext) {
    if !can_play() {
        return;
    }
    cx.executor().allow_parking();
    let build = ready(fake_game());
    let stage = cx.new(|_| StageModel::new(false));
    assert!(stage.update(cx, |stage, cx| stage.begin(None, None, Some(&build), cx)));
    wait(cx, &stage, "the title", |stage| {
        *stage.status() == Status::Playing
    });
    cx.update(|cx| {
        let stage = stage.read(cx);
        assert_eq!((stage.step(), stage.length()), (0, 0), "no run yet");
        assert!(!stage.newer(Some(&build)));
        assert!(stage.newer(Some(&ready(PathBuf::from("/other/game")))));
    });

    // A touch on the title starts a run. A finger that did not go down does nothing.
    let mut now = Instant::now();
    stage.update(cx, |stage, _| {
        stage.touch(Phase::Move, Some((9, 9)));
        assert_eq!(stage.finger(), None);
        stage.touch(Phase::Down, Some((100, 200)));
        stage.touch(Phase::Up, None);
    });
    play_to(cx, &stage, &mut now, 60);

    stage.update(cx, StageModel::pause);
    let old = cx.update(|cx| stage.read(cx).picture().unwrap().id);
    stage.update(cx, |stage, _| stage.tick(now + FRAME * 9));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(stage.read(cx).picture().unwrap().id, old, "it stands still"));

    // The bar shows a small picture at once, and the game goes there when the director lets go.
    stage.update(cx, |stage, cx| stage.hold(21, cx));
    cx.update(|cx| {
        let stage = stage.read(cx);
        assert_eq!((stage.step(), stage.length()), (21, 60));
        assert_eq!(stage.picture().unwrap().size(0).width.0, 130);
    });
    stage.update(cx, StageModel::let_go);
    wait(cx, &stage, "step 21", |stage| {
        *stage.status() == Status::Paused
    });
    cx.update(|cx| {
        let stage = stage.read(cx);
        assert_eq!((stage.step(), stage.length()), (21, 60));
        assert_eq!(stage.picture().unwrap().size(0).width.0, 780);
    });

    // The game stands still, and the director points: at the square, near it, far from it, by name.
    stage.update(cx, |stage, cx| {
        stage.point_at((0, 0), cx);
        assert_eq!(
            stage.pointing(),
            None,
            "not before the director stops the game"
        );
        stage.stop_and_point(cx);
        let square = stage.things()[0].clone();
        let (x, y) = (square.x.unsigned_abs(), square.y.unsigned_abs());
        for (at, found) in [
            ((x + 5, y + 5), true),
            ((x + 70, y), true),
            ((x + 300, y + 300), false),
        ] {
            stage.point_at(at, cx);
            let pointing = stage.pointing().unwrap();
            assert_eq!(pointing.at, Some(at));
            assert_eq!(pointing.thing.is_some(), found, "{at:?} from {square:?}");
        }
        stage.point_at_name("Square", cx);
        let shot = stage.shot().unwrap();
        assert_eq!((shot.point.x, shot.point.y), (x + 10, y + 10));
        assert_eq!((shot.point.step, shot.take.unwrap().steps), (21, 21));
        // Another moment has the thing somewhere else.
        stage.hold(30, cx);
        assert!(stage.shot().is_none());
        stage.let_go(cx);
    });
    wait(cx, &stage, "step 30", |stage| {
        *stage.status() == Status::Paused
    });
    cx.update(|cx| assert!(stage.read(cx).pointing().is_some(), "still pointing"));
    stage.update(cx, |stage, cx| {
        stage.hold(21, cx);
        stage.let_go(cx);
    });
    wait(cx, &stage, "step 21 again", |stage| {
        *stage.status() == Status::Paused
    });

    // The old touches play again until the director touches the game.
    stage.update(cx, StageModel::play);
    now = Instant::now();
    play_to(cx, &stage, &mut now, 30);
    cx.update(|cx| assert_eq!(stage.read(cx).length(), 60));
    stage.update(cx, |stage, _| {
        stage.touch(Phase::Down, Some((300, 300)));
    });
    cx.update(|cx| assert_eq!(stage.read(cx).length(), stage.read(cx).step()));

    // Nobody draws the window, so the game waits.
    std::thread::sleep(Duration::from_millis(600));
    cx.executor().advance_clock(Duration::from_millis(600));
    wait(cx, &stage, "a pause", |stage| {
        *stage.status() == Status::Paused
    });
}

#[gpui_kit::test]
fn the_stage_says_why_there_is_no_game(cx: &mut TestAppContext) {
    if !can_play() {
        return;
    }
    cx.executor().allow_parking();
    let stage = cx.new(|_| StageModel::new(false));
    assert!(!stage.update(cx, |stage, cx| stage.begin(None, None, None, cx)));
    let status = |cx: &mut TestAppContext| cx.update(|cx| stage.read(cx).status().clone());
    assert_eq!(status(cx), Status::Building);
    let failed = PlayBuild::Failed {
        reason: "no cargo".to_owned(),
    };
    stage.update(cx, |stage, cx| stage.on_build(Some(&failed), cx));
    let no_build = Status::Stopped(Problem::NoBuild, "no cargo".to_owned());
    assert_eq!(status(cx), no_build);

    // Only a game that the director waits for starts by itself.
    let build = ready(fake_game().with_file_name("no-game"));
    stage.update(cx, |stage, cx| stage.on_build(Some(&build), cx));
    assert_eq!(status(cx), no_build);
    stage.update(cx, |stage, cx| {
        stage.begin(None, None, None, cx);
        stage.on_build(Some(&build), cx);
    });
    wait(cx, &stage, "an end", |stage| {
        matches!(
            stage.status(),
            Status::Stopped(Problem::NotStarted | Problem::Crashed, _)
        )
    });
}

#[gpui_kit::test]
fn a_way_of_a_question_reaches_the_game(cx: &mut TestAppContext) {
    if !can_play() {
        return;
    }
    cx.executor().allow_parking();
    let build = ready(fake_game());
    let stage = cx.new(|_| StageModel::new(false));
    for way in [Some("long"), None] {
        let wanted = way.map(str::to_owned);
        stage.update(cx, |stage, cx| stage.begin(None, wanted, Some(&build), cx));
        wait(cx, &stage, "the title", |stage| {
            *stage.status() == Status::Playing
        });
        let mut now = Instant::now();
        stage.update(cx, |stage, _| {
            stage.touch(Phase::Down, Some((100, 200)));
            stage.touch(Phase::Up, None);
        });
        play_to(cx, &stage, &mut now, 5);
        stage.update(cx, |stage, cx| {
            assert_eq!(stage.way(), way);
            stage.stop_and_point(cx);
            assert_eq!(stage.things()[0].name, way.unwrap_or("Square"));
            stage.point_at_name(way.unwrap_or("Square"), cx);
            // Another program plays the take of a way in another way.
            assert_eq!(stage.shot().unwrap().take.is_some(), way.is_none());
        });
    }
}

#[gpui_kit::test]
fn a_wide_game_gets_the_keys(cx: &mut TestAppContext) {
    if !can_play() {
        return;
    }
    cx.executor().allow_parking();
    let build = ready(fake_game());
    let stage = cx.new(|_| StageModel::new(false));
    stage.update(cx, |stage, cx| {
        stage.set_wide(true);
        assert!(!stage.key("right", true), "no game yet");
        stage.begin(None, None, Some(&build), cx);
    });
    wait(cx, &stage, "the title", |stage| {
        *stage.status() == Status::Playing
    });
    // Any key starts a run, and an arrow moves the square.
    let mut now = Instant::now();
    stage.update(cx, |stage, _| {
        for key in ["n", "tab", "f1", "é"] {
            assert!(!stage.key(key, true), "{key} is not a key of the game");
        }
        assert!(stage.key("space", true) && stage.key("space", false));
    });
    play_to(cx, &stage, &mut now, 5);
    stage.update(cx, |stage, _| assert!(stage.key("right", true)));
    play_to(cx, &stage, &mut now, 20);
    let right = stage.update(cx, |stage, cx| {
        stage.stop_and_point(cx);
        stage.point_at_name("Square", cx);
        let shot = stage.shot().unwrap();
        assert_eq!(shot.point.size, (1920, 1080));
        let keys = shot.take.unwrap().keys;
        let right = keys.iter().find(|press| press.key == "ArrowRight");
        assert_eq!(right.map(|press| (press.at, press.down)), Some((5, true)));
        stage.things()[0].x
    });

    // The old keys play again until the director presses one.
    stage.update(cx, |stage, cx| {
        stage.hold(1, cx);
        stage.let_go(cx);
    });
    wait(cx, &stage, "step 1", |stage| {
        *stage.status() == Status::Paused
    });
    assert!(cx.update(|cx| stage.read(cx).things()[0].x) < right);
    stage.update(cx, StageModel::play);
    now = Instant::now();
    stage.update(cx, |stage, _| stage.hover((900, 500)));
    play_to(cx, &stage, &mut now, 3);
    cx.update(|cx| assert_eq!(stage.read(cx).length(), 20, "the mouse stops no replay"));
    stage.update(cx, |stage, _| assert!(stage.key("a", true)));
    cx.update(|cx| assert_eq!(stage.read(cx).length(), stage.read(cx).step()));
}
