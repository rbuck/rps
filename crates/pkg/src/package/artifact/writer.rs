use super::types::{FILES, MAX_FILE};
use super::{Artifact, ArtifactError};
use crate::Package;
use flate2::{Compression, GzBuilder};
use std::{fs, path::Path};

impl Artifact {
    pub fn build(directory: &Path) -> Result<Self, ArtifactError> {
        if !fs::symlink_metadata(directory)?.is_dir() {
            return Err(ArtifactError::Invalid("expected package directory"));
        }
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            if !entry
                .file_name()
                .to_str()
                .is_some_and(|name| FILES.contains(&name))
            {
                return Err(ArtifactError::Invalid("unexpected authored file"));
            }
        }
        let manifest = Self::read_file(&directory.join("manifest.toml"), MAX_FILE)?;
        let program = Self::read_file(&directory.join("program.rpn"), MAX_FILE)?;
        let readme = Self::read_file(&directory.join("README.md"), MAX_FILE)?;
        let license = Self::read_file(&directory.join("LICENSE"), MAX_FILE)?;
        Self::build_bytes(&manifest, &program, &readme, &license)
    }

    pub fn build_bytes(
        manifest: &[u8],
        program: &[u8],
        readme: &[u8],
        license: &[u8],
    ) -> Result<Self, ArtifactError> {
        let files = [
            ("LICENSE", license),
            ("README.md", readme),
            ("manifest.toml", manifest),
            ("program.rpn", program),
        ];
        if files.iter().any(|(_, data)| data.len() as u64 > MAX_FILE) {
            return Err(ArtifactError::Invalid("file size limit"));
        }
        let manifest = std::str::from_utf8(manifest)
            .map_err(|_| ArtifactError::Invalid("manifest encoding"))?;
        let program =
            std::str::from_utf8(program).map_err(|_| ArtifactError::Invalid("program encoding"))?;
        let package = Package::parse(manifest, program)?;
        let root = &package.spec.coordinate.id.0;
        let encoder = GzBuilder::new()
            .mtime(0)
            .write(Vec::new(), Compression::default());
        let mut archive = tar::Builder::new(encoder);
        for (name, data) in files {
            let mut header = tar::Header::new_ustar();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_uid(0);
            header.set_gid(0);
            header.set_mtime(0);
            header.set_entry_type(tar::EntryType::Regular);
            archive.append_data(&mut header, format!("{root}/{name}"), data)?;
        }
        let bytes = archive.into_inner()?.finish()?;
        Self::read(&bytes)
    }
}
