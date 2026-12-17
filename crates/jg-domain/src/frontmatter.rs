//! A Markdown file with a TOML header between two `+++` lines.

use toml_edit::{DocumentMut, Item};

const FENCE: &str = "+++";

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrontmatterError {
    #[error("the file must start with a line \"+++\"")]
    NoStart,
    #[error("the header that starts on line 1 has no closing line \"+++\"")]
    NoEnd,
}

impl FrontmatterError {
    pub fn line(self) -> u32 {
        1
    }
}

/// Splits a file into its header (without the `+++` lines) and its body.
pub fn split(text: &str) -> Result<(&str, &str), FrontmatterError> {
    let rest = text
        .strip_prefix(FENCE)
        .and_then(|rest| rest.strip_prefix('\n'))
        .ok_or(FrontmatterError::NoStart)?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches('\n') == FENCE {
            return Ok((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    Err(FrontmatterError::NoEnd)
}

/// Joins a header (ending in a newline) and a body.
pub fn join(header: &str, body: &str) -> String {
    format!("{FENCE}\n{header}{FENCE}\n{body}")
}

/// Sets one top-level field. Every other byte of the header stays the same.
pub fn set_field(
    header: &str,
    key: &str,
    value: impl Into<toml_edit::Value>,
) -> Result<String, toml_edit::TomlError> {
    let mut doc: DocumentMut = header.parse()?;
    match doc.get_mut(key).and_then(Item::as_value_mut) {
        Some(old) => {
            let decor = old.decor().clone();
            *old = value.into();
            *old.decor_mut() = decor;
        }
        None => doc[key] = toml_edit::value(value),
    }
    Ok(doc.to_string())
}
