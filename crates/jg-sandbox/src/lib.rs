//! The run sandbox. Every process of a run starts inside it: Seatbelt (`sandbox-exec`) on macOS,
//! bubblewrap on Linux. Windows has no sandbox: a job object only ends the whole process tree.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;

use tokio::process::{Child, Command};

/// The variables that a run gets from the service. Everything else in the service's environment
/// stays out: a token there is not for the game or an agent.
pub const ENVIRONMENT: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LANG",
    "LC_ALL",
    // The user's proxy and certificates, for cargo's downloads.
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    // Linux: the Vulkan driver, for the screenshot.
    "VK_DRIVER_FILES",
    "VK_ICD_FILENAMES",
    "XDG_RUNTIME_DIR",
    // macOS: another Xcode.
    "DEVELOPER_DIR",
    // Windows: what the MSVC tools and the system libraries need.
    "APPDATA",
    "COMSPEC",
    "LOCALAPPDATA",
    "NUMBER_OF_PROCESSORS",
    "OS",
    "PATHEXT",
    "PROCESSOR_ARCHITECTURE",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "SYSTEMDRIVE",
    "SYSTEMROOT",
    "USERPROFILE",
    "WINDIR",
];

/// What one run may touch. Every path is absolute; missing paths are left out.
#[derive(Clone, Debug, Default)]
pub struct SandboxSpec {
    /// The work folder, the run's temp folder, the tool home, the build folder and the cargo cache.
    pub writable: Vec<PathBuf>,
    /// Inside `writable` but never written: the worktree's `.git` file and the main `.git` folder.
    pub read_only: Vec<PathBuf>,
    /// Never read: the secret paths, Jam Goblin's run and config folders.
    pub denied: Vec<PathBuf>,
    /// macOS: a file path that only this run's profile names, so the reaper can find the run's
    /// processes. [`RunChild::spawn`] creates it and a `.control` file next to it, and
    /// [`RunChild::end`] removes both. Its folder must exist and be outside every `denied` path.
    pub marker: PathBuf,
    /// Linux: `/dev/dri` for the game's screenshot. macOS always allows the GPU.
    pub allow_gpu: bool,
    /// The game on the stage needs no network, so it gets none.
    pub allow_network: bool,
}

/// Whether the run sandbox works on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Ready,
    /// Windows: agents run without a sandbox (design, accepted risk).
    NotSandboxed,
    /// Linux: `bwrap` is not installed.
    Missing,
    /// The sandbox tool fails. On Ubuntu 24.04 and later, `AppArmor` blocks it until a profile for
    /// `bwrap` is installed. `detail` is the tool's error output.
    Blocked {
        detail: String,
    },
}

/// `program` with `args`, wrapped so that it starts inside the run sandbox. Set the folder, the
/// environment and the standard streams on the result, then start it with [`RunChild::spawn`].
pub fn command(spec: &SandboxSpec, program: impl AsRef<OsStr>, args: &[&OsStr]) -> Command {
    #[cfg(target_os = "macos")]
    return macos::command(spec, program.as_ref(), args);
    #[cfg(target_os = "linux")]
    return linux::command(spec, program.as_ref(), args);
    #[cfg(windows)]
    {
        let _ = spec;
        let mut command = Command::new(program);
        command.args(args);
        command
    }
}

#[cfg_attr(windows, allow(clippy::unused_async))]
pub async fn check() -> Status {
    #[cfg(target_os = "macos")]
    return macos::check().await;
    #[cfg(target_os = "linux")]
    return linux::check().await;
    #[cfg(windows)]
    Status::NotSandboxed
}

/// A started run. [`RunChild::end`] stops it and every process it started.
pub struct RunChild {
    pub child: Child,
    #[cfg(unix)]
    group: u32,
    #[cfg(target_os = "macos")]
    marker: PathBuf,
    #[cfg(windows)]
    _job: windows::Job,
}

impl RunChild {
    /// Starts `command` from [`command`] in its own process group (Unix) or job object (Windows).
    pub fn spawn(spec: &SandboxSpec, mut command: Command) -> io::Result<Self> {
        #[cfg(unix)]
        command.process_group(0);
        command.kill_on_drop(true);
        #[cfg(target_os = "macos")]
        macos::create_markers(&spec.marker)?;
        let child = command.spawn()?;
        #[cfg(unix)]
        let group = child.id().unwrap_or_default();
        #[cfg(windows)]
        let job = windows::Job::new()?.with(&child)?;
        #[cfg(not(target_os = "macos"))]
        let _ = spec;
        Ok(Self {
            child,
            #[cfg(unix)]
            group,
            #[cfg(target_os = "macos")]
            marker: spec.marker.clone(),
            #[cfg(windows)]
            _job: job,
        })
    }

    /// Stops the run's first process if it still runs, waits for it, and then stops what is left:
    /// on Linux the process namespace ends with bubblewrap; on macOS the reaper finds the processes
    /// by the marker; on Windows closing the job object ends the tree.
    pub async fn end(mut self) {
        let _ = self.child.start_kill();
        #[cfg(unix)]
        kill_group(self.group);
        let _ = self.child.wait().await;
        #[cfg(target_os = "macos")]
        {
            macos::reap(&self.marker);
            macos::remove_markers(&self.marker);
        }
    }
}

/// A run that is dropped without [`RunChild::end`] still loses its process group.
#[cfg(unix)]
impl Drop for RunChild {
    fn drop(&mut self) {
        if self.child.id().is_some() {
            kill_group(self.group);
        }
    }
}

#[cfg(unix)]
fn kill_group(group: u32) {
    let Ok(group) = libc::pid_t::try_from(group) else {
        return;
    };
    if group <= 1 {
        return;
    }
    #[allow(unsafe_code)]
    // SAFETY: `kill` has no memory effects; a negative pid names the process group.
    unsafe {
        libc::kill(-group, libc::SIGKILL);
    }
}
