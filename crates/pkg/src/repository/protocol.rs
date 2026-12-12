use crate::{Package, PackageCoordinate, PackageLocation, RepositoryError, Url};

/// Protocol-specific discovery and acquisition within a repository.
/// Repository ordering is the responsibility of SourcesResolver.
pub trait Resolver {
    fn schemes(&self) -> &[&str];

    /// Returns None only when the requested exact version is absent.
    fn resolve(
        &self,
        repository: &Url,
        coordinate: &PackageCoordinate,
    ) -> Result<Option<PackageLocation>, Box<RepositoryError>>;

    /// Acquires the package at a previously resolved location.
    fn acquire(&self, location: &PackageLocation) -> Result<Package, Box<RepositoryError>>;
}
