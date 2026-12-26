//! Reads a Jam Goblin project folder and its logs from disk. Only `jg-service` depends on this crate.

mod load;
mod logs;
mod write;

use std::io;

pub use load::{blob_info, is_build_output, load_project, log_path, moved_files, read_chunk};
pub use logs::{append, read_lines};
pub use write::{write_config, write_file};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("the path is outside the project folder")]
    OutsideRoot,
    #[error("the file does not exist")]
    NotFound,
    #[error("the folder has no jamgoblin.toml, so it is not a Jam Goblin project")]
    NotAProject,
    #[error("the project needs schema version {needed}; update Jam Goblin to open it")]
    NewerSchema { needed: u32 },
}
