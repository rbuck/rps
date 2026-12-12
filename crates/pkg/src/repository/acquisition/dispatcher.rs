use super::{
    AcquisitionDispatcher, AcquisitionError, AcquisitionLimits, ResourceAcquirer,
    filesystem::file_path,
};
use crate::{Url, repository::resource_uri};
impl AcquisitionDispatcher {
    pub fn register(
        &mut self,
        scheme: &str,
        protocol: impl ResourceAcquirer + 'static,
    ) -> Result<(), AcquisitionError> {
        if self.protocols.contains_key(scheme) {
            return Err(AcquisitionError::DuplicateProtocol);
        }
        self.protocols.insert(scheme.into(), Box::new(protocol));
        Ok(())
    }

    pub fn acquire(
        &self,
        repository: &Url,
        path: &str,
        limits: &AcquisitionLimits,
    ) -> Result<Vec<u8>, AcquisitionError> {
        if !matches!(repository.scheme(), "file" | "https" | "memory") {
            return Err(AcquisitionError::UnsupportedProtocol);
        }
        let uri =
            resource_uri(repository, path).map_err(|_| AcquisitionError::InvalidResourcePath)?;
        if uri.scheme() == "file" {
            let root = file_path(repository)?.canonicalize()?;
            let target = file_path(&uri)?.canonicalize()?;
            if !target.starts_with(root) {
                return Err(AcquisitionError::InvalidResourcePath);
            }
        }
        self.protocols
            .get(uri.scheme())
            .ok_or(AcquisitionError::UnsupportedProtocol)?
            .acquire(&uri, limits)
    }
}
