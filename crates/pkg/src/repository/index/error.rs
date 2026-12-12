use crate::{package::SourceId, repository::acquisition::AcquisitionError};
use std::{error::Error, fmt};

#[derive(Debug)]
pub struct IndexError {
    pub source: Box<SourceId>,
    pub field: String,
    pub cause: Option<Box<dyn Error>>,
}
impl fmt::Display for IndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "index {:?}: invalid {}", self.source, self.field)
    }
}
impl Error for IndexError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause.as_deref()
    }
}
#[derive(Debug)]
pub enum IndexRefreshError {
    Acquisition(AcquisitionError),
    Invalid(IndexError),
    Conflict,
    InvalidTimestamp,
}
#[derive(Debug)]
pub enum IndexRestoreError {
    Inventory(String),
    MissingDocument,
    FingerprintMismatch,
    Invalid(IndexError),
    Conflict,
}
impl fmt::Display for IndexRefreshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "index refresh: {self:?}")
    }
}
impl Error for IndexRefreshError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Acquisition(e) => Some(e),
            Self::Invalid(e) => Some(e),
            _ => None,
        }
    }
}
impl fmt::Display for IndexRestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "index restore: {self:?}")
    }
}
impl Error for IndexRestoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            _ => None,
        }
    }
}
