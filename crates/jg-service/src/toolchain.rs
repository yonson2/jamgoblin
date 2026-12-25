//! The toolchain: checks git, the linker, Jam Goblin's own Rust and (on Linux) the run sandbox,
//! and installs what is missing. The install runs outside the run sandbox: it is the service's
//! own work, not an agent's.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use jg_domain::common::ContentHash;
use jg_engine_bevy::{BINARYEN_VERSION, RUST_VERSION, Tools, WASM_BINDGEN_VERSION};
use jg_protocol::toolchain::{
    InstallStep, Part, PartState, PartStatus, StepState, ToolchainStatus,
};
use jg_protocol::{PushEvent, ReplyBody, ReplyResult};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::broadcast;

use crate::projects::rejected;
use crate::runtime::parse_version;

const RUSTUP_VERSION: &str = "1.29.4";
const WASM_STD: &str = "rust-std-wasm32-unknown-unknown";
const TIMEOUT: Duration = Duration::from_secs(20);

/// SHA-256 of `rustup-init` 1.29.4 for each host, from
/// `static.rust-lang.org/rustup/archive/1.29.4/<host>/rustup-init[.exe].sha256` (2026-12-22).
const RUSTUP_SHA256: &[(&str, &str)] = &[
    (
        "aarch64-apple-darwin",
        "217d1f3386b158fa54c14e234bf59b060abfb955d511e2603e94ace0467796f8",
    ),
    (
        "x86_64-apple-darwin",
        "f97e49b1b02ec47930267463c8f1167971e1cef8b664ef98eabb891cdd420d40",
    ),
    (
        "x86_64-unknown-linux-gnu",
        "dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13",
    ),
    (
        "aarch64-unknown-linux-gnu",
        "62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125",
    ),
    (
        "x86_64-pc-windows-msvc",
        "0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b",
    ),
    (
        "aarch64-pc-windows-msvc",
        "0d1c9c7694cc96d5d578fbc014b0dad3ee9672759a8647e2db36198ba9fa8297",
    ),
];

/// The archive names and SHA-256 of `wasm-bindgen` 0.2.130 and binaryen 134.a for each host, from
/// their GitHub releases (2026-12-22). wasm-bindgen has no build for Windows on ARM: the `x86_64`
/// one runs there.
const WEB_TOOLS: &[(&str, [(&str, &str); 2])] = &[
    (
        "aarch64-apple-darwin",
        [
            (
                "aarch64-apple-darwin",
                "b90ddb9357f584b1af897d58ad77e4cce2b48fc17e2a967bc249a87f72809444",
            ),
            (
                "arm64-macos",
                "59b85a599916ea2956cf2cd83d7daf26911b3aa695c2102bb1daf39b818d732c",
            ),
        ],
    ),
    (
        "x86_64-apple-darwin",
        [
            (
                "x86_64-apple-darwin",
                "eb209c115b7cb95832423c1aa3f4d06d6c53f63ef74fc4b6fb79ef0b2eea5f10",
            ),
            (
                "x86_64-macos",
                "d79456af91d338282f04bce729445c84da569442b91fb1f0eab2c94175ed99ac",
            ),
        ],
    ),
    (
        "x86_64-unknown-linux-gnu",
        [
            (
                "x86_64-unknown-linux-musl",
                "9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f",
            ),
            (
                "x86_64-linux",
                "1d36402f83ccef82f7d53ed5cc4a1f55b73b4e9e141e469397cdcdc33d46f6dd",
            ),
        ],
    ),
    (
        "aarch64-unknown-linux-gnu",
        [
            (
                "aarch64-unknown-linux-musl",
                "99ffc93ce80081b91632e2b539b782821a8f3439ab0fddc645287462b2f55d3d",
            ),
            (
                "aarch64-linux",
                "9dee1c7735f4aaff2a18bd62b6087147f49dff66e709de436ffa7560a208c4df",
            ),
        ],
    ),
    (
        "x86_64-pc-windows-msvc",
        [
            (
                "x86_64-pc-windows-msvc",
                "844d23f1b56097549b936dd2e0d561fadebc1e8c9e985d5068b6b919654104ad",
            ),
            (
                "x86_64-windows",
                "ef0abc38c2ff255e767709ee8796597bfb728f3eb5715eed9041b6398ac7ed16",
            ),
        ],
    ),
    (
        "aarch64-pc-windows-msvc",
        [
            (
                "x86_64-pc-windows-msvc",
                "844d23f1b56097549b936dd2e0d561fadebc1e8c9e985d5068b6b919654104ad",
            ),
            (
                "arm64-windows",
                "f623aa770cf721a94c1894ba1f856585551a3187425151ffbefd4faea9e0d5f1",
            ),
        ],
    ),
];

