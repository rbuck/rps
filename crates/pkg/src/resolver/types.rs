use crate::{
    PackageCoordinate, PackageId, Version,
    package::{QualifiedCoordinate, SourceId},
    repository::index::Publication,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub enum PublicationRequest {
    Latest(PackageId),
    Exact(PackageCoordinate),
    Qualified(QualifiedCoordinate),
}

#[derive(Debug, Clone)]
pub struct ResolvedPublication {
    pub(super) source: SourceId,
    pub(super) publication: Publication,
}
impl ResolvedPublication {
    pub(crate) fn from_catalog(entry: &crate::CatalogEntry) -> Self {
        Self {
            source: entry.source().clone(),
            publication: entry.publication().clone(),
        }
    }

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
}

#[derive(Debug, Clone)]
pub struct ResolvedClosure {
    pub(super) roots: Vec<QualifiedCoordinate>,
    pub(super) publications: BTreeMap<PackageId, ResolvedPublication>,
}
impl ResolvedClosure {
    pub fn roots(&self) -> impl Iterator<Item = &QualifiedCoordinate> {
        self.roots.iter()
    }

    pub fn publications(&self) -> impl Iterator<Item = &ResolvedPublication> {
        self.publications.values()
    }

    pub fn get(&self, package: &PackageId) -> Option<&ResolvedPublication> {
        self.publications.get(package)
    }

    pub fn len(&self) -> usize {
        self.publications.len()
    }

    pub fn is_empty(&self) -> bool {
        self.publications.is_empty()
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Candidate<'a> {
    pub source: &'a SourceId,
    pub coordinate: &'a PackageCoordinate,
    pub precedence: usize,
}
impl Candidate<'_> {
    pub fn version(&self) -> &Version {
        &self.coordinate.version
    }
}

pub(super) type Traversal<T> = (Vec<PackageCoordinate>, BTreeMap<PackageId, T>);
