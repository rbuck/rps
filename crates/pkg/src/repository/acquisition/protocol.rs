use super::{AcquisitionError, AcquisitionLimits};
use crate::Url;
use std::io::Read;

pub trait ResourceAcquirer {
    fn acquire(&self, uri: &Url, limits: &AcquisitionLimits) -> Result<Vec<u8>, AcquisitionError>;
}

pub(super) fn bounded_read(
    reader: impl Read,
    limits: &AcquisitionLimits,
) -> Result<Vec<u8>, AcquisitionError> {
    let mut bytes = Vec::new();
    reader
        .take(limits.max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limits.max_bytes {
        return Err(AcquisitionError::LimitExceeded);
    }
    Ok(bytes)
}