const HOST: &str = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "aarch64-apple-darwin"
} else if cfg!(target_os = "macos") {
    "x86_64-apple-darwin"
} else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
    "aarch64-pc-windows-msvc"
} else if cfg!(target_os = "windows") {
    "x86_64-pc-windows-msvc"
} else if cfg!(target_arch = "aarch64") {
    "aarch64-unknown-linux-gnu"
} else {
    "x86_64-unknown-linux-gnu"
};

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

/// Jam Goblin's own Rust folders, never the user's `~/.rustup` or `~/.cargo`.
pub struct Paths {
    root: PathBuf,
    /// One build folder per game (Q17).
    builds: PathBuf,
    pub rustup_home: PathBuf,
    /// The cargo cache, shared by every game (Q17).
    pub cargo_home: PathBuf,
    downloads: PathBuf,
}

impl Paths {
    pub fn new(data: &Path) -> Self {
        let root = data.join("toolchain");
        Self {
            builds: data.join("builds"),
            rustup_home: root.join("rustup"),
            cargo_home: root.join("cargo"),
            downloads: root.join("downloads"),
            root,
        }
    }

    fn rustup(&self) -> PathBuf {
        self.cargo_home.join("bin").join(format!("rustup{EXE}"))
    }

    /// A command with only Jam Goblin's Rust settings: the user's `RUSTUP_*`, `CARGO*` and
    /// `RUSTC*` variables are removed.
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        for (key, _) in std::env::vars_os() {
            let key_text = key.to_string_lossy();
            if ["RUSTUP_", "CARGO", "RUSTC", "RUSTFLAGS", "RUSTDOC"]
                .iter()
                .any(|prefix| key_text.starts_with(prefix))
            {
                command.env_remove(&key);
            }
        }
        command
            .env("RUSTUP_HOME", &self.rustup_home)
            .env("CARGO_HOME", &self.cargo_home)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        command
    }
}

pub struct Toolchain {
    paths: Paths,
    /// `JAMGOBLIN_RUSTUP_INIT`: a `rustup-init` program to run instead of the download.
    rustup_init: Option<PathBuf>,
    status: Mutex<ToolchainStatus>,
    pushes: broadcast::Sender<PushEvent>,
    installing: AtomicBool,
}

impl Toolchain {
    pub fn new(
        data: &Path,
        rustup_init: Option<OsString>,
        pushes: broadcast::Sender<PushEvent>,
    ) -> Self {
        Self {
            paths: Paths::new(data),
            rustup_init: rustup_init.map(PathBuf::from),
            status: Mutex::default(),
            pushes,
            installing: AtomicBool::new(false),
        }
    }

