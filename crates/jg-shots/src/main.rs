//! Starts the debug `jamgoblin` with the GPUI Kit driver on stdin and captures its window.
//!
//! Step 1 captures one window to `shots/<os>/window.png`. Fixtures and screens arrive in step 5.

use anyhow::{Context as _, Result, bail};
use std::io::{BufRead as _, BufReader, Lines, Write as _};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};

const OS: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(target_os = "windows") {
    "windows"
} else {
    "linux"
};

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let app = root
        .join("target/debug")
        .join(format!("jamgoblin{}", std::env::consts::EXE_SUFFIX));
    if !app.exists() {
        bail!(
            "{} not found; build it with `cargo build -p jg-app --features driver`",
            app.display()
        );
    }
    let out = root.join("shots").join(OS);
    std::fs::create_dir_all(&out)?;
    // A fresh home: the app keeps its settings there, and the service its socket and logs.
    let home = std::env::temp_dir().join(format!("jamgoblin-shots-{}", std::process::id()));
    let fake_claude = root.join("fixtures/_bin").join(if cfg!(windows) {
        "claude.cmd"
    } else {
        "claude"
    });
    let result = capture(&app, &home, &fake_claude, &out.join("window.png"));
    let _ = std::fs::remove_dir_all(&home);
    result
}

fn capture(app: &Path, home: &Path, fake_claude: &Path, png: &Path) -> Result<()> {
    let mut child = Command::new(app)
        .env("JAMGOBLIN_HOME", home)
        .env("JAMGOBLIN_CLAUDE_PATH", fake_claude)
        .env("JAMGOBLIN_PIN_CLOCK_MS", "60000")
        .env("GPUI_KIT_DRIVER", "stdin")
        .env("GPUI_KIT_DRIVER_SIZE", "1200x800")
        .env("JAMGOBLIN_AUDIO", "none")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting {}", app.display()))?;
    let mut stdin = child.stdin.take().context("app stdin")?;
    let mut replies = BufReader::new(child.stdout.take().context("app stdout")?).lines();

    let path = PathBuf::from(png);
    for command in [
        "appearance light".to_string(),
        "frame 3".to_string(),
        "wait 1500".to_string(),
        "frame 3".to_string(),
        format!("screenshot {}", quote(&path)),
    ] {
        writeln!(stdin, "{command}")?;
        stdin.flush()?;
        let reply = next_reply(&mut replies)?;
        if !reply.starts_with(r#"{"ok":true"#) {
            let _ = child.kill();
            bail!("window: `{command}` failed: {reply}");
        }
    }
    writeln!(stdin, "quit")?;
    drop(stdin);
    child.wait()?;
    println!("{}", path.display());
    Ok(())
}

// The driver's tokenizer treats a backslash inside quotes as an escape.
fn quote(path: &Path) -> String {
    let text = path
        .display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!("\"{text}\"")
}

// The driver answers each command with one JSON line; other stdout lines are app output.
fn next_reply(replies: &mut Lines<BufReader<ChildStdout>>) -> Result<String> {
    for line in replies {
        let line = line?;
        if line.starts_with('{') {
            return Ok(line);
        }
    }
    bail!("the app closed before it answered")
}
