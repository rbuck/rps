use super::{IndexError, IndexSet, SourceIndex, SourceIndexState};
use crate::{SourcesList, package::SourceId};
use std::collections::BTreeSet;
impl IndexSet {
    pub fn new(sources: &SourcesList) -> Self {
        let mut result = Self::default();
        result.reconcile(sources);
        result
    }

    pub fn reconcile(&mut self, sources: &SourcesList) {
        let configured: BTreeSet<_> = sources.sources().collect();
        self.sources.retain(|source, _| configured.contains(source));
        for source in configured {
            self.sources.entry(source.clone()).or_insert(SourceIndex {
                source,
                state: SourceIndexState::Unavailable,
                last_attempt: None,
                last_success: None,
            });
        }
    }

    pub fn get(&self, source: &SourceId) -> Option<&SourceIndex> {
        self.sources.get(source)
    }

    pub fn sources(&self) -> impl Iterator<Item = &SourceIndex> {
        self.sources.values()
    }

    pub fn discard(&mut self, source: &SourceId) -> Result<(), IndexError> {
        let entry = self.sources.get_mut(source).ok_or_else(|| IndexError {
            source: Box::new(source.clone()),
            field: "unknown source".into(),
            cause: None,
        })?;
        entry.state = SourceIndexState::Unavailable;
        entry.last_success = None;
        Ok(())
    }
}