    /// The last check. Its `parts` are empty until the first check ends.
    pub fn status(&self) -> ToolchainStatus {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Checks every part, keeps the result and pushes it to every client.
    pub async fn check(&self) -> ToolchainStatus {
        let mut parts = vec![check_git().await, check_linker().await];
        parts.push(self.check_rust().await);
        if cfg!(target_os = "linux") {
            parts.push(check_sandbox().await);
        }
        let folders = [self.paths.root.clone(), self.paths.builds.clone()];
        let sizes =
            tokio::task::spawn_blocking(move || folders.map(|folder| folder_bytes(&folder)))
                .await
                .unwrap_or_default();
        let status = ToolchainStatus {
            parts,
            installing: self.installing.load(Ordering::SeqCst),
            linux_packages_command: linux_packages().map(|packages| packages.command("sudo")),
            toolchain_bytes: sizes[0],
            builds_bytes: sizes[1],
        };
        tracing::info!(?status, "toolchain check");
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = status.clone();
        let _ = self.pushes.send(PushEvent::Toolchain(status.clone()));
        status
    }

    async fn check_rust(&self) -> PartStatus {
        let rustup = self.paths.rustup();
        if !rustup.is_file() {
            return part(Part::Rust, PartState::Missing, None, None);
        }
        let version = self
            .output(&rustup, &["run", RUST_VERSION, "rustc", "--version"])
            .await
            .ok()
            .and_then(|out| parse_version(&out));
        if version.as_deref() != Some(RUST_VERSION) {
            let detail = format!("Rust {RUST_VERSION} is not installed");
            return part(Part::Rust, PartState::Outdated, version, Some(detail));
        }
        let list = self
            .output(
                &rustup,
                &[
                    "component",
                    "list",
                    "--installed",
                    "--toolchain",
                    RUST_VERSION,
                ],
            )
            .await
            .unwrap_or_default();
        let mut missing = missing_components(&list);
        let tools = self.tools();
        if !tools.wasm_bindgen.is_file() {
            missing.push("wasm-bindgen");
        }
        if !tools.wasm_opt.is_file() {
            missing.push("wasm-opt");
        }
        if missing.is_empty() {
            part(Part::Rust, PartState::Ready, version, None)
        } else {
            let detail = format!("missing: {}", missing.join(", "));
            part(Part::Rust, PartState::Outdated, version, Some(detail))
        }
    }

    /// Jam Goblin's own tools, for the engine pack.
    pub fn tools(&self) -> Tools {
        Tools::new(&self.paths.root)
    }

    /// Whether a game can be built: the last check found the linker and Rust.
    pub fn can_build(&self) -> bool {
        let status = self.status();
        [Part::Linker, Part::Rust].into_iter().all(|part| {
            status
                .get(part)
                .is_some_and(|status| status.state == PartState::Ready)
        })
    }

    async fn output(&self, program: &Path, args: &[&str]) -> Result<String> {
        let mut command = self.paths.command(program);
        command.args(args);
        output(command).await
    }

    /// Starts the install of every part that is not ready. The guard keeps the service alive
    /// until the install ends.
    pub async fn start_install(
        self: &Arc<Self>,
        accept_build_tools_licence: bool,
        guard: impl Send + 'static,
    ) -> ReplyResult {
        if self.installing.swap(true, Ordering::SeqCst) {
            return rejected("the toolchain install is running");
        }
        let status = self.check().await;
        let linker_ready = status
            .get(Part::Linker)
            .is_some_and(|linker| linker.state == PartState::Ready);
        if cfg!(windows) && !linker_ready && !accept_build_tools_licence {
            self.installing.store(false, Ordering::SeqCst);
            return rejected("accept the Visual Studio Build Tools licence first");
        }
        let toolchain = Arc::clone(self);
        tokio::spawn(async move {
            let _guard = guard;
            toolchain.install(&status).await;
            toolchain.installing.store(false, Ordering::SeqCst);
            toolchain.check().await;
        });
        ReplyResult::Ok(ReplyBody::Done)
    }

    async fn install(&self, status: &ToolchainStatus) {
        let ready = |part| {
            status
                .get(part)
                .is_some_and(|status| status.state == PartState::Ready)
        };
        if !ready(Part::Linker) {
            let result = self.install_linker().await;
            self.finish(InstallStep::Linker, result);
        }
        if ready(Part::Rust) {
            return;
        }
        let result = if self.paths.rustup().is_file() {
            self.update_rust().await
        } else {
            let rustup_init = match &self.rustup_init {
                Some(program) => Ok(program.clone()),
                None => self.download_rustup_init().await,
            };
            match rustup_init {
                Ok(program) => self.install_rust(&program).await,
                Err(error) => {
                    self.finish(InstallStep::Download, Err(error));
                    return;
                }
            }
        };
        let result = match result {
            Ok(()) => self.install_web_tools().await,
            error => error,
        };
        if result.is_ok()
            && let Err(error) = self.fetch_crates().await
        {
            // The first build downloads what is missing.
            tracing::warn!(%error, "cannot download the crates of a new game");
        }
        self.finish(InstallStep::Rust, result);
    }

    async fn install_rust(&self, rustup_init: &Path) -> Result<()> {
        self.progress(InstallStep::Rust, StepState::Running, None);
        let mut command = self.paths.command(rustup_init);
        command
            .args(["-y", "--no-modify-path", "--profile", "minimal"])
            .args(["--default-toolchain", RUST_VERSION])
            .args(["-c", "rustfmt,clippy", "-t", "wasm32-unknown-unknown"])
            .env("RUSTUP_INIT_SKIP_PATH_CHECK", "yes");
        self.run_logged(InstallStep::Rust, command).await
    }

    /// `wasm-bindgen` and `wasm-opt`, for the web export.
    async fn install_web_tools(&self) -> Result<()> {
        let (_, [bindgen, binaryen]) = WEB_TOOLS
            .iter()
            .find(|(host, _)| *host == HOST)
            .context("Jam Goblin has no web tools for this computer")?;
        let tools = self.tools();
        let bin = self.paths.root.join("bin");
        for (program, name, inside, url, sha256) in [
            (
                &tools.wasm_bindgen,
                format!("wasm-bindgen-{WASM_BINDGEN_VERSION}"),
                format!("wasm-bindgen-{WASM_BINDGEN_VERSION}-{}", bindgen.0),
                format!(
                    "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/\
                     {WASM_BINDGEN_VERSION}/wasm-bindgen-{WASM_BINDGEN_VERSION}-{}.tar.gz",
                    bindgen.0
                ),
                bindgen.1,
            ),
            (
                &tools.wasm_opt,
                format!("binaryen-{BINARYEN_VERSION}"),
                format!("binaryen-version_{BINARYEN_VERSION}"),
                format!(
                    "https://github.com/WebAssembly/binaryen/releases/download/\
                     version_{BINARYEN_VERSION}/binaryen-version_{BINARYEN_VERSION}-{}.tar.gz",
                    binaryen.0
                ),
                binaryen.1,
            ),
        ] {
            if program.is_file() {
                continue;
            }
            let line = Some(format!("Downloading {name}"));
            self.progress(InstallStep::Rust, StepState::Running, line);
            let archive = self.paths.downloads.join(format!("{name}.tar.gz"));
            download(&url, &archive, Some(sha256)).await?;
            unpack(&archive, inside.as_ref(), &bin.join(&name)).await?;
        }
        Ok(())
    }

    /// Downloads the crates of the template, so the first build of a new game needs no network.
    async fn fetch_crates(&self) -> Result<()> {
        let game = tempfile::tempdir()?;
        let line = Some("Downloading the parts of a new game".to_owned());
        self.progress(InstallStep::Rust, StepState::Running, line);
        jg_engine_bevy::scaffold(game.path(), "New Game", "com.example.newgame", false)?;
        let cargo = self
            .paths
            .cargo_home
            .join("bin")
            .join(format!("cargo{EXE}"));
        let mut command = self.paths.command(&cargo);
        command
            .args(["fetch", "--locked", "--target", HOST])
            .args(["--target", "wasm32-unknown-unknown"])
            .current_dir(game.path().join("game"));
        self.run_logged(InstallStep::Rust, command).await
    }

    /// rustup is there, but the pinned toolchain or a part of it is not.
    async fn update_rust(&self) -> Result<()> {
        self.progress(InstallStep::Rust, StepState::Running, None);
        let rustup = self.paths.rustup();
        let steps: [&[&str]; 3] = [
            &["toolchain", "install", RUST_VERSION, "--profile", "minimal"],
            &[
                "component",
                "add",
                "--toolchain",
                RUST_VERSION,
                "rustfmt",
                "clippy",
            ],
            &[
                "target",
                "add",
                "--toolchain",
                RUST_VERSION,
                "wasm32-unknown-unknown",
            ],
        ];
        for args in steps {
            let mut command = self.paths.command(&rustup);
            command.args(args);
            self.run_logged(InstallStep::Rust, command).await?;
        }
        Ok(())
    }

    async fn download_rustup_init(&self) -> Result<PathBuf> {
        self.progress(InstallStep::Download, StepState::Running, None);
        let (_, sha256) = RUSTUP_SHA256
            .iter()
            .find(|(host, _)| *host == HOST)
            .context("Jam Goblin has no rustup for this computer")?;
        let url = format!(
            "https://static.rust-lang.org/rustup/archive/{RUSTUP_VERSION}/{HOST}/rustup-init{EXE}"
        );
        let file = self
            .paths
            .downloads
            .join(format!("rustup-init-{RUSTUP_VERSION}{EXE}"));
        download(&url, &file, Some(sha256)).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))?;
        }
        self.finish(InstallStep::Download, Ok(()));
        Ok(file)
    }

    #[cfg(target_os = "macos")]
    async fn install_linker(&self) -> Result<()> {
        self.progress(InstallStep::Linker, StepState::Running, None);
        // The OS shows its own dialog and needs no admin password.
        let mut command = Command::new("/usr/bin/xcode-select");
        command.arg("--install");
        let _ = output(command).await;
        let line = Some("Waiting for the Command Line Tools to install".to_owned());
        self.progress(InstallStep::Linker, StepState::Running, line);
        for _ in 0..360 {
            tokio::time::sleep(Duration::from_secs(10)).await;
            if command_line_tools().await {
                return Ok(());
            }
        }
        bail!("the Command Line Tools did not install within an hour")
    }

    #[cfg(target_os = "linux")]
    async fn install_linker(&self) -> Result<()> {
        self.progress(InstallStep::Linker, StepState::Running, None);
        let Some(packages) = linux_packages() else {
            bail!(
                "Jam Goblin does not know the package names for this Linux. Install the packages \
                 that Bevy lists for Linux"
            );
        };
        let mut command = Command::new("pkexec");
        command.args(packages.args());
        if let Err(error) = self.run_logged(InstallStep::Linker, command).await {
            bail!(
                "{error}. Run this command in a terminal: {}",
                packages.command("sudo")
            );
        }
        Ok(())
    }

    /// Microsoft's installer shows its own admin prompt. Exit code 3010 means "restart needed".
    #[cfg(windows)]
    async fn install_linker(&self) -> Result<()> {
        self.progress(InstallStep::Linker, StepState::Running, None);
        let file = self.paths.downloads.join("vs_buildtools.exe");
        download("https://aka.ms/vs/18/stable/vs_buildtools.exe", &file, None).await?;
        let vc_tools = if cfg!(target_arch = "aarch64") {
            "Microsoft.VisualStudio.Component.VC.Tools.ARM64"
        } else {
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64"
        };
        let arguments = format!(
            "--quiet --wait --norestart --nocache --addProductLang En-us --add {vc_tools} \
             --add Microsoft.VisualStudio.Component.Windows11SDK.28000"
        );
        let script = format!(
            "$p = Start-Process -FilePath '{}' -ArgumentList '{arguments}' -Verb RunAs -Wait \
             -PassThru; exit $p.ExitCode",
            file.display().to_string().replace('\'', "''")
        );
        let mut command = Command::new("powershell.exe");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        command.stdin(Stdio::null()).kill_on_drop(true);
        let status = command.status().await?;
        match status.code() {
            Some(0 | 3010) => Ok(()),
            Some(1223 | 1602) => bail!("the install was cancelled"),
            code => bail!("the Build Tools installer failed with code {code:?}"),
        }
    }

    /// Runs a command and pushes each output line as progress. Fails on a nonzero exit.
    async fn run_logged(&self, step: InstallStep, mut command: Command) -> Result<()> {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().context("cannot start the installer")?;
        let stdout = child.stdout.take().map(|out| self.forward(step, out));
        let stderr = child.stderr.take().map(|err| self.forward(step, err));
        let status = child.wait().await?;
        for task in [stdout, stderr].into_iter().flatten() {
            let _ = task.await;
        }
        if !status.success() {
            bail!("the installer failed ({status})");
        }
        Ok(())
    }

    /// Progress bars end their lines with `\r`, so both `\r` and `\n` end a line.
    fn forward(
        &self,
        step: InstallStep,
        stream: impl AsyncRead + Unpin + Send + 'static,
    ) -> tokio::task::JoinHandle<()> {
        let pushes = self.pushes.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stream);
            let mut bytes = Vec::new();
            while reader
                .read_until(b'\n', &mut bytes)
                .await
                .is_ok_and(|n| n > 0)
            {
                let text = String::from_utf8_lossy(&bytes);
                if let Some(line) = text
                    .split(['\r', '\n'])
                    .rfind(|line| !line.trim().is_empty())
                {
                    tracing::info!(?step, line, "install");
                    let _ = pushes.send(PushEvent::InstallProgress {
                        step,
                        state: StepState::Running,
                        line: Some(line.trim().to_owned()),
                    });
                }
                bytes.clear();
            }
        })
    }

    fn finish(&self, step: InstallStep, result: Result<()>) {
        let state = match result {
            Ok(()) => StepState::Done,
            Err(error) => {
                tracing::warn!(?step, %error, "install step failed");
                StepState::Failed {
                    reason: format!("{error:#}"),
                }
            }
        };
        self.progress(step, state, None);
    }

    fn progress(&self, step: InstallStep, state: StepState, line: Option<String>) {
        let _ = self
            .pushes
            .send(PushEvent::InstallProgress { step, state, line });
    }
}

