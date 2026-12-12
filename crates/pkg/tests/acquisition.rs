use pkg::{
    Url,
    repository::{
        RepositorySpec, SourcesList, SourcesSnapshot,
        acquisition::{AcquisitionDispatcher, AcquisitionError, AcquisitionLimits, MemoryAcquirer},
        index_uri, resource_uri,
    },
};

#[test]
fn configuration_and_layout() -> Result<(), Box<dyn std::error::Error>> {
    let mut sources = SourcesList::new();
    let uri = Url::parse("https://example.org/repo")?;
    sources.add_repository(RepositorySpec {
        uri: uri.clone(),
        distributions: vec!["staging".into(), "stable".into()],
    })?;
    assert!(
        sources
            .add_repository(RepositorySpec {
                uri: uri.clone(),
                distributions: vec!["stable".into()]
            })
            .is_err()
    );
    let snapshot = sources.snapshot();
    let encoded = toml::to_string(&snapshot)?;
    let restored = SourcesList::restore(toml::from_str::<SourcesSnapshot>(&encoded)?)?;
    assert_eq!(restored.snapshot(), snapshot);
    assert_eq!(
        index_uri(&restored.sources().next().unwrap())?.as_str(),
        "https://example.org/repo/dists/staging/Packages.toml"
    );
    for path in [
        "../x",
        "pool/%2e%2e/x",
        "/x",
        "//other/x",
        "pool/x?y",
        "pool/x#y",
        "pool/a\\b",
    ] {
        assert!(resource_uri(&uri, path).is_err());
    }
    Ok(())
}

#[test]
fn memory_dispatch_and_limits() -> Result<(), Box<dyn std::error::Error>> {
    let base = Url::parse("memory://test/repo/")?;
    let mut memory = MemoryAcquirer::default();
    memory.insert(resource_uri(&base, "pool/x.tar.gz")?, vec![1, 2, 3])?;
    let mut dispatcher = AcquisitionDispatcher::default();
    dispatcher.register("memory", memory)?;
    assert_eq!(
        dispatcher.acquire(&base, "pool/x.tar.gz", &AcquisitionLimits { max_bytes: 3 })?,
        vec![1, 2, 3]
    );
    assert!(matches!(
        dispatcher.acquire(&base, "pool/x.tar.gz", &AcquisitionLimits { max_bytes: 2 }),
        Err(AcquisitionError::LimitExceeded)
    ));
    assert!(matches!(
        dispatcher.acquire(
            &base,
            "pool/missing.tar.gz",
            &AcquisitionLimits { max_bytes: 3 }
        ),
        Err(AcquisitionError::NotFound)
    ));
    Ok(())
}
