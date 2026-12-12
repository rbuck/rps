use super::{
    IndexInventory, IndexInventoryEntry, IndexRestoreError, IndexSet, IndexSnapshot, IndexStatus,
    PublicationEvidence, RepositoryIndex, RestoreReport, SourceIndexState, consistency::conflicts,
    inventory::hex, parser::digest,
};
use crate::{SourcesList, package::artifact::ArtifactIntegrity};
use std::collections::BTreeMap;
impl IndexSet {
    pub fn snapshot(&self) -> IndexSnapshot {
        let mut inventory = IndexInventory {
            schema_version: "1.0.0".into(),
            indexes: Vec::new(),
        };
        let mut documents = BTreeMap::new();
        for entry in self.sources() {
            let state = match &entry.state {
                SourceIndexState::Current(_) => IndexStatus::Current,
                SourceIndexState::Stale(_) => IndexStatus::Stale,
                SourceIndexState::Unavailable => IndexStatus::Unavailable,
            };
            let sha256 = entry.index().map(|i| {
                documents.insert(entry.source.clone(), i.document().to_vec());
                hex(i.fingerprint())
            });
            inventory.indexes.push(IndexInventoryEntry {
                repository: entry.source.uri.clone(),
                distribution: entry.source.distribution.clone(),
                state,
                last_attempt: entry.last_attempt,
                last_success: entry.last_success,
                sha256,
            });
        }
        IndexSnapshot {
            inventory,
            documents,
        }
    }

    pub fn restore(
        sources: &SourcesList,
        mut snapshot: IndexSnapshot,
        evidence: &[PublicationEvidence],
    ) -> Result<(Self, RestoreReport), IndexRestoreError> {
        snapshot.inventory.validate()?;
        let mut result = Self::new(sources);
        let mut report = RestoreReport::default();
        let mut candidates = BTreeMap::new();
        let mut statuses = BTreeMap::new();
        for metadata in snapshot.inventory.indexes {
            let source = metadata.source();
            let Some(entry) = result.sources.get_mut(&source) else {
                continue;
            };
            entry.last_attempt = metadata.last_attempt;
            entry.last_success = metadata.last_success;
            if metadata.state == IndexStatus::Unavailable {
                continue;
            }
            let candidate = (|| {
                let bytes = snapshot
                    .documents
                    .remove(&source)
                    .ok_or(IndexRestoreError::MissingDocument)?;
                if metadata.sha256.as_deref().and_then(digest)
                    != Some(ArtifactIntegrity::calculate(&bytes).sha256)
                {
                    return Err(IndexRestoreError::FingerprintMismatch);
                }
                RepositoryIndex::parse(source.clone(), bytes).map_err(IndexRestoreError::Invalid)
            })();
            match candidate {
                Ok(index) => {
                    candidates.insert(source.clone(), index);
                    statuses.insert(source, metadata.state);
                }
                Err(error) => {
                    report.failures.insert(source, error);
                }
            }
        }
        for source in conflicts(std::iter::empty(), &candidates, evidence) {
            candidates.remove(&source);
            report.failures.insert(source, IndexRestoreError::Conflict);
        }
        for (source, index) in candidates {
            result
                .sources
                .get_mut(&source)
                .expect("configured source")
                .state = if statuses[&source] == IndexStatus::Current {
                SourceIndexState::Current(index)
            } else {
                SourceIndexState::Stale(index)
            };
        }
        Ok((result, report))
    }
}
