use super::{IndexRefreshError, IndexRestoreError};
use crate::{
    PackageCoordinate, PackageId, Version,
    package::{QualifiedCoordinate, SourceId, artifact::ArtifactIntegrity},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use toml::value::Datetime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publication {
    pub coordinate: PackageCoordinate,
    pub description: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub license: String,
    pub dependencies: BTreeMap<PackageId, Version>,
    pub filename: String,
    pub integrity: ArtifactIntegrity,
}

#[derive(Debug, Clone)]
pub struct RepositoryIndex {
    pub(super) source: SourceId,
    pub(super) publications: BTreeMap<PackageCoordinate, Publication>,
    pub(super) document: Vec<u8>,
    pub(super) fingerprint: [u8; 32],
}
impl RepositoryIndex {
    pub fn source(&self) -> &SourceId {
        &self.source
    }

    pub fn document(&self) -> &[u8] {
        &self.document
    }

    pub fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }

    pub fn publications(&self) -> impl Iterator<Item = &Publication> {
        self.publications.values()
    }

    pub fn get(&self, coordinate: &PackageCoordinate) -> Option<&Publication> {
        self.publications.get(coordinate)
    }

    pub fn len(&self) -> usize {
        self.publications.len()
    }

    pub fn is_empty(&self) -> bool {
        self.publications.is_empty()
    }
}

#[derive(Debug, Clone)]
pub enum SourceIndexState {
    Current(RepositoryIndex),
    Stale(RepositoryIndex),
    Unavailable,
}
#[derive(Debug, Clone)]
pub struct SourceIndex {
    pub(super) source: SourceId,
    pub(super) state: SourceIndexState,
    pub(super) last_attempt: Option<Datetime>,
    pub(super) last_success: Option<Datetime>,
}
impl SourceIndex {
    pub fn source(&self) -> &SourceId {
        &self.source
    }

    pub fn state(&self) -> &SourceIndexState {
        &self.state
    }

    pub fn index(&self) -> Option<&RepositoryIndex> {
        match &self.state {
            SourceIndexState::Current(i) | SourceIndexState::Stale(i) => Some(i),
            SourceIndexState::Unavailable => None,
        }
    }

    pub fn last_attempt(&self) -> Option<Datetime> {
        self.last_attempt
    }

    pub fn last_success(&self) -> Option<Datetime> {
        self.last_success
    }
}
#[derive(Debug, Default, Clone)]
pub struct IndexSet {
    pub(super) sources: BTreeMap<SourceId, SourceIndex>,
}
#[derive(Debug, Clone)]
pub struct PublicationEvidence {
    pub coordinate: QualifiedCoordinate,
    pub integrity: ArtifactIntegrity,
}
#[derive(Debug)]
pub struct RefreshReport {
    pub sources: Vec<SourceRefreshResult>,
}
#[derive(Debug)]
pub struct SourceRefreshResult {
    pub source: SourceId,
    pub outcome: RefreshOutcome,
}
#[derive(Debug)]
pub enum RefreshOutcome {
    Updated,
    Unchanged,
    Stale { error: IndexRefreshError },
    Unavailable { error: IndexRefreshError },
}
#[derive(Debug, Default)]
pub struct RestoreReport {
    pub failures: BTreeMap<SourceId, IndexRestoreError>,
}
#[derive(Debug, Clone)]
pub struct IndexSnapshot {
    pub inventory: IndexInventory,
    pub documents: BTreeMap<SourceId, Vec<u8>>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexInventory {
    pub schema_version: String,
    pub indexes: Vec<IndexInventoryEntry>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexInventoryEntry {
    pub repository: crate::Url,
    pub distribution: String,
    pub state: IndexStatus,
    pub last_attempt: Option<Datetime>,
    pub last_success: Option<Datetime>,
    pub sha256: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndexStatus {
    Current,
    Stale,
    Unavailable,
}
