use super::{
    AcquisitionError, AcquisitionLimits, FileAcquirer, ResourceAcquirer, protocol::bounded_read,
};
use crate::Url;
use std::{fs, path::PathBuf};

pub(super) fn file_path(uri: &Url) -> Result<PathBuf, AcquisitionError> {
    if uri.scheme() != "file"
        || uri.host_str().is_some_and(|h| h != "localhost")
        || uri.query().is_some()
        || uri.fragment().is_some()
    {
        return Err(AcquisitionError::InvalidUri);
    }
    uri.to_file_path().map_err(|_| AcquisitionError::InvalidUri)
}

impl ResourceAcquirer for FileAcquirer {
    fn acquire(&self, uri: &Url, limits: &AcquisitionLimits) -> Result<Vec<u8>, AcquisitionError> {
        let path = file_path(uri)?;
        let metadata = fs::metadata(&path)?;
        if !metadata.is_file() {
            return Err(AcquisitionError::InvalidResourcePath);
        }
        if metadata.len() > limits.max_bytes {
            return Err(AcquisitionError::LimitExceeded);
        }
        bounded_read(fs::File::open(path)?, limits)
    }
}
