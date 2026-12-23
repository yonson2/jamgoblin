//! Seatbelt. The profile follows the rules tested on macOS 27.2 (docs/research/2026-12-21-m2-findings.md).
//! Paths go in as `-D` parameters, so no path is quoted inside the profile. In SBPL a later, more
//! specific rule wins over an earlier one.

use std::ffi::{CString, OsStr, OsString};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tokio::process::Command;

use crate::{SandboxSpec, Status};

/// Only this file, never a `sandbox-exec` found on `PATH`.
const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

pub fn command(spec: &SandboxSpec, program: &OsStr, args: &[&OsStr]) -> Command {
    let (profile, params) = profile(spec);
    let mut command = Command::new(SANDBOX_EXEC);
    command.arg("-p").arg(profile);
    for (key, path) in params {
        let mut define = OsString::from(format!("-D{key}="));
        define.push(path.as_os_str());
        command.arg(define);
    }
    command.arg("--").arg(program).args(args);
    command
}

/// The profile text and its parameters.
pub fn profile(spec: &SandboxSpec) -> (String, Vec<(String, PathBuf)>) {
    let mut params = Vec::new();
    let mut add = |prefix: &str, paths: &[PathBuf]| -> Vec<String> {
        paths
            .iter()
            .filter_map(|path| real_path(path))
            .enumerate()
            .map(|(index, path)| {
                let key = format!("{prefix}{index}");
                params.push((key.clone(), path));
                key
            })
            .collect()
    };
    let writable = add("W", &spec.writable);
    let read_only = add("R", &spec.read_only);
    let denied = add("D", &spec.denied);

    let mut text = String::from("(version 1)\n(allow default)\n(deny file-write*)\n");
    text.push_str("(allow file-write* (literal \"/dev/null\"))\n");
    for key in &writable {
        let _ = writeln!(text, "(allow file-write* (subpath (param \"{key}\")))");
    }
    for key in &read_only {
        let _ = writeln!(text, "(deny file-write* (subpath (param \"{key}\")))");
    }
    for key in &denied {
        let _ = writeln!(
            text,
            "(deny file-read* file-write* (subpath (param \"{key}\")))"
        );
        let _ = writeln!(
            text,
            "(deny network-outbound (remote unix-socket (subpath (param \"{key}\"))))"
        );
    }
    if !spec.allow_network {
        text.push_str("(deny network*)\n");
    }
    params.push(("MARKER".to_owned(), marker_path(&spec.marker)));
    text.push_str("(deny file-read* (literal (param \"MARKER\")))\n");
    text.push_str("(deny signal)\n(allow signal (target same-sandbox))\n");
    text.push_str("(deny process-info*)\n(allow process-info* (target same-sandbox))\n");
    (text, params)
}

/// Seatbelt matches real paths: `/tmp` is `/private/tmp`. A missing path gives `None`.
fn real_path(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok()
}

/// The marker may not exist yet, so only its folder is resolved.
fn marker_path(marker: &Path) -> PathBuf {
    match (marker.parent().and_then(real_path), marker.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => marker.to_path_buf(),
    }
}

pub async fn check() -> Status {
    let output = Command::new(SANDBOX_EXEC)
        .args(["-p", "(version 1)(allow default)", "/usr/bin/true"])
        .output()
        .await;
    match output {
        Ok(output) if output.status.success() => Status::Ready,
        Ok(output) => Status::Blocked {
            detail: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        },
        Err(error) => Status::Blocked {
            detail: error.to_string(),
        },
    }
}

type SandboxCheck =
    unsafe extern "C" fn(libc::pid_t, *const libc::c_char, libc::c_int, ...) -> libc::c_int;

const SANDBOX_FILTER_PATH: libc::c_int = 1;

/// `sandbox_check` from `libsystem_sandbox`, a private interface, found at run time. `None` when
/// a macOS release removes it.
fn sandbox_check() -> Option<SandboxCheck> {
    let name = c"sandbox_check";
    #[allow(unsafe_code)]
    // SAFETY: `dlsym` with `RTLD_DEFAULT` and a valid C string only looks the symbol up.
    let symbol = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    if symbol.is_null() {
        return None;
    }
    #[allow(unsafe_code)]
    // SAFETY: the symbol is `int sandbox_check(pid_t, const char *, int type, ...)` (tested on
    // macOS 27.2 and 27.3; research notes).
    Some(unsafe { std::mem::transmute::<*mut libc::c_void, SandboxCheck>(symbol) })
}

