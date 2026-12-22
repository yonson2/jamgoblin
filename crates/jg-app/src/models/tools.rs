//! The latest `RuntimeStatus` of each runtime, the tool in use and the logins. Settings and first
//! run read it.

use std::collections::BTreeMap;

use jg_protocol::{Login, PushEvent};

use crate::words;

/// A runtime the service checks.
pub struct Known {
    pub runtime: &'static str,
    pub name: &'static str,
    pub maker: &'static str,
    /// The install page, opened from "How to install".
    pub install: &'static str,
}

/// The runtimes the service checks.
pub const KNOWN: [Known; 2] = [
    Known {
        runtime: "claude-code",
        name: words::CLAUDE_CODE,
        maker: words::FROM_ANTHROPIC,
        install: "https://code.claude.com/docs/en/setup",
    },
    Known {
        runtime: "codex",
        name: words::CODEX,
        maker: words::FROM_OPENAI,
        install: "https://developers.openai.com/codex/cli",
    },
];

/// The path through API keys or `OpenRouter`. It has no check yet.
pub const API_KEYS: &str = "api-keys";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolStatus {
    pub runtime: String,
    pub installed: bool,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolsModel {
    pub tools: Vec<ToolStatus>,
    /// The runtime of the next session. With `None`, no agent can work.
    pub uses: Option<String>,
    pub logins: BTreeMap<String, Login>,
}

impl ToolsModel {
    /// Keeps the latest status of the runtime that `event` names. Other events are ignored.
    pub fn apply(&mut self, event: &PushEvent) {
        if let PushEvent::AgentTools { uses, logins } = event {
            self.uses.clone_from(uses);
            self.logins.clone_from(logins);
        }
        if let PushEvent::RuntimeStatus {
            runtime,
            installed,
            version,
        } = event
        {
            let status = ToolStatus {
                runtime: runtime.clone(),
                installed: *installed,
                version: version.clone(),
            };
            match self.tools.iter_mut().find(|tool| tool.runtime == *runtime) {
                Some(tool) => *tool = status,
                None => self.tools.push(status),
            }
        }
    }

    pub fn get(&self, runtime: &str) -> Option<&ToolStatus> {
        self.tools.iter().find(|tool| tool.runtime == runtime)
    }

    /// `None` when the tool is not installed, or keeps its own login outside Jam Goblin.
    pub fn login(&self, runtime: &str) -> Option<Login> {
        self.logins.get(runtime).copied()
    }

    /// True when the service has reported every known runtime and none is installed.
    pub fn none_found(&self) -> bool {
        KNOWN
            .iter()
            .all(|known| self.get(known.runtime).is_some_and(|tool| !tool.installed))
    }

    /// "Installed 2.1.0", "Installed, version unknown", "Not installed", or "Checking…" before
    /// the service reports.
    pub fn status_text(&self, runtime: &str) -> String {
        match self.get(runtime) {
            None => words::CHECKING.to_owned(),
            Some(tool) if !tool.installed => words::NOT_INSTALLED.to_owned(),
            Some(ToolStatus {
                version: Some(version),
                ..
            }) => format!("{} {version}", words::INSTALLED),
            Some(_) => words::INSTALLED_VERSION_UNKNOWN.to_owned(),
        }
    }
}
