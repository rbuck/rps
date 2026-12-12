use super::{ConfigurationError, sources::valid_distribution};
use crate::{Url, package::SourceId};

pub fn normalize_uri(uri: &Url) -> Result<Url, ConfigurationError> {
    if !matches!(uri.scheme(), "file" | "https" | "memory") {
        return Err(ConfigurationError::UnsupportedProtocol);
    }
    if uri.cannot_be_a_base()
        || !uri.username().is_empty()
        || uri.password().is_some()
        || uri.query().is_some()
        || uri.fragment().is_some()
        || (uri.scheme() == "file"
            && (uri.to_file_path().is_err() || uri.host_str().is_some_and(|h| h != "localhost")))
        || (uri.scheme() == "https" && uri.host_str().is_none())
    {
        return Err(ConfigurationError::InvalidUri);
    }
    let mut result = uri.clone();
    if !result.path().ends_with('/') {
        result
            .path_segments_mut()
            .map_err(|_| ConfigurationError::InvalidUri)?
            .push("");
    }
    Ok(result)
}

pub fn resource_uri(repository: &Url, path: &str) -> Result<Url, ConfigurationError> {
    let base = normalize_uri(repository)?;
    if path.split('/').any(|part| {
        part.is_empty()
            || matches!(part, "." | "..")
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
    }) {
        return Err(ConfigurationError::InvalidPath);
    }
    let result = base
        .join(path)
        .map_err(|_| ConfigurationError::InvalidPath)?;
    if result.scheme() != base.scheme()
        || result.host_str() != base.host_str()
        || result.port() != base.port()
        || !result.path().starts_with(base.path())
    {
        return Err(ConfigurationError::InvalidPath);
    }
    Ok(result)
}

pub(super) fn index_path(source: &SourceId) -> Result<String, ConfigurationError> {
    if !valid_distribution(&source.distribution) {
        return Err(ConfigurationError::InvalidDistributions);
    }
    Ok(format!("dists/{}/Packages.toml", source.distribution))
}

pub fn index_uri(source: &SourceId) -> Result<Url, ConfigurationError> {
    resource_uri(&source.uri, &index_path(source)?)
}

pub fn artifact_uri(repository: &Url, filename: &str) -> Result<Url, ConfigurationError> {
    let name = filename
        .strip_prefix("pool/")
        .ok_or(ConfigurationError::InvalidPath)?;
    if name.contains('/') || !name.ends_with(".tar.gz") {
        return Err(ConfigurationError::InvalidPath);
    }
    resource_uri(repository, filename)
}
