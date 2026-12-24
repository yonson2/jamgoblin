//! Project format v0 and event log v0. No I/O: every parser takes `&str`, and every writer returns `String`.

#[macro_use]
pub mod common;

pub mod asset;
pub mod card;
pub mod check;
pub mod decision;
pub mod event;
pub mod frontmatter;
pub mod note;
pub mod project;
pub mod review;
pub mod rules;
pub mod snapshot;
pub mod task;
pub mod version;

pub const SCHEMA_VERSION: u32 = 0;
pub const EVENT_VERSION: u32 = 0;
