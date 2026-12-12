use crate::{PackageCoordinate, PackageId, PackageSpec, SymbolReference, Version};
use hp15c_isa::{Instruction, Label};
use std::{collections::BTreeMap, error::Error, fmt};
use toml::{Table, Value};

#[derive(Debug)]
pub enum ManifestError {
    Syntax(toml::de::Error),
    InvalidField(String),
    UnknownField(String),
    InvalidVersion {
        field: String,
        source: semver::Error,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(error) => write!(f, "invalid manifest: {error}"),
            Self::InvalidField(field) => write!(f, "invalid manifest field: {field}"),
            Self::UnknownField(field) => write!(f, "unknown manifest field: {field}"),
            Self::InvalidVersion { field, source } => {
                write!(f, "invalid exact version for {field}: {source}")
            }
        }
    }
}

impl Error for ManifestError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Syntax(source) => Some(source),
            Self::InvalidVersion { source, .. } => Some(source),
            Self::InvalidField(_) | Self::UnknownField(_) => None,
        }
    }
}

fn invalid(field: &str) -> Box<ManifestError> {
    Box::new(ManifestError::InvalidField(field.into()))
}

fn validate_fields(
    table: &Table,
    prefix: &str,
    allowed: &[&str],
) -> Result<(), Box<ManifestError>> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(Box::new(ManifestError::UnknownField(format!(
                "{prefix}{key}"
            ))));
        }
    }
    Ok(())
}

pub(crate) fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

fn coordinate(
    name: &str,
    version: &str,
    field: &str,
) -> Result<PackageCoordinate, Box<ManifestError>> {
    if !valid_name(name) {
        return Err(invalid(field));
    }
    let version = Version::parse(version).map_err(|source| {
        Box::new(ManifestError::InvalidVersion {
            field: field.into(),
            source,
        })
    })?;
    Ok(PackageCoordinate {
        id: PackageId(name.into()),
        version,
    })
}

fn label(token: &str, field: &str) -> Result<Label, Box<ManifestError>> {
    match format!("LBL {token}").parse::<Instruction>() {
        Ok(Instruction::Label(label)) if label.to_string() == token => Ok(label),
        _ => Err(invalid(field)),
    }
}

pub(crate) fn valid_tags<'a>(mut tags: impl Iterator<Item = &'a str>) -> bool {
    tags.all(|tag| !tag.trim().is_empty())
}

impl PackageSpec {
    /// Parse package metadata independently of program contents.
    /// Dependencies must specify exact semantic versions.
    pub fn parse(manifest: &str) -> Result<Self, Box<ManifestError>> {
        let document = manifest
            .parse::<Table>()
            .map_err(|error| Box::new(ManifestError::Syntax(error)))?;
        validate_fields(
            &document,
            "",
            &[
                "schema_version",
                "package",
                "metadata",
                "dependencies",
                "imports",
                "exports",
            ],
        )?;
        let schema_version = document
            .get("schema_version")
            .and_then(Value::as_str)
            .and_then(|value| Version::parse(value).ok())
            .filter(|version| *version == Version::new(1, 0, 0))
            .ok_or_else(|| invalid("schema_version"))?;
        let metadata = document
            .get("metadata")
            .and_then(Value::as_table)
            .ok_or_else(|| invalid("metadata"))?
            .clone();
        for key in ["description", "license"] {
            if !metadata
                .get(key)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
            {
                return Err(invalid(&format!("metadata.{key}")));
            }
        }
        if let Some(value) = metadata.get("documentation")
            && value.as_str() != Some("README.md")
        {
            return Err(invalid("metadata.documentation"));
        }
        if let Some(value) = metadata.get("authors")
            && !value
                .as_array()
                .is_some_and(|authors| authors.iter().all(|a| a.as_str().is_some()))
        {
            return Err(invalid("metadata.authors"));
        }
        for key in ["categories", "keywords"] {
            if let Some(value) = metadata.get(key)
                && !value.as_array().is_some_and(|tags| {
                    tags.iter().all(|tag| tag.as_str().is_some())
                        && valid_tags(tags.iter().filter_map(Value::as_str))
                })
            {
                return Err(invalid(&format!("metadata.{key}")));
            }
        }
        let package = document
            .get("package")
            .and_then(Value::as_table)
            .ok_or_else(|| invalid("package"))?;
        validate_fields(package, "package.", &["name", "version", "relocatable"])?;
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("package.name"))?;
        let version = package
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("package.version"))?;
        let relocatable = match package.get("relocatable") {
            Some(value) => value
                .as_bool()
                .ok_or_else(|| invalid("package.relocatable"))?,
            None => true,
        };
        let primary = coordinate(name, version, "package.name/version")?;
        let mut dependencies = Vec::new();
        if let Some(value) = document.get("dependencies") {
            let table = value.as_table().ok_or_else(|| invalid("dependencies"))?;
            for (name, value) in table {
                let field = format!("dependencies.{name}");
                let version = value.as_str().ok_or_else(|| invalid(&field))?;
                dependencies.push(coordinate(name, version, &field)?);
            }
        }
        let mut imports = BTreeMap::new();
        if let Some(value) = document.get("imports") {
            let table = value.as_table().ok_or_else(|| invalid("imports"))?;
            for (token, value) in table {
                let field = format!("imports.{token}");
                let local = label(token, &field)?;
                let name = value.as_str().ok_or_else(|| invalid(&field))?;
                let dependency = dependencies
                    .iter()
                    .find(|dependency| dependency.id.0 == name)
                    .ok_or_else(|| invalid(&field))?;
                imports.insert(
                    local,
                    SymbolReference {
                        package: dependency.id.clone(),
                        name: name.into(),
                    },
                );
            }
        }
        let mut exports = BTreeMap::new();
        if let Some(value) = document.get("exports") {
            let table = value.as_table().ok_or_else(|| invalid("exports"))?;
            for (name, value) in table {
                let field = format!("exports.{name}");
                if !valid_name(name) {
                    return Err(invalid(&field));
                }
                let token = value.as_str().ok_or_else(|| invalid(&field))?;
                let local = label(token, &field)?;
                if imports.contains_key(&local) {
                    return Err(invalid(&field));
                }
                exports.insert(name.clone(), local);
            }
        }
        if exports.is_empty() {
            return Err(invalid("exports"));
        }
        Ok(Self {
            schema_version,
            metadata,
            coordinate: primary,
            dependencies,
            relocatable,
            imports,
            exports,
        })
    }
}
