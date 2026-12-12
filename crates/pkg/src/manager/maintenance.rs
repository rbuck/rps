use super::{CheckIssue, ManagerError, PackageManager, RemovePolicy, RemoveRequest, RemoveTarget};
use crate::{
    PackageCatalog, PublicationRequest, PublicationResolveError, SelectionError,
    package::QualifiedCoordinate,
    repository::index::{IndexSet, RefreshReport},
    resolver::{LoadError, resolve_local_excluding},
    store::{RemovedPackages, StoreError},
};
use std::collections::BTreeSet;
use toml::value::Datetime;

fn store_error(error: StoreError) -> Box<ManagerError> {
    Box::new(ManagerError::Store(Box::new(error)))
}

fn uncertain(error: &PublicationResolveError) -> bool {
    match error {
        PublicationResolveError::Store(_) | PublicationResolveError::InvalidMetadata(_) => true,
        PublicationResolveError::Selection(error) => matches!(
            error.as_ref(),
            SelectionError::Store(_) | SelectionError::InvalidMetadata(_)
        ),
        PublicationResolveError::Closure(error) => match error.as_ref() {
            LoadError::Acquisition { source, .. } => matches!(
                source.as_ref(),
                SelectionError::Store(_) | SelectionError::InvalidMetadata(_)
            ),
            _ => false,
        },
    }
}

impl PackageManager {
    pub fn verify(&self, coordinate: &QualifiedCoordinate) -> Result<(), Box<ManagerError>> {
        self.store.verify(coordinate).map_err(store_error)
    }

    pub fn check(&self) -> Vec<CheckIssue> {
        let mut issues = Vec::new();
        for entry in self.list() {
            let coordinate = &entry.coordinate;
            if let Err(error) = self.store.verify(coordinate) {
                issues.push(CheckIssue::Artifact(coordinate.clone(), Box::new(error)));
            } else if let Err(error) = crate::resolve_local(
                &self.store,
                &self.sources,
                &[PublicationRequest::Qualified(coordinate.clone())],
            ) {
                issues.push(CheckIssue::Dependency(coordinate.clone(), error));
            }
        }
        issues
    }

    /// Stage the entire removal. Persist the store snapshot before finalizing.
    pub fn remove(
        &mut self,
        request: &RemoveRequest,
    ) -> Result<RemovedPackages, Box<ManagerError>> {
        let mut selected = BTreeSet::new();
        for target in &request.targets {
            let mut found = false;
            for entry in self.list() {
                let coordinate = &entry.coordinate;
                let matches = match target {
                    RemoveTarget::Package(id) => &coordinate.coordinate.id == id,
                    RemoveTarget::Coordinate(value) => &coordinate.coordinate == value,
                    RemoveTarget::Qualified(value) => coordinate == value,
                };
                if matches {
                    selected.insert(coordinate.clone());
                    found = true;
                }
            }
            if !found {
                return Err(store_error(StoreError::NotFound));
            }
        }
        if request.policy == RemovePolicy::ProtectDependents && !selected.is_empty() {
            for entry in self
                .list()
                .filter(|entry| !selected.contains(&entry.coordinate))
            {
                let root = [PublicationRequest::Qualified(entry.coordinate.clone())];
                match crate::resolve_local(&self.store, &self.sources, &root) {
                    Ok(_) => (),
                    Err(error) if uncertain(&error) => {
                        return Err(Box::new(ManagerError::Resolution(error)));
                    }
                    Err(_) => continue,
                }
                if let Err(error) =
                    resolve_local_excluding(&self.store, &self.sources, &root, &selected)
                {
                    if uncertain(&error) {
                        return Err(Box::new(ManagerError::Resolution(error)));
                    }
                    return Err(Box::new(ManagerError::ProtectedDependent(Box::new(
                        entry.coordinate.clone(),
                    ))));
                }
            }
        }
        self.store
            .remove_batch(&selected.into_iter().collect::<Vec<_>>())
            .map_err(store_error)
    }

    pub fn abort_removal(&mut self, receipt: RemovedPackages) -> Result<(), Box<ManagerError>> {
        self.store.abort_batch(receipt).map_err(store_error)
    }

    /// Call only after durable application persistence of the new inventory.
    pub fn finalize_removal(&mut self, receipt: RemovedPackages) -> Result<(), Box<ManagerError>> {
        self.store.finalize_batch(receipt).map_err(store_error)
    }

    /// Repair damaged artifacts using only matching retained publication identities.
    /// Does not select new versions, acquire missing dependencies or refresh indexes.
    pub fn repair(&mut self) -> super::RepairReport {
        let damaged: Vec<_> = self
            .list()
            .filter(|entry| self.store.verify(&entry.coordinate).is_err())
            .cloned()
            .collect();
        let mut outcomes = Vec::new();
        for entry in damaged {
            let coordinate = entry.coordinate;
            let selected = self
                .catalog
                .publication(&coordinate)
                .filter(|publication| publication.publication().integrity == entry.artifact)
                .map(crate::ResolvedPublication::from_catalog);
            let outcome = match selected {
                Some(selected) => self.acquire_one(&selected),
                None => Err(Box::new(ManagerError::RepairUnavailable(Box::new(
                    coordinate.clone(),
                )))),
            };
            outcomes.push((coordinate, outcome));
        }
        super::RepairReport { outcomes }
    }

    /// Stage removal of every retained archive association, including withdrawn sources.
    /// Persist the empty inventory before finalizing or collecting orphan archives.
    pub fn purge_archives(&mut self) -> Result<RemovedPackages, Box<ManagerError>> {
        let coordinates: Vec<_> = self.list().map(|entry| entry.coordinate.clone()).collect();
        self.store.remove_batch(&coordinates).map_err(store_error)
    }

    /// Collect unreferenced archive files only after the current inventory is durable.
    pub fn purge_orphans(&mut self) -> Result<Vec<std::path::PathBuf>, Box<ManagerError>> {
        self.store.purge_orphans().map_err(store_error)
    }

    pub fn purge_indexes(&mut self) -> Result<(), Box<ManagerError>> {
        let indexes = IndexSet::new(&self.sources);
        let catalog = PackageCatalog::build(&self.sources, &indexes)
            .map_err(|error| Box::new(ManagerError::Catalog(error)))?;
        self.indexes = indexes;
        self.catalog = catalog;
        Ok(())
    }

    /// Discard old indexes before refreshing; failed sources cannot retain stale indexes.
    pub fn rebuild(&mut self, attempted_at: Datetime) -> Result<RefreshReport, Box<ManagerError>> {
        self.purge_indexes()?;
        self.update(attempted_at)
    }
}
