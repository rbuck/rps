use pkg::{ManifestError, PackageSpec, Version};

const MANIFEST: &str = r#"
schema_version = "1.0.0"
[package]
name = "absolute-plus-x"
version = "1.0.0"
relocatable = true

[metadata]
description = "Example"
license = "MIT"

[exports]
this = "C"

[dependencies]
square = "1.0.0"
root = "1.0.0"
"#;

#[test]
fn parses_exact_dependencies() {
    let spec = PackageSpec::parse(MANIFEST).unwrap();
    assert_eq!(spec.coordinate.id.0, "absolute-plus-x");
    assert_eq!(spec.coordinate.version, Version::new(1, 0, 0));
    assert!(spec.relocatable);
    assert_eq!(spec.dependencies.len(), 2);
    assert_eq!(spec.dependencies[0].id.0, "root");
    assert_eq!(spec.dependencies[1].id.0, "square");
}

#[test]
fn accepts_no_dependencies() {
    let manifest = MANIFEST.split("[dependencies]").next().unwrap();
    assert!(
        PackageSpec::parse(manifest)
            .unwrap()
            .dependencies
            .is_empty()
    );
}

#[test]
fn rejects_version_ranges() {
    let manifest = MANIFEST.replace("square = \"1.0.0\"", "square = \"^1.0\"");
    assert!(matches!(
        *PackageSpec::parse(&manifest).unwrap_err(),
        ManifestError::InvalidVersion { .. }
    ));
}

#[test]
fn rejects_invalid_metadata() {
    for manifest in [
        MANIFEST.replace("relocatable = true", "relocatable = 1"),
        MANIFEST.replace("absolute-plus-x", "../invalid"),
        MANIFEST.replace("root = \"1.0.0\"", "root = 1"),
    ] {
        assert!(matches!(
            *PackageSpec::parse(&manifest).unwrap_err(),
            ManifestError::InvalidField(_)
        ));
    }
}

#[test]
fn rejects_duplicate_toml_keys() {
    let manifest = format!("{MANIFEST}\nroot = \"2.0.0\"\n");
    assert!(matches!(
        *PackageSpec::parse(&manifest).unwrap_err(),
        ManifestError::Syntax(_)
    ));
}

#[test]
fn parses_imports_and_exports() {
    use hp15c_isa::{Digit, Label};

    let base = MANIFEST.replace("[exports]\nthis = \"C\"\n", "");
    let manifest = format!(
        "{base}\n[imports]\nA = \"square\"\n\".2\" = \"root\"\n\n[exports]\nabsolute-plus-x = \"C\"\n"
    );
    let spec = PackageSpec::parse(&manifest).unwrap();
    assert_eq!(spec.imports.len(), 2);
    assert_eq!(spec.imports[&Label::A].package.0, "square");
    assert_eq!(spec.imports[&Label::A].name, "square");
    assert_eq!(
        spec.imports[&Label::Decimal(Digit::new(2).unwrap())].name,
        "root"
    );
    assert_eq!(spec.exports["absolute-plus-x"], Label::C);
}

#[test]
fn accepts_absent_imports() {
    let spec = PackageSpec::parse(MANIFEST).unwrap();
    assert!(spec.imports.is_empty());
    assert_eq!(spec.exports.len(), 1);
}

#[test]
fn rejects_invalid_linkage() {
    for linkage in [
        "[imports]\nF = \"square\"",
        "[imports]\nA = \"missing\"",
        "[imports]\nA = 1",
        "[imports]\n\" A\" = \"square\"",
        "[exports]\nentry = \"I\"",
        "[exports]\nentry = 1",
        "[exports]\n\"bad name\" = \"A\"",
        "[imports]\nA = \"square\"\n[exports]\nentry = \"A\"",
    ] {
        let base = if linkage.contains("[exports]") {
            MANIFEST.replace("[exports]\nthis = \"C\"\n", "")
        } else {
            MANIFEST.to_owned()
        };
        let manifest = format!("{base}\n{linkage}\n");
        assert!(matches!(
            *PackageSpec::parse(&manifest).unwrap_err(),
            ManifestError::InvalidField(_)
        ));
    }
}

#[test]
fn relocation_permission_defaults_to_true() {
    let omitted = MANIFEST.replace("relocatable = true", "");
    let fixed = MANIFEST.replace("relocatable = true", "relocatable = false");
    assert!(PackageSpec::parse(&omitted).unwrap().relocatable);
    assert!(PackageSpec::parse(MANIFEST).unwrap().relocatable);
    assert!(!PackageSpec::parse(&fixed).unwrap().relocatable);
}

#[test]
fn rejects_unknown_operational_fields() {
    for (manifest, expected) in [
        (
            MANIFEST.replace("relocatable = true", "relocateable = false"),
            "package.relocateable",
        ),
        (
            MANIFEST.replace("[dependencies]", "[dependancies]"),
            "dependancies",
        ),
        (format!("{MANIFEST}\n[improts]\nA = \"square\""), "improts"),
        (format!("{MANIFEST}\n[exprots]\nentry = \"A\""), "exprots"),
        (
            format!("{MANIFEST}\n[package.extra]\nvalue = true"),
            "package.extra",
        ),
    ] {
        assert!(matches!(
            *PackageSpec::parse(&manifest).unwrap_err(),
            ManifestError::UnknownField(field) if field == expected
        ));
    }
}

#[test]
fn accepts_descriptive_metadata_without_operational_effects() {
    let manifest = format!("{MANIFEST}\n[metadata.custom]\nvalue = 42\n");
    let spec = PackageSpec::parse(&manifest).unwrap();
    assert!(spec.relocatable);
    assert_eq!(spec.dependencies.len(), 2);
}

#[test]
fn rejects_non_table_metadata() {
    let manifest = MANIFEST
        .replace(
            "[metadata]\ndescription = \"Example\"\nlicense = \"MIT\"",
            "",
        )
        .replace(
            "schema_version = \"1.0.0\"",
            "schema_version = \"1.0.0\"\nmetadata = true",
        );
    assert!(matches!(
        *PackageSpec::parse(&manifest).unwrap_err(),
        ManifestError::InvalidField(field) if field == "metadata"
    ));
}

#[test]
fn discovery_metadata_is_optional_and_validated() {
    let spec = PackageSpec::parse(MANIFEST).unwrap();
    assert_eq!(spec.categories().count(), 0);
    assert_eq!(spec.keywords().count(), 0);
    for key in ["categories", "keywords"] {
        for value in ["[]", "['Mathematics', 'Power law']"] {
            let manifest = MANIFEST.replace("[exports]", &format!("{key} = {value}\n[exports]"));
            let spec = PackageSpec::parse(&manifest).unwrap();
            let tags: Vec<_> = if key == "categories" {
                spec.categories().collect()
            } else {
                spec.keywords().collect()
            };
            assert_eq!(tags.len(), if value == "[]" { 0 } else { 2 });
        }
        for value in ["'math'", "[1]", "['']", "['  ']"] {
            let manifest = MANIFEST.replace("[exports]", &format!("{key} = {value}\n[exports]"));
            assert!(PackageSpec::parse(&manifest).is_err());
        }
    }
}
