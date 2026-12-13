use crate::PackageSpec;
use std::{collections::BTreeSet, error::Error};

/// Caller-supplied vocabulary used to validate package categories during publication.
///
/// The package library does not load, locate, or persist this vocabulary. Applications
/// choose its source and pass the resulting value to publisher operations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CategoryVocabulary {
    categories: BTreeSet<String>,
}

impl CategoryVocabulary {
    /// Construct a vocabulary, rejecting malformed or duplicate category names.
    pub fn new(
        categories: impl IntoIterator<Item = String>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut validated = BTreeSet::new();
        for name in categories {
            if name.is_empty()
                || !name.split('-').all(|part| {
                    !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_lowercase())
                })
                || !validated.insert(name.clone())
            {
                return Err(format!("invalid or duplicate category: {name}").into());
            }
        }
        Ok(Self { categories: validated })
    }

    /// Return the categories in deterministic lexical order.
    pub fn categories(&self) -> impl Iterator<Item = &str> {
        self.categories.iter().map(String::as_str)
    }

    pub(super) fn validate(&self, spec: &PackageSpec) -> Result<(), Box<dyn Error>> {
        for category in spec.categories() {
            if !self.categories.contains(category) {
                return Err(format!("unknown category: {category}").into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::CategoryVocabulary;

    #[test]
    fn accepts_valid_category_names() {
        let vocabulary = CategoryVocabulary::new(vec!["photography".into(), "image-tools".into()])
            .unwrap();
        assert_eq!(
            vocabulary.categories().collect::<Vec<_>>(),
            vec!["image-tools", "photography"]
        );
    }

    #[test]
    fn rejects_invalid_and_duplicate_category_names() {
        for categories in [
            vec!["Photography".into()],
            vec!["image--tools".into()],
            vec!["image_tools".into()],
            vec!["photography".into(), "photography".into()],
        ] {
            assert!(CategoryVocabulary::new(categories).is_err());
        }
    }
}
