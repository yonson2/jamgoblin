//! The latest toolchain status and the install progress. First run and Settings read it.

use jg_protocol::PushEvent;
use jg_protocol::toolchain::{InstallStep, StepState, ToolchainStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepProgress {
    pub step: InstallStep,
    pub state: StepState,
    /// The last output line of the step. A failed step keeps it.
    pub line: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolchainModel {
    /// `None` until the service's first check ends.
    pub status: Option<ToolchainStatus>,
    /// The steps of the last install, in the order they started.
    pub steps: Vec<StepProgress>,
}

impl ToolchainModel {
    pub fn apply(&mut self, event: &PushEvent) {
        match event {
            PushEvent::Toolchain(status) => self.status = Some(status.clone()),
            PushEvent::InstallProgress { step, state, line } => {
                self.progress(*step, state, line.as_ref());
            }
            _ => {}
        }
    }

    /// A step that starts again (`Running` with no line) starts with an empty line.
    fn progress(&mut self, step: InstallStep, state: &StepState, line: Option<&String>) {
        let restart = *state == StepState::Running && line.is_none();
        let Some(progress) = self.steps.iter_mut().find(|progress| progress.step == step) else {
            self.steps.push(StepProgress {
                step,
                state: state.clone(),
                line: line.cloned(),
            });
            return;
        };
        progress.state = state.clone();
        if restart {
            progress.line = None;
        } else if let Some(line) = line {
            progress.line = Some(line.clone());
        }
    }

    /// The step that changed last: the running one, or the last one that ended.
    pub fn latest(&self) -> Option<&StepProgress> {
        self.steps
            .iter()
            .find(|progress| progress.state == StepState::Running)
            .or_else(|| self.steps.last())
    }

    pub fn installing(&self) -> bool {
        self.status.as_ref().is_some_and(|status| status.installing)
    }
}

#[cfg(test)]
mod tests {
    use jg_protocol::toolchain::{Part, PartState, PartStatus};

    use super::*;

    fn progress(step: InstallStep, state: StepState, line: Option<&str>) -> PushEvent {
        PushEvent::InstallProgress {
            step,
            state,
            line: line.map(str::to_owned),
        }
    }

    #[test]
    fn steps_keep_their_last_line() {
        let mut model = ToolchainModel::default();
        model.apply(&progress(InstallStep::Download, StepState::Running, None));
        model.apply(&progress(InstallStep::Download, StepState::Done, None));
        model.apply(&progress(InstallStep::Rust, StepState::Running, None));
        model.apply(&progress(
            InstallStep::Rust,
            StepState::Running,
            Some("info: downloading"),
        ));
        let failed = StepState::Failed {
            reason: "no network".into(),
        };
        model.apply(&progress(InstallStep::Rust, failed.clone(), None));
        assert_eq!(
            model.steps,
            [
                StepProgress {
                    step: InstallStep::Download,
                    state: StepState::Done,
                    line: None,
                },
                StepProgress {
                    step: InstallStep::Rust,
                    state: failed,
                    line: Some("info: downloading".into()),
                },
            ]
        );
        assert_eq!(
            model.latest().map(|latest| latest.step),
            Some(InstallStep::Rust)
        );
        model.apply(&progress(InstallStep::Rust, StepState::Running, None));
        assert_eq!(model.steps[1].line, None);
    }

    #[test]
    fn the_status_is_the_latest() {
        let mut model = ToolchainModel::default();
        assert!(!model.installing());
        let status = ToolchainStatus {
            parts: vec![PartStatus {
                part: Part::Rust,
                state: PartState::Missing,
                version: None,
                detail: None,
            }],
            installing: true,
            linux_packages_command: None,
            toolchain_bytes: 0,
            builds_bytes: 0,
        };
        model.apply(&PushEvent::Toolchain(status.clone()));
        assert!(model.installing());
        assert_eq!(model.status, Some(status));
    }
}
