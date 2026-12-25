//! The stage with the fake game, in the run sandbox where this computer has one.

use std::path::PathBuf;

use jg_stage::{End, Event, Game, Launch, Phase, Picture, Take};
use tokio::sync::mpsc::UnboundedReceiver;

const SIZE: (u32, u32) = (60, 90);

fn launch(bad: &str) -> Launch {
    Launch {
        program: PathBuf::from(env!("CARGO_BIN_EXE_jg-fake-game")),
        size: SIZE,
        seed: 5,
        denied: Vec::new(),
        env: vec![("FAKE_GAME".to_owned(), bad.to_owned())],
    }
}

/// False where the sandbox does not work: then no game can start.
async fn can_play() -> bool {
    let status = jg_sandbox::check().await;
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

struct Player {
    game: Game,
    events: UnboundedReceiver<Event>,
}

impl Player {
    fn new(launch: Launch) -> Self {
        let (game, events) = Game::start(launch);
        Self { game, events }
    }

    async fn step(&mut self) -> Picture {
        self.game.step();
        match self.events.recv().await {
            Some(Event::Picture(picture)) => picture,
            other => panic!("no picture: {other:?}"),
        }
    }

    async fn state(&mut self) -> String {
        self.game.state();
        match self.events.recv().await {
            Some(Event::State(state)) => state,
            other => panic!("no state: {other:?}"),
        }
    }

    /// Steps until the game ends.
    async fn end(&mut self) -> End {
        loop {
            self.game.step();
            match self.events.recv().await {
                Some(Event::Ended(end)) => return end,
                Some(_) => {}
                None => panic!("no end"),
            }
        }
    }
}

/// Plays from the title into a run, and moves the finger.
async fn play(player: &mut Player) -> (Picture, Take) {
    assert_eq!(player.step().await.run_step, 0);
    assert_eq!(player.game.take(), None);
    player.game.touch(Phase::Down, 1, 1);
    player.step().await;
    player.game.touch(Phase::Up, 1, 1);
    for _ in 0..9 {
        player.step().await;
    }
    player.game.touch(Phase::Down, 30, 40);
    player.step().await;
    player.game.touch(Phase::Move, 33, 44);
    let mut last = player.step().await;
    for _ in 0..20 {
        last = player.step().await;
    }
    (last, player.game.take().unwrap())
}

#[tokio::test]
async fn a_take_plays_the_same_run_again() {
    if !can_play().await {
        return;
    }
    let mut first = Player::new(launch(""));
    let (picture, take) = play(&mut first).await;
    assert_eq!((take.seed, take.steps, take.touches.len()), (5, 32, 2));
    assert_eq!(picture.run_step, 32);
    assert_eq!(picture.things[0].name, "Square");
    assert_eq!(picture.pixels.len(), 60 * 90 * 4);

    // A stored take is the same take.
    let text = serde_json::to_string(&take).unwrap();
    let take: Take = serde_json::from_str(&text).unwrap();

    // With a picture for each step.
    let mut again = Player::new(launch(""));
    again.game.replay(take.clone());
    let mut last = again.step().await;
    for _ in 1..take.steps {
        last = again.step().await;
    }
    assert_eq!((last.pixels, last.things), (picture.pixels, picture.things));
    assert_eq!(again.state().await, first.state().await);
    assert_eq!(again.game.take(), Some(take.clone()));

    // Fast, to the middle. From there the director plays on.
    let mut middle = Player::new(launch(""));
    middle.game.replay(take.clone());
    middle.game.skip(15);
    middle.game.touch(Phase::Down, 9, 9);
    assert_eq!(middle.step().await.run_step, 16);
    let new = middle.game.take().unwrap();
    assert_eq!((new.steps, new.touches.len()), (16, 3));
    assert_eq!(new.touches[..2], take.touches[..]);
}

#[tokio::test]
async fn a_take_with_keys_plays_the_same_run_again() {
    if !can_play().await {
        return;
    }
    let mut first = Player::new(launch(""));
    first.step().await;
    first.game.key("Space", true);
    first.step().await;
    // It went down before the run, so it does not count in the take.
    first.game.key("Space", false);
    first.game.touch(Phase::Hover, 9, 9);
    first.step().await;
    first.game.key("ArrowRight", true);
    for _ in 0..8 {
        first.step().await;
    }
    first.game.key("ArrowRight", false);
    first.game.key("ArrowLeft", true);
    let mut last = first.step().await;
    for _ in 0..4 {
        last = first.step().await;
    }
    let take = first.game.take().unwrap();
    assert_eq!(
        (take.steps, take.touches.len(), take.keys.len()),
        (15, 1, 3)
    );

    let mut again = Player::new(launch(""));
    again.game.replay(take.clone());
    again.game.skip(5);
    // The mouse over the picture does not end the replay.
    again.game.touch(Phase::Hover, 1, 1);
    again.game.skip(take.steps - 6);
    let picture = again.step().await;
    assert_eq!((picture.pixels, picture.things), (last.pixels, last.things));
    assert_eq!(again.state().await, first.state().await);
    assert_eq!(again.game.take(), Some(take));
}

#[tokio::test]
async fn the_next_run_has_the_next_seed() {
    if !can_play().await {
        return;
    }
    let mut player = Player::new(launch(""));
    play(&mut player).await;
    player.game.touch(Phase::Up, 33, 44);
    player.game.skip(600);
    assert_eq!(player.step().await.run_step, 0);
    assert_eq!(player.game.take(), None);
    let (_, second) = play_again(&mut player).await;
    assert_eq!((second.seed, second.steps), (6, 1));
}

async fn play_again(player: &mut Player) -> (Picture, Take) {
    player.game.touch(Phase::Down, 1, 1);
    let picture = player.step().await;
    (picture, player.game.take().unwrap())
}

#[tokio::test]
async fn a_bad_game_ends_with_a_reason() {
    if !can_play().await {
        return;
    }
    // A `println!` in the game does no harm.
    let mut player = Player::new(launch("noise"));
    assert_eq!(player.step().await.step, 1);
    assert_eq!(player.step().await.step, 2);
    drop(player.game);
    assert!(matches!(
        player.events.recv().await,
        Some(Event::Ended(End::Closed))
    ));

    let End::Crashed { log } = Player::new(launch("crash")).end().await else {
        panic!("it did not crash");
    };
    assert!(log.contains("the beetle is gone"), "{log}");

    let End::Crashed { log } = Player::new(launch("size")).end().await else {
        panic!("a wrong size is a problem");
    };
    assert!(log.contains("not of (60, 90)"), "{log}");

    let missing = Launch {
        program: PathBuf::from("/no/such/game"),
        ..launch("")
    };
    assert!(!matches!(Player::new(missing).end().await, End::Closed));
}

/// Slow: the stage waits 10 seconds for an answer.
#[tokio::test]
async fn a_game_that_hangs_is_stopped() {
    if !can_play().await {
        return;
    }
    let end = Player::new(launch("hang")).end().await;
    assert!(matches!(end, End::Hung { .. }), "{end:?}");
}
