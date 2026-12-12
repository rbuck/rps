use super::{MemoryPackageSource, MemoryResolver};
use crate::{
    ExactVersionSelector, Package, PackageCoordinate, PackageLocation, PackageSource,
    RepositoryError, Resolver, Url, VersionSelector,
};
use std::ops::Bound::{Included, Unbounded};

impl MemoryPackageSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, package: Package) -> Result<(), RepositoryError> {
        self.insert_into("", package)
    }

    pub fn insert_into(
        &mut self,
        partition: &str,
        package: Package,
    ) -> Result<(), RepositoryError> {
        let key = Self::key(partition, &package.spec.coordinate)?;
        match self.packages.entry(key) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(package);
                Ok(())
            }
            std::collections::btree_map::Entry::Occupied(entry) => {
                Err(RepositoryError::Duplicate(entry.key().clone()))
            }
        }
    }

    pub fn get(
        &self,
        partition: &str,
        coordinate: &PackageCoordinate,
    ) -> Result<Option<&Package>, RepositoryError> {
        Ok(self.packages.get(&Self::key(partition, coordinate)?))
    }

    /// Search canonical keys by exact match or a single trailing wildcard.
    /// Default partition keys begin with `/`; named keys begin with `name/`.
    pub fn search(&self, pattern: &str) -> Result<Vec<&Package>, RepositoryError> {
        let prefix = pattern.strip_suffix('*');
        let key = prefix.unwrap_or(pattern);
        if key.contains('*') {
            return Err(RepositoryError::InvalidKey(pattern.into()));
        }
        if prefix.is_some() {
            Ok(self
                .packages
                .range::<str, _>((Included(key), Unbounded))
                .take_while(|(candidate, _)| candidate.starts_with(key))
                .map(|(_, package)| package)
                .collect())
        } else {
            Ok(self.packages.get(key).into_iter().collect())
        }
    }

    fn key(partition: &str, coordinate: &PackageCoordinate) -> Result<String, RepositoryError> {
        fn valid_segment(value: &str) -> bool {
            let mut bytes = value.bytes();
            bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
                && bytes.all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        }

        if (!partition.is_empty() && !valid_segment(partition)) || !valid_segment(&coordinate.id.0)
        {
            return Err(RepositoryError::InvalidKey(format!(
                "{partition}/{}",
                coordinate.id.0
            )));
        }
        Ok(format!(
            "{partition}/{}/{}",
            coordinate.id.0, coordinate.version
        ))
    }
}

impl PackageSource for MemoryPackageSource {
    type Error = RepositoryError;

    fn acquire(&self, coordinate: &PackageCoordinate) -> Result<Package, Self::Error> {
        self.get("", coordinate)?
            .cloned()
            .ok_or_else(|| RepositoryError::NotFound(coordinate.clone()))
    }
}

impl MemoryResolver {
    pub fn new(source: MemoryPackageSource) -> Self {
        Self {
            source,
            selector: ExactVersionSelector,
        }
    }

    fn partition(uri: &Url) -> Result<&str, RepositoryError> {
        if uri.scheme() != "memory"
            || !uri.as_str().starts_with("memory://")
            || !uri.username().is_empty()
            || uri.password().is_some()
            || uri.port().is_some()
            || uri.query().is_some()
            || uri.fragment().is_some()
        {
            return Err(RepositoryError::InvalidUri(uri.to_string()));
        }
        Ok(uri.host_str().unwrap_or(""))
    }

    fn package_uri(
        partition: &str,
        coordinate: &PackageCoordinate,
    ) -> Result<Url, RepositoryError> {
        let key = MemoryPackageSource::key(partition, coordinate)?;
        let uri = format!("memory://{key}");
        Url::parse(&uri).map_err(|_| RepositoryError::InvalidUri(uri))
    }
}

impl Resolver for MemoryResolver {
    fn schemes(&self) -> &[&str] {
        &["memory"]
    }

    fn resolve(
        &self,
        repository: &Url,
        coordinate: &PackageCoordinate,
    ) -> Result<Option<PackageLocation>, Box<RepositoryError>> {
        let partition = Self::partition(repository)?;
        if !matches!(repository.path(), "" | "/") {
            return Err(Box::new(RepositoryError::InvalidUri(
                repository.to_string(),
            )));
        }
        let uri = Self::package_uri(partition, coordinate)?;
        // Exact matching permits a direct lookup instead of enumerating versions.
        let Some(package) = self.source.get(partition, coordinate)? else {
            return Ok(None);
        };
        let candidate = &package.spec.coordinate.version;
        Ok(self
            .selector
            .select(&coordinate.version, std::slice::from_ref(candidate))
            .map(|_| PackageLocation {
                coordinate: package.spec.coordinate.clone(),
                uri,
            }))
    }

    fn acquire(&self, location: &PackageLocation) -> Result<Package, Box<RepositoryError>> {
        let partition = Self::partition(&location.uri)?;
        if Self::package_uri(partition, &location.coordinate)? != location.uri {
            return Err(Box::new(RepositoryError::InvalidUri(
                location.uri.to_string(),
            )));
        }
        self.source
            .get(partition, &location.coordinate)?
            .cloned()
            .ok_or_else(|| Box::new(RepositoryError::MissingLocation(location.uri.to_string())))
    }
}