fn part(
    part: Part,
    state: PartState,
    version: Option<String>,
    detail: Option<String>,
) -> PartStatus {
    PartStatus {
        part,
        state,
        version,
        detail,
    }
}

/// The components that `rustup component list --installed` does not list.
fn missing_components(list: &str) -> Vec<&'static str> {
    let has = |wanted: &str| {
        list.lines()
            .map(str::trim)
            .any(|line| line == wanted || line.starts_with(&format!("{wanted}-")))
    };
    let mut missing = Vec::new();
    for component in ["rustfmt", "clippy"] {
        if !has(component) {
            missing.push(component);
        }
    }
    if !list.lines().any(|line| line.trim() == WASM_STD) {
        missing.push("wasm32-unknown-unknown");
    }
    missing
}

/// macOS: `xcode-select -p` succeeds when the Command Line Tools or Xcode are installed.
async fn command_line_tools() -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let mut command = Command::new("/usr/bin/xcode-select");
    command.arg("-p");
    output(command).await.is_ok()
}

async fn check_git() -> PartStatus {
    let Some(git) = find_git() else {
        return part(Part::Git, PartState::Missing, None, None);
    };
    // Without the Command Line Tools, `/usr/bin/git` only opens the install dialog.
    if cfg!(target_os = "macos") && git == Path::new("/usr/bin/git") && !command_line_tools().await
    {
        let detail = "git comes with the Command Line Tools".to_owned();
        return part(Part::Git, PartState::Missing, None, Some(detail));
    }
    let mut command = Command::new(&git);
    command.arg("--version");
    match output(command).await {
        Ok(out) => part(Part::Git, PartState::Ready, parse_version(&out), None),
        Err(error) => part(
            Part::Git,
            PartState::Blocked,
            None,
            Some(format!("{error:#}")),
        ),
    }
}

