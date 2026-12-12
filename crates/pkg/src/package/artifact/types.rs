use super::{ArtifactError, ArtifactIntegrity};
use crate::{Package, PackageCoordinate};
use std::{fs, io::Read, path::Path};

pub(super) const MAX_FILE: u64 = 4 * 1024 * 1024;
pub(crate) const MAX_ARCHIVE: u64 = 16 * 1024 * 1024;
pub(super) const MAX_EXPANDED: u64 = 17 * 1024 * 1024;
pub(super) const FILES: [&str; 4] = ["manifest.toml", "program.rpn", "README.md", "LICENSE"];

#[derive(Debug, Clone)]
pub struct ArtifactContents {
    pub package: Package,
    pub readme: Vec<u8>,
    pub license: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Artifact {
    pub(super) bytes: Vec<u8>,
    pub(super) contents: ArtifactContents,
    pub(super) integrity: ArtifactIntegrity,
}

impl Artifact {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn inspect(&self) -> &ArtifactContents {
        &self.contents
    }

    pub fn integrity(&self) -> &ArtifactIntegrity {
        &self.integrity
    }

    pub fn filename(&self) -> String {
        let coordinate = &self.contents.package.spec.coordinate;
        artifact_filename(coordinate)
    }

    pub fn verify(
        &self,
        coordinate: &PackageCoordinate,
        expected: &ArtifactIntegrity,
    ) -> Result<(), ArtifactError> {
        if &self.integrity != expected || &self.contents.package.spec.coordinate != coordinate {
            return Err(ArtifactError::IntegrityMismatch);
        }
        Ok(())
    }

    /// Read a bounded regular file, without following a final-component symlink.
    pub(super) fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>, ArtifactError> {
        if !fs::symlink_metadata(path)?.is_file() {
            return Err(ArtifactError::Invalid("expected regular file"));
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(ArtifactError::Invalid("file size limit"));
        }
        Ok(bytes)
    }
}

pub(crate) fn artifact_filename(coordinate: &PackageCoordinate) -> String {
    format!("{}_{}.tar.gz", coordinate.id.0, coordinate.version)
}
