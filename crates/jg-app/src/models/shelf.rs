//! The games on the shelf: what the service says about each game of the settings.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
use jg_protocol::Glance;

pub struct Game {
    pub path: PathBuf,
    pub glance: Glance,
    /// The last picture from a check.
    pub picture: Option<Arc<Image>>,
}

#[derive(Default)]
pub struct ShelfModel {
    /// In the order of the settings: the last one opened is first.
    pub games: Vec<Game>,
}

impl ShelfModel {
    pub fn game(&self, path: &Path) -> Option<&Game> {
        self.games.iter().find(|game| game.path == path)
    }

    /// `None`: there is no game in this folder now. `order` is the recent list.
    pub fn set(&mut self, path: &Path, glance: Option<Glance>, order: &[PathBuf]) {
        let old = self.games.iter().position(|game| game.path == path);
        let old = old.map(|index| self.games.remove(index));
        if let Some(mut glance) = glance {
            // The picture is only in `picture`. The same picture is not decoded again.
            let bytes = std::mem::take(&mut glance.picture);
            let same = old
                .and_then(|game| game.picture)
                .filter(|picture| picture.bytes() == bytes);
            let picture = same.or_else(|| {
                (!bytes.is_empty()).then(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
            });
            self.games.push(Game {
                path: path.to_path_buf(),
                glance,
                picture,
            });
        }
        let place = |game: &Game| order.iter().position(|path| *path == game.path);
        self.games.retain(|game| place(game).is_some());
        self.games.sort_by_key(|game| place(game));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_stand_in_the_order_of_the_settings() {
        let order: Vec<PathBuf> = ["/a", "/b", "/c"].map(PathBuf::from).to_vec();
        let mut shelf = ShelfModel::default();
        for path in ["/c", "/a", "/b", "/other"] {
            shelf.set(Path::new(path), Some(Glance::default()), &order);
        }
        let paths = |shelf: &ShelfModel| -> Vec<PathBuf> {
            shelf.games.iter().map(|game| game.path.clone()).collect()
        };
        assert_eq!(paths(&shelf), order);
        shelf.set(&order[1], None, &order);
        assert_eq!(paths(&shelf), [order[0].clone(), order[2].clone()]);
    }
}