/// `PATH` first, then the usual install folders. An app started from the Finder or the Dock has
/// no shell `PATH`.
pub fn find_git() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    if cfg!(windows) {
        if let Some(programs) = std::env::var_os("ProgramFiles") {
            folders.push(PathBuf::from(programs).join("Git").join("cmd"));
        }
    } else {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    }
    folders
        .into_iter()
        .map(|folder| folder.join(format!("git{EXE}")))
        .find(|git| git.is_file())
}

#[cfg(target_os = "macos")]
async fn check_linker() -> PartStatus {
    if command_line_tools().await {
        part(Part::Linker, PartState::Ready, None, None)
    } else {
        let detail = "the Command Line Tools are not installed".to_owned();
        part(Part::Linker, PartState::Missing, None, Some(detail))
    }
}

/// `cc` and the system libraries that Bevy needs.
#[cfg(target_os = "linux")]
async fn check_linker() -> PartStatus {
    let mut cc = Command::new("cc");
    cc.arg("--version");
    if output(cc).await.is_err() {
        let detail = "no C compiler (cc)".to_owned();
        return part(Part::Linker, PartState::Missing, None, Some(detail));
    }
    let mut libraries = Command::new("pkg-config");
    libraries.args(["--exists", "alsa", "libudev"]);
    if output(libraries).await.is_err() {
        let detail = "the ALSA or udev development files are missing".to_owned();
        return part(Part::Linker, PartState::Missing, None, Some(detail));
    }
    part(Part::Linker, PartState::Ready, None, None)
}

