//! The app's own settings, `<config>/settings.toml`: recent projects and "Reduce motion". Not project state.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const RECENT_MAX: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub recent: Vec<PathBuf>,
    pub reduce_motion: bool,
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
