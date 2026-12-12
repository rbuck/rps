use super::types::Traversal;
use crate::{PackageClosure, PackageCoordinate, PackageId, PackageSource};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

/// Request to acquire packages and their transitive dependencies.
#[derive(Debug, Clone)]
pub struct LoadRequest {
    pub programs: Vec<PackageCoordinate>,
}

/// Protocol-independent package loader.
pub struct Loader<S: PackageSource> {
    source: S,
}

/// Failure to construct a consistent exact-version dependency closure.
#[derive(Debug)]
pub enum LoadError<E> {
    EmptyRequest,
    Acquisition {
        requested: PackageCoordinate,
        required_by: Option<PackageCoordinate>,
        source: E,
    },
    CoordinateMismatch {
        requested: PackageCoordinate,
        actual: PackageCoordinate,
    },
    VersionConflict {
        selected: PackageCoordinate,
        selected_by: Option<PackageCoordinate>,
        requested: PackageCoordinate,
        required_by: Option<PackageCoordinate>,
    },
}

impl<E: fmt::Display> fmt::Display for LoadError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRequest => write!(f, "no packages requested"),
            Self::Acquisition {
                requested,
                required_by,
                source,
            } => write!(
                f,
                "cannot acquire {requested:?} required by {required_by:?}: {source}"
            ),
            Self::CoordinateMismatch { requested, actual } => {
                write!(f, "requested {requested:?}, acquired {actual:?}")
            }
            Self::VersionConflict {
                selected,
                selected_by,
                requested,
                required_by,
            } => write!(
                f,
                "version conflict: {selected:?} required by {selected_by:?}; {requested:?} required by {required_by:?}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for LoadError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Acquisition { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl<S: PackageSource> Loader<S> {
    pub fn new(source: S) -> Self {
        Self { source }
    }

    /// Acquire each exact coordinate once. Cycles terminate through deduplication.
    /// No partial closure is returned on failure.
    pub fn load(&self, request: &LoadRequest) -> Result<PackageClosure, Box<LoadError<S::Error>>> {
        let (roots, packages) = traverse(
            &request.programs,
            |id| self.source.acquire(id),
            |p| &p.spec.coordinate,
            |p| p.spec.dependencies.clone(),
        )?;
        Ok(PackageClosure { roots, packages })
    }
}

pub(super) fn traverse<T, E>(
    programs: &[PackageCoordinate],
    acquire: impl Fn(&PackageCoordinate) -> Result<T, E>,
    coordinate: impl Fn(&T) -> &PackageCoordinate,
    dependencies: impl Fn(&T) -> Vec<PackageCoordinate>,
) -> Result<Traversal<T>, Box<LoadError<E>>> {
    let mut seen = BTreeSet::new();
    let roots: Vec<_> = programs
        .iter()
        .filter(|coordinate| seen.insert((**coordinate).clone()))
        .cloned()
        .collect();
    if roots.is_empty() {
        return Err(Box::new(LoadError::EmptyRequest));
    }
    let mut pending: VecDeque<_> = roots
        .iter()
        .cloned()
        .map(|coordinate| (coordinate, None))
        .collect();
    let mut packages = BTreeMap::<PackageId, T>::new();
    let mut origins = BTreeMap::<PackageId, Option<PackageCoordinate>>::new();
    while let Some((requested, required_by)) = pending.pop_front() {
        if let Some(existing) = packages.get(&requested.id) {
            if *coordinate(existing) != requested {
                return Err(Box::new(LoadError::VersionConflict {
                    selected: coordinate(existing).clone(),
                    selected_by: origins[&requested.id].clone(),
                    requested,
                    required_by,
                }));
            }
            continue;
        }
        let package = acquire(&requested).map_err(|source| {
            Box::new(LoadError::Acquisition {
                requested: requested.clone(),
                required_by: required_by.clone(),
                source,
            })
        })?;
        if coordinate(&package) != &requested {
            return Err(Box::new(LoadError::CoordinateMismatch {
                requested,
                actual: coordinate(&package).clone(),
            }));
        }
        pending.extend(
            dependencies(&package)
                .into_iter()
                .map(|dependency| (dependency, Some(requested.clone()))),
        );
        origins.insert(requested.id.clone(), required_by);
        packages.insert(requested.id, package);
    }
    Ok((roots, packages))
}
