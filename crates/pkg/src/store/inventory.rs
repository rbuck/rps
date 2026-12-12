use super::{PackageStore, StoreError, StoredPackage};
use crate::package::valid_name;

impl PackageStore {
    pub(super) fn validate(&self, entry: &StoredPackage) -> Result<(), StoreError> {
        let coordinate = &entry.coordinate;
        if !valid_name(&coordinate.coordinate.id.0)
            || !valid_name(&coordinate.source.distribution)
            || coordinate.source.uri.cannot_be_a_base()
            || coordinate.source.uri.fragment().is_some()
            || entry.artifact.size == 0
        {
            return Err(StoreError::InvalidInventory);
        }
        for existing in self.entries.values() {
            if existing.coordinate.source.uri == coordinate.source.uri
                && existing.coordinate.coordinate == coordinate.coordinate
                && existing.artifact != entry.artifact
            {
                return Err(StoreError::PublicationConflict);
            }
            if existing.artifact.sha256 == entry.artifact.sha256
                && (existing.artifact != entry.artifact
                    || existing.coordinate.coordinate != coordinate.coordinate)
            {
                return Err(StoreError::InvalidInventory);
            }
        }
        Ok(())
    }

    pub(super) fn ready(&self) -> Result<(), StoreError> {
        if self.pending.is_some() {
            return Err(StoreError::PendingRemoval);
        }
        Ok(())
    }
}
