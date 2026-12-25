//! A game for the tests that speaks the live protocol of the template (`live.rs`). It needs no Rust
//! toolchain and no GPU. A square falls, follows the finger, and moves with the left and right
//! arrows. The title waits for a touch or a key, and a run ends after 600 steps.
//!
//! `FAKE_GAME` makes it bad: `crash`, `hang`, `noise` or `size`. `GAME_CHOICE` gives the square
//! another name.

use std::io::{BufRead as _, Write as _};

const RUN_STEPS: u32 = 600;
const SQUARE: u32 = 20;

#[derive(Default)]
struct Fake {
    width: u32,
    height: u32,
    seed: u64,
    name: String,
    step: u32,
    run: u32,
    run_step: u32,
    x: u32,
    y: u32,
    /// A touch or a key on the title starts a run with the next step.
    starts: bool,
    left: bool,
    right: bool,
}

impl Fake {
    fn advance(&mut self) {
        self.step += 1;
        if std::mem::take(&mut self.starts) {
            self.run += 1;
            self.run_step = 0;
            let seed = self.seed + u64::from(self.run - 1);
            self.x = u32::try_from(seed * 37 % u64::from(self.width)).unwrap_or_default();
            self.y = 0;
            (self.left, self.right) = (false, false);
        } else if self.run_step == 0 {
            return;
        }
        self.run_step += 1;
        self.y = (self.y + 3) % self.height;
        let right = self.x + 2 * u32::from(self.right);
        self.x = right.saturating_sub(2 * u32::from(self.left));
        if self.run_step > RUN_STEPS {
            self.run_step = 0;
        }
    }

    fn is_square(&self, x: u32, y: u32) -> bool {
        self.run_step > 0
            && (self.x..self.x + SQUARE).contains(&x)
            && (self.y..self.y + SQUARE).contains(&y)
    }

    fn picture(&self) -> Vec<u8> {
        let mut out = b"JGF1".to_vec();
        let mut number = |number: u32| out.extend_from_slice(&number.to_le_bytes());
        for value in [self.step, self.width, self.height, self.run, self.run_step] {
            number(value);
        }
        let things = if self.run_step > 0 {
            format!("{}\t{} {} {SQUARE} {SQUARE}\n", self.name, self.x, self.y)
        } else {
            String::new()
        };
        number(u32::try_from(things.len()).unwrap_or_default());
        out.extend_from_slice(things.as_bytes());
        for y in 0..self.height {
            for x in 0..self.width {
                let color = if self.is_square(x, y) {
                    [186, 228, 85, 255]
                } else {
                    [21, 16, 37, 255]
                };
                out.extend_from_slice(&color);
            }
        }
        out
    }
}

fn main() {
    let env = |name: &str| std::env::var(name).unwrap_or_default();
    let size = env("GAME_LIVE");
    let (width, height) = size.split_once('x').expect("GAME_LIVE is <w>x<h>");
    let bad = env("FAKE_GAME");
    let mut game = Fake {
        width: width.parse().expect("a width"),
        height: height.parse().expect("a height"),
        seed: env("GAME_SEED").parse().unwrap_or(1),
        name: std::env::var("GAME_CHOICE").unwrap_or("Square".to_owned()),
        ..Fake::default()
    };
    if bad == "size" {
        game.width += 1;
    }
    let mut stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        let words: Vec<&str> = line.split(' ').collect();
        let number = |at: usize| words.get(at).and_then(|word| word.parse::<u32>().ok());
        match words[0] {
            "d" | "kd" if game.run_step == 0 => game.starts = true,
            "d" | "m" => (game.x, game.y) = (number(1).unwrap_or(0), number(2).unwrap_or(0)),
            // As in a real game, a touch that no step sees does nothing.
            "u" => game.starts = false,
            "kd" | "ku" => match words.get(1) {
                Some(&"ArrowLeft") => game.left = words[0] == "kd",
                Some(&"ArrowRight") => game.right = words[0] == "kd",
                _ => {}
            },
            "play" => game.starts = true,
            "f" => (0..number(1).unwrap_or(0)).for_each(|_| game.advance()),
            "s" => {
                game.advance();
                match (bad.as_str(), game.step) {
                    ("crash", 3) => panic!("the beetle is gone"),
                    ("hang", 3) => std::thread::sleep(std::time::Duration::from_mins(5)),
                    ("noise", _) => println!("JGF the knight says hello"),
                    _ => {}
                }
                stdout.write_all(&game.picture()).expect("a picture");
            }
            "state" => {
                let state = format!("{} {} {} {}", game.run, game.run_step, game.x, game.y);
                let length = u32::try_from(state.len()).unwrap_or_default();
                stdout.write_all(b"JGS1").expect("a state");
                stdout.write_all(&length.to_le_bytes()).expect("a state");
                stdout.write_all(state.as_bytes()).expect("a state");
            }
            _ => {}
        }
        stdout.flush().expect("a pipe");
    }
}
