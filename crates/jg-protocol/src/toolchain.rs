//! The toolchain check and install: what the first-run and Settings screens show.

use serde::{Deserialize, Serialize};

/// The parts a game needs, in the order the screens list them. `Sandbox` is on Linux only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Git,
    /// The C linker and system libraries: the Command Line Tools on macOS, the Visual Studio
    /// Build Tools on Windows, and the system packages on Linux.
    Linker,
    /// Jam Goblin's own Rust, at the template's pinned version, with its components and targets.
    Rust,
    Sandbox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartState {
    Ready,
    Missing,
    /// Present, but not the pinned version, or a component is missing. "Install" fixes it.
    Outdated,
    /// Present, but it does not work. `detail` says why and what to do.
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartStatus {
    pub part: Part,
    pub state: PartState,
    pub version: Option<String>,
    pub detail: Option<String>,
}

/// One step of `InstallToolchain`. Each step is skipped when its part is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallStep {
    Linker,
    Download,
    Rust,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Running,
    Done,
    Failed { reason: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainStatus {
    pub parts: Vec<PartStatus>,
    /// True from `InstallToolchain` until the install ends.
    pub installing: bool,
    /// The command that installs the Linux packages, for systems where Jam Goblin cannot ask for
    /// the admin password. `None` on macOS and Windows.
    pub linux_packages_command: Option<String>,
    /// Bytes in Jam Goblin's Rust folders (the toolchain and the cargo cache).
    pub toolchain_bytes: u64,
    /// Bytes in the build folders of every game.
    pub builds_bytes: u64,
}

impl ToolchainStatus {
    pub fn get(&self, part: Part) -> Option<&PartStatus> {
        self.parts.iter().find(|status| status.part == part)
    }

    /// True when every part is ready.
    pub fn ready(&self) -> bool {
        !self.parts.is_empty()
            && self
                .parts
                .iter()
                .all(|status| status.state == PartState::Ready)
    }
}
