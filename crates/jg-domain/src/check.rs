use std::fmt;

use serde::{Deserialize, Serialize};

use crate::common::RelPath;

/// One problem in one file. `problem` is in plain words, because the UI shows it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CheckFailure {
    pub file: RelPath,
    pub line: Option<u32>,
    pub problem: String,
}

impl CheckFailure {
    pub fn new(file: &RelPath, line: Option<u32>, problem: impl Into<String>) -> Self {
        Self {
            file: file.clone(),
            line,
            problem: problem.into(),
        }
    }
}

impl fmt::Display for CheckFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}: {}", self.file, self.problem),
            None => write!(f, "{}: {}", self.file, self.problem),
        }
    }
}
