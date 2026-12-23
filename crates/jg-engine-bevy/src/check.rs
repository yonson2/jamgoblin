//! The check of a game: format, clippy, tests and the replay. It stops at the first failure.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::{self, Write as _};

use crate::{Engine, Failure, Progress};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Format,
    Clippy,
    Test,
    Replay,
    Screenshot,
    Build,
    WebBuild,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Format => "format",
            Self::Clippy => "clippy",
            Self::Test => "tests",
            Self::Replay => "replay",
            Self::Screenshot => "screenshot",
            Self::Build => "build",
            Self::WebBuild => "web build",
        })
    }
}

const HASHES: &str = "game/replay-hashes.txt";
const SEEDS: [u64; 3] = [1, 2, 3];
const RATES: [&str; 3] = ["30", "60", "120"];

/// `--locked`: a new dependency must be in `Cargo.lock`, so the merge check sees it.
const STAGES: &[(Stage, &[&str])] = &[
    (Stage::Format, &["fmt", "--check"]),
    (
        Stage::Clippy,
        &[
            "clippy",
            "--locked",
            "--all-targets",
            "--features",
            "dev_tools",
            "--",
            "-D",
            "warnings",
        ],
    ),
    (
        Stage::Clippy,
        &[
            "clippy",
            "--locked",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    ),
    (Stage::Test, &["test", "--locked"]),
];

impl Engine {
    pub async fn check(&self, progress: Progress<'_>) -> Result<(), Failure> {
        for (stage, args) in STAGES {
            let output = self.cargo(args, &[], false, progress).await?;
            if !output.success {
                return Err(Failure::Game {
                    stage: *stage,
                    output: output.report(),
                });
            }
        }
        self.replay(progress).await
    }

    /// Plays the `replay` scene for each seed and frame rate, without the renderer, and compares
    /// the state that each run ends in.
    pub async fn replay(&self, progress: Progress<'_>) -> Result<(), Failure> {
        let fail = |output: String| {
            Err(Failure::Game {
                stage: Stage::Replay,
                output,
            })
        };
        let picture = self.temp.join("unused.png");
        let mut hashes = BTreeMap::new();
        for seed in SEEDS {
            let seed_text = seed.to_string();
            let mut states = Vec::new();
            for rate in RATES {
                let env = [
                    ("GAME_SEED", OsStr::new(&seed_text)),
                    ("GAME_SHOT_FPS", OsStr::new(rate)),
                    ("GAME_SHOT_SCENE", OsStr::new("replay")),
                    ("GAME_SHOT", picture.as_os_str()),
                ];
                let run = ["run", "--locked", "--features", "dev_tools"];
                let output = self.cargo(&run, &env, false, progress).await?;
                let Some(state) = output.lines.iter().find_map(|line| parse_state(line)) else {
                    return fail(format!(
                        "seed {seed} at {rate} frames per second: the replay did not end\n{}",
                        output.report()
                    ));
                };
                states.push(state);
            }
            if states.iter().any(|state| state != &states[0]) {
                let mut text = format!(
                    "seed {seed}: the game is not deterministic. It ends in another state at \
                     another frame rate:"
                );
                for (rate, state) in RATES.iter().zip(&states) {
                    let _ = write!(text, "\n{rate} frames per second: {state}");
                }
                return fail(text);
            }
            let hash = states[0].split(' ').next().unwrap_or_default();
            hashes.insert(seed, hash.to_owned());
        }
        let pinned = tokio::fs::read_to_string(self.root.join(HASHES)).await;
        if parse_hashes(&pinned.unwrap_or_default()) == hashes {
            return Ok(());
        }
        let mut text = format!(
            "the game changed: the replay ends in another state than {HASHES} says. If the task \
             changes the rules of the game, put these lines in that file:"
        );
        for (seed, hash) in &hashes {
            let _ = write!(text, "\n{seed} {hash}");
        }
        fail(text)
    }
}

/// `GAME_STATE step <n>: <hash> (<summary>)` gives `<hash> (<summary>)`.
fn parse_state(line: &str) -> Option<String> {
    let (_, state) = line.split_once("GAME_STATE step ")?;
    let (_, state) = state.split_once(": ")?;
    Some(state.to_owned())
}

/// `<seed> <hash>` on each line. `#` starts a comment.
fn parse_hashes(text: &str) -> BTreeMap<u64, String> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let (seed, hash) = line.trim().split_once(' ')?;
            Some((seed.parse().ok()?, hash.trim().to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_state_and_the_pinned_hashes() {
        let line = "2026-12-22T10:00:00Z  INFO game::dev_tools: GAME_STATE step 1200: \
                    da964666fb0415e6 (score 3 in 1200 steps)";
        assert_eq!(
            parse_state(line).as_deref(),
            Some("da964666fb0415e6 (score 3 in 1200 steps)")
        );
        assert_eq!(parse_state("INFO game: run seed 1"), None);
        assert_eq!(
            parse_hashes("# seed hash\n1 aa\n2 bb\n"),
            BTreeMap::from([(1, "aa".to_owned()), (2, "bb".to_owned())])
        );
    }
}