/// The MSVC C++ tools, found with `vswhere`, and a Windows SDK.
#[cfg(windows)]
async fn check_linker() -> PartStatus {
    let programs = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let Some(programs) = programs else {
        return part(Part::Linker, PartState::Missing, None, None);
    };
    let vswhere = programs.join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let vc_tools = if cfg!(target_arch = "aarch64") {
        "Microsoft.VisualStudio.Component.VC.Tools.ARM64"
    } else {
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64"
    };
    let mut command = Command::new(vswhere);
    command.args(["-latest", "-products", "*", "-requires", vc_tools]);
    command.args(["-property", "installationPath"]);
    let has_vc = output(command)
        .await
        .is_ok_and(|out| !out.trim().is_empty());
    let has_sdk = programs.join(r"Windows Kits\10\Lib").is_dir();
    match (has_vc, has_sdk) {
        (true, true) => part(Part::Linker, PartState::Ready, None, None),
        (false, _) => {
            let detail = "the Visual Studio C++ tools are not installed".to_owned();
            part(Part::Linker, PartState::Missing, None, Some(detail))
        }
        (true, false) => {
            let detail = "no Windows SDK is installed".to_owned();
            part(Part::Linker, PartState::Missing, None, Some(detail))
        }
    }
}

async fn check_sandbox() -> PartStatus {
    match jg_sandbox::check().await {
        jg_sandbox::Status::Ready => part(Part::Sandbox, PartState::Ready, None, None),
        jg_sandbox::Status::NotSandboxed | jg_sandbox::Status::Missing => {
            part(Part::Sandbox, PartState::Missing, None, None)
        }
        jg_sandbox::Status::Blocked { detail } => {
            part(Part::Sandbox, PartState::Blocked, None, Some(detail))
        }
    }
}

/// The package tool and the packages that Bevy needs, for the distributions Jam Goblin knows.
struct LinuxPackages {
    tool: &'static [&'static str],
    packages: &'static [&'static str],
}

impl LinuxPackages {
    fn args(&self) -> Vec<&'static str> {
        self.tool.iter().chain(self.packages).copied().collect()
    }

    fn command(&self, admin: &str) -> String {
        format!("{admin} {}", self.args().join(" "))
    }
}

fn linux_packages() -> Option<LinuxPackages> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let release = std::fs::read_to_string("/etc/os-release").ok()?;
    packages_for(&release)
}

