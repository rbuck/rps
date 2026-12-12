use crate::package::artifact::ArtifactError;
use std::{error::Error, fmt, io};

#[derive(Debug)]
pub enum StoreError {
    NotFound,
    InvalidInventory,
    PublicationConflict,
    PendingRemoval,
    InvalidReceipt,
    Artifact(ArtifactError),
    Io(io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "package not retained"),
            Self::InvalidInventory => write!(f, "invalid store inventory"),
            Self::PublicationConflict => write!(f, "immutable publication conflict"),
            Self::PendingRemoval => write!(f, "removal awaiting persistence"),
            Self::InvalidReceipt => write!(f, "invalid removal receipt"),
            Self::Artifact(error) => write!(f, "{error}"),
            Self::Io(error) => write!(f, "store I/O: {error}"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Artifact(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ArtifactError> for StoreError {
    fn from(error: ArtifactError) -> Self {
        Self::Artifact(error)
    }
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
