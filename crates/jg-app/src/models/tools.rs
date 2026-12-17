//! The latest `RuntimeStatus` of each runtime. Settings and first run read it.

use jg_protocol::PushEvent;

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
}
