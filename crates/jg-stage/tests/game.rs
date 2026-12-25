//! The stage with a real game: `JG_GAME` is its program, with `assets` next to it. It needs a GPU
//! or a software one. `just template` runs it. There is no window and no sound.

use std::path::PathBuf;
use std::time::Instant;

use jg_stage::{Event, Game, Launch, Phase, Picture, Take};
use tokio::sync::mpsc::UnboundedReceiver;

const SIZE: (u32, u32) = (390, 844);
const STEPS: u32 = 1200;

/// A finger that goes down every 40 steps, draws a line and goes up. Between: an arrow and the mouse.
fn take() -> Take {
    let mut take = Take::new(7, SIZE);
    for step in 0..STEPS {
        take.steps = step;
        let (x, y) = (60 + step * 7 % 270, 200 + step * 11 % 450);
        match step % 40 {
            0 => take.touch(Phase::Down, x, y),
            21 => take.touch(Phase::Up, x, y),
            1..21 => take.touch(Phase::Move, x, y),
            25 => take.key("ArrowRight", true),
            32 => take.key("ArrowRight", false),
            36 => take.touch(Phase::Hover, x, y),
            _ => {}
        }
    }
    take.steps = STEPS;
    take
}

fn start() -> (Game, UnboundedReceiver<Event>) {
    let program = PathBuf::from(std::env::var_os("JG_GAME").expect("JG_GAME is not set"));
    Game::start(Launch {
        program: program.canonicalize().unwrap(),
        size: SIZE,
        seed: 7,
        ..Launch::default()
    })
}

async fn picture(game: &Game, events: &mut UnboundedReceiver<Event>) -> Picture {
    game.step();
    match events.recv().await {
        Some(Event::Picture(picture)) => picture,
        other => panic!("no picture: {other:?}"),
    }
}

/// The end of the run: its state, then one more picture.
async fn end(game: &Game, events: &mut UnboundedReceiver<Event>) -> (String, Vec<u8>) {
    game.state();
    let Some(Event::State(state)) = events.recv().await else {
        panic!("no state");
    };
    let picture = picture(game, events).await;
    assert_eq!((picture.run, picture.run_step), (1, STEPS + 1));
    (state, picture.pixels)
}

#[tokio::test]
#[ignore = "needs a real game; run `just template`"]
async fn a_take_of_a_real_game_is_exact() {
    let take = take();
    let (seen, mut events) = start();
    // The time on the title changes nothing.
    for _ in 0..25 {
        picture(&seen, &mut events).await;
    }
    seen.replay(take.clone());
    let started = Instant::now();
    for step in 0..STEPS {
        let picture = picture(&seen, &mut events).await;
        if step == 0 {
            let mut names = picture.things.iter().map(|thing| &thing.name);
            assert!(names.any(|name| name == "Player"), "{:?}", picture.things);
        }
    }
    println!("{STEPS} steps with a picture: {:?}", started.elapsed());
    assert_eq!(seen.take(), Some(take.clone()));
    let first = end(&seen, &mut events).await;

    let (fast, mut events) = start();
    fast.replay(take);
    picture(&fast, &mut events).await;
    let started = Instant::now();
    fast.skip(STEPS - 1);
    let second = end(&fast, &mut events).await;
    println!("{STEPS} steps with none: {:?}", started.elapsed());
    println!("state: {}", first.0);
    assert_eq!(second.0, first.0);
    assert!(second.1 == first.1, "the pictures differ");
}
