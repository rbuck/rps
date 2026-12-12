use crate::{
    PackageCoordinate, PackageId, Version,
    package::{QualifiedCoordinate, SourceId},
    repository::index::{IndexStatus, Publication},
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct PackageCatalog {
    pub(super) packages: BTreeMap<PackageId, BTreeMap<Version, Vec<CatalogEntry>>>,
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub(super) source: SourceId,
    pub(super) publication: Publication,
    pub(super) freshness: IndexStatus,
    pub(super) precedence: usize,
}

impl CatalogEntry {
    pub fn source(&self) -> &SourceId {
        &self.source
    }

    pub fn publication(&self) -> &Publication {
        &self.publication
    }

    pub fn coordinate(&self) -> &PackageCoordinate {
        &self.publication.coordinate
    }

    pub fn qualified_coordinate(&self) -> QualifiedCoordinate {
        QualifiedCoordinate {
            source: self.source.clone(),
            coordinate: self.coordinate().clone(),
        }
    }

    pub fn freshness(&self) -> IndexStatus {
        self.freshness
    }

    pub fn precedence(&self) -> usize {
        self.precedence
    }
}
