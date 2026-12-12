use crate::PackageSpec;
use std::{collections::BTreeSet, error::Error, fs, io::ErrorKind, path::Path};

const DEFAULT_CATEGORIES: &[&str] = &[
    "mathematics",
    "statistics",
    "finance",
    "science",
    "engineering",
    "surveying",
    "photography",
    "navigation",
    "games",
    "utilities",
];

fn vocabulary(path: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let document = match fs::read_to_string(path) {
        Ok(text) => text.parse::<toml::Table>()?,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(DEFAULT_CATEGORIES.iter().map(|s| (*s).to_owned()).collect());
        }
        Err(error) => return Err(error.into()),
    };
    if document.len() != 1 {
        return Err("expected only categories in vocabulary".into());
    }
    let entries = document
        .get("categories")
        .and_then(toml::Value::as_array)
        .ok_or("expected categories array in vocabulary")?;
    let mut result = BTreeSet::new();
    for entry in entries {
        let name = entry.as_str().ok_or("expected category string")?;
        if name.is_empty()
            || !name
                .split('-')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_lowercase()))
            || !result.insert(name.to_owned())
        {
            return Err(format!("invalid or duplicate category: {name}").into());
        }
    }
    Ok(result)
}

pub(super) fn validate(spec: &PackageSpec) -> Result<(), Box<dyn Error>> {
    let home = std::env::home_dir().ok_or("cannot determine home directory")?;
    let path = home.join(".rps/keywords.toml");
    let allowed = vocabulary(&path).map_err(|e| {
        super::error::context(e, format!("read category vocabulary: {}", path.display()))
    })?;
    for category in spec.categories() {
        if !allowed.contains(category) {
            return Err(format!("unknown category: {category}").into());
        }
    }
    Ok(())
}
