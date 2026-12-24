//! Starts the debug `jamgoblin` with the GPUI Kit driver on stdin, visits every screen of every
//! fixture, and saves `shots/<os>/<fixture>/<screen>.png`.
//!
//! `jg-shots [--fixture <name>] [--compare]`. The app with no game is the pseudo-fixture
//! `first-run`. With `--compare`, each image is compared with `shots-baseline/macos/` and the
//! changed or new ones are listed in `shots/<os>/changed.txt`.

use anyhow::{Context as _, Result, bail};
use std::io::{BufRead as _, BufReader, Lines, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const OS: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(target_os = "windows") {
    "windows"
} else {
    "linux"
};

/// The sidebar screens, by their ids in design file 46.
const NAV: [&str; 6] = ["studio", "chat", "needs-you", "tasks", "assets", "rights"];
const DEPARTMENTS: [&str; 6] = ["producer", "art", "audio", "story", "code", "qa"];
const FIRST_RUN: &str = "first-run";
/// These runs are also shot in dark mode, into `<folder>-dark`.
const DARK: [&str; 6] = [
    "studio-busy",
    FIRST_RUN,
    "decision-waiting",
    "check-failed",
    "export-blocked",
    "review-findings",
];

/// A pixel differs when a channel moves by more than this.
const CHANNEL_TOLERANCE: u8 = 8;
/// An image has changed when more than 1 in this many of its pixels differ (0.1%).
const CHANGED_ONE_IN: usize = 1000;

/// One app start: an optional project, whether the agent tools are found, and the screens to capture.
struct Run {
    folder: String,
    dark: bool,
    open: Option<PathBuf>,
    tools_found: bool,
    screens: Vec<(String, Vec<String>)>,
}

fn main() -> Result<()> {
    let (only, compare) = parse_args()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let app = root
        .join("target/debug")
        .join(format!("jamgoblin{}", std::env::consts::EXE_SUFFIX));
    if !app.exists() {
        bail!(
            "{} not found; build it with `cargo build -p jg-service -p jg-app --features jg-app/driver`",
            app.display()
        );
    }
    let fake = |name: &str| {
        let suffix = if cfg!(windows) { ".cmd" } else { "" };
        root.join("fixtures/_bin").join(format!("{name}{suffix}"))
    };
    let (fake_claude, fake_codex) = (fake("claude"), fake("codex"));
    let runs = runs(&root, only.as_deref())?;
    let out = root.join("shots").join(OS);
    let mut cleared = Vec::new();
    let mut shots = Vec::new();
    let mut failures = Vec::new();
    for run in &runs {
        let folder = out.join(&run.folder);
        if !cleared.contains(&folder) {
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder)?;
            cleared.push(folder.clone());
        }
        let tools = if run.tools_found {
            [fake_claude.as_path(), fake_codex.as_path()]
        } else {
            [Path::new("none"); 2]
        };
        match capture(&app, run, tools, &folder) {
            Ok(done) => shots.extend(done.into_iter().map(|screen| (run.folder.clone(), screen))),
            Err(error) => failures.push(format!("{error:#}")),
        }
    }
    if compare {
        let changed = compare_all(&root.join("shots-baseline/macos"), &out, &shots)?;
        println!("{changed} of {} screens changed or are new", shots.len());
    }
    println!("{} screens in {}", shots.len(), out.display());
    if !failures.is_empty() {
        bail!("screens failed:\n{}", failures.join("\n"));
    }
    Ok(())
}

fn parse_args() -> Result<(Option<String>, bool)> {
    let mut only = None;
    let mut compare = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fixture" => only = Some(args.next().context("--fixture needs a name")?),
            "--compare" => compare = true,
            _ => bail!("usage: jg-shots [--fixture <name>] [--compare]"),
        }
    }
    Ok((only, compare))
}

