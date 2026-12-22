//! What no process in a run sandbox can read (design, "Secret paths"). A path that does not exist
//! is left out by the sandbox.

use std::path::PathBuf;

use jg_protocol::paths::Folders;

use crate::agents::codex_home;

const HOME: &[&str] = &[
    // Logins.
    ".ssh",
    ".gnupg",
    ".git-credentials",
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".cargo/credentials.toml",
    ".codex/auth.json",
    ".config/gh",
    ".config/git/credentials",
    ".config/gcloud",
    ".config/op",
    ".password-store",
    ".local/share/keyrings",
    // Browsers and mail.
    ".mozilla",
    ".thunderbird",
    ".config/google-chrome",
    ".config/chromium",
    ".config/BraveSoftware",
    ".config/microsoft-edge",
];

#[cfg(target_os = "macos")]
const HOME_MACOS: &[&str] = &[
    "Library/Application Support/1Password",
    "Library/Application Support/Bitwarden",
    "Library/Application Support/Arc",
    "Library/Application Support/BraveSoftware",
    "Library/Application Support/Chromium",
    "Library/Application Support/Firefox",
    "Library/Application Support/Google",
    "Library/Application Support/Microsoft Edge",
    "Library/Application Support/zen",
    "Library/Cookies",
    "Library/Group Containers",
    "Library/Mail",
    "Library/Messages",
    "Library/Safari",
    // macOS guards these with a privacy prompt, so an unattended run would show it.
    "Desktop",
    "Documents",
    "Downloads",
    "Pictures/Photos Library.photoslibrary",
];

pub fn list(folders: &Folders) -> Vec<PathBuf> {
    // The director token is in one of the first two. Only a Codex session gets the Codex home.
    let mut paths = vec![
        folders.runtime.clone(),
        folders.config.clone(),
        codex_home(&folders.data),
    ];
    if let Some(home) = std::env::home_dir() {
        paths.extend(HOME.iter().map(|path| home.join(path)));
        #[cfg(target_os = "macos")]
        paths.extend(HOME_MACOS.iter().map(|path| home.join(path)));
    }
    paths
}
