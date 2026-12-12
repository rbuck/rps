use super::{
    IndexRefreshError, IndexSet, PublicationEvidence, RefreshOutcome, RefreshReport,
    RepositoryIndex, SourceIndexState, SourceRefreshResult,
    consistency::conflicts,
    inventory::{later, utc},
    parser::MAX_INDEX,
};
use crate::{
    SourcesList,
    package::SourceId,
    repository::{
        acquisition::{AcquisitionDispatcher, AcquisitionError, AcquisitionLimits},
        layout::index_path,
    },
};
use std::collections::BTreeMap;
use toml::value::Datetime;

fn acquire(
    source: &SourceId,
    acquirer: &AcquisitionDispatcher,
) -> Result<RepositoryIndex, IndexRefreshError> {
    let path = index_path(source)
        .map_err(|_| IndexRefreshError::Acquisition(AcquisitionError::InvalidResourcePath))?;
    let bytes = acquirer
        .acquire(
            &source.uri,
            &path,
            &AcquisitionLimits {
                max_bytes: MAX_INDEX,
            },
        )
        .map_err(IndexRefreshError::Acquisition)?;
    RepositoryIndex::parse(source.clone(), bytes).map_err(IndexRefreshError::Invalid)
}
impl IndexSet {
    pub fn refresh(
        &mut self,
        sources: &SourcesList,
        acquirer: &AcquisitionDispatcher,
        evidence: &[PublicationEvidence],
        attempted_at: Datetime,
    ) -> RefreshReport {
        self.reconcile(sources);
        let mut candidates = BTreeMap::new();
        let mut errors = BTreeMap::new();
        for source in sources.sources() {
            let previous = &self.sources[&source];
            if !utc(attempted_at)
                || previous
                    .last_attempt
                    .is_some_and(|t| later(t, attempted_at))
                || previous
                    .last_success
                    .is_some_and(|t| later(t, attempted_at))
            {
                errors.insert(source, IndexRefreshError::InvalidTimestamp);
                continue;
            }
            match acquire(&source, acquirer) {
                Ok(index) => {
                    candidates.insert(source, index);
                }
                Err(error) => {
                    errors.insert(source, error);
                }
            }
        }
        for source in conflicts(
            self.sources.values().filter_map(|s| s.index()),
            &candidates,
            evidence,
        ) {
            candidates.remove(&source);
            errors.insert(source, IndexRefreshError::Conflict);
        }
        let mut report = RefreshReport {
            sources: Vec::new(),
        };
        for source in sources.sources() {
            let entry = self.sources.get_mut(&source).expect("reconciled source");
            let outcome = if let Some(index) = candidates.remove(&source) {
                let unchanged = entry
                    .index()
                    .is_some_and(|old| old.fingerprint() == index.fingerprint());
                entry.state = SourceIndexState::Current(index);
                entry.last_attempt = Some(attempted_at);
                entry.last_success = Some(attempted_at);
                if unchanged {
                    RefreshOutcome::Unchanged
                } else {
                    RefreshOutcome::Updated
                }
            } else {
                let error = errors.remove(&source).expect("candidate or error");
                if !matches!(&error, IndexRefreshError::InvalidTimestamp) {
                    entry.last_attempt = Some(attempted_at);
                }
                match std::mem::replace(&mut entry.state, SourceIndexState::Unavailable) {
                    SourceIndexState::Current(index) | SourceIndexState::Stale(index) => {
                        entry.state = SourceIndexState::Stale(index);
                        RefreshOutcome::Stale { error }
                    }
                    SourceIndexState::Unavailable => RefreshOutcome::Unavailable { error },
                }
            };
            report.sources.push(SourceRefreshResult { source, outcome });
        }
        report
    }
}
impl RefreshReport {
    pub fn updated_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|s| matches!(s.outcome, RefreshOutcome::Updated))
            .count()
    }

    pub fn unchanged_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|s| matches!(s.outcome, RefreshOutcome::Unchanged))
            .count()
    }

    pub fn stale_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|s| matches!(s.outcome, RefreshOutcome::Stale { .. }))
            .count()
    }

    pub fn unavailable_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|s| matches!(s.outcome, RefreshOutcome::Unavailable { .. }))
            .count()
    }

    pub fn has_failures(&self) -> bool {
        self.stale_count() + self.unavailable_count() != 0
    }
}
