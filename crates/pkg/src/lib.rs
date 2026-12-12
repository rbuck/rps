//! Package metadata, acquisition and dependency resolution.

#![forbid(unsafe_code)]

pub mod catalog;
pub mod manager;
pub mod package;
pub mod publisher;
pub mod repository;
pub mod resolver;
pub mod store;

pub use catalog::{CatalogEntry, CatalogError, PackageCatalog};
pub use package::{
    ManifestError, Package, PackageCoordinate, PackageId, PackageSpec, SymbolReference, Version,
};
pub use repository::{
    MemoryPackageSource, MemoryResolver, PackageLocation, RepositoryError, RepositorySpec,
    ResolveError, Resolver, SourcesList, SourcesResolver, Url,
};
pub use resolver::{
    ExactVersionSelector, LoadError, LoadRequest, Loader, PackageClosure, PackageSource,
    VersionSelector,
};
pub use resolver::{
    PublicationRequest, PublicationResolveError, ResolvedClosure, ResolvedPublication,
    SelectionError, resolve_catalog, resolve_local,
};

pub use manager::{
    CheckIssue, GetOutcome, GetReport, ManagerError, PackageManager, RemovePolicy, RemoveRequest,
    RemoveTarget, RepairReport,
};
