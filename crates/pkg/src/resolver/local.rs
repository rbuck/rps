use super::{
    PublicationRequest, PublicationResolveError, ResolvedClosure, ResolvedPublication,
    SelectionError, publication::resolve, types::Candidate,
};
use crate::{package::QualifiedCoordinate, repository::index::Publication};
use std::collections::{BTreeMap, BTreeSet};

/// Resolve retained identities first, reading only selected archives.
pub fn resolve_local(
    store: &crate::store::PackageStore,
    sources: &crate::SourcesList,
    requests: &[PublicationRequest],
) -> Result<ResolvedClosure, Box<PublicationResolveError>> {
    resolve_local_excluding(store, sources, requests, &BTreeSet::new())
}

pub(crate) fn resolve_local_excluding(
    store: &crate::store::PackageStore,
    sources: &crate::SourcesList,
    requests: &[PublicationRequest],
    excluded: &BTreeSet<QualifiedCoordinate>,
) -> Result<ResolvedClosure, Box<PublicationResolveError>> {
    let precedence: BTreeMap<_, _> = sources
        .sources()
        .enumerate()
        .map(|(rank, source)| (source, rank))
        .collect();
    resolve(
        requests,
        |id| {
            store
                .list()
                .filter_map(|entry| {
                    if &entry.coordinate.coordinate.id != id || excluded.contains(&entry.coordinate)
                    {
                        return None;
                    }
                    let rank = precedence
                        .get(&entry.coordinate.source)
                        .copied()
                        .unwrap_or(usize::MAX);
                    Some(Candidate {
                        source: &entry.coordinate.source,
                        coordinate: &entry.coordinate.coordinate,
                        precedence: rank,
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
        },
        |candidate| {
            let qualified = QualifiedCoordinate {
                source: candidate.source.clone(),
                coordinate: candidate.coordinate.clone(),
            };
            let entry = store.get(&qualified).expect("selected inventory entry");
            let package = store
                .read(&qualified)
                .map_err(|e| Box::new(SelectionError::Store(Box::new(e))))?;
            let invalid = || Box::new(SelectionError::InvalidMetadata(Box::new(qualified.clone())));
            let description = package
                .spec
                .metadata
                .get("description")
                .and_then(toml::Value::as_str)
                .ok_or_else(invalid)?
                .to_owned();
            let license = package
                .spec
                .metadata
                .get("license")
                .and_then(toml::Value::as_str)
                .ok_or_else(invalid)?
                .to_owned();
            let categories = package.spec.categories().map(str::to_owned).collect();
            let keywords = package.spec.keywords().map(str::to_owned).collect();
            let coordinate = package.spec.coordinate;
            let filename = format!(
                "pool/{}",
                crate::package::artifact::artifact_filename(&coordinate)
            );
            let dependencies = package
                .spec
                .dependencies
                .into_iter()
                .map(|c| (c.id, c.version))
                .collect();
            Ok(ResolvedPublication {
                source: qualified.source,
                publication: Publication {
                    coordinate,
                    description,
                    categories,
                    keywords,
                    license,
                    dependencies,
                    filename,
                    integrity: entry.artifact.clone(),
                },
            })
        },
    )
}
