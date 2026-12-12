use super::{IndexError, Publication, RepositoryIndex};
use crate::{
    PackageCoordinate, PackageId, Version,
    package::{
        SourceId,
        artifact::{ArtifactIntegrity, MAX_ARCHIVE, artifact_filename},
        valid_name, valid_tags,
    },
    repository::{artifact_uri, index_uri, normalize_uri},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const MAX_INDEX: u64 = 16 * 1024 * 1024;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: String,
    packages: Vec<Record>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    name: String,
    version: String,
    description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    categories: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keywords: Vec<String>,
    license: String,
    filename: String,
    size: u64,
    sha256: String,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
}
pub(super) fn digest(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut result = [0; 32];
    for (i, byte) in result.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(result)
}
impl RepositoryIndex {
    pub fn parse(mut source: SourceId, bytes: Vec<u8>) -> Result<Self, IndexError> {
        source.uri = normalize_uri(&source.uri).map_err(|e| IndexError {
            source: Box::new(source.clone()),
            field: "source".into(),
            cause: Some(Box::new(e)),
        })?;
        let invalid = |field: &str| IndexError {
            source: Box::new(source.clone()),
            field: field.into(),
            cause: None,
        };
        index_uri(&source).map_err(|_| invalid("source"))?;
        if bytes.len() as u64 > MAX_INDEX {
            return Err(invalid("document size"));
        }
        let text = std::str::from_utf8(&bytes).map_err(|e| IndexError {
            cause: Some(Box::new(e)),
            ..invalid("UTF-8")
        })?;
        let doc: Document = toml::from_str(text).map_err(|e| IndexError {
            cause: Some(Box::new(e)),
            ..invalid("TOML")
        })?;
        if doc.schema_version != "1.0.0" || doc.packages.len() > 50_000 {
            return Err(invalid("schema or publication count"));
        }
        let mut publications = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        for (i, record) in doc.packages.into_iter().enumerate() {
            let bad = |field: &str| invalid(&format!("packages[{i}].{field}"));
            if !valid_name(&record.name) {
                return Err(bad("name"));
            }
            let coordinate = PackageCoordinate {
                id: PackageId(record.name),
                version: Version::parse(&record.version).map_err(|e| IndexError {
                    cause: Some(Box::new(e)),
                    ..bad("version")
                })?,
            };
            if record.description.trim().is_empty() || record.license.trim().is_empty() {
                return Err(bad("metadata"));
            }
            for (field, tags) in [
                ("categories", &record.categories),
                ("keywords", &record.keywords),
            ] {
                if !valid_tags(tags.iter().map(String::as_str)) {
                    return Err(bad(field));
                }
            }
            if record.filename != format!("pool/{}", artifact_filename(&coordinate))
                || artifact_uri(&source.uri, &record.filename).is_err()
            {
                return Err(bad("filename"));
            }
            let sha256 = digest(&record.sha256).ok_or_else(|| bad("sha256"))?;
            if record.size == 0
                || record.size > MAX_ARCHIVE
                || sizes
                    .insert(sha256, record.size)
                    .is_some_and(|size| size != record.size)
            {
                return Err(bad("size"));
            }
            let mut dependencies = BTreeMap::new();
            for (name, version) in record.dependencies {
                if !valid_name(&name) {
                    return Err(bad("dependencies"));
                }
                dependencies.insert(
                    PackageId(name),
                    Version::parse(&version).map_err(|e| IndexError {
                        cause: Some(Box::new(e)),
                        ..bad("dependencies")
                    })?,
                );
            }
            let publication = Publication {
                coordinate: coordinate.clone(),
                description: record.description,
                categories: record.categories,
                keywords: record.keywords,
                license: record.license,
                dependencies,
                filename: record.filename,
                integrity: ArtifactIntegrity {
                    size: record.size,
                    sha256,
                },
            };
            if publications.insert(coordinate, publication).is_some() {
                return Err(bad("duplicate coordinate"));
            }
        }
        Ok(Self {
            source,
            publications,
            fingerprint: ArtifactIntegrity::calculate(&bytes).sha256,
            document: bytes,
        })
    }
}

impl RepositoryIndex {
    /// Serialize using the same schema and validation as incoming indexes.
    pub fn from_publications(
        source: SourceId,
        publications: impl IntoIterator<Item = Publication>,
    ) -> Result<Self, IndexError> {
        let mut publications: Vec<_> = publications.into_iter().collect();
        publications.sort_by(|a, b| a.coordinate.cmp(&b.coordinate));
        let doc = Document {
            schema_version: "1.0.0".into(),
            packages: publications
                .into_iter()
                .map(|p| Record {
                    name: p.coordinate.id.0,
                    version: p.coordinate.version.to_string(),
                    description: p.description,
                    categories: p.categories,
                    keywords: p.keywords,
                    license: p.license,
                    filename: p.filename,
                    size: p.integrity.size,
                    sha256: super::inventory::hex(&p.integrity.sha256),
                    dependencies: p
                        .dependencies
                        .into_iter()
                        .map(|(id, v)| (id.0, v.to_string()))
                        .collect(),
                })
                .collect(),
        };
        let text = toml::to_string(&doc).map_err(|e| IndexError {
            source: Box::new(source.clone()),
            field: "TOML serialization".into(),
            cause: Some(Box::new(e)),
        })?;
        Self::parse(source, text.into_bytes())
    }
}