/// The file next to the marker that the run's profile allows. Many sandboxes deny every path by
/// default, so they deny the marker too; only the run's profile denies the marker and allows this.
fn control_path(marker: &Path) -> PathBuf {
    let mut name = marker.file_name().unwrap_or_default().to_os_string();
    name.push(".control");
    marker.with_file_name(name)
}

/// `sandbox_check` reports a missing file as denied for every process, so both files must exist
/// while the run lives.
pub fn create_markers(marker: &Path) -> io::Result<()> {
    fs::write(marker, "")?;
    fs::write(control_path(marker), "")
}

pub fn remove_markers(marker: &Path) {
    let _ = fs::remove_file(control_path(marker));
    let _ = fs::remove_file(marker);
}

/// This user's processes whose sandbox denies reading the marker and allows its control file: the
/// run's. Empty when the check does not answer as tested.
fn run_pids(marker: &Path) -> Vec<libc::pid_t> {
    let Some(check) = sandbox_check() else {
        tracing::warn!("sandbox_check is missing; only the process group was stopped");
        return Vec::new();
    };
    let marker = marker_path(marker);
    let control = control_path(&marker);
    if !marker.is_file() || !control.is_file() {
        tracing::warn!("the run's marker files are missing; only the process group was stopped");
        return Vec::new();
    }
    let (Ok(marker), Ok(control)) = (c_path(&marker), c_path(&control)) else {
        return Vec::new();
    };
    let denied = |pid: libc::pid_t, path: &CString| {
        #[allow(unsafe_code)]
        // SAFETY: both strings are valid C strings that live across the call; the filter type
        // `SANDBOX_FILTER_PATH` takes one `const char *` argument.
        unsafe {
            check(
                pid,
                c"file-read-data".as_ptr(),
                SANDBOX_FILTER_PATH,
                path.as_ptr(),
            )
        }
    };
    let Ok(me) = libc::pid_t::try_from(std::process::id()) else {
        return Vec::new();
    };
    // The service has no sandbox, so it must read both files. Any other answer means the check
    // changed, and then no process is stopped.
    if denied(me, &marker) != 0 || denied(me, &control) != 0 {
        tracing::warn!(
            "sandbox_check does not answer as tested; only the process group was stopped"
        );
        return Vec::new();
    }
    user_pids()
        .into_iter()
        .filter_map(|pid| libc::pid_t::try_from(pid).ok())
        .filter(|&pid| pid != me && denied(pid, &marker) == 1 && denied(pid, &control) == 0)
        .collect()
}

fn c_path(path: &Path) -> Result<CString, std::ffi::NulError> {
    CString::new(path.as_os_str().as_encoded_bytes())
}

/// Kills the run's processes that left its process group.
pub fn reap(marker: &Path) {
    for pid in run_pids(marker) {
        tracing::info!(pid, "stopping a process left by the run");
        #[allow(unsafe_code)]
        // SAFETY: `kill` has no memory effects.
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }
}

/// The ids of this user's processes, from `ps`.
fn user_pids() -> Vec<u32> {
    #[allow(unsafe_code)]
    // SAFETY: `getuid` cannot fail and has no memory effects.
    let uid = unsafe { libc::getuid() };
    let Ok(output) = std::process::Command::new("/bin/ps")
        .args(["-U", &uid.to_string(), "-o", "pid="])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finds only the run's process, and kills nothing.
    #[tokio::test(flavor = "current_thread")]
    async fn only_the_run_is_found() {
        if check().await != Status::Ready {
            eprintln!("skipped: sandbox-exec does not work here");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("run-1");
        let other = dir.path().join("run-2");
        assert_eq!(
            run_pids(&marker),
            Vec::<libc::pid_t>::new(),
            "missing marker files"
        );
        create_markers(&marker).unwrap();
        create_markers(&other).unwrap();
        let spec = SandboxSpec {
            marker: marker.clone(),
            ..SandboxSpec::default()
        };
        let mut child = command(&spec, OsStr::new("/bin/sleep"), &[OsStr::new("30")])
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let pid = libc::pid_t::try_from(child.id().unwrap()).unwrap();
        assert_eq!(run_pids(&marker), vec![pid]);
        assert_eq!(run_pids(&other), Vec::<libc::pid_t>::new());
        child.start_kill().unwrap();
        child.wait().await.unwrap();
    }
}
