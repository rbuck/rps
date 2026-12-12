use crate::package::SourceId;
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum CatalogError {
    SourceMismatch(Box<SourceId>),
    InconsistentPublication,
}
impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "catalog construction: {self:?}")
    }
}
impl Error for CatalogError {}
