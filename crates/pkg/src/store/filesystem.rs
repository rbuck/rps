use super::{PackageStore, StoreError, StoredPackage};
use crate::package::artifact::Artifact;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

impl PackageStore {
    pub(super) fn path(&self, entry: &StoredPackage) -> PathBuf {
        let coordinate = &entry.coordinate.coordinate;
        let digest: String = entry
            .artifact
            .sha256
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.directory.join(format!(
            "{}_{}_{}.tar.gz",
            coordinate.id.0, coordinate.version, digest
        ))
    }

    pub(super) fn verified(&self, entry: &StoredPackage) -> Result<Artifact, StoreError> {
        let artifact = Artifact::read_file_artifact(&self.path(entry))?;
        artifact.verify(&entry.coordinate.coordinate, &entry.artifact)?;
        Ok(artifact)
    }

    pub(super) fn commit(&self, entry: &StoredPackage, bytes: &[u8]) -> Result<(), StoreError> {
        if self.verified(entry).is_ok() {
            return Ok(());
        }
        let path = self.path(entry);
        let (temporary, mut file) = loop {
            let temporary = self.directory.join(format!(
                ".partial-{}-{}",
                std::process::id(),
                NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
            {
                Ok(file) => break (temporary, file),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        };
        let result = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, path)?;
            #[cfg(unix)]
            fs::File::open(&self.directory)?.sync_all()?;
            Ok::<(), std::io::Error>(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result?;
        Ok(())
    }
}

impl PackageStore {
    /// Delete only unreferenced, canonically named regular archive files.
    /// The caller must have durably persisted the current inventory.
    pub fn purge_orphans(&mut self) -> Result<Vec<PathBuf>, StoreError> {
        self.ready()?;
        let retained: std::collections::BTreeSet<_> =
            self.list().map(|entry| self.path(entry)).collect();
        let mut removed = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let path = entry.path();
            if retained.contains(&path) || !entry.file_type()?.is_file() {
                continue;
            }
            if entry.file_name().to_str().is_some_and(is_archive_name) {
                fs::remove_file(&path)?;
                removed.push(path);
            }
        }
        removed.sort();
        Ok(removed)
    }
}

fn is_archive_name(name: &str) -> bool {
    let Some((coordinate, digest)) = name
        .strip_suffix(".tar.gz")
        .and_then(|name| name.rsplit_once('_'))
    else {
        return false;
    };
    let Some((id, version)) = coordinate.rsplit_once('_') else {
        return false;
    };
    crate::package::valid_name(id)
        && crate::Version::parse(version).is_ok()
        && digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
