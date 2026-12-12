use super::{ManagerError, PackageManager};
use crate::{
    PackageCatalog, PackageId, PublicationRequest, RepositorySpec, ResolvedClosure, SourcesList,
    Url,
    repository::{
        ConfigurationError,
        acquisition::AcquisitionDispatcher,
        index::{IndexSet, PublicationEvidence, RefreshReport},
    },
    resolve_catalog, resolve_local,
    store::{PackageStore, StoredPackage},
};
use toml::value::Datetime;

impl PackageManager {
    pub fn new(
        sources: SourcesList,
        store: PackageStore,
        acquisition: AcquisitionDispatcher,
    ) -> Result<Self, Box<ManagerError>> {
        let indexes = IndexSet::new(&sources);
        Self::restore(sources, indexes, store, acquisition)
    }

    pub fn restore(
        sources: SourcesList,
        mut indexes: IndexSet,
        store: PackageStore,
        acquisition: AcquisitionDispatcher,
    ) -> Result<Self, Box<ManagerError>> {
        indexes.reconcile(&sources);
        let catalog = PackageCatalog::build(&sources, &indexes)
            .map_err(|e| Box::new(ManagerError::Catalog(e)))?;
        Ok(Self {
            sources,
            indexes,
            catalog,
            store,
            acquisition,
        })
    }

    pub fn sources(&self) -> &SourcesList {
        &self.sources
    }

    pub fn indexes(&self) -> &IndexSet {
        &self.indexes
    }

    pub fn catalog(&self) -> &PackageCatalog {
        &self.catalog
    }

    pub fn store(&self) -> &PackageStore {
        &self.store
    }

    pub fn repositories(&self) -> impl Iterator<Item = &RepositorySpec> {
        self.sources.repositories().iter()
    }

    pub fn list(&self) -> impl Iterator<Item = &StoredPackage> {
        self.store.list()
    }

    pub fn search<'a>(&'a self, query: &str) -> impl Iterator<Item = &'a PackageId> + 'a {
        self.catalog.search(query)
    }

    fn configure(
        &mut self,
        change: impl FnOnce(&mut SourcesList) -> Result<(), ConfigurationError>,
    ) -> Result<(), Box<ManagerError>> {
        let mut sources = self.sources.clone();
        change(&mut sources).map_err(|e| Box::new(ManagerError::Configuration(e)))?;
        let mut indexes = self.indexes.clone();
        indexes.reconcile(&sources);
        let catalog = PackageCatalog::build(&sources, &indexes)
            .map_err(|e| Box::new(ManagerError::Catalog(e)))?;
        self.sources = sources;
        self.indexes = indexes;
        self.catalog = catalog;
        Ok(())
    }

    pub fn add_repository(&mut self, repository: RepositorySpec) -> Result<(), Box<ManagerError>> {
        self.configure(|s| s.add_repository(repository))
    }

    pub fn remove_repository(&mut self, uri: &Url) -> Result<(), Box<ManagerError>> {
        self.configure(|s| s.remove_repository(uri))
    }

    pub fn replace_repository(
        &mut self,
        repository: RepositorySpec,
    ) -> Result<(), Box<ManagerError>> {
        self.configure(|s| s.replace_repository(repository))
    }

    pub fn move_repository(&mut self, uri: &Url, position: usize) -> Result<(), Box<ManagerError>> {
        self.configure(|s| s.move_repository(uri, position))
    }

    /// Refresh using an application-supplied UTC timestamp.
    pub fn update(&mut self, attempted_at: Datetime) -> Result<RefreshReport, Box<ManagerError>> {
        let evidence: Vec<_> = self
            .store
            .list()
            .map(|entry| PublicationEvidence {
                coordinate: entry.coordinate.clone(),
                integrity: entry.artifact.clone(),
            })
            .collect();
        let mut indexes = self.indexes.clone();
        let report = indexes.refresh(&self.sources, &self.acquisition, &evidence, attempted_at);
        let catalog = PackageCatalog::build(&self.sources, &indexes)
            .map_err(|e| Box::new(ManagerError::Catalog(e)))?;
        self.indexes = indexes;
        self.catalog = catalog;
        Ok(report)
    }

    pub fn resolve(
        &self,
        requests: &[PublicationRequest],
    ) -> Result<ResolvedClosure, Box<ManagerError>> {
        resolve_catalog(&self.catalog, requests).map_err(|e| Box::new(ManagerError::Resolution(e)))
    }

    pub fn resolve_local(
        &self,
        requests: &[PublicationRequest],
    ) -> Result<ResolvedClosure, Box<ManagerError>> {
        resolve_local(&self.store, &self.sources, requests)
            .map_err(|e| Box::new(ManagerError::Resolution(e)))
    }
}
