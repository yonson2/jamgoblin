//! The app's own settings, `<config>/settings.toml`: the games on the shelf, what the director
//! played, and how the app looks and sounds. Not project state.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const RECENT_MAX: usize = 100;
const GAMES: &str = "Jam Goblin";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    /// Day or night, as the computer has it.
    #[default]
    Computer,
    Day,
    Night,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// The games on the shelf. The last one opened is first.
    pub recent: Vec<PathBuf>,
    pub reduce_motion: bool,
    pub light: Light,
    /// The game plays with no sound.
    pub quiet: bool,
    /// No goblin stands in the picture of the game.
    pub hides_goblins: bool,
    /// Where new games go. `None`: a folder in the home folder.
    pub games: Option<PathBuf>,
    /// The idea that is not a game yet.
    pub draft: Option<PathBuf>,
    /// How many versions each game had when the director played it last.
    pub played: BTreeMap<String, u32>,
}

impl AppSettings {
    /// A missing or broken file gives the defaults.
    pub fn load(config: &Path) -> Self {
        std::fs::read_to_string(file(config))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, config: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(config)?;
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        std::fs::write(file(config), text)
    }

    pub fn games_folder(&self) -> PathBuf {
        self.games.clone().unwrap_or_else(|| {
            let home = std::env::home_dir().unwrap_or_default();
            home.join(GAMES)
        })
    }

    pub fn versions_played(&self, game: &Path) -> u32 {
        let played = self.played.get(game.to_string_lossy().as_ref());
        played.copied().unwrap_or(0)
    }

    /// Puts `path` first in the recent list.
    pub fn add_recent(&mut self, path: &Path) {
        self.recent.retain(|recent| recent != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(RECENT_MAX);
    }
}

fn file(config: &Path) -> PathBuf {
    config.join("settings.toml")
}
