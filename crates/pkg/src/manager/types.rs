use crate::{
    PackageCatalog, ResolvedClosure, SourcesList,
    package::QualifiedCoordinate,
    repository::{acquisition::AcquisitionDispatcher, index::IndexSet},
    store::PackageStore,
};

pub struct PackageManager {
    pub(super) sources: SourcesList,
    pub(super) indexes: IndexSet,
    pub(super) catalog: PackageCatalog,
    pub(super) store: PackageStore,
    pub(super) acquisition: AcquisitionDispatcher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetOutcome {
    Reused,
    Associated,
    Acquired,
    Repaired,
}

#[derive(Debug)]
pub struct GetReport {
    pub closure: ResolvedClosure,
    pub outcomes: Vec<(QualifiedCoordinate, GetOutcome)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveTarget {
    Package(crate::PackageId),
    Coordinate(crate::PackageCoordinate),
    Qualified(QualifiedCoordinate),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RemovePolicy {
    #[default]
    ProtectDependents,
    Force,
}

#[derive(Debug, Clone)]
pub struct RemoveRequest {
    pub targets: Vec<RemoveTarget>,
    pub policy: RemovePolicy,
}

#[derive(Debug)]
pub enum CheckIssue {
    Artifact(QualifiedCoordinate, Box<crate::store::StoreError>),
    Dependency(QualifiedCoordinate, Box<crate::PublicationResolveError>),
}

/// Results for damaged retained artifacts; healthy entries are omitted.
#[derive(Debug)]
pub struct RepairReport {
    pub outcomes: Vec<(
        QualifiedCoordinate,
        Result<GetOutcome, Box<super::ManagerError>>,
    )>,
}
