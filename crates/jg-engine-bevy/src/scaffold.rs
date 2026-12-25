//! A new game from the template.

use std::fs;
use std::io;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use rust_embed::RustEmbed;

/// The files that git tracks. A developer who runs cargo in the template leaves build output there.
#[derive(RustEmbed)]
#[folder = "../../templates/bevy-2d"]
#[exclude = "game/target/*"]
#[exclude = "game/mobile/target/*"]
#[exclude = "game/mobile/android/*/build/*"]
#[exclude = "*.DS_Store"]
struct Template;

/// What makes the upright template wide: a file, its text and the new text.
const WIDE: [(&str, &str, &str); 2] = [
    (
        "game/src/lib.rs",
        "const SCREEN: UVec2 = UVec2::new(390, 844);",
        "const SCREEN: UVec2 = UVec2::new(1280, 720);",
    ),
    (
        "game/web/index.html",
        "width: min(100vw, 56.25dvh); height: 100%;",
        "width: min(100vw, 177.78dvh); height: min(100dvh, 56.25vw);",
    ),
];
/// The template has the hashes of both shapes. A game gets its own ones, as `HASHES`.
const HASHES: &str = "game/replay-hashes.txt";
const WIDE_HASHES: &str = "game/replay-hashes-wide.txt";

/// Writes the template to `dest`, which is an empty folder, with the game's name and id. The game
/// is for an upright screen, or for a `wide` one.
pub fn scaffold(dest: &Path, title: &str, app_id: &str, wide: bool) -> Result<()> {
    if fs::read_dir(dest)?.next().is_some() {
        bail!("{} is not empty", dest.display());
    }
    for path in Template::iter().filter(|path| path != WIDE_HASHES) {
        let from = if wide && path == HASHES {
            WIDE_HASHES
        } else {
            &*path
        };
        let file = Template::get(from).with_context(|| format!("the template has no {from}"))?;
        let to = dest.join(&*path);
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder)?;
        }
        if path == "game/Cargo.toml" {
            let text = std::str::from_utf8(&file.data)?;
            fs::write(&to, set_app(text, title, app_id)?)?;
        } else if let Some((_, old, new)) = WIDE.iter().find(|(file, ..)| wide && *file == path) {
            let text = std::str::from_utf8(&file.data)?;
            if !text.contains(old) {
                bail!("{path} has no {old}");
            }
            fs::write(&to, text.replace(old, new))?;
        } else {
            fs::write(&to, &file.data)?;
        }
        make_executable(&path, &to)?;
    }
    Ok(())
}

/// The embedded files have no modes.
#[cfg(unix)]
fn make_executable(path: &str, file: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let script = Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "sh");
    if script || path.ends_with("/gradlew") {
        fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(windows)]
#[allow(clippy::unnecessary_wraps)]
fn make_executable(_: &str, _: &Path) -> io::Result<()> {
    Ok(())
}

/// Sets `[package.metadata.app]`. The template's `build.rs` and Gradle read these two lines with
/// no TOML parser, so the name has no quote, no backslash and no control character.
fn set_app(manifest: &str, title: &str, app_id: &str) -> Result<String> {
    let name: String = title
        .chars()
        .filter(|c| !c.is_control() && *c != '\\')
        .map(|c| if c == '"' { '\'' } else { c })
        .collect();
    let mut document: toml_edit::DocumentMut = manifest.parse()?;
    let app = &mut document["package"]["metadata"]["app"];
    for (key, value) in [("name", name.as_str()), ("id", app_id)] {
        let line = app[key].as_value_mut().context("the template has no app")?;
        // Double quotes, also for a name that holds a single quote.
        let decor = line.decor().clone();
        *line = format!("\"{value}\"").parse()?;
        *line.decor_mut() = decor;
    }
    Ok(document.to_string())
}

