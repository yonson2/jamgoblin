use std::fs;
use std::path::Path;

use jg_domain::project::{ProjectConfig, write_project_config};

use crate::StoreError;

/// Replaces `jamgoblin.toml` through a temporary file, so a reader never sees half a file.
pub fn write_config(root: &Path, config: &ProjectConfig) -> Result<(), StoreError> {
    let temporary = root.join("jamgoblin.toml.tmp");
    fs::write(&temporary, write_project_config(config))?;
    fs::rename(&temporary, root.join("jamgoblin.toml"))?;
    Ok(())
}
