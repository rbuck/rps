pub mod artifact;
mod manifest;
mod types;

pub use manifest::ManifestError;
pub use types::{
    Package, PackageCoordinate, PackageId, PackageSpec, QualifiedCoordinate, SourceId,
    SymbolReference, Version,
};

pub(crate) use manifest::{valid_name, valid_tags};
