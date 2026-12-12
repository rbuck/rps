use super::{
    PackageStore, RemovedPackage, RemovedPackages, StoreError, StoreInventory, StoredPackage,
};
use crate::{
    Package, PackageCoordinate,
    package::{
        QualifiedCoordinate,
        artifact::{Artifact, ArtifactIntegrity},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

impl PackageStore {
    pub fn open(
        directory: impl AsRef<Path>,
        inventory: StoreInventory,
    ) -> Result<Self, StoreError> {
        fs::create_dir_all(directory.as_ref())?;
        if !fs::symlink_metadata(directory.as_ref())?.is_dir() {
            return Err(StoreError::InvalidInventory);
        }
        let mut store = Self {
            directory: fs::canonicalize(directory)?,
            entries: BTreeMap::new(),
            pending: None,
        };
        for entry in inventory.packages {
            store.validate(&entry)?;
            if store
                .entries
                .insert(entry.coordinate.clone(), entry)
                .is_some()
            {
                return Err(StoreError::InvalidInventory);
            }
        }
        Ok(store)
    }

    pub fn snapshot(&self) -> StoreInventory {
        StoreInventory {
            packages: self.entries.values().cloned().collect(),
        }
    }

    pub fn list(&self) -> impl Iterator<Item = &StoredPackage> {
        self.entries.values()
    }

    pub fn find<'a>(
        &'a self,
        coordinate: &'a PackageCoordinate,
    ) -> impl Iterator<Item = &'a StoredPackage> {
        self.list()
            .filter(move |entry| &entry.coordinate.coordinate == coordinate)
    }

    pub fn get(&self, coordinate: &QualifiedCoordinate) -> Option<&StoredPackage> {
        self.entries.get(coordinate)
    }

    pub fn contains(&self, artifact: &ArtifactIntegrity) -> bool {
        self.list().any(|entry| &entry.artifact == artifact)
    }

    pub fn read(&self, coordinate: &QualifiedCoordinate) -> Result<Package, StoreError> {
        let entry = self.get(coordinate).ok_or(StoreError::NotFound)?;
        Ok(self.verified(entry)?.inspect().package.clone())
    }

    pub fn verify(&self, coordinate: &QualifiedCoordinate) -> Result<(), StoreError> {
        let entry = self.get(coordinate).ok_or(StoreError::NotFound)?;
        self.verified(entry)?;
        Ok(())
    }

    pub fn insert(
        &mut self,
        coordinate: QualifiedCoordinate,
        expected: ArtifactIntegrity,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        self.ready()?;
        let entry = StoredPackage {
            coordinate,
            artifact: expected,
        };
        self.validate(&entry)?;
        Artifact::read_verified(bytes, &entry.coordinate.coordinate, &entry.artifact)?;
        self.commit(&entry, bytes)?;
        self.entries.insert(entry.coordinate.clone(), entry);
        Ok(())
    }

    pub fn associate(
        &mut self,
        coordinate: QualifiedCoordinate,
        artifact: ArtifactIntegrity,
    ) -> Result<(), StoreError> {
        self.ready()?;
        let entry = StoredPackage {
            coordinate,
            artifact,
        };
        self.validate(&entry)?;
        if !self.contains(&entry.artifact) {
            return Err(StoreError::NotFound);
        }
        self.verified(&entry)?;
        self.entries.insert(entry.coordinate.clone(), entry);
        Ok(())
    }

    pub fn remove(
        &mut self,
        coordinate: &QualifiedCoordinate,
    ) -> Result<RemovedPackage, StoreError> {
        let mut batch = self.remove_batch(std::slice::from_ref(coordinate))?;
        Ok(RemovedPackage {
            package: batch.packages.pop().expect("one removal"),
        })
    }

    pub fn remove_batch(
        &mut self,
        coordinates: &[QualifiedCoordinate],
    ) -> Result<RemovedPackages, StoreError> {
        self.ready()?;
        let unique: BTreeSet<_> = coordinates.iter().collect();
        let packages: Vec<_> = unique
            .into_iter()
            .map(|coordinate| self.get(coordinate).cloned().ok_or(StoreError::NotFound))
            .collect::<Result<_, _>>()?;
        for package in &packages {
            self.entries.remove(&package.coordinate);
        }
        self.pending = Some(packages.clone());
        Ok(RemovedPackages { packages })
    }

    pub fn abort_removal(&mut self, removal: RemovedPackage) -> Result<(), StoreError> {
        self.abort_batch(RemovedPackages {
            packages: vec![removal.package],
        })
    }

    pub fn abort_batch(&mut self, removal: RemovedPackages) -> Result<(), StoreError> {
        if self.pending.as_ref() != Some(&removal.packages) {
            return Err(StoreError::InvalidReceipt);
        }
        for package in removal.packages {
            self.entries.insert(package.coordinate.clone(), package);
        }
        self.pending = None;
        Ok(())
    }

    /// Call only after the application has durably persisted the new snapshot.
    pub fn finalize_removal(&mut self, removal: RemovedPackage) -> Result<(), StoreError> {
        self.finalize_batch(RemovedPackages {
            packages: vec![removal.package],
        })
    }

    /// Attempt all unreferenced artifact deletions, returning the first cleanup error.
    /// Logical removal remains committed even if physical cleanup fails.
    pub fn finalize_batch(&mut self, removal: RemovedPackages) -> Result<(), StoreError> {
        if self.pending.as_ref() != Some(&removal.packages) {
            return Err(StoreError::InvalidReceipt);
        }
        self.pending = None;
        let mut failure = None;
        let mut paths = BTreeSet::new();
        for package in removal.packages {
            if !self.contains(&package.artifact) && paths.insert(self.path(&package)) {
                match fs::remove_file(self.path(&package)) {
                    Ok(()) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => {
                        failure.get_or_insert(error);
                    }
                }
            }
        }
        failure.map_or(Ok(()), |error| Err(error.into()))
    }
}
