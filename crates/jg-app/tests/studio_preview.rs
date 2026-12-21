//! The studio easel and monitor images: `ProjectModel::studio_artwork` and `studio_game_preview`.

use std::fs;
use std::path::{Path, PathBuf};

use jg_app::models::project::ProjectModel;
use jg_protocol::jg_domain::common::{ContentHash, ProjectId, RelPath};
use jg_protocol::jg_domain::snapshot::GAME_PREVIEW;
use tempfile::TempDir;

const ARTWORK: &str = "art-src/hero.png";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A copy of `export-blocked`, which selects an artwork and has a game preview.
fn copy() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().canonicalize().unwrap().join("game");
    copy_dir(&fixture("export-blocked"), &root);
    (dir, root)
}

fn load(root: &Path) -> ProjectModel {
    ProjectModel::from_snapshot(
        ProjectId::from_canonical_path(&root.to_string_lossy()),
        jg_store::load_project(root).unwrap(),
    )
}

fn hash_of(root: &Path, path: &str) -> String {
    ContentHash::of(&fs::read(root.join(path)).unwrap()).to_string()
}

#[test]
fn the_fixture_gives_both_images_with_their_hashes() {
    let (_dir, root) = copy();
    let model = load(&root);

    let (path, revision) = model.studio_artwork().unwrap();
    assert_eq!(path.as_str(), ARTWORK);
    assert!(revision.ends_with(&hash_of(&root, ARTWORK)));

    let (path, revision) = model.studio_game_preview().unwrap();
    assert_eq!(path.as_str(), GAME_PREVIEW);
    assert!(revision.ends_with(&hash_of(&root, GAME_PREVIEW)));
}

#[test]
fn a_new_project_has_neither_image() {
    let model = load(&fixture("new-project").canonicalize().unwrap());
    assert_eq!(model.studio_artwork(), None);
    assert_eq!(model.studio_game_preview(), None);
}

#[test]
fn missing_images_give_none() {
    let (_dir, root) = copy();
    fs::remove_file(root.join(ARTWORK)).unwrap();
    fs::remove_file(root.join(GAME_PREVIEW)).unwrap();
    let model = load(&root);
    assert_eq!(model.studio_artwork(), None);
    assert_eq!(model.studio_game_preview(), None);
}

#[test]
fn a_selection_that_is_not_a_png_in_the_project_gives_none() {
    let (_dir, root) = copy();
    let config = root.join("jamgoblin.toml");
    let text = fs::read_to_string(&config).unwrap();
    for selection in ["art-src/missing.png", "audio-src/theme.wav", "../hero.png"] {
        fs::write(&config, text.replace(ARTWORK, selection)).unwrap();
        assert_eq!(load(&root).studio_artwork(), None, "{selection}");
    }
}

#[test]
fn replacing_a_file_at_the_same_path_changes_only_the_revision() {
    let (_dir, root) = copy();
    let mut model = load(&root);
    let artwork = model.studio_artwork().unwrap();
    let preview = model.studio_game_preview().unwrap();

    fs::copy(root.join("art-src/tiles.png"), root.join(ARTWORK)).unwrap();
    fs::copy(root.join("art-src/boss.png"), root.join(GAME_PREVIEW)).unwrap();
    model.apply_snapshot(jg_store::load_project(&root).unwrap());

    let new_artwork = model.studio_artwork().unwrap();
    let new_preview = model.studio_game_preview().unwrap();
    assert_eq!(new_artwork.0, artwork.0);
    assert_ne!(new_artwork.1, artwork.1);
    assert_eq!(new_preview.0, preview.0);
    assert_ne!(new_preview.1, preview.1);
}

#[test]
fn a_new_selection_changes_the_artwork() {
    let (_dir, root) = copy();
    let mut model = load(&root);
    let config = root.join("jamgoblin.toml");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace(ARTWORK, "art-src/tiles.png")).unwrap();
    model.apply_snapshot(jg_store::load_project(&root).unwrap());

    let (path, revision) = model.studio_artwork().unwrap();
    assert_eq!(path.as_str(), "art-src/tiles.png");
    assert!(revision.ends_with(&hash_of(&root, "art-src/tiles.png")));
}

#[test]
fn the_same_files_in_another_project_give_other_revisions() {
    let (_a, first) = copy();
    let (_b, second) = copy();
    let first = load(&first);
    let second = load(&second);
    let (first_path, first_revision) = first.studio_artwork().unwrap();
    let (second_path, second_revision) = second.studio_artwork().unwrap();
    assert_eq!(first_path, second_path);
    assert_ne!(first_revision, second_revision);
    assert_ne!(
        first.studio_game_preview().unwrap().1,
        second.studio_game_preview().unwrap().1
    );
}

#[test]
fn the_artwork_choices_are_the_png_files() {
    let (_dir, root) = copy();
    let model = load(&root);
    let choices: Vec<&str> = model.artwork_choices().map(RelPath::as_str).collect();
    assert_eq!(
        choices,
        [
            "art-src/boss.png",
            "art-src/hero.png",
            "art-src/tiles.png",
            "game/sprites/boss.png",
            "game/sprites/hero.png",
            "game/sprites/tiles.png",
        ]
    );
}
