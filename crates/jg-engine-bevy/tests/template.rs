//! Makes a game from the template, then runs the check, the replay and the screenshot on it. The web
//! export has its test in `jg-service`. This needs Jam Goblin's toolchain and takes minutes, so it
//! runs only with `just template` and in its CI job.
//!
//! - `JG_TOOLCHAIN`: the toolchain folder (`<data>/toolchain`).
//! - `JG_TEMPLATE_WORK`: where the game and its build folder go. CI keeps the build between runs.
//! - `JG_NO_GPU=1`: skips the screenshot.

use std::path::{Path, PathBuf};

use jg_engine_bevy::{Engine, Failure, PROGRAM, Stage, Tools};

fn folder(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")))
}

fn show(line: &str) {
    println!("{line}");
}

/// A new game in a folder of `work`, which passes its check and has a picture of its title.
async fn new_game(work: &Path, temp: &Path, wide: bool) -> Engine {
    let root = work.join(if wide { "wide game" } else { "game folder" });
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    jg_engine_bevy::scaffold(&root, "Moss Knight", "com.example.mossknight", wide).unwrap();
    let secret = temp.join("secret");
    std::fs::create_dir_all(&secret).unwrap();
    let engine = Engine {
        tools: Tools::new(&folder("JG_TOOLCHAIN")),
        root,
        build: work.join("build"),
        temp: temp.to_path_buf(),
        denied: vec![secret],
    };
    engine.check(&show).await.unwrap();
    if std::env::var_os("JG_NO_GPU").is_none() {
        let picture = temp.join("title.png");
        let size = if wide { (1280, 720) } else { (540, 1200) };
        engine
            .screenshot("title", size, &picture, &show)
            .await
            .unwrap();
        assert!(std::fs::metadata(&picture).unwrap().len() > 1000);
    }
    engine
}

#[tokio::test]
#[ignore = "needs the toolchain; run `just template`"]
async fn a_new_game_passes_its_check() {
    let work = folder("JG_TEMPLATE_WORK");
    let temp = tempfile::tempdir().unwrap();
    new_game(&work, temp.path(), true).await;
    let engine = new_game(&work, temp.path(), false).await;
    let root = engine.root.clone();

    // The program for `crates/jg-stage/tests/game.rs`.
    let stage = work.join("stage");
    let _ = std::fs::remove_dir_all(&stage);
    engine.keep(&stage, &show).await.unwrap();
    assert!(stage.join(PROGRAM).is_file());

    // The same seed plays another game: the check says so, and what to do.
    let enemies = root.join("game/src/demo/enemies.rs");
    let code = std::fs::read_to_string(&enemies).unwrap();
    std::fs::write(&enemies, code.replace("speed: 40.", "speed: 41.")).unwrap();
    let Err(Failure::Game { stage, output }) = engine.check(&show).await else {
        panic!("the check passed");
    };
    assert_eq!(stage, Stage::Replay, "{output}");
    assert!(output.contains("the game changed"), "{output}");

    // The director cannot point at a thing with no name.
    assert!(code.contains("        #Enemy\n"));
    std::fs::write(&enemies, code.replace("        #Enemy\n", "")).unwrap();
    let Err(Failure::Game { stage, output }) = engine.check(&show).await else {
        panic!("the check passed");
    };
    assert_eq!(stage, Stage::Replay, "{output}");
    assert!(output.contains("a sprite has no name"), "{output}");
}
