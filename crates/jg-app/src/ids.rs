//! Stable element ids for the driver and the tests. Screen ids are those of design file 46.

use jg_protocol::jg_domain::task::Department;

pub const NEEDS_YOU_COUNT: &str = "needs-you-count";

pub fn nav(screen: &str) -> String {
    format!("nav-{screen}")
}

pub fn spot(department: Department) -> String {
    format!("spot-{}", department.as_str())
}

/// The status line under a studio spot.
pub fn status(department: Department) -> String {
    format!("status-{}", department.as_str())
}