/// From Bevy's `docs/linux_dependencies.md` (checked 2026-12-21), with the Wayland packages.
fn packages_for(os_release: &str) -> Option<LinuxPackages> {
    let mut ids = Vec::new();
    for line in os_release.lines() {
        if let Some(value) = line
            .strip_prefix("ID=")
            .or_else(|| line.strip_prefix("ID_LIKE="))
        {
            ids.extend(value.trim_matches('"').split_whitespace());
        }
    }
    let is = |name: &str| ids.contains(&name);
    if is("debian") || is("ubuntu") {
        Some(LinuxPackages {
            tool: &["apt-get", "install", "-y"],
            packages: &[
                "g++",
                "pkg-config",
                "libx11-dev",
                "libasound2-dev",
                "libudev-dev",
                "libxkbcommon-x11-0",
                "libwayland-dev",
                "libxkbcommon-dev",
            ],
        })
    } else if is("fedora") {
        Some(LinuxPackages {
            tool: &["dnf", "install", "-y"],
            packages: &[
                "gcc-c++",
                "pkgconf-pkg-config",
                "libX11-devel",
                "alsa-lib-devel",
                "systemd-devel",
                "wayland-devel",
                "libxkbcommon-devel",
            ],
        })
    } else if is("arch") {
        Some(LinuxPackages {
            tool: &["pacman", "-S", "--needed", "--noconfirm"],
            packages: &[
                "base-devel",
                "pkgconf",
                "libx11",
                "alsa-lib",
                "libxcursor",
                "libxrandr",
                "libxi",
                "wayland",
                "libxkbcommon",
            ],
        })
    } else {
        None
    }
}

/// Downloads with the system's `curl` (macOS, Windows 10 and later, most Linux), or `wget`.
/// Both use the system's certificates and proxy settings. A file with a different SHA-256 is
/// deleted. Only `https://` is allowed, and `file://` for tests.
async fn download(url: &str, file: &Path, sha256: Option<&str>) -> Result<()> {
    if let Some(folder) = file.parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    let part = file.with_extension("part");
    let proto = if url.starts_with("file://") {
        "=file"
    } else {
        "=https"
    };
    let mut curl = Command::new("curl");
    curl.args(["--proto", proto, "--tlsv1.2", "-fsSL", "--retry", "3", "-o"])
        .arg(&part)
        .arg(url);
    let result = match output(curl).await {
        Err(error) if is_not_found(&error) => {
            let mut wget = Command::new("wget");
            wget.args(["--https-only", "-q", "-O"]).arg(&part).arg(url);
            output(wget).await
        }
        other => other,
    };
    result.with_context(|| format!("cannot download {url}"))?;
    let bytes = tokio::fs::read(&part).await?;
    if let Some(expected) = sha256
        && ContentHash::of(&bytes).as_str() != expected
    {
        let _ = tokio::fs::remove_file(&part).await;
        bail!("the download of {url} has the wrong SHA-256");
    }
    tokio::fs::rename(&part, file).await?;
    Ok(())
}

/// The system's `tar`. On Windows, a `tar` on `PATH` can be the one of git, which reads `C:` as
/// the name of a computer.
fn tar() -> PathBuf {
    match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => PathBuf::from(root).join(r"System32\tar.exe"),
        _ => PathBuf::from("tar"),
    }
}

/// Unpacks a `.tar.gz` and moves its folder `inside` to `to`. A part of an archive never looks
/// like an installed tool.
async fn unpack(archive: &Path, inside: &Path, to: &Path) -> Result<()> {
    let part = to.with_extension("part");
    let _ = tokio::fs::remove_dir_all(&part).await;
    tokio::fs::create_dir_all(&part).await?;
    let mut tar = Command::new(tar());
    tar.arg("-xzf").arg(archive).arg("-C").arg(&part);
    output(tar).await.context("cannot unpack the download")?;
    let _ = tokio::fs::remove_dir_all(to).await;
    tokio::fs::rename(part.join(inside), to).await?;
    tokio::fs::remove_dir_all(&part).await?;
    Ok(())
}

/// The bytes of every file in a folder. Links are not followed. A missing folder is 0.
fn folder_bytes(folder: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_bytes(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |meta| meta.len()),
            _ => 0,
        })
        .sum()
}

