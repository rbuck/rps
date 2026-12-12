//! Distribution artifacts, independent of repository acquisition and installation.

mod error;
mod integrity;
mod reader;
mod types;
mod writer;

pub use error::ArtifactError;
pub use integrity::ArtifactIntegrity;
pub use types::{Artifact, ArtifactContents};

pub(crate) use types::MAX_ARCHIVE;
pub(crate) use types::artifact_filename;