/// A first id for the game, for example `com.example.mossknight`. The stores refuse `com.example`,
/// so the director chooses the real one before the game ships.
pub fn app_id(title: &str) -> String {
    let mut slug: String = title
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if !slug.starts_with(|c: char| c.is_ascii_lowercase()) {
        slug.insert_str(0, "game");
    }
    format!("com.example.{slug}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BEVY_VERSION, RUST_VERSION, WASM_BINDGEN_VERSION};

    fn text(path: &str) -> String {
        let file = Template::get(path).unwrap_or_else(|| panic!("no {path}"));
        String::from_utf8(file.data.into_owned()).unwrap()
    }

    #[test]
    fn a_new_game_has_its_name_and_id() {
        let temp = tempfile::tempdir().unwrap();
        scaffold(
            temp.path(),
            "Bob's \"Big\" \\ Day",
            "com.example.bob",
            false,
        )
        .unwrap();
        let manifest = fs::read_to_string(temp.path().join("game/Cargo.toml")).unwrap();
        assert!(manifest.contains("\nname = \"Bob's 'Big'  Day\"\nid = \"com.example.bob\"\n"));
        assert!(manifest.contains("# The app's identity"));
        for path in [
            ".gitignore",
            "art-src/DepartureMono-OFL.txt",
            "game/Cargo.lock",
            "game/web/index.html",
            "game/src/main.rs",
        ] {
            assert!(temp.path().join(path).is_file(), "{path}");
        }
        assert!(!temp.path().join(WIDE_HASHES).exists());
        assert!(scaffold(temp.path(), "Again", "com.example.again", false).is_err());
    }

    #[test]
    fn a_wide_game_has_its_own_screen_page_and_hashes() {
        let temp = tempfile::tempdir().unwrap();
        scaffold(temp.path(), "Wide", "com.example.wide", true).unwrap();
        let written = |path: &str| fs::read_to_string(temp.path().join(path)).unwrap();
        for (path, _, new) in WIDE {
            assert!(written(path).contains(new), "{path}");
        }
        assert_eq!(written(HASHES), text(WIDE_HASHES));
        assert!(!temp.path().join(WIDE_HASHES).exists());
    }

    #[cfg(unix)]
    #[test]
    fn scripts_can_run() {
        use std::os::unix::fs::PermissionsExt as _;
        let temp = tempfile::tempdir().unwrap();
        scaffold(temp.path(), "A", "com.example.a", false).unwrap();
        for path in [
            "game/mobile/android/gradlew",
            "game/mobile/ios/build_rust_deps.sh",
        ] {
            let mode = fs::metadata(temp.path().join(path)).unwrap().permissions();
            assert_eq!(mode.mode() & 0o111, 0o111, "{path}");
        }
    }

    #[test]
    fn ids_are_valid_on_every_target() {
        assert_eq!(app_id("Moss Knight"), "com.example.mossknight");
        assert_eq!(app_id("2048!"), "com.example.game2048");
        assert_eq!(app_id("ドラゴン"), "com.example.game");
    }

    #[test]
    fn the_versions_match_the_template() {
        let lock = text("game/Cargo.lock");
        for (name, version) in [
            ("bevy", BEVY_VERSION),
            ("wasm-bindgen", WASM_BINDGEN_VERSION),
        ] {
            let package = format!("name = \"{name}\"\nversion = \"{version}\"\n");
            assert!(lock.contains(&package), "{package}");
        }
        let pin = format!("channel = \"{RUST_VERSION}\"");
        assert!(text("game/rust-toolchain.toml").contains(&pin));
    }

    /// Everything in `templates/` is MIT-0: it goes into people's games.
    #[test]
    fn no_template_file_carries_a_gpl_header() {
        let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
        let mut folders = vec![templates];
        let mut files = 0;
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("target") {
                        folders.push(path);
                    }
                    continue;
                }
                files += 1;
                let bytes = fs::read(&path).unwrap();
                let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2000)]).to_lowercase();
                assert!(
                    !head.contains("gpl-3.0") && !head.contains("gnu general public license"),
                    "{}",
                    path.display()
                );
            }
        }
        assert!(files > 50);
    }
}
