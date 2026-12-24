//! The picture of the game from its last check: `ProjectModel::game_preview`.

use std::fs;
use std::path::{Path, PathBuf};

use jg_app::models::project::ProjectModel;
use jg_protocol::jg_domain::common::{ContentHash, ProjectId};
use jg_protocol::jg_domain::snapshot::GAME_PREVIEW;
use tempfile::TempDir;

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

/// A copy of `export-blocked`, which has a game preview.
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
fn the_fixture_gives_the_picture_with_its_hash() {
    let (_dir, root) = copy();
    let model = load(&root);

    let (path, revision) = model.game_preview().unwrap();
    assert_eq!(path.as_str(), GAME_PREVIEW);
    assert!(revision.ends_with(&hash_of(&root, GAME_PREVIEW)));
}

#[test]
fn a_new_project_has_no_picture() {
    let model = load(&fixture("new-project").canonicalize().unwrap());
    assert_eq!(model.game_preview(), None);
}

#[test]
fn a_missing_picture_gives_none() {
    let (_dir, root) = copy();
    fs::remove_file(root.join(GAME_PREVIEW)).unwrap();
    let model = load(&root);
    assert_eq!(model.game_preview(), None);
}

#[test]
fn a_new_picture_changes_only_the_revision() {
    let (_dir, root) = copy();
    let mut model = load(&root);
    let preview = model.game_preview().unwrap();

    fs::copy(root.join("art-src/boss.png"), root.join(GAME_PREVIEW)).unwrap();
    model.apply_snapshot(jg_store::load_project(&root).unwrap());

    let new_preview = model.game_preview().unwrap();
    assert_eq!(new_preview.0, preview.0);
    assert_ne!(new_preview.1, preview.1);
}

#[test]
fn the_same_files_in_another_project_give_other_revisions() {
    let (_a, first) = copy();
    let (_b, second) = copy();
    let first = load(&first);
    let second = load(&second);
    assert_ne!(
        first.game_preview().unwrap().1,
        second.game_preview().unwrap().1
    );
}
