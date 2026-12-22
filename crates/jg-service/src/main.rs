//! `jamgoblind`: opens projects, watches their files and serves the protocol to the app.

mod agent_socket;
mod builds;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the scheduler uses the rest from step 8")
)]
mod git;
mod new_game;
mod producer;
mod projects;
mod recorder;
mod replay;
mod runtime;
mod secret_paths;
mod session;
mod socket;
#[cfg(windows)]
mod socket_windows;
mod tokens;
mod toolchain;
mod tools;
mod watch;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, bail};
use clap::Parser;
use jg_protocol::paths::{Folders, SocketName, director_token_path, service_socket};
use jg_protocol::{BUILD, PushEvent};
use tokio::sync::{broadcast, watch as state};

use crate::projects::Projects;
use crate::recorder::Secrets;
use crate::runtime::Found;
use crate::toolchain::Toolchain;

#[derive(Parser)]
#[command(name = "jamgoblind", version, about = "The Jam Goblin service")]
struct Args {
    /// The socket path (macOS, Linux) or pipe name (Windows). Default: the socket of this build.
    #[arg(long)]
    socket: Option<String>,
    /// Replay every opened project's logs at this speed (demo mode).
    #[arg(long)]
    replay: Option<f64>,
}

/// What the service shares with every session.
pub struct Service {
    pub projects: Projects,
    /// The agent tools. Each client gets their status after `Welcome`.
    pub runtimes: Vec<Found>,
    pub secrets: Arc<Secrets>,
    /// `Hello` must carry it.
    pub director_token: String,
    pub toolchain: Arc<Toolchain>,
    /// Pushes for every client, not for one project: the toolchain status and install progress.
    pub pushes: broadcast::Sender<PushEvent>,
    /// What no command of a game or an agent can read.
    pub secret_paths: Vec<PathBuf>,
    clients: state::Sender<usize>,
}

impl Service {
    /// The program file of an agent tool, when it is installed.
    pub fn program(&self, runtime: &str) -> Option<&Path> {
        self.runtimes
            .iter()
            .find(|found| found.runtime == runtime)?
            .program
            .as_deref()
    }

    /// Counts one client until the guard drops.
    pub fn client(self: &Arc<Self>) -> ClientGuard {
        self.clients.send_modify(|n| *n += 1);
        ClientGuard(Arc::clone(self))
    }
}

pub struct ClientGuard(Arc<Service>);

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.clients.send_modify(|n| *n -= 1);
    }
}

struct Config {
    socket: SocketName,
    token_path: PathBuf,
    replay: Option<f64>,
    claude_path: Option<OsString>,
    codex_path: Option<OsString>,
    rustup_init: Option<OsString>,
    data: PathBuf,
    secret_paths: Vec<PathBuf>,
    idle_exit: Duration,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let home = std::env::var_os("JAMGOBLIN_HOME").map(PathBuf::from);
    let claude_path = std::env::var_os("JAMGOBLIN_CLAUDE_PATH");
    let codex_path = std::env::var_os("JAMGOBLIN_CODEX_PATH");
    let rustup_init = std::env::var_os("JAMGOBLIN_RUSTUP_INIT");
    let idle_secs = std::env::var("JAMGOBLIN_IDLE_EXIT_SECS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(60);
    if let Some(speed) = args.replay
        && !(speed.is_finite() && speed > 0.0)
    {
        bail!("--replay needs a speed above 0");
    }

    let folders = Folders::new(home);
    let _log_guard = init_logs(&folders.logs)?;
    let socket = match args.socket {
        Some(name) if cfg!(windows) => SocketName::Pipe(name),
        Some(path) => SocketName::Unix(PathBuf::from(path)),
        None => service_socket(&folders, BUILD),
    };
    let config = Config {
        token_path: director_token_path(&folders, &socket),
        socket,
        replay: args.replay,
        claude_path,
        codex_path,
        rustup_init,
        secret_paths: secret_paths::list(&folders),
        data: folders.data.clone(),
        idle_exit: Duration::from_secs(idle_secs),
    };
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(config))
}

/// Logs go to `<logs>/jamgoblind.log`, rotated daily, never to stdout.
fn init_logs(logs: &Path) -> anyhow::Result<tracing_appender::non_blocking::WorkerGuard> {
    std::fs::create_dir_all(logs).with_context(|| format!("cannot create {}", logs.display()))?;
    let appender = tracing_appender::rolling::daily(logs, "jamgoblind.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .init();
    Ok(guard)
}

/// Install progress comes in bursts of output lines. A client that lags gets the status again.
const PUSHES: usize = 1024;

async fn run(config: Config) -> anyhow::Result<()> {
    if socket::is_live(&config.socket).await {
        tracing::info!(socket = %config.socket, "another service is live; exiting");
        return Ok(());
    }
    // Written only once the bind succeeds, so a service that lost the race never replaces the
    // token of the one that serves. A client that connects before the token is written is closed
    // and tries again (the app's `service_client::connect`).
    let listener =
        socket::bind(&config.socket).with_context(|| format!("cannot bind {}", config.socket))?;
    let director_token = tokens::write_director_token(&config.token_path)
        .with_context(|| format!("cannot write {}", config.token_path.display()))?;
    tracing::info!(socket = %config.socket, build = BUILD, replay = ?config.replay, "service started");

    let runtimes = vec![
        runtime::check(&runtime::CLAUDE_CODE, config.claude_path).await,
        runtime::check(&runtime::CODEX, config.codex_path).await,
    ];
    tracing::info!(?runtimes, "agent tool check");
    let (clients, idle) = state::channel(0);
    let (pushes, _) = broadcast::channel(PUSHES);
    let toolchain = Arc::new(Toolchain::new(
        &config.data,
        config.rustup_init,
        pushes.clone(),
    ));
    let service = Arc::new(Service {
        projects: Projects::new(config.replay, config.data),
        secret_paths: config.secret_paths,
        runtimes,
        secrets: Arc::new(Secrets::from_env()),
        director_token,
        toolchain: Arc::clone(&toolchain),
        pushes,
        clients,
    });
    tokio::spawn(async move { toolchain.check().await });

    let idle_exit = idle_exit(idle, config.idle_exit);
    tokio::pin!(idle_exit);
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            accepted = socket::accept(&listener) => match accepted {
                Ok(stream) => {
                    tokio::spawn(session::serve(stream, Arc::clone(&service)));
                }
                Err(error) => tracing::warn!(%error, "accept failed"),
            },
            () = &mut idle_exit => {
                tracing::info!("no clients; idle exit");
                break;
            }
            () = &mut shutdown => {
                tracing::info!("shutdown signal");
                break;
            }
        }
    }
    drop(listener);
    socket::cleanup(&config.socket);
    tokens::remove_director_token(&config.token_path, &service.director_token);
    Ok(())
}

/// Returns when there has been no client for `after`.
async fn idle_exit(mut clients: state::Receiver<usize>, after: Duration) {
    loop {
        if clients.wait_for(|&n| n == 0).await.is_err() {
            return;
        }
        tokio::select! {
            () = tokio::time::sleep(after) => return,
            changed = clients.wait_for(|&n| n > 0) => if changed.is_err() { return },
        }
    }
}

#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let Ok(mut term) = signal(SignalKind::terminate()) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

#[cfg(windows)]
async fn shutdown_signal() {
    let Ok(mut close) = tokio::signal::windows::ctrl_close() else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = close.recv() => {}
    }
}
