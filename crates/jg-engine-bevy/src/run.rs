//! Runs one command in the run sandbox and collects its output.

use std::ffi::OsStr;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use jg_sandbox::RunChild;
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::sync::mpsc;

use crate::{Engine, Progress};

/// A first build takes minutes. A game that hangs must still end.
const TIMEOUT_MINUTES: u64 = 30;
/// The lines of a failed command that go to the agent and the director.
const REPORT_LINES: usize = 200;

/// Everything else in the service's environment stays out: a token there is not for the game.
const ENVIRONMENT: &[&str] = &[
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

pub struct Output {
    pub success: bool,
    pub lines: Vec<String>,
}

impl Output {
    /// The first lines that say something: no cargo progress and no passed tests.
    pub fn report(&self) -> String {
        let lines: Vec<&str> = self
            .lines
            .iter()
            .map(String::as_str)
            .filter(|line| !is_noise(line))
            .collect();
        let mut text = lines[..lines.len().min(REPORT_LINES)].join("\n");
        if lines.len() > REPORT_LINES {
            text.push_str("\n(more lines were left out)");
        }
        text
    }
}

fn is_noise(line: &str) -> bool {
    let progress = [
        "Adding ",
        "Blocking ",
        "Checking ",
        "Compiling ",
        "Downloaded ",
        "Downloading ",
        "Fresh ",
        "Locking ",
        "Updating ",
    ];
    let trimmed = line.trim_start();
    (trimmed.len() < line.len() && progress.iter().any(|word| trimmed.starts_with(word)))
        || (line.starts_with("test ") && line.ends_with(" ... ok"))
}

pub struct Run<'a> {
    pub program: &'a OsStr,
    pub args: &'a [&'a OsStr],
    pub env: &'a [(&'a str, &'a OsStr)],
    pub allow_gpu: bool,
}

impl Engine {
    /// `cargo` in the game's folder.
    pub(crate) async fn cargo(
        &self,
        args: &[&str],
        env: &[(&str, &OsStr)],
        allow_gpu: bool,
        progress: Progress<'_>,
    ) -> Result<Output> {
        let exe = if cfg!(windows) { "cargo.exe" } else { "cargo" };
        let cargo = self.tools.cargo_home.join("bin").join(exe);
        let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        let run = Run {
            program: cargo.as_os_str(),
            args: &args,
            env,
            allow_gpu,
        };
        self.run(&run, progress).await
    }

    pub(crate) async fn run(&self, run: &Run<'_>, progress: Progress<'_>) -> Result<Output> {
        tokio::fs::create_dir_all(&self.build).await?;
        let spec = self.sandbox(run.allow_gpu);
        let mut command = jg_sandbox::command(&spec, run.program, run.args);
        command.env_clear();
        for name in ENVIRONMENT {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command
            .env("RUSTUP_HOME", &self.tools.rustup_home)
            .env("CARGO_HOME", &self.tools.cargo_home)
            .env("CARGO_TARGET_DIR", &self.build)
            .env("CARGO_TERM_COLOR", "never")
            .env("TMPDIR", &self.temp)
            .env("TEMP", &self.temp)
            .env("TMP", &self.temp)
            .envs(run.env.iter().copied())
            .current_dir(self.root.join("game"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = RunChild::spawn(&spec, command)
            .with_context(|| format!("cannot start {}", run.program.display()))?;
        let (sender, mut receiver) = mpsc::unbounded_channel();
        if let Some(stdout) = child.child.stdout.take() {
            tokio::spawn(forward(stdout, sender.clone()));
        }
        if let Some(stderr) = child.child.stderr.take() {
            tokio::spawn(forward(stderr, sender.clone()));
        }
        drop(sender);

        let mut lines = Vec::new();
        let mut keep = |line: String| {
            progress(&line);
            lines.push(line);
        };
        let timeout = tokio::time::sleep(Duration::from_mins(TIMEOUT_MINUTES));
        tokio::pin!(timeout);
        let status: Option<std::io::Result<ExitStatus>> = loop {
            tokio::select! {
                Some(line) = receiver.recv() => keep(line),
                status = child.child.wait() => break Some(status),
                () = &mut timeout => break None,
            }
        };
        // It also ends what the command left running, so both streams close.
        child.end().await;
        while let Some(line) = receiver.recv().await {
            keep(line);
        }
        let Some(status) = status else {
            bail!(
                "{} did not end within {TIMEOUT_MINUTES} minutes",
                run.program.display()
            );
        };
        Ok(Output {
            success: status?.success(),
            lines,
        })
    }
}

async fn forward(stream: impl AsyncRead + Unpin, lines: mpsc::UnboundedSender<String>) {
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    while reader
        .read_until(b'\n', &mut bytes)
        .await
        .is_ok_and(|read| read > 0)
    {
        let line = String::from_utf8_lossy(&bytes);
        if lines.send(line.trim_end().to_owned()).is_err() {
            return;
        }
        bytes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_leaves_out_progress_and_passed_tests() {
        let mut lines: Vec<String> = [
            "   Compiling game v0.1.0",
            "test canvas::tests::fits ... ok",
            "test rng::tests::draws ... FAILED",
            "Compiling is a word in this message",
        ]
        .map(str::to_owned)
        .to_vec();
        let output = |lines| Output {
            success: false,
            lines,
        };
        assert_eq!(
            output(lines.clone()).report(),
            "test rng::tests::draws ... FAILED\nCompiling is a word in this message"
        );
        lines.extend((0..REPORT_LINES).map(|n| n.to_string()));
        let report = output(lines).report();
        assert_eq!(report.lines().count(), REPORT_LINES + 1);
        assert!(report.ends_with("(more lines were left out)"));
    }
}
