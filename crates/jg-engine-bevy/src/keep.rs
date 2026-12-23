//! The program for the stage. The check already built it, so this is fast right after a check.

use std::fs;
use std::path::Path;

use crate::web::copy_folder;
use crate::{Engine, Failure, Progress, Stage};

/// The program's name in the folder that [`Engine::keep`] makes.
pub const PROGRAM: &str = if cfg!(windows) { "game.exe" } else { "game" };

impl Engine {
    /// Puts the game's program and its assets into `out`, which must not exist yet. `out` appears
    /// only when it is complete.
    pub async fn keep(&self, out: &Path, progress: Progress<'_>) -> Result<(), Failure> {
        let build = ["build", "--locked", "--features", "dev_tools"];
        let output = self.cargo(&build, &[], false, progress).await?;
        if !output.success {
            return Err(Failure::Game {
                stage: Stage::Build,
                output: output.report(),
            });
        }
        let program = format!("{}{}", self.crate_name()?, std::env::consts::EXE_SUFFIX);
        let part = out.with_extension("part");
        let _ = fs::remove_dir_all(&part);
        copy_folder(&self.root.join("game/assets"), &part.join("assets"))?;
        fs::copy(self.build.join("debug").join(program), part.join(PROGRAM))?;
        fs::rename(&part, out)?;
        Ok(())
    }
}
