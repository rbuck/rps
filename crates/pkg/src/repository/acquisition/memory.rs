use super::{AcquisitionError, AcquisitionLimits, MemoryAcquirer, ResourceAcquirer};
use crate::Url;
impl MemoryAcquirer {
    pub fn insert(&mut self, uri: Url, bytes: Vec<u8>) -> Result<(), AcquisitionError> {
        if uri.scheme() != "memory" {
            return Err(AcquisitionError::InvalidUri);
        }
        self.resources.insert(uri, bytes);
        Ok(())
    }
}
impl ResourceAcquirer for MemoryAcquirer {
    fn acquire(&self, uri: &Url, limits: &AcquisitionLimits) -> Result<Vec<u8>, AcquisitionError> {
        let bytes = self.resources.get(uri).ok_or(AcquisitionError::NotFound)?;
        if bytes.len() as u64 > limits.max_bytes {
            return Err(AcquisitionError::LimitExceeded);
        }
        Ok(bytes.clone())
    }
}
