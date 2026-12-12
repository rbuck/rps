use crate::ManifestError;
use std::{error::Error, fmt, io};

#[derive(Debug)]
pub enum ArtifactError {
    Io(io::Error),
    Manifest(Box<ManifestError>),
    Invalid(&'static str),
    IntegrityMismatch,
}

impl fmt::Display for ArtifactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "artifact I/O: {error}"),
            Self::Manifest(error) => write!(f, "artifact manifest: {error}"),
            Self::Invalid(reason) => write!(f, "invalid artifact: {reason}"),
            Self::IntegrityMismatch => write!(f, "artifact integrity mismatch"),
        }
    }
}

impl Error for ArtifactError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Manifest(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}

impl From<io::Error> for ArtifactError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<Box<ManifestError>> for ArtifactError {
    fn from(error: Box<ManifestError>) -> Self {
        Self::Manifest(error)
    }
}
