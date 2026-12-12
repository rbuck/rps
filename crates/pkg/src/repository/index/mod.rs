//! Validated repository indexes and application-owned snapshots.
mod consistency;
mod error;
mod inventory;
mod parser;
mod refresh;
mod snapshot;
mod state;
mod types;

pub(crate) use consistency::validate_consistency;
pub use error::{IndexError, IndexRefreshError, IndexRestoreError};
pub use inventory::index_filename;
pub use types::*;

pub(crate) use parser::MAX_INDEX;
