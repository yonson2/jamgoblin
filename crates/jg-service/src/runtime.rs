//! The agent tool checks: finds `claude` and `codex`, and reads their versions.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use jg_protocol::PushEvent;
use tokio::process::Command;

const TIMEOUT: Duration = Duration::from_secs(2);

/// One agent CLI: its runtime id, its program names, and its install folders as
/// (environment variable, folder inside it).
pub struct Runtime {
    pub id: &'static str,
    names: &'static [&'static str],
    folders: &'static [(&'static str, &'static str)],
}

/// From the Claude Code setup docs (checked 2026-12-17): the native installer uses `~/.local/bin`.
/// `~/.claude/local` is a legacy npm install.
#[cfg(not(windows))]
pub const CLAUDE_CODE: Runtime = Runtime {
    id: jg_drivers::CLAUDE_CODE,
    names: &["claude"],
    folders: &[
        ("HOME", ".local/bin"),
        ("HOME", ".claude/local"),
        ("HOME", ".npm-global/bin"),
    ],
};
#[cfg(windows)]
pub const CLAUDE_CODE: Runtime = Runtime {
    id: jg_drivers::CLAUDE_CODE,
    names: &["claude.exe", "claude.cmd"],
    folders: &[("USERPROFILE", r".local\bin"), ("APPDATA", "npm")],
};

/// From the Codex install scripts (checked 2026-12-17): `install.sh` uses `~/.local/bin`, and
/// `install.ps1` uses `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`.
#[cfg(not(windows))]
pub const CODEX: Runtime = Runtime {
    id: jg_drivers::CODEX,
    names: &["codex"],
    folders: &[("HOME", ".local/bin"), ("HOME", ".npm-global/bin")],
};
#[cfg(windows)]
pub const CODEX: Runtime = Runtime {
    id: jg_drivers::CODEX,
    names: &["codex.exe", "codex.cmd"],
    folders: &[
        ("LOCALAPPDATA", r"Programs\OpenAI\Codex\bin"),
        ("APPDATA", "npm"),
    ],
};

/// The npm and Homebrew folders are the tools' defaults.
#[cfg(not(windows))]
const SHARED_FOLDERS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin"];
#[cfg(windows)]
const SHARED_FOLDERS: &[&str] = &[];

/// What the check found.
#[derive(Clone, Debug)]
pub struct Found {
    pub runtime: &'static str,
    pub program: Option<PathBuf>,
    pub version: Option<String>,
}

impl Found {
    pub fn push(&self) -> PushEvent {
        PushEvent::RuntimeStatus {
            runtime: self.runtime.to_owned(),
            installed: self.program.is_some(),
            version: self.version.clone(),
        }
    }
}

/// `setting` is `JAMGOBLIN_CLAUDE_PATH` or `JAMGOBLIN_CODEX_PATH`: the program file, or `none`.
/// If unset, the service searches.
pub async fn check(runtime: &Runtime, setting: Option<OsString>) -> Found {
    let program = match setting {
        Some(value) if value == "none" => None,
        Some(path) => Some(PathBuf::from(path)).filter(|path| path.is_file()),
        None => find(runtime),
    };
    let version = match &program {
        Some(program) => version(program).await,
        None => None,
    };
    Found {
        runtime: runtime.id,
        program,
        version,
    }
}

/// `PATH` first, then the install folders. An app started from the Finder or the Dock has no shell `PATH`.
fn find(runtime: &Runtime) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installs = runtime.folders.iter().filter_map(|(variable, folder)| {
        std::env::var_os(variable).map(|base| PathBuf::from(base).join(folder))
    });
    std::env::split_paths(&path)
        .chain(installs)
        .chain(SHARED_FOLDERS.iter().map(PathBuf::from))
        .flat_map(|folder| runtime.names.iter().map(move |name| folder.join(name)))
        .find(|program| program.is_file())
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

/// The first token like `2.1.348` in `2.1.348 (Claude Code)` or `0.178.0` in `codex-cli 0.178.0`.
pub(crate) fn parse_version(output: &str) -> Option<String> {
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
        assert_eq!(
            parse_version("codex-cli 0.178.0\n").as_deref(),
            Some("0.178.0")
        );
        assert_eq!(parse_version("no version here"), None);
        assert_eq!(parse_version(""), None);
    }
}
