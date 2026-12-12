use crate::package::{QualifiedCoordinate, artifact::ArtifactIntegrity};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPackage {
    pub coordinate: QualifiedCoordinate,
    pub artifact: ArtifactIntegrity,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoreInventory {
    pub packages: Vec<StoredPackage>,
}

#[derive(Debug)]
pub struct PackageStore {
    pub(super) directory: PathBuf,
    pub(super) entries: BTreeMap<QualifiedCoordinate, StoredPackage>,
    pub(super) pending: Option<Vec<StoredPackage>>,
}

/// Receipt for a logical removal awaiting durable application persistence.
#[derive(Debug)]
pub struct RemovedPackage {
    pub(super) package: StoredPackage,
}

/// Receipt for a staged batch awaiting durable inventory persistence.
#[derive(Debug)]
pub struct RemovedPackages {
    pub(super) packages: Vec<StoredPackage>,
}

impl RemovedPackages {
    pub fn packages(&self) -> &[StoredPackage] {
        &self.packages
    }
}
