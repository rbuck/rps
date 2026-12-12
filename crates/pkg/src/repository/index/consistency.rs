use super::{Publication, PublicationEvidence, RepositoryIndex};
use crate::{
    PackageCoordinate, Url,
    package::{SourceId, artifact::ArtifactIntegrity},
};
use std::collections::{BTreeMap, BTreeSet};

// Established evidence takes precedence; mutually conflicting new candidates
// are rejected symmetrically, independent of acquisition order.
pub(super) fn conflicts<'a>(
    established: impl Iterator<Item = &'a RepositoryIndex>,
    candidates: &BTreeMap<SourceId, impl std::borrow::Borrow<RepositoryIndex>>,
    evidence: &[PublicationEvidence],
) -> BTreeSet<SourceId> {
    type Key = (Url, PackageCoordinate);
    let mut known: BTreeMap<Key, Vec<&Publication>> = BTreeMap::new();
    let mut retained: BTreeMap<Key, Vec<&ArtifactIntegrity>> = BTreeMap::new();
    for index in established {
        for p in index.publications() {
            known
                .entry((index.source().uri.clone(), p.coordinate.clone()))
                .or_default()
                .push(p);
        }
    }
    for e in evidence {
        retained
            .entry((
                e.coordinate.source.uri.clone(),
                e.coordinate.coordinate.clone(),
            ))
            .or_default()
            .push(&e.integrity);
    }
    let mut rejected = BTreeSet::new();
    let mut pending: BTreeMap<Key, Vec<(&SourceId, &Publication)>> = BTreeMap::new();
    for (source, index) in candidates {
        for p in index.borrow().publications() {
            let key = (source.uri.clone(), p.coordinate.clone());
            if known
                .get(&key)
                .is_some_and(|v| v.iter().any(|old| *old != p))
                || retained
                    .get(&key)
                    .is_some_and(|v| v.iter().any(|old| *old != &p.integrity))
            {
                rejected.insert(source.clone());
            }
            pending.entry(key).or_default().push((source, p));
        }
    }
    // Ignore candidates already rejected by established evidence when comparing new ones.
    let mut mutual = BTreeSet::new();
    for entries in pending.values() {
        let eligible: Vec<_> = entries
            .iter()
            .copied()
            .filter(|(s, _)| !rejected.contains(*s))
            .collect();
        if let Some((_, first)) = eligible.first().copied()
            && eligible.iter().any(|(_, p)| *p != first)
        {
            for (source, _) in eligible {
                mutual.insert(source.clone());
            }
        }
    }
    rejected.extend(mutual);
    rejected
}

pub(crate) fn validate_consistency<'a>(indexes: impl Iterator<Item = &'a RepositoryIndex>) -> bool {
    let candidates: BTreeMap<_, _> = indexes
        .map(|index| (index.source().clone(), index))
        .collect();
    conflicts(std::iter::empty(), &candidates, &[]).is_empty()
}
