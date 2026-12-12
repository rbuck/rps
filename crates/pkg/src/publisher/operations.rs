use super::filesystem::{directory, read, write};
use crate::{
    Url,
    package::{
        SourceId,
        artifact::{Artifact, MAX_ARCHIVE},
    },
    repository::{
        artifact_uri,
        index::{MAX_INDEX, Publication, RepositoryIndex, validate_consistency},
        index_uri, normalize_uri,
    },
};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

fn location(uri: &Url, distribution: &str) -> Result<(SourceId, PathBuf, PathBuf), Box<dyn Error>> {
    let uri = normalize_uri(uri)?;
    let root = uri
        .to_file_path()
        .map_err(|_| "publication requires a file:// repository")?;
    let source = SourceId {
        uri,
        distribution: distribution.into(),
    };
    let index = index_uri(&source)?
        .to_file_path()
        .map_err(|_| "invalid index path")?;
    Ok((source, root, index))
}

fn indexes(source: &SourceId, root: &Path) -> Result<Vec<RepositoryIndex>, Box<dyn Error>> {
    let mut result = Vec::new();
    for entry in fs::read_dir(root.join("dists"))? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            return Err("unexpected distribution entry".into());
        }
        let distribution = entry
            .file_name()
            .into_string()
            .map_err(|_| "invalid distribution name")?;
        let (source, _, path) = location(&source.uri, &distribution)?;
        let bytes = read(&path, MAX_INDEX)?.ok_or("missing distribution index")?;
        result.push(RepositoryIndex::parse(source, bytes)?);
    }
    if !validate_consistency(result.iter()) {
        return Err("conflicting repository indexes".into());
    }
    Ok(result)
}

/// Initialize an empty distribution without replacing an existing index.
/// Repository mutation requires a single writer.
pub fn initialize(uri: &Url, distribution: &str) -> Result<(), Box<dyn Error>> {
    let (source, root, path) = location(uri, distribution)?;
    directory(&root)?;
    directory(&root.join("pool"))?;
    directory(&root.join("dists"))?;
    let existing = indexes(&source, &root)?;
    if existing.iter().any(|i| i.source() == &source) {
        return Ok(());
    }
    let index = RepositoryIndex::from_publications(source, [])?;
    directory(path.parent().ok_or("missing index parent")?)?;
    write(&path, index.document(), false)?;
    Ok(())
}

/// Validate package contents and the publisher's category vocabulary.
pub fn validate(input: &Path) -> Result<Artifact, Box<dyn Error>> {
    let artifact = Artifact::build(input)?;
    super::categories::validate(&artifact.inspect().package.spec)?;
    Ok(artifact)
}

/// Build an archive in an existing output directory, without overwriting different bytes.
pub fn pack(input: &Path, output: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let artifact = validate(input)?;
    let path = output.join(artifact.filename());
    retain(&path, &artifact)?;
    Ok(path)
}

fn retain(path: &Path, artifact: &Artifact) -> Result<(), Box<dyn Error>> {
    match read(path, MAX_ARCHIVE)? {
        Some(bytes) if bytes.as_slice() == artifact.bytes() => Ok(()),
        Some(_) => Err("immutable artifact conflict".into()),
        None => Ok(write(path, artifact.bytes(), false)?),
    }
}

/// Publish to an initialized filesystem distribution. Artifact precedes index commit.
/// A failed index commit may leave an unreferenced immutable artifact.
pub fn publish(input: &Path, uri: &Url, distribution: &str) -> Result<Publication, Box<dyn Error>> {
    let artifact = validate(input)?;
    let spec = &artifact.inspect().package.spec;
    let publication = Publication {
        coordinate: spec.coordinate.clone(),
        categories: spec.categories().map(str::to_owned).collect(),
        keywords: spec.keywords().map(str::to_owned).collect(),
        description: spec
            .metadata
            .get("description")
            .and_then(toml::Value::as_str)
            .ok_or("missing description")?
            .into(),
        license: spec
            .metadata
            .get("license")
            .and_then(toml::Value::as_str)
            .ok_or("missing license")?
            .into(),
        dependencies: spec
            .dependencies
            .iter()
            .map(|c| (c.id.clone(), c.version.clone()))
            .collect(),
        filename: format!("pool/{}", artifact.filename()),
        integrity: artifact.integrity().clone(),
    };
    let (source, root, path) = location(uri, distribution)?;
    for dir in [&root, &root.join("pool"), &root.join("dists")] {
        if !fs::symlink_metadata(dir)?.is_dir() {
            return Err("expected repository directory".into());
        }
    }
    let existing = indexes(&source, &root)?;
    let target = existing
        .iter()
        .find(|i| i.source() == &source)
        .ok_or("initialize distribution first")?;
    for index in &existing {
        if index
            .get(&publication.coordinate)
            .is_some_and(|p| p != &publication)
        {
            return Err("immutable publication conflict".into());
        }
    }
    let already = target.get(&publication.coordinate).is_some();
    let candidate = RepositoryIndex::from_publications(
        source.clone(),
        target
            .publications()
            .filter(|p| p.coordinate != publication.coordinate)
            .cloned()
            .chain(std::iter::once(publication.clone())),
    )?;
    if !validate_consistency(
        existing
            .iter()
            .filter(|i| i.source() != &source)
            .chain(std::iter::once(&candidate)),
    ) {
        return Err("conflicting repository publication".into());
    }
    let artifact_path = artifact_uri(&source.uri, &publication.filename)?
        .to_file_path()
        .map_err(|_| "invalid artifact path")?;
    retain(&artifact_path, &artifact)?;
    if !already {
        write(&path, candidate.document(), true)?;
    }
    Ok(publication)
}