fn runs(root: &Path, only: Option<&str>) -> Result<Vec<Run>> {
    let mut fixtures: Vec<String> = std::fs::read_dir(root.join("fixtures"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('_'))
        .collect();
    fixtures.sort();
    if let Some(only) = only
        && only != FIRST_RUN
        && !fixtures.iter().any(|name| name == only)
    {
        bail!("no fixture named {only}");
    }
    let mut runs: Vec<Run> = fixtures
        .into_iter()
        .filter(|name| only.is_none_or(|only| only == name))
        .map(|name| Run {
            open: Some(root.join("fixtures").join(&name)),
            tools_found: name != "cli-missing",
            screens: project_screens(),
            dark: false,
            folder: name,
        })
        .collect();
    if only.is_none_or(|only| only == FIRST_RUN) {
        let settings = vec!["click id:to-settings".to_owned()];
        for (screen, route, tools_found) in [
            (FIRST_RUN, Vec::new(), true),
            ("first-run-cli-missing", settings, false),
        ] {
            runs.push(Run {
                folder: FIRST_RUN.to_owned(),
                dark: false,
                open: None,
                tools_found,
                screens: vec![(screen.to_owned(), route)],
            });
        }
    }
    let dark: Vec<Run> = runs
        .iter()
        .filter(|run| DARK.contains(&run.folder.as_str()))
        .map(|run| Run {
            folder: format!("{}-dark", run.folder),
            dark: true,
            open: run.open.clone(),
            tools_found: run.tools_found,
            screens: run.screens.clone(),
        })
        .collect();
    runs.extend(dark);
    Ok(runs)
}

/// Each sidebar screen, then each department through its studio spot.
fn project_screens() -> Vec<(String, Vec<String>)> {
    let nav = NAV
        .iter()
        .map(|screen| ((*screen).to_owned(), vec![format!("click id:nav-{screen}")]));
    let departments = DEPARTMENTS.iter().map(|department| {
        (
            format!("department-{department}"),
            vec![
                "click id:nav-studio".to_owned(),
                format!("click id:spot-{department}"),
            ],
        )
    });
    // The last ones have no sidebar.
    let last = [
        ("play", ["nav-play"].as_slice()),
        ("parts", &["tab-parts"]),
        ("settings", &["play-settings"]),
        ("shelf", &["settings-back", "to-shelf"]),
        ("new-game", &["new-jar"]),
    ]
    .map(|(screen, ids)| {
        let clicks = ids.iter().map(|id| format!("click id:{id}"));
        (screen.to_owned(), clicks.collect())
    });
    nav.chain(departments).chain(last).collect()
}

struct Driver {
    child: Child,
    stdin: ChildStdin,
    replies: Lines<BufReader<ChildStdout>>,
}

impl Driver {
    fn send(&mut self, command: &str) -> Result<()> {
        writeln!(self.stdin, "{command}")?;
        self.stdin.flush()?;
        let reply = next_reply(&mut self.replies)?;
        if !reply.starts_with(r#"{"ok":true"#) {
            bail!("`{command}` failed: {reply}");
        }
        Ok(())
    }
}

/// Captures every screen of `run` and returns the screen ids saved.
/// `tools` holds the Claude Code and Codex program paths, or `none`.
fn capture(app: &Path, run: &Run, tools: [&Path; 2], folder: &Path) -> Result<Vec<String>> {
    // A fresh home for each run: the app keeps its settings there, and the service its socket,
    // token and logs. On Windows the pipe name comes from the home, so a run that reused a home
    // could reach the previous run's service while it waits for its idle exit.
    let home = std::env::temp_dir().join(format!(
        "jamgoblin-shots-{}-{}-{}",
        std::process::id(),
        run.folder,
        run.screens[0].0
    ));
    let mut command = Command::new(app);
    command
        .env("JAMGOBLIN_HOME", &home)
        .env("JAMGOBLIN_CLAUDE_PATH", tools[0])
        .env("JAMGOBLIN_CODEX_PATH", tools[1])
        .env("JAMGOBLIN_PIN_CLOCK_MS", "60000")
        // The service the app starts leaves soon after the app quits.
        .env("JAMGOBLIN_IDLE_EXIT_SECS", "1")
        .env("GPUI_KIT_DRIVER", "stdin")
        // Fits the CI runners' screens (macOS 1024x653, Windows 1024x720), so local and CI shots match.
        .env("GPUI_KIT_DRIVER_SIZE", "1000x640")
        .env("JAMGOBLIN_AUDIO", "none")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if let Some(open) = &run.open {
        command.arg("--open").arg(open);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("starting {}", app.display()))?;
    let stdin = child.stdin.take().context("app stdin")?;
    let replies = BufReader::new(child.stdout.take().context("app stdout")?).lines();
    let mut driver = Driver {
        child,
        stdin,
        replies,
    };
    let result = visit(&mut driver, run, folder);
    if result.is_ok() {
        let _ = writeln!(driver.stdin, "quit");
        let _ = driver.stdin.flush();
    } else {
        let _ = driver.child.kill();
    }
    let _ = driver.child.wait();
    let _ = std::fs::remove_dir_all(&home);
    result
}

fn visit(driver: &mut Driver, run: &Run, folder: &Path) -> Result<Vec<String>> {
    let appearance = if run.dark {
        "appearance dark"
    } else {
        "appearance light"
    };
    for command in [appearance, "frame 3", "wait 1500", "frame 3"] {
        driver
            .send(command)
            .with_context(|| format!("{}: start", run.folder))?;
    }
    let mut saved = Vec::new();
    for (screen, route) in &run.screens {
        let png = folder.join(format!("{screen}.png"));
        let steps = route
            .iter()
            .flat_map(|step| [step.clone(), "frame 3".to_owned()])
            .chain([
                "wait 500".to_owned(),
                "frame 3".to_owned(),
                // The driver keeps the pointer inside the window. This corner is empty padding.
                "move 2 2".to_owned(),
                "frame 3".to_owned(),
                format!("screenshot {}", quote(&png)),
            ]);
        for step in steps {
            driver
                .send(&step)
                .with_context(|| format!("{}/{screen}", run.folder))?;
        }
        println!("{}", png.display());
        saved.push(screen.clone());
    }
    Ok(saved)
}

/// Writes `changed.txt` and returns how many screens changed or are new.
fn compare_all(baseline: &Path, out: &Path, shots: &[(String, String)]) -> Result<usize> {
    let mut lines = Vec::new();
    for (folder, screen) in shots {
        let name = format!("{folder}/{screen}.png");
        let old = baseline.join(&name);
        let verdict = if !old.exists() {
            Some("new")
        } else if changed(&old, &out.join(&name))? {
            Some("changed")
        } else {
            None
        };
        if let Some(verdict) = verdict {
            lines.push(format!("{name} {verdict}\n"));
        }
    }
    std::fs::write(out.join("changed.txt"), lines.concat())?;
    Ok(lines.len())
}

fn changed(old: &Path, new: &Path) -> Result<bool> {
    let open = |path: &Path| {
        image::open(path)
            .with_context(|| format!("reading {}", path.display()))
            .map(|image| image.to_rgba8())
    };
    let (old, new) = (open(old)?, open(new)?);
    if old.dimensions() != new.dimensions() {
        return Ok(true);
    }
    let differ = old
        .pixels()
        .zip(new.pixels())
        .filter(|(a, b)| {
            a.0.iter()
                .zip(b.0.iter())
                .any(|(x, y)| x.abs_diff(*y) > CHANNEL_TOLERANCE)
        })
        .count();
    let total = old.as_raw().len() / 4;
    Ok(differ * CHANGED_ONE_IN > total)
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
