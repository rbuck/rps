use crate::{PackageCoordinate, Url};
use std::fmt;

#[derive(Debug)]
pub enum RepositoryError {
    NotFound(PackageCoordinate),
    Duplicate(String),
    InvalidKey(String),
    InvalidUri(String),
    MissingLocation(String),
    Backend {
        source: Box<dyn std::error::Error + 'static>,
    },
}

impl fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(coordinate) => write!(
                f,
                "package not found: {}@{}",
                coordinate.id.0, coordinate.version
            ),
            Self::Duplicate(key) => write!(f, "duplicate package: {key}"),
            Self::InvalidKey(key) => write!(f, "invalid package key: {key}"),
            Self::InvalidUri(uri) => write!(f, "invalid repository URI: {uri}"),
            Self::MissingLocation(uri) => write!(f, "package location not found: {uri}"),
            Self::Backend { source } => write!(f, "repository backend failed: {source}"),
        }
    }
}

impl std::error::Error for RepositoryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backend { source } => Some(source.as_ref()),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum ResolveError {
    DuplicateScheme(String),
    UnsupportedScheme(String),
    NotFound(PackageCoordinate),
    Protocol {
        uri: Url,
        source: Box<RepositoryError>,
    },
}

impl ResolveError {
    pub(super) fn protocol(uri: &Url, source: Box<RepositoryError>) -> Box<Self> {
        Box::new(Self::Protocol {
            uri: uri.clone(),
            source,
        })
    }
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateScheme(scheme) => write!(f, "resolver already registered for {scheme}"),
            Self::UnsupportedScheme(scheme) => write!(f, "no resolver registered for {scheme}"),
            Self::NotFound(coordinate) => write!(
                f,
                "package not found: {}@{}",
                coordinate.id.0, coordinate.version
            ),
            Self::Protocol { uri, source } => write!(f, "resolution failed at {uri}: {source}"),
        }
    }
}

impl std::error::Error for ResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Protocol { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigurationError {
    InvalidUri,
    UnsupportedProtocol,
    InvalidDistributions,
    Duplicate,
    NotFound,
    InvalidPosition,
    SchemaVersion,
    InvalidPath,
}

impl fmt::Display for ConfigurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "repository configuration: {self:?}")
    }
}
impl std::error::Error for ConfigurationError {}
