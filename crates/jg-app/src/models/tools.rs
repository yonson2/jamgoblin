//! The latest `RuntimeStatus` of each runtime. Settings and first run read it.

use jg_protocol::PushEvent;

use crate::words;

/// The runtimes the service checks, with their names.
pub const KNOWN: [(&str, &str); 2] = [("claude-code", words::CLAUDE_CODE), ("codex", words::CODEX)];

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
}

impl ToolsModel {
    /// Keeps the latest status of the runtime that `event` names. Other events are ignored.
    pub fn apply(&mut self, event: &PushEvent) {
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

    /// True when the service has reported every known runtime and none is installed.
    pub fn none_found(&self) -> bool {
        KNOWN
            .iter()
            .all(|(runtime, _)| self.get(runtime).is_some_and(|tool| !tool.installed))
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
