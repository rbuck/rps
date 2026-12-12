use crate::{ExactVersionSelector, Package, PackageCoordinate, Resolver, Url};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageLocation {
    pub coordinate: PackageCoordinate,
    pub uri: Url,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositorySpec {
    pub uri: Url,
    pub distributions: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SourcesList {
    pub(super) repositories: Vec<RepositorySpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcesSnapshot {
    pub schema_version: String,
    pub repositories: Vec<RepositorySpec>,
}

/// In-memory package repository with independent logical partitions.
#[derive(Debug, Default)]
pub struct MemoryPackageSource {
    pub(super) packages: BTreeMap<String, Package>,
}

/// Resolves memory repository URIs against an owned package store.
#[derive(Debug)]
pub struct MemoryResolver {
    pub(super) source: MemoryPackageSource,
    pub(super) selector: ExactVersionSelector,
}

/// Resolves exact package coordinates across configured repositories.
pub struct SourcesResolver {
    pub(super) sources: SourcesList,
    pub(super) resolvers: Vec<Box<dyn Resolver>>,
}
