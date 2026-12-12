use crate::{
    Package, PackageCoordinate, PackageLocation, PackageSource, ResolveError, Resolver,
    SourcesList, Url,
};

use super::SourcesResolver;

impl SourcesResolver {
    pub fn new(sources: SourcesList) -> Self {
        Self {
            sources,
            resolvers: Vec::new(),
        }
    }

    pub fn register<R: Resolver + 'static>(
        &mut self,
        resolver: R,
    ) -> Result<(), Box<ResolveError>> {
        for scheme in resolver.schemes() {
            if self
                .resolvers
                .iter()
                .any(|registered| registered.schemes().contains(scheme))
            {
                return Err(Box::new(ResolveError::DuplicateScheme((*scheme).into())));
            }
        }
        self.resolvers.push(Box::new(resolver));
        Ok(())
    }

    fn resolver(&self, uri: &Url) -> Result<&dyn Resolver, Box<ResolveError>> {
        self.resolvers
            .iter()
            .find(|resolver| resolver.schemes().contains(&uri.scheme()))
            .map(|resolver| resolver.as_ref())
            .ok_or_else(|| Box::new(ResolveError::UnsupportedScheme(uri.scheme().into())))
    }

    pub fn resolve(
        &self,
        coordinate: &PackageCoordinate,
    ) -> Result<Option<PackageLocation>, Box<ResolveError>> {
        for spec in self.sources.repositories() {
            let repository = &spec.uri;
            let result = self
                .resolver(repository)?
                .resolve(repository, coordinate)
                .map_err(|error| ResolveError::protocol(repository, error))?;
            if result.is_some() {
                return Ok(result);
            }
        }
        Ok(None)
    }

    pub fn acquire(&self, location: &PackageLocation) -> Result<Package, Box<ResolveError>> {
        self.resolver(&location.uri)?
            .acquire(location)
            .map_err(|error| ResolveError::protocol(&location.uri, error))
    }
}

impl PackageSource for SourcesResolver {
    type Error = Box<ResolveError>;

    fn acquire(&self, coordinate: &PackageCoordinate) -> Result<Package, Self::Error> {
        let location = self
            .resolve(coordinate)?
            .ok_or_else(|| Box::new(ResolveError::NotFound(coordinate.clone())))?;
        self.acquire(&location)
    }
}
