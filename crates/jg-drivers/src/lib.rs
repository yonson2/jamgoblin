//! The agent drivers. Each one starts a vendor's own, unmodified CLI inside the run sandbox and
//! turns what it prints into the events of the run log. The CLI keeps the login: a driver never
//! reads it.

mod claude;
pub mod codex;
mod session;

use std::ffi::OsString;
use std::path::PathBuf;

use jg_domain::common::TaskId;
use jg_domain::event::Role;
use jg_sandbox::SandboxSpec;

pub use session::Session;

/// The runtime id of Claude Code, as `RuntimeStatus` and the run log use it.
pub const CLAUDE_CODE: &str = "claude-code";
/// The runtime id of Codex.
pub const CODEX: &str = "codex";

/// Which CLI runs, and what its driver must know.
#[derive(Clone, Debug)]
pub enum Runtime {
    ClaudeCode,
    /// `home` is Jam Goblin's own `CODEX_HOME`, with its own login.
    Codex {
        home: PathBuf,
    },
}

/// One turn of an agent: the CLI gets `prompt`, works until it is done, and exits.
#[derive(Clone, Debug)]
pub struct SessionSpec {
    pub runtime: Runtime,
    /// The CLI's program file.
    pub program: PathBuf,
    pub role: Role,
    pub task: Option<TaskId>,
    /// Where the agent works.
    pub folder: PathBuf,
    /// The role and the rules, from the process pack.
    pub instructions: String,
    pub prompt: String,
    /// `None` is the CLI's own choice.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The vendor's id of a session to go on with.
    pub resume: Option<String>,
    pub tools: Tools,
    /// More variables for the CLI and everything it starts.
    pub env: Vec<(String, OsString)>,
    /// A folder for this run only. It exists, and `sandbox` lets the run write to it.
    pub temp: PathBuf,
    /// What the run may touch. The driver adds the files that keep the CLI's login fresh.
    pub sandbox: SandboxSpec,
}

/// The `jg` tools: the MCP shim, and the socket and token of this run.
#[derive(Clone, Debug)]
pub struct Tools {
    pub program: PathBuf,
    pub socket: String,
    pub token: String,
}