fn is_not_found(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

/// Runs a command with a time limit. Fails on a nonzero exit. A program that does not exist
/// gives an `io::Error` of kind `NotFound`.
async fn output(mut command: Command) -> Result<String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let out = tokio::time::timeout(TIMEOUT, command.output())
        .await
        .context("timed out")??;
    if !out.status.success() {
        bail!(
            "{} failed: {}",
            command.as_std().get_program().to_string_lossy(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_are_read_from_rustup() {
        let full = "cargo-aarch64-apple-darwin\nclippy-aarch64-apple-darwin\n\
                    rust-std-aarch64-apple-darwin\nrust-std-wasm32-unknown-unknown\n\
                    rustc-aarch64-apple-darwin\nrustfmt-aarch64-apple-darwin\n";
        assert_eq!(missing_components(full), Vec::<&str>::new());
        let minimal = "cargo-x86_64-unknown-linux-gnu\nrustc-x86_64-unknown-linux-gnu\n";
        assert_eq!(
            missing_components(minimal),
            ["rustfmt", "clippy", "wasm32-unknown-unknown"]
        );
    }

    #[test]
    fn folder_sizes_add_up() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        std::fs::write(dir.path().join("a/one"), [0; 10]).unwrap();
        std::fs::write(dir.path().join("a/b/two"), [0; 5]).unwrap();
        assert_eq!(folder_bytes(dir.path()), 15);
        assert_eq!(folder_bytes(&dir.path().join("missing")), 0);
    }

    #[test]
    fn every_host_has_its_hashes() {
        assert!(RUSTUP_SHA256.iter().any(|(host, _)| *host == HOST));
        for ((host, hash), (web_host, tools)) in RUSTUP_SHA256.iter().zip(WEB_TOOLS) {
            assert_eq!(host, web_host);
            assert_eq!(hash.len(), 64);
            assert!(tools.iter().all(|(_, hash)| hash.len() == 64));
        }
        assert_eq!(RUSTUP_SHA256.len(), WEB_TOOLS.len());
    }

    #[tokio::test]
    async fn an_archive_unpacks_to_its_place() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("tool-1.2/bin")).unwrap();
        std::fs::write(dir.path().join("tool-1.2/bin/tool"), "x").unwrap();
        let archive = dir.path().join("tool.tar.gz");
        let mut tar = Command::new(tar());
        tar.arg("-czf").arg(&archive).arg("-C").arg(dir.path());
        tar.arg("tool-1.2");
        output(tar).await.unwrap();
        let to = dir.path().join("bin/tool-1.2");
        for _ in 0..2 {
            unpack(&archive, Path::new("tool-1.2"), &to).await.unwrap();
        }
        assert!(to.join("bin/tool").is_file());
        assert_eq!(
            std::fs::read_dir(dir.path().join("bin")).unwrap().count(),
            1
        );
    }

    #[test]
    fn distributions_get_their_packages() {
        let ubuntu = "NAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n";
        assert_eq!(
            packages_for(ubuntu).unwrap().command("sudo"),
            "sudo apt-get install -y g++ pkg-config libx11-dev libasound2-dev libudev-dev \
             libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev"
        );
        let mint = "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n";
        assert_eq!(packages_for(mint).unwrap().tool[0], "apt-get");
        assert_eq!(packages_for("ID=fedora\n").unwrap().tool[0], "dnf");
        assert_eq!(
            packages_for("ID=endeavouros\nID_LIKE=arch\n").unwrap().tool[0],
            "pacman"
        );
        assert!(packages_for("ID=nixos\n").is_none());
    }

    fn file_url(path: &Path) -> String {
        let text = path.to_string_lossy().replace('\\', "/");
        if text.starts_with('/') {
            format!("file://{text}")
        } else {
            format!("file:///{text}")
        }
    }

    #[tokio::test]
    async fn downloads_are_checked() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.bin");
        std::fs::write(&source, b"rustup").unwrap();
        let good = ContentHash::of(b"rustup");
        let file = dir.path().join("out/rustup-init");
        download(&file_url(&source), &file, Some(good.as_str()))
            .await
            .unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"rustup");

        let bad = dir.path().join("out/bad");
        let error = download(&file_url(&source), &bad, Some(&"0".repeat(64)))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("SHA-256"), "{error}");
        assert!(!bad.exists());
        assert!(!bad.with_extension("part").exists());

        let missing = file_url(&dir.path().join("nothing"));
        assert!(download(&missing, &bad, None).await.is_err());
    }

    #[tokio::test]
    async fn the_users_rust_settings_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path());
        let env_program = if cfg!(windows) { "cmd" } else { "env" };
        let mut command = paths.command(Path::new(env_program));
        if cfg!(windows) {
            command.args(["/C", "set"]);
        }
        let out = output(command).await.unwrap();
        let rust_vars: Vec<&str> = out
            .lines()
            .filter(|line| {
                ["RUSTUP_", "CARGO", "RUSTC", "RUSTFLAGS", "RUSTDOC"]
                    .iter()
                    .any(|prefix| line.to_ascii_uppercase().starts_with(prefix))
            })
            .map(|line| line.split('=').next().unwrap_or_default())
            .collect();
        let mut rust_vars: Vec<String> = rust_vars.iter().map(|v| v.to_ascii_uppercase()).collect();
        rust_vars.sort();
        assert_eq!(rust_vars, ["CARGO_HOME", "RUSTUP_HOME"]);
    }
}
