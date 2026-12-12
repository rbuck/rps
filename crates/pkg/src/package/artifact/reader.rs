use super::types::{FILES, MAX_ARCHIVE, MAX_EXPANDED, MAX_FILE};
use super::{Artifact, ArtifactContents, ArtifactError, ArtifactIntegrity};
use crate::{Package, PackageCoordinate};
use flate2::read::MultiGzDecoder;
use std::{collections::BTreeMap, fs, io::Read, path::Path};

impl Artifact {
    pub fn read_file_artifact(path: &Path) -> Result<Self, ArtifactError> {
        Self::read(&Self::read_file(path, MAX_ARCHIVE)?)
    }

    pub fn read_verified(
        bytes: &[u8],
        coordinate: &PackageCoordinate,
        expected: &ArtifactIntegrity,
    ) -> Result<Self, ArtifactError> {
        if bytes.len() as u64 > MAX_ARCHIVE || &ArtifactIntegrity::calculate(bytes) != expected {
            return Err(ArtifactError::IntegrityMismatch);
        }
        let artifact = Self::read(bytes)?;
        artifact.verify(coordinate, expected)?;
        Ok(artifact)
    }

    pub fn read(bytes: &[u8]) -> Result<Self, ArtifactError> {
        if bytes.len() as u64 > MAX_ARCHIVE {
            return Err(ArtifactError::Invalid("compressed size limit"));
        }
        let mut expanded = Vec::new();
        MultiGzDecoder::new(bytes)
            .take(MAX_EXPANDED + 1)
            .read_to_end(&mut expanded)?;
        if expanded.len() as u64 > MAX_EXPANDED {
            return Err(ArtifactError::Invalid("expanded size limit"));
        }
        let mut archive = tar::Archive::new(expanded.as_slice());
        let mut files = BTreeMap::new();
        let mut root = None::<String>;
        let mut directory_seen = false;
        let mut end = 0usize;
        for entry in archive.entries()?.raw(true) {
            let mut entry = entry?;
            if entry.size() > MAX_FILE {
                return Err(ArtifactError::Invalid("file size limit"));
            }
            end += 512 + (entry.size() as usize).div_ceil(512) * 512;
            let path = entry.path_bytes();
            let path =
                std::str::from_utf8(&path).map_err(|_| ArtifactError::Invalid("non-UTF-8 path"))?;
            let kind = entry.header().entry_type();
            let path = if kind.is_dir() {
                path.strip_suffix('/').unwrap_or(path)
            } else {
                path
            };
            let mut parts = path.split('/');
            let name = parts.next().unwrap_or_default();
            if name.is_empty()
                || name == "."
                || name == ".."
                || name.contains('\\')
                || name.contains(':')
            {
                return Err(ArtifactError::Invalid("unsafe root"));
            }
            if root.as_deref().is_some_and(|r| r != name) {
                return Err(ArtifactError::Invalid("multiple roots"));
            }
            root.get_or_insert_with(|| name.to_owned());
            if kind.is_dir() && parts.next().is_none() && !directory_seen && entry.size() == 0 {
                directory_seen = true;
                continue;
            }
            if !kind.is_file() {
                return Err(ArtifactError::Invalid("unsupported archive entry"));
            }
            let file = parts
                .next()
                .ok_or(ArtifactError::Invalid("missing file path"))?;
            if parts.next().is_some()
                || !FILES.contains(&file)
                || files.contains_key(file)
                || entry.size() > MAX_FILE
            {
                return Err(ArtifactError::Invalid(
                    "unexpected, duplicate or oversized file",
                ));
            }
            let file = file.to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data)?;
            files.insert(file, data);
        }
        if expanded.len() % 512 != 0
            || expanded
                .get(end..)
                .is_none_or(|tail| tail.len() < 1024 || tail.iter().any(|byte| *byte != 0))
        {
            return Err(ArtifactError::Invalid("invalid TAR termination"));
        }
        let mut take = |name: &str| {
            files
                .remove(name)
                .ok_or(ArtifactError::Invalid("missing mandatory file"))
        };
        let manifest = String::from_utf8(take("manifest.toml")?)
            .map_err(|_| ArtifactError::Invalid("manifest encoding"))?;
        let source = String::from_utf8(take("program.rpn")?)
            .map_err(|_| ArtifactError::Invalid("program encoding"))?;
        let package = Package::parse(&manifest, &source)?;
        if root.as_deref() != Some(package.spec.coordinate.id.0.as_str()) {
            return Err(ArtifactError::Invalid("package root mismatch"));
        }
        Ok(Self {
            bytes: bytes.to_vec(),
            integrity: ArtifactIntegrity::calculate(bytes),
            contents: ArtifactContents {
                package,
                readme: take("README.md")?,
                license: take("LICENSE")?,
            },
        })
    }

    /// Create a new package directory; never overwrite an existing destination.
    pub fn extract(&self, parent: &Path) -> Result<(), ArtifactError> {
        let package = &self.contents.package;
        let root = parent.join(&package.spec.coordinate.id.0);
        fs::create_dir(&root)?;
        for (name, data) in [
            ("manifest.toml", package.manifest.as_bytes()),
            ("program.rpn", package.source.as_bytes()),
            ("README.md", self.contents.readme.as_slice()),
            ("LICENSE", self.contents.license.as_slice()),
        ] {
            use std::io::Write;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(root.join(name))?
                .write_all(data)?;
        }
        Ok(())
    }
}
