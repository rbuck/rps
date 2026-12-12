use super::{IndexInventory, IndexInventoryEntry, IndexRestoreError, IndexStatus, parser::digest};
use crate::{
    package::{SourceId, artifact::ArtifactIntegrity},
    repository::{index_uri, normalize_uri},
};
use std::collections::BTreeSet;
use toml::value::Datetime;

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn index_filename(source: &SourceId) -> String {
    let uri = normalize_uri(&source.uri).unwrap_or_else(|_| source.uri.clone());
    let mut bytes = uri.as_str().as_bytes().to_vec();
    bytes.push(0);
    bytes.extend_from_slice(source.distribution.as_bytes());
    format!("{}.toml", hex(&ArtifactIntegrity::calculate(&bytes).sha256))
}

pub(super) fn utc(value: Datetime) -> bool {
    value.date.is_some() && value.time.is_some() && value.to_string().ends_with('Z')
}

pub(super) fn later(a: Datetime, b: Datetime) -> bool {
    // UTC date/time components compare chronologically, including fractional seconds.
    match (a.date, a.time, b.date, b.time) {
        (Some(ad), Some(at), Some(bd), Some(bt)) => {
            (
                ad.year,
                ad.month,
                ad.day,
                at.hour,
                at.minute,
                at.second,
                at.nanosecond,
            ) > (
                bd.year,
                bd.month,
                bd.day,
                bt.hour,
                bt.minute,
                bt.second,
                bt.nanosecond,
            )
        }
        _ => false,
    }
}
impl IndexInventoryEntry {
    pub(super) fn source(&self) -> SourceId {
        SourceId {
            uri: self.repository.clone(),
            distribution: self.distribution.clone(),
        }
    }
}
impl IndexInventory {
    pub(super) fn validate(&self) -> Result<(), IndexRestoreError> {
        let invalid = |s: &str| IndexRestoreError::Inventory(s.into());
        if self.schema_version != "1.0.0" {
            return Err(invalid("schema version"));
        }
        let mut seen = BTreeSet::new();
        for e in &self.indexes {
            let source = e.source();
            if normalize_uri(&source.uri).ok().as_ref() != Some(&source.uri)
                || index_uri(&source).is_err()
                || !seen.insert(source)
            {
                return Err(invalid("source identity"));
            }
            if e.last_attempt.is_some_and(|t| !utc(t))
                || e.last_success.is_some_and(|t| !utc(t))
                || matches!((e.last_success,e.last_attempt), (Some(s),Some(a)) if later(s,a))
            {
                return Err(invalid("timestamps"));
            }
            if e.state == IndexStatus::Unavailable {
                if e.sha256.is_some() {
                    return Err(invalid("unavailable fingerprint"));
                }
            } else if e.sha256.as_deref().and_then(digest).is_none() {
                return Err(invalid("fingerprint"));
            }
            if e.state == IndexStatus::Current
                && (e.last_success.is_none() || e.last_attempt != e.last_success)
            {
                return Err(invalid("current timestamps"));
            }
        }
        Ok(())
    }

    pub fn from_toml(document: &str) -> Result<Self, IndexRestoreError> {
        let result: Self =
            toml::from_str(document).map_err(|e| IndexRestoreError::Inventory(e.to_string()))?;
        result.validate()?;
        Ok(result)
    }

    pub fn to_toml(&self) -> Result<String, IndexRestoreError> {
        self.validate()?;
        toml::to_string(self).map_err(|e| IndexRestoreError::Inventory(e.to_string()))
    }
}
