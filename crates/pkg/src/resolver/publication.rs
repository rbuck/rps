use super::{
    PublicationRequest, PublicationResolveError, ResolvedClosure, SelectionError, loader::traverse,
    types::Candidate,
};
use crate::{PackageCoordinate, PackageId, catalog::PackageCatalog};
use std::{cmp::Ordering, collections::BTreeMap};

fn select<'a>(
    request: &PublicationRequest,
    candidates: impl Iterator<Item = Candidate<'a>>,
) -> Result<Candidate<'a>, Box<SelectionError>> {
    let mut best: Option<Candidate<'a>> = None;
    let mut ambiguous = false;
    for candidate in candidates {
        let eligible = match request {
            PublicationRequest::Latest(_) => {
                candidate.precedence != usize::MAX && candidate.version().pre.is_empty()
            }
            PublicationRequest::Exact(coordinate) => {
                candidate.precedence != usize::MAX && candidate.coordinate == coordinate
            }
            PublicationRequest::Qualified(coordinate) => {
                *candidate.coordinate == coordinate.coordinate
                    && candidate.source == &coordinate.source
            }
        };
        if !eligible {
            continue;
        }
        let Some(previous) = best else {
            best = Some(candidate);
            continue;
        };
        match candidate
            .version()
            .cmp_precedence(previous.version())
            .then_with(|| previous.precedence.cmp(&candidate.precedence))
        {
            Ordering::Greater => {
                best = Some(candidate);
                ambiguous = false;
            }
            Ordering::Equal if candidate.version() != previous.version() => ambiguous = true,
            _ => (),
        }
    }
    let best =
        best.ok_or_else(|| Box::new(SelectionError::Unavailable(Box::new(request.clone()))))?;
    if ambiguous {
        return Err(Box::new(SelectionError::Ambiguous(
            best.coordinate.id.clone(),
        )));
    }
    Ok(best)
}

pub(super) fn resolve<'a, I: Iterator<Item = Candidate<'a>>>(
    requests: &[PublicationRequest],
    candidates: impl Fn(&PackageId) -> I,
    read: impl Fn(Candidate<'a>) -> Result<super::ResolvedPublication, Box<SelectionError>>,
) -> Result<ResolvedClosure, Box<PublicationResolveError>> {
    let mut roots = Vec::new();
    let mut selected = BTreeMap::new();
    for request in requests {
        let id = match request {
            PublicationRequest::Latest(id) => id,
            PublicationRequest::Exact(c) => &c.id,
            PublicationRequest::Qualified(c) => &c.coordinate.id,
        };
        let candidate = select(request, candidates(id))
            .map_err(|e| Box::new(PublicationResolveError::Selection(e)))?;
        let qualified = crate::package::QualifiedCoordinate {
            source: candidate.source.clone(),
            coordinate: candidate.coordinate.clone(),
        };
        if let Some(previous) = selected
            .insert(qualified.coordinate.clone(), candidate)
            .map(|p| crate::package::QualifiedCoordinate {
                source: p.source.clone(),
                coordinate: p.coordinate.clone(),
            })
            && previous != qualified
        {
            return Err(Box::new(PublicationResolveError::Selection(Box::new(
                SelectionError::QualifiedConflict(Box::new(previous), Box::new(qualified)),
            ))));
        }
        roots.push(qualified.coordinate);
    }
    let (roots, publications) = traverse(
        &roots,
        |coordinate| {
            if let Some(candidate) = selected.get(coordinate) {
                return read(*candidate);
            }
            select(
                &PublicationRequest::Exact(coordinate.clone()),
                candidates(&coordinate.id),
            )
            .and_then(&read)
        },
        |p| p.coordinate(),
        |p| {
            p.publication()
                .dependencies
                .iter()
                .map(|(id, version)| PackageCoordinate {
                    id: id.clone(),
                    version: version.clone(),
                })
                .collect()
        },
    )
    .map_err(|e| Box::new(PublicationResolveError::Closure(e)))?;
    let roots = roots
        .iter()
        .map(|coordinate| publications[&coordinate.id].qualified_coordinate())
        .collect();
    Ok(ResolvedClosure {
        roots,
        publications,
    })
}

pub fn resolve_catalog(
    catalog: &PackageCatalog,
    requests: &[PublicationRequest],
) -> Result<ResolvedClosure, Box<PublicationResolveError>> {
    resolve(
        requests,
        |id| {
            catalog.candidates(id).map(|entry| Candidate {
                source: entry.source(),
                coordinate: &entry.publication().coordinate,
                precedence: entry.precedence(),
            })
        },
        |candidate| {
            let qualified = crate::package::QualifiedCoordinate {
                source: candidate.source.clone(),
                coordinate: candidate.coordinate.clone(),
            };
            let entry = catalog
                .publication(&qualified)
                .expect("selected catalog entry");
            Ok(super::ResolvedPublication::from_catalog(entry))
        },
    )
}
