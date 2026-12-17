//! The Claude Code check: finds `claude`, and reads its version.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use jg_protocol::PushEvent;
use tokio::process::Command;

const RUNTIME: &str = "claude-code";
const TIMEOUT: Duration = Duration::from_secs(2);

#[cfg(windows)]
const NAMES: &[&str] = &["claude.exe", "claude.cmd"];
#[cfg(not(windows))]
const NAMES: &[&str] = &["claude"];

/// `setting` is `JAMGOBLIN_CLAUDE_PATH`: the program file, or `none`. If unset, the service searches.
pub async fn check(setting: Option<OsString>) -> PushEvent {
    let program = match setting {
        Some(value) if value == "none" => None,
        Some(path) => Some(PathBuf::from(path)).filter(|path| path.is_file()),
        None => find(),
    };
    let version = match &program {
        Some(program) => version(program).await,
        None => None,
    };
    PushEvent::RuntimeStatus {
        runtime: RUNTIME.to_owned(),
        installed: program.is_some(),
        version,
    }
}

/// `PATH` first, then the install folders. An app started from the Finder or the Dock has no shell `PATH`.
fn find() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(install_folders())
        .flat_map(|folder| NAMES.iter().map(move |name| folder.join(name)))
        .find(|program| program.is_file())
}

/// From the Claude Code setup docs (checked 2026-12-17): the native installer uses `~/.local/bin`.
/// `~/.claude/local` is a legacy npm install. The npm and Homebrew folders are the tools' defaults.
#[cfg(not(windows))]
fn install_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        folders
            .extend([".local/bin", ".claude/local", ".npm-global/bin"].map(|dir| home.join(dir)));
    }
    folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    folders
}

#[cfg(windows)]
fn install_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        folders.push(profile.join(r".local\bin"));
    }
    if let Some(app_data) = std::env::var_os("APPDATA").map(PathBuf::from) {
        folders.push(app_data.join("npm"));
    }
    folders
}

/// Runs `<program> --version`. `None` if it fails, times out or prints no version.
async fn version(program: &Path) -> Option<String> {
    let run = Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(TIMEOUT, run).await.ok()?.ok()?;
    parse_version(&String::from_utf8_lossy(&output.stdout))
}

/// The first token like `2.1.348` in `2.1.348 (Claude Code)`.
fn parse_version(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .find(|token| {
            token.starts_with(|c: char| c.is_ascii_digit())
                && token.contains('.')
                && token
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn reads_the_version_token() {
        assert_eq!(
            parse_version("2.1.348 (Claude Code)\n").as_deref(),
            Some("2.1.348")
        );
        assert_eq!(
            parse_version("claude 2.0.1-beta\n").as_deref(),
            Some("2.0.1-beta")
        );
        assert_eq!(parse_version("no version here"), None);
        assert_eq!(parse_version(""), None);
    }
}
