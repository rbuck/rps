//! Deliberately retained, verified package artifacts and provenance.

mod error;
mod filesystem;
mod inventory;
mod operations;
mod types;

pub use error::StoreError;
pub use types::{PackageStore, RemovedPackage, RemovedPackages, StoreInventory, StoredPackage};
