//! Immutable, derived repository publication catalog.
mod construction;
mod error;
mod query;
mod types;

pub use error::CatalogError;
pub use types::{CatalogEntry, PackageCatalog};
