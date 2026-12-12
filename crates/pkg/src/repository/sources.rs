use super::{ConfigurationError, RepositorySpec, SourcesList, SourcesSnapshot, normalize_uri};
use crate::{Url, package::SourceId};

pub(super) fn valid_distribution(value: &str) -> bool {
    !value.is_empty()
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn validate(mut spec: RepositorySpec) -> Result<RepositorySpec, ConfigurationError> {
    spec.uri = normalize_uri(&spec.uri)?;
    let mut seen = std::collections::BTreeSet::new();
    if spec.distributions.is_empty()
        || spec
            .distributions
            .iter()
            .any(|d| !valid_distribution(d) || !seen.insert(d))
    {
        return Err(ConfigurationError::InvalidDistributions);
    }
    Ok(spec)
}

impl SourcesList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn restore(snapshot: SourcesSnapshot) -> Result<Self, ConfigurationError> {
        if snapshot.schema_version != "1.0.0" {
            return Err(ConfigurationError::SchemaVersion);
        }
        let mut result = Self::default();
        for spec in snapshot.repositories {
            result.add_repository(spec)?;
        }
        Ok(result)
    }

    pub fn add_repository(&mut self, spec: RepositorySpec) -> Result<(), ConfigurationError> {
        let spec = validate(spec)?;
        if self.repositories.iter().any(|r| r.uri == spec.uri) {
            return Err(ConfigurationError::Duplicate);
        }
        self.repositories.push(spec);
        Ok(())
    }

    fn position(&self, uri: &Url) -> Result<usize, ConfigurationError> {
        let uri = normalize_uri(uri)?;
        self.repositories
            .iter()
            .position(|r| r.uri == uri)
            .ok_or(ConfigurationError::NotFound)
    }

    pub fn remove_repository(&mut self, uri: &Url) -> Result<(), ConfigurationError> {
        let position = self.position(uri)?;
        self.repositories.remove(position);
        Ok(())
    }

    pub fn replace_repository(&mut self, spec: RepositorySpec) -> Result<(), ConfigurationError> {
        let spec = validate(spec)?;
        let position = self.position(&spec.uri)?;
        self.repositories[position] = spec;
        Ok(())
    }

    pub fn move_repository(
        &mut self,
        uri: &Url,
        position: usize,
    ) -> Result<(), ConfigurationError> {
        let old = self.position(uri)?;
        if position >= self.repositories.len() {
            return Err(ConfigurationError::InvalidPosition);
        }
        let spec = self.repositories.remove(old);
        self.repositories.insert(position, spec);
        Ok(())
    }

    pub fn repositories(&self) -> &[RepositorySpec] {
        &self.repositories
    }

    pub fn sources(&self) -> impl Iterator<Item = SourceId> + '_ {
        self.repositories.iter().flat_map(|r| {
            r.distributions.iter().map(move |d| SourceId {
                uri: r.uri.clone(),
                distribution: d.clone(),
            })
        })
    }

    pub fn snapshot(&self) -> SourcesSnapshot {
        SourcesSnapshot {
            schema_version: "1.0.0".into(),
            repositories: self.repositories.clone(),
        }
    }
}
