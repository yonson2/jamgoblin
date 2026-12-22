//! A picture of one scene of the game.

use std::ffi::OsStr;
use std::path::Path;

use crate::{Engine, Failure, Progress, Stage};

impl Engine {
    /// Writes a PNG of a scene to `file`, which is inside the temporary folder. It opens no window.
    pub async fn screenshot(
        &self,
        scene: &str,
        (width, height): (u32, u32),
        file: &Path,
        progress: Progress<'_>,
    ) -> Result<(), Failure> {
        let size = format!("{width}x{height}");
        let env = [
            ("GAME_SHOT", file.as_os_str()),
            ("GAME_SHOT_SCENE", OsStr::new(scene)),
            ("GAME_SHOT_SIZE", OsStr::new(&size)),
            ("GAME_SEED", OsStr::new("1")),
        ];
        let run = ["run", "--locked", "--features", "dev_tools"];
        let output = self.cargo(&run, &env, true, progress).await?;
        if output.success && file.is_file() {
            return Ok(());
        }
        if output
            .lines
            .iter()
            .any(|line| line.contains("Unable to find a GPU"))
        {
            return Err(Failure::Engine(anyhow::anyhow!("No GPU found")));
        }
        Err(Failure::Game {
            stage: Stage::Screenshot,
            output: output.report(),
        })
    }
}
