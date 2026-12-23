//! bubblewrap. The whole file system is read-only, then the writable paths are bound back, and the
//! denied paths are hidden. A new process namespace ends every process when the run ends.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use tokio::process::Command;

use crate::{SandboxSpec, Status};

const BWRAP: &str = "bwrap";

/// The flags that every run uses, after the mounts.
const ISOLATION: &[&str] = &[
    "--proc",
    "/proc",
    "--unshare-user",
    "--unshare-pid",
    "--die-with-parent",
    "--new-session",
    "--disable-userns",
];

pub fn command(spec: &SandboxSpec, program: &OsStr, args: &[&OsStr]) -> Command {
    let mut command = Command::new(BWRAP);
    command
        .args(bwrap_args(spec))
        .arg("--")
        .arg(program)
        .args(args);
    command
}

/// The arguments before `--`. Later mounts cover earlier ones, so the order matters.
pub fn bwrap_args(spec: &SandboxSpec) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["--ro-bind".into(), "/".into(), "/".into()];
    args.extend(["--dev".into(), "/dev".into()]);
    if spec.allow_gpu && Path::new("/dev/dri").exists() {
        args.extend(["--dev-bind".into(), "/dev/dri".into(), "/dev/dri".into()]);
    }
    let mut mount = |flag: &str, path: &Path| {
        args.extend([flag.into(), path.into(), path.into()]);
    };
    for path in spec.writable.iter().filter(|path| path.exists()) {
        mount("--bind", path);
    }
    for path in spec.read_only.iter().filter(|path| path.exists()) {
        mount("--ro-bind", path);
    }
    for path in &spec.denied {
        if path.is_dir() {
            args.extend(["--tmpfs".into(), path.into()]);
        } else if path.exists() {
            args.extend(["--ro-bind".into(), "/dev/null".into(), path.into()]);
        }
    }
    args.extend(ISOLATION.iter().map(OsString::from));
    if !spec.allow_network {
        args.push("--unshare-net".into());
    }
    args
}

pub async fn check() -> Status {
    let output = Command::new(BWRAP)
        .args(["--ro-bind", "/", "/", "--dev", "/dev"])
        .args(ISOLATION)
        .args(["--", "true"])
        .output()
        .await;
    match output {
        Ok(output) if output.status.success() => Status::Ready,
        Ok(output) => Status::Blocked {
            detail: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Status::Missing,
        Err(error) => Status::Blocked {
            detail: error.to_string(),
        },
    }
}
