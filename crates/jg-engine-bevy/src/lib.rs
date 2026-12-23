//! The Bevy engine pack: makes a game from the template, checks it, takes its picture, and exports
//! it for the web. Every command runs inside the run sandbox: a game's build scripts, tests and
//! systems are code that an agent wrote.

mod check;
mod keep;
mod run;
mod scaffold;
mod shot;
mod web;

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use jg_sandbox::SandboxSpec;

pub use check::Stage;
pub use keep::PROGRAM;
pub use scaffold::{app_id, scaffold};

/// The Bevy version of the template.
pub const BEVY_VERSION: &str = "0.20.1";
/// The Rust version that the template pins.
pub const RUST_VERSION: &str = "1.100.1";
/// The `wasm-bindgen` version in the template's `Cargo.lock`. The command must have the same one.
pub const WASM_BINDGEN_VERSION: &str = "0.2.130";
/// The binaryen release that `wasm-opt` comes from.
pub const BINARYEN_VERSION: &str = "134.a";

/// Jam Goblin's own tools.
#[derive(Clone, Debug)]
pub struct Tools {
    pub rustup_home: PathBuf,
    pub cargo_home: PathBuf,
    pub wasm_bindgen: PathBuf,
    pub wasm_opt: PathBuf,
}

impl Tools {
    /// The tools in Jam Goblin's toolchain folder, as the service installs them.
    pub fn new(toolchain: &Path) -> Self {
        let exe = if cfg!(windows) { ".exe" } else { "" };
        let bin = toolchain.join("bin");
        Self {
            rustup_home: toolchain.join("rustup"),
            cargo_home: toolchain.join("cargo"),
            wasm_bindgen: bin
                .join(format!("wasm-bindgen-{WASM_BINDGEN_VERSION}"))
                .join(format!("wasm-bindgen{exe}")),
            wasm_opt: bin
                .join(format!("binaryen-{BINARYEN_VERSION}"))
                .join("bin")
                .join(format!("wasm-opt{exe}")),
        }
    }
}

/// The engine pack for one work folder of a game.
#[derive(Clone, Debug)]
pub struct Engine {
    pub tools: Tools,
    /// The folder that holds `game/`. It always has the same path for one `build` folder: cargo
    /// builds the wrong program when two folders share a build folder (cargo issue 12516).
    pub root: PathBuf,
    /// The build folder (`CARGO_TARGET_DIR`).
    pub build: PathBuf,
    /// A folder for this use only. It exists.
    pub temp: PathBuf,
    /// The secret paths, which no command can read.
    pub denied: Vec<PathBuf>,
}

/// Why an operation did not work.
#[derive(Debug)]
pub enum Failure {
    /// The game has a problem. `output` is for the agent and the director.
    Game { stage: Stage, output: String },
    /// Jam Goblin or this computer has a problem.
    Engine(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::Engine(error.into())
    }
}

/// Gets each line of output as it comes.
pub type Progress<'a> = &'a (dyn Fn(&str) + Send + Sync);

impl Engine {
    fn manifest(&self) -> anyhow::Result<toml_edit::DocumentMut> {
        Ok(std::fs::read_to_string(self.root.join("game/Cargo.toml"))?.parse()?)
    }

    fn crate_name(&self) -> anyhow::Result<String> {
        let manifest = self.manifest()?;
        let name = manifest["package"]["name"].as_str();
        Ok(name.context("the game has no name")?.to_owned())
    }

    /// The commands can write only the build folder, the temporary folder and the cargo cache. The
    /// game itself is not in the list, so a check never changes what it checks.
    fn sandbox(&self, allow_gpu: bool) -> SandboxSpec {
        SandboxSpec {
            writable: vec![
                self.build.clone(),
                self.temp.clone(),
                self.tools.cargo_home.join("registry"),
                self.tools.cargo_home.join("git"),
            ],
            read_only: Vec::new(),
            denied: self.denied.clone(),
            marker: self.temp.join("run-marker"),
            allow_gpu,
            allow_network: true,
        }
    }
}
