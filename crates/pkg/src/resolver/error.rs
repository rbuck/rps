use super::{LoadError, PublicationRequest};
use crate::{PackageId, package::QualifiedCoordinate, store::StoreError};
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum SelectionError {
    Unavailable(Box<PublicationRequest>),
    Ambiguous(PackageId),
    Store(Box<StoreError>),
    InvalidMetadata(Box<QualifiedCoordinate>),
    QualifiedConflict(Box<QualifiedCoordinate>, Box<QualifiedCoordinate>),
}
impl fmt::Display for SelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "publication selection: {self:?}")
    }
}
impl Error for SelectionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Store(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum PublicationResolveError {
    Selection(Box<SelectionError>),
    Closure(Box<LoadError<Box<SelectionError>>>),
    Store(Box<StoreError>),
    InvalidMetadata(Box<QualifiedCoordinate>),
}
impl fmt::Display for PublicationResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "publication resolution: {self:?}")
    }
}
impl Error for PublicationResolveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Selection(e) => Some(e.as_ref()),
            Self::Closure(e) => Some(e.as_ref()),
            Self::Store(e) => Some(e.as_ref()),
            Self::InvalidMetadata(_) => None,
        }
    }
}
