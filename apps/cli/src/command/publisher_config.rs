use pkg::publisher::CategoryVocabulary;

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
use std::{error::Error, fs, io::ErrorKind, path::PathBuf};

/// Load publisher policy from the CLI's application configuration directory.
pub(super) fn category_vocabulary() -> Result<CategoryVocabulary, Box<dyn Error>> {
    let home = std::env::var_os("HOME").ok_or("cannot determine home directory")?;
    let path = PathBuf::from(home).join(".rps/keywords.toml");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return CategoryVocabulary::new(
                DEFAULT_CATEGORIES.iter().map(|name| (*name).to_owned()),
            );
        }
        Err(error) => return Err(format!("read category vocabulary {}: {error}", path.display()).into()),
    };
    let document = text.parse::<toml::Table>()?;
    if document.len() != 1 {
        return Err("expected only categories in vocabulary".into());
    }
    let entries = document
        .get("categories")
        .and_then(toml::Value::as_array)
        .ok_or("expected categories array in vocabulary")?;
    let categories = entries
        .iter()
        .map(|entry| {
            entry
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| -> Box<dyn Error> { "expected category string".into() })
        })
        .collect::<Result<Vec<_>, _>>()?;
    CategoryVocabulary::new(categories)
        .map_err(|error| format!("read category vocabulary {}: {error}", path.display()).into())
}
