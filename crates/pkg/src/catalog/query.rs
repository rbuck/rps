use super::{CatalogEntry, PackageCatalog};
use crate::{PackageCoordinate, PackageId, Version, package::QualifiedCoordinate};

impl PackageCatalog {
    pub fn len(&self) -> usize {
        self.packages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }

    pub fn packages(&self) -> impl Iterator<Item = &PackageId> + '_ {
        self.packages.keys()
    }

    pub fn search<'a>(&'a self, query: &str) -> impl Iterator<Item = &'a PackageId> + 'a {
        let query = query.trim().to_lowercase();
        self.packages
            .iter()
            .filter(move |(id, versions)| {
                id.0.to_lowercase().contains(&query)
                    || versions.values().flatten().any(|entry| {
                        let publication = entry.publication();
                        std::iter::once(&publication.description)
                            .chain(&publication.categories)
                            .chain(&publication.keywords)
                            .any(|value| value.to_lowercase().contains(&query))
                    })
            })
            .map(|(id, _)| id)
    }

    pub fn versions(&self, package: &PackageId) -> impl Iterator<Item = &Version> + '_ {
        self.packages
            .get(package)
            .into_iter()
            .flat_map(|versions| versions.keys().rev())
    }

    pub fn candidates<'a>(
        &'a self,
        package: &PackageId,
    ) -> impl Iterator<Item = &'a CatalogEntry> + use<'a> {
        self.packages
            .get(package)
            .into_iter()
            .flat_map(|versions| versions.values().rev().flatten())
    }

    pub fn publications(
        &self,
        coordinate: &PackageCoordinate,
    ) -> impl Iterator<Item = &CatalogEntry> + '_ {
        self.packages
            .get(&coordinate.id)
            .and_then(|versions| versions.get(&coordinate.version))
            .into_iter()
            .flatten()
    }

    pub fn publication(&self, coordinate: &QualifiedCoordinate) -> Option<&CatalogEntry> {
        self.publications(&coordinate.coordinate)
            .find(|entry| entry.source() == &coordinate.source)
    }
}
