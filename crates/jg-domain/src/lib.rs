//! The project format and the event log. No I/O: every parser takes `&str`, and every writer returns `String`.

#[macro_use]
pub mod common;

pub mod asset;
pub mod card;
pub mod check;
pub mod decision;
pub mod event;
pub mod frontmatter;
pub mod migrate;
pub mod note;
pub mod project;
pub mod review;
pub mod rules;
pub mod snapshot;
pub mod task;
pub mod version;

/// One number for every file of the format and for the lines of the logs. A change of any of them
/// raises it, and adds a step to `migrate`.
pub const SCHEMA_VERSION: u32 = 1;
