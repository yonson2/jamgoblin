//! The web export: a folder that any web server can serve.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};

use crate::run::Run;
use crate::{Engine, Failure, Progress, Stage};

const TARGET: &str = "wasm32-unknown-unknown";

impl Engine {
    /// Builds the game for the web into `out`, which must not exist yet. Returns its size in bytes.
    /// `out` appears only when it is complete.
    pub async fn export_web(&self, out: &Path, progress: Progress<'_>) -> Result<u64, Failure> {
        let fail = |output: String| Failure::Game {
            stage: Stage::WebBuild,
            output,
        };
        // Panic messages hold source paths. Without this, a published game shows the director's
        // user name. The separator is the one of `CARGO_ENCODED_RUSTFLAGS`.
        let mut flags = OsString::new();
        for (path, name) in [
            (&self.tools.cargo_home, "cargo"),
            (&self.build, "build"),
            (&self.root, "."),
        ] {
            if !flags.is_empty() {
                flags.push("\u{1f}");
            }
            flags.push("--remap-path-prefix=");
            flags.push(path);
            flags.push(format!("={name}"));
        }
        let env = [
            ("CARGO_ENCODED_RUSTFLAGS", flags.as_os_str()),
            // wasm-bindgen removes the debug data anyway.
            ("CARGO_PROFILE_RELEASE_DEBUG", OsStr::new("false")),
        ];
        let build = [
            "build",
            "--locked",
            "--release",
            "--target",
            TARGET,
            "--features",
            "web",
        ];
        let output = self.cargo(&build, &env, false, progress).await?;
        if !output.success {
            return Err(fail(output.report()));
        }

        let manifest = fs::read_to_string(self.root.join("game/Cargo.toml"))?;
        let manifest: toml_edit::DocumentMut = manifest.parse()?;
        let text = |item: &toml_edit::Item| item.as_str().map(str::to_owned);
        let crate_name = text(&manifest["package"]["name"]).context("the game has no name")?;
        let title = text(&manifest["package"]["metadata"]["app"]["name"]).unwrap_or_default();

        let made = self.temp.join("web");
        let _ = fs::remove_dir_all(&made);
        let wasm = self
            .build
            .join(TARGET)
            .join("release")
            .join(format!("{crate_name}.wasm"));
        let args = [
            OsStr::new("--target"),
            OsStr::new("web"),
            OsStr::new("--no-typescript"),
            OsStr::new("--out-name"),
            OsStr::new("game"),
            OsStr::new("--out-dir"),
            made.as_os_str(),
            wasm.as_os_str(),
        ];
        self.tool(&self.tools.wasm_bindgen, &args, progress).await?;

        // No feature flags: `wasm-opt` then keeps to the features that the module names. With
        // `--all-features` it writes a format that browsers cannot read yet.
        let module = made.join("game_bg.wasm");
        let args = [
            OsStr::new("-Oz"),
            OsStr::new("-o"),
            module.as_os_str(),
            module.as_os_str(),
        ];
        self.tool(&self.tools.wasm_opt, &args, progress).await?;

        let page = fs::read_to_string(self.root.join("game/web/index.html"))
            .context("the game has no web/index.html")?;
        fs::write(
            made.join("index.html"),
            page.replace("{{name}}", &escape(&title)),
        )?;
        copy_folder(&self.root.join("game/assets"), &made.join("assets"))?;

        // The temporary folder can be on another disk, so the copy goes beside `out` first.
        let part = out.with_extension("part");
        let _ = fs::remove_dir_all(&part);
        let bytes = copy_folder(&made, &part)?;
        fs::rename(&part, out)?;
        let _ = fs::remove_dir_all(&made);
        Ok(bytes)
    }

    async fn tool(
        &self,
        program: &Path,
        args: &[&OsStr],
        progress: Progress<'_>,
    ) -> Result<(), Failure> {
        let run = Run {
            program: program.as_os_str(),
            args,
            env: &[],
            allow_gpu: false,
        };
        let output = self.run(&run, progress).await?;
        if output.success {
            return Ok(());
        }
        Err(Failure::Game {
            stage: Stage::WebBuild,
            output: output.report(),
        })
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Copies files and folders, and no links: a link could bring a file from outside the game into
/// the export. Returns the bytes copied.
fn copy_folder(from: &Path, to: &Path) -> Result<u64> {
    fs::create_dir_all(to)?;
    let mut bytes = 0;
    let entries = fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))?;
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        let to = to.join(entry.file_name());
        if kind.is_dir() {
            bytes += copy_folder(&entry.path(), &to)?;
        } else if kind.is_file() {
            bytes += fs::copy(entry.path(), &to)?;
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_copy_leaves_links_out() {
        let temp = tempfile::tempdir().unwrap();
        let from = temp.path().join("from");
        fs::create_dir_all(from.join("images")).unwrap();
        fs::write(from.join("images/a.png"), "abc").unwrap();
        fs::write(temp.path().join("secret"), "secret").unwrap();
        std::os::unix::fs::symlink(temp.path().join("secret"), from.join("link")).unwrap();

        let to = temp.path().join("to");
        assert_eq!(copy_folder(&from, &to).unwrap(), 3);
        assert!(to.join("images/a.png").is_file());
        assert!(!to.join("link").exists());
    }

    #[test]
    fn a_title_cannot_break_the_page() {
        assert_eq!(escape("</title><b>&"), "&lt;/title&gt;&lt;b&gt;&amp;");
    }
}
