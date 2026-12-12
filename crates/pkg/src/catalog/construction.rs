use super::{CatalogEntry, CatalogError, PackageCatalog};
use crate::{
    SourcesList,
    repository::index::{IndexSet, IndexStatus, SourceIndexState, validate_consistency},
};

impl PackageCatalog {
    pub fn build(sources: &SourcesList, indexes: &IndexSet) -> Result<Self, Box<CatalogError>> {
        let mut result = Self::default();
        let mut eligible = Vec::new();
        for (precedence, source) in sources.sources().enumerate() {
            let Some(state) = indexes.get(&source) else {
                continue;
            };
            let (index, freshness) = match state.state() {
                SourceIndexState::Current(index) => (index, IndexStatus::Current),
                SourceIndexState::Stale(index) => (index, IndexStatus::Stale),
                SourceIndexState::Unavailable => continue,
            };
            if state.source() != &source || index.source() != &source {
                return Err(Box::new(CatalogError::SourceMismatch(Box::new(source))));
            }
            eligible.push(index);
            for publication in index.publications() {
                result
                    .packages
                    .entry(publication.coordinate.id.clone())
                    .or_default()
                    .entry(publication.coordinate.version.clone())
                    .or_default()
                    .push(CatalogEntry {
                        source: source.clone(),
                        publication: publication.clone(),
                        freshness,
                        precedence,
                    });
            }
        }
        if !validate_consistency(eligible.into_iter()) {
            return Err(Box::new(CatalogError::InconsistentPublication));
        }
        Ok(result)
    }
}
