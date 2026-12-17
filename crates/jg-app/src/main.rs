use std::path::PathBuf;
use std::time::Instant;

use clap::Parser;
use jg_app::AppConfig;
use jg_app::audio::AudioMode;

#[derive(Parser)]
#[command(name = "jamgoblin", version, about = "Jam Goblin")]
struct Args {
    /// Open this project at start.
    #[arg(long)]
    open: Option<PathBuf>,
    /// Connect to this socket path (macOS, Linux) or pipe name (Windows).
    #[arg(long)]
    socket: Option<String>,
}

fn main() {
    let started = Instant::now();
    // Read while the process has one thread: the local offset is not readable later on some systems.
    let local_offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let args = Args::parse();
    let audio = if std::env::var("JAMGOBLIN_AUDIO").is_ok_and(|value| value == "none") {
        AudioMode::Disabled
    } else {
        AudioMode::Output
    };
    jg_app::run(AppConfig {
        open: args.open,
        socket: args.socket,
        home: std::env::var_os("JAMGOBLIN_HOME").map(PathBuf::from),
        pin_clock_ms: std::env::var("JAMGOBLIN_PIN_CLOCK_MS")
            .ok()
            .and_then(|value| value.parse().ok()),
        audio,
        timing: std::env::var("JAMGOBLIN_TIMING")
            .is_ok_and(|value| value == "1")
            .then_some(started),
        local_offset,
    });
}
