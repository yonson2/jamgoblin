use std::fs;
use std::path::Path;

use jg_domain::common::RelPath;
use jg_domain::project::{ProjectConfig, write_project_config};

use crate::StoreError;

/// Replaces `jamgoblin.toml` through a temporary file, so a reader never sees half a file.
pub fn write_config(root: &Path, config: &ProjectConfig) -> Result<(), StoreError> {
    let path = RelPath::new("jamgoblin.toml");
    write_file(root, &path, &write_project_config(config))
}

/// Writes one of the project's text files through a temporary file.
pub fn write_file(root: &Path, path: &RelPath, text: &str) -> Result<(), StoreError> {
    let file = root.join(path.as_str());
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = root.join(format!("{path}.tmp"));
    fs::write(&temporary, text)?;
    fs::rename(&temporary, file)?;
    Ok(())
}
