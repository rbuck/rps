use pkg::Version;
use pkg::{ExactVersionSelector, VersionSelector};

#[test]
fn selects_only_the_requested_version() {
    let selector = ExactVersionSelector;
    let candidates = [
        Version::new(2, 0, 0),
        Version::new(1, 0, 0),
        Version::new(1, 1, 0),
    ];
    assert_eq!(
        selector.select(&Version::new(1, 0, 0), &candidates),
        Some(&candidates[1])
    );
    assert_eq!(selector.select(&Version::new(1, 2, 0), &candidates), None);
    assert_eq!(selector.select(&Version::new(1, 0, 0), &[]), None);
}

#[test]
fn distinguishes_prerelease_and_build_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let selector = ExactVersionSelector;
    let candidates = [
        Version::parse("1.0.0-alpha")?,
        Version::parse("1.0.0+build.1")?,
        Version::parse("1.0.0+build.2")?,
        Version::new(1, 0, 0),
    ];
    for candidate in &candidates {
        assert_eq!(selector.select(candidate, &candidates), Some(candidate));
    }
    assert_eq!(
        selector.select(&Version::parse("1.0.0-beta")?, &candidates),
        None
    );
    Ok(())
}
