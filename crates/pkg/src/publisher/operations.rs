use super::error::context;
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
    let uri =
        normalize_uri(uri).map_err(|e| context(e, format!("invalid repository URI: {uri}")))?;
    let root = uri
        .to_file_path()
        .map_err(|_| format!("publication requires a file:// repository: {uri}"))?;
    let source = SourceId {
        uri,
        distribution: distribution.into(),
    };
    let index = index_uri(&source)
        .map_err(|e| {
            context(
                e,
                format!("invalid distribution {distribution:?} in {}", source.uri),
            )
        })?
        .to_file_path()
        .map_err(|_| format!("invalid index path for {distribution:?} in {}", source.uri))?;
    Ok((source, root, index))
}

fn indexes(source: &SourceId, root: &Path) -> Result<Vec<RepositoryIndex>, Box<dyn Error>> {
    let mut result = Vec::new();
    let dists = root.join("dists");
    for entry in fs::read_dir(&dists)
        .map_err(|e| context(e, format!("read distributions: {}", dists.display())))?
    {
        let entry = entry.map_err(|e| context(e, format!("read entry in {}", dists.display())))?;
        let entry_path = entry.path();
        let kind = entry.file_type().map_err(|e| {
            context(
                e,
                format!("inspect distribution entry: {}", entry_path.display()),
            )
        })?;
        if entry.file_name() == "index.html" && kind.is_file() {
            continue;
        }
        if !kind.is_dir() || entry.file_name() == "index.html" {
            return Err(format!(
                "unexpected distribution entry: {} (expected distribution directory or regular index.html)",
                entry_path.display()
            ).into());
        }
        let distribution = entry
            .file_name()
            .into_string()
            .map_err(|_| format!("invalid distribution name: {}", entry_path.display()))?;
        let (source, _, path) = location(&source.uri, &distribution)?;
        let bytes = read(&path, MAX_INDEX)?
            .ok_or_else(|| format!("missing distribution index: {}", path.display()))?;
        result
            .push(RepositoryIndex::parse(source, bytes).map_err(|e| {
                context(e, format!("parse distribution index: {}", path.display()))
            })?);
    }
    if !validate_consistency(result.iter()) {
        return Err(format!("conflicting repository indexes in {}", dists.display()).into());
    }
    Ok(result)
}

/// Initialize an empty distribution without replacing an existing index.
/// Repository mutation requires a single writer.
pub fn initialize(uri: &Url, distribution: &str) -> Result<(), Box<dyn Error>> {
    let (source, root, path) = location(uri, distribution)?;
    if distribution == "index.html" {
        return Err(format!("reserved distribution name: {distribution}").into());
    }
    directory(&root)?;
    directory(&root.join("pool"))?;
    directory(&root.join("dists"))?;
    let existing = indexes(&source, &root)?;
    if existing.iter().any(|i| i.source() == &source) {
        return Ok(());
    }
    let index = RepositoryIndex::from_publications(source, [])
        .map_err(|e| context(e, format!("construct index: {}", path.display())))?;
    directory(path.parent().ok_or("missing index parent")?)?;
    write(&path, index.document(), false)?;
    Ok(())
}

/// Validate package contents and the publisher's category vocabulary.
pub fn validate(
    input: &Path,
    vocabulary: &super::CategoryVocabulary,
) -> Result<Artifact, Box<dyn Error>> {
    let artifact = Artifact::build(input)
        .map_err(|e| context(e, format!("build package: {}", input.display())))?;
    vocabulary.validate(&artifact.inspect().package.spec)
        .map_err(|e| context(e, format!("validate categories: {}", input.display())))?;
    Ok(artifact)
}

/// Build an archive in an existing output directory, without overwriting different bytes.
pub fn pack(
    input: &Path,
    output: &Path,
    vocabulary: &super::CategoryVocabulary,
) -> Result<PathBuf, Box<dyn Error>> {
    let artifact = validate(input, vocabulary)?;
    let path = output.join(artifact.filename());
    retain(&path, &artifact)?;
    Ok(path)
}

fn retain(path: &Path, artifact: &Artifact) -> Result<(), Box<dyn Error>> {
    match read(path, MAX_ARCHIVE)? {
        Some(bytes) if bytes.as_slice() == artifact.bytes() => Ok(()),
        Some(_) => Err(format!("immutable artifact conflict: {}", path.display()).into()),
        None => Ok(write(path, artifact.bytes(), false)?),
    }
}

/// Publish to an initialized filesystem distribution. Artifact precedes index commit.
/// A failed index commit may leave an unreferenced immutable artifact.
pub fn publish(
    input: &Path,
    uri: &Url,
    distribution: &str,
    vocabulary: &super::CategoryVocabulary,
) -> Result<Publication, Box<dyn Error>> {
    let artifact = validate(input, vocabulary)?;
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
        if !fs::symlink_metadata(dir)
            .map_err(|e| {
                context(
                    e,
                    format!("inspect repository directory: {}", dir.display()),
                )
            })?
            .is_dir()
        {
            return Err(format!("expected repository directory: {}", dir.display()).into());
        }
    }
    let existing = indexes(&source, &root)?;
    let target = existing
        .iter()
        .find(|i| i.source() == &source)
        .ok_or_else(|| format!("initialize distribution first: {}", path.display()))?;
    for index in &existing {
        if index
            .get(&publication.coordinate)
            .is_some_and(|p| p != &publication)
        {
            return Err(format!(
                "immutable publication conflict: {} in {}",
                artifact.filename(),
                index.source().distribution
            )
            .into());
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
    )
    .map_err(|e| context(e, format!("construct index: {}", path.display())))?;
    if !validate_consistency(
        existing
            .iter()
            .filter(|i| i.source() != &source)
            .chain(std::iter::once(&candidate)),
    ) {
        return Err(format!("conflicting repository publication: {}", path.display()).into());
    }
    let artifact_path = artifact_uri(&source.uri, &publication.filename)
        .map_err(|e| context(e, format!("invalid artifact URI: {}", publication.filename)))?
        .to_file_path()
        .map_err(|_| format!("invalid artifact path: {}", publication.filename))?;
    retain(&artifact_path, &artifact)?;
    if !already {
        write(&path, candidate.document(), true)?;
    }
    Ok(publication)
}
