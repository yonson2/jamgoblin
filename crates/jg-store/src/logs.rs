use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::Path;

use jg_domain::check::CheckFailure;
use jg_domain::common::RelPath;
use jg_domain::event::{EventLine, is_live_only, parse_line, write_line};

use crate::StoreError;

/// Parses every line of a log. Lines that do not parse become failures.
pub(crate) fn parse_log(path: &RelPath, text: &str) -> (Vec<EventLine>, Vec<CheckFailure>) {
    let mut lines = Vec::new();
    let mut failures = Vec::new();
    for (text, line_no) in text.lines().zip(1u32..) {
        match parse_line(path, line_no, text) {
            Ok(line) => lines.push(line),
            Err(failure) => failures.push(failure),
        }
    }
    (lines, failures)
}

/// Reads at most `max` file lines, starting at line index `from`. Lines that do not parse are left out.
pub fn read_lines(path: &Path, from: u32, max: u32) -> Result<Vec<EventLine>, StoreError> {
    let text = fs::read_to_string(path)?;
    let name = RelPath::new(path.file_name().unwrap_or_default().to_string_lossy());
    Ok(text
        .lines()
        .zip(1u32..)
        .skip(from as usize)
        .take(max as usize)
        .filter_map(|(text, line_no)| parse_line(&name, line_no, text).ok())
        .collect())
}

/// Appends one line. Live-only events are skipped.
pub fn append(path: &Path, line: &EventLine) -> Result<(), StoreError> {
    if is_live_only(&line.event) {
        return Ok(());
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{}", write_line(line))?;
    Ok(())
}
