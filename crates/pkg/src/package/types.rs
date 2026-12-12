use super::ManifestError;
use hp15c_isa::Label;
use std::collections::BTreeMap;

pub use semver::Version;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageCoordinate {
    pub id: PackageId,
    pub version: Version,
}

#[derive(Debug, Clone)]
pub struct PackageSpec {
    pub schema_version: Version,
    pub metadata: toml::Table,
    pub coordinate: PackageCoordinate,
    pub dependencies: Vec<PackageCoordinate>,
    pub relocatable: bool,
    pub imports: BTreeMap<Label, SymbolReference>,
    pub exports: BTreeMap<String, Label>,
}

impl PackageSpec {
    pub fn categories(&self) -> impl Iterator<Item = &str> + use<'_> {
        self.metadata_tags("categories")
    }

    pub fn keywords(&self) -> impl Iterator<Item = &str> + use<'_> {
        self.metadata_tags("keywords")
    }

    fn metadata_tags(&self, key: &str) -> impl Iterator<Item = &str> + use<'_> {
        self.metadata
            .get(key)
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_str)
    }
}

#[derive(Debug, Clone)]
pub struct Package {
    pub spec: PackageSpec,
    pub source: String,
    pub manifest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolReference {
    pub package: PackageId,
    pub name: String,
}

impl Package {
    /// Validate metadata and retain authored source without preparing instructions.
    pub fn parse(manifest: &str, program: &str) -> Result<Self, Box<ManifestError>> {
        Ok(Self {
            spec: PackageSpec::parse(manifest)?,
            source: program.to_owned(),
            manifest: manifest.to_owned(),
        })
    }
}

/// An independently indexed distribution within a repository.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceId {
    pub uri: url::Url,
    pub distribution: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct QualifiedCoordinate {
    pub source: SourceId,
    pub coordinate: PackageCoordinate,
}
