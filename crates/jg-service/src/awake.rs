//! The Mac stays awake while a goblin works, only on the charger. A closed lid still lets it sleep.

use tokio::process::{Child, Command};

/// Until the child is dropped, or the service ends.
pub fn hold() -> Option<Child> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let held = Command::new("/usr/bin/caffeinate")
        // `-s` does nothing on the battery.
        .args(["-s", "-w", &std::process::id().to_string()])
        .kill_on_drop(true)
        .spawn();
    held.inspect_err(|error| tracing::warn!(%error, "the computer can sleep during the work"))
        .ok()
}
