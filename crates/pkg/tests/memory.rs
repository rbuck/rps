use pkg::{
    MemoryPackageSource, MemoryResolver, PackageSource, RepositoryError, RepositorySpec,
    ResolveError, Resolver, SourcesList, SourcesResolver, Url,
};
use pkg::{Package, PackageCoordinate, PackageId, PackageSpec, Version};

fn package(name: &str, major: u64) -> Package {
    Package {
        spec: PackageSpec {
            schema_version: Version::new(1, 0, 0),
            metadata: Default::default(),
            coordinate: PackageCoordinate {
                id: PackageId(name.into()),
                version: Version::new(major, 0, 0),
            },
            dependencies: Vec::new(),
            relocatable: true,
            imports: Default::default(),
            exports: Default::default(),
        },
        source: String::new(),
        manifest: String::new(),
    }
}

fn sources(uris: Vec<Url>) -> Result<SourcesList, Box<dyn std::error::Error>> {
    let mut sources = SourcesList::new();
    for uri in uris {
        sources.add_repository(RepositorySpec {
            uri,
            distributions: vec!["stable".into()],
        })?;
    }
    Ok(sources)
}

#[test]
fn partitions_and_prefix_search() -> Result<(), RepositoryError> {
    let mut source = MemoryPackageSource::new();
    let square = package("square", 1);
    let coordinate = square.spec.coordinate.clone();
    source.insert(square.clone())?;
    source.insert_into("lts", square.clone())?;
    source.insert_into("lts", package("square", 2))?;
    source.insert_into("lts", package("root", 1))?;
    source.insert_into("lts-extra", square.clone())?;
    source.insert_into("experimental", square.clone())?;

    assert_eq!(source.search("*")?.len(), 6);
    assert_eq!(source.search("/*")?.len(), 1);
    assert_eq!(source.search("lts/*")?.len(), 3);
    assert_eq!(source.search("lts/square/*")?.len(), 2);
    assert_eq!(source.search("lts/square/1.0.0")?.len(), 1);
    assert!(source.search("missing/*")?.is_empty());
    assert!(source.search("*/square/*").is_err());
    assert!(source.get("experimental", &coordinate)?.is_some());
    assert!(source.get("missing", &coordinate)?.is_none());
    assert_eq!(source.acquire(&coordinate)?.spec.coordinate, coordinate);
    assert!(matches!(
        source.insert(square),
        Err(RepositoryError::Duplicate(_))
    ));
    assert_eq!(source.search("*")?.len(), 6);
    Ok(())
}

#[test]
fn resolve_memory_uris() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = MemoryPackageSource::new();
    let square = package("square", 1);
    let coordinate = square.spec.coordinate.clone();
    source.insert(square.clone())?;
    source.insert_into("lts", square)?;
    let resolver = MemoryResolver::new(source);
    assert_eq!(resolver.schemes(), &["memory"]);

    for (repository, expected) in [
        ("memory://", "memory:///square/1.0.0"),
        ("memory:///", "memory:///square/1.0.0"),
        ("memory://lts", "memory://lts/square/1.0.0"),
        ("memory://lts/", "memory://lts/square/1.0.0"),
    ] {
        let location = resolver
            .resolve(&Url::parse(repository)?, &coordinate)?
            .unwrap();
        assert_eq!(location.uri.as_str(), expected);
        assert_eq!(resolver.acquire(&location)?.spec.coordinate, coordinate);
    }
    assert!(
        resolver
            .resolve(&Url::parse("memory://experimental")?, &coordinate)?
            .is_none()
    );
    for invalid in [
        "memory:/",
        "memory://lts/subdir",
        "memory://lts?x=1",
        "memory://lts#x",
        "https://lts/",
    ] {
        assert!(
            resolver
                .resolve(&Url::parse(invalid)?, &coordinate)
                .is_err()
        );
    }
    let mut location = resolver
        .resolve(&Url::parse("memory://lts")?, &coordinate)?
        .unwrap();
    location.uri = Url::parse("memory://lts/root/1.0.0")?;
    assert!(resolver.acquire(&location).is_err());
    location.uri = Url::parse("memory://missing/square/1.0.0")?;
    assert!(matches!(
        *resolver.acquire(&location).unwrap_err(),
        RepositoryError::MissingLocation(_)
    ));
    Ok(())
}

#[test]
fn repository_precedence() -> Result<(), Box<dyn std::error::Error>> {
    let square = package("square", 1);
    let coordinate = square.spec.coordinate.clone();
    let mut source = MemoryPackageSource::new();
    source.insert(square.clone())?;
    source.insert_into("lts", square.clone())?;
    source.insert_into("experimental", square)?;
    let sources = sources(vec![
        Url::parse("memory://missing")?,
        Url::parse("memory://experimental")?,
        Url::parse("memory://lts")?,
        Url::parse("memory://")?,
    ])?;
    let mut resolver = SourcesResolver::new(sources);
    resolver.register(MemoryResolver::new(source))?;
    let location = resolver.resolve(&coordinate)?.unwrap();
    assert_eq!(location.uri.as_str(), "memory://experimental/square/1.0.0");
    assert_eq!(resolver.acquire(&location)?.spec.coordinate, coordinate);
    assert_eq!(
        PackageSource::acquire(&resolver, &coordinate)?
            .spec
            .coordinate,
        coordinate
    );
    let missing = package("square", 2).spec.coordinate;
    assert!(resolver.resolve(&missing)?.is_none());
    assert!(matches!(
        *PackageSource::acquire(&resolver, &missing).unwrap_err(),
        ResolveError::NotFound(_)
    ));
    assert!(matches!(
        *resolver
            .register(MemoryResolver::new(MemoryPackageSource::new()))
            .unwrap_err(),
        ResolveError::DuplicateScheme(_)
    ));
    Ok(())
}

#[test]
fn repository_errors_do_not_fall_back() -> Result<(), Box<dyn std::error::Error>> {
    let square = package("square", 1);
    let coordinate = square.spec.coordinate.clone();
    for first in ["https://example.invalid/", "memory://lts/subdir"] {
        let mut source = MemoryPackageSource::new();
        source.insert(square.clone())?;
        let mut resolver =
            SourcesResolver::new(sources(vec![Url::parse(first)?, Url::parse("memory://")?])?);
        resolver.register(MemoryResolver::new(source))?;
        let error = resolver.resolve(&coordinate).unwrap_err();
        if first.starts_with("https:") {
            assert!(matches!(*error, ResolveError::UnsupportedScheme(_)));
        } else {
            assert!(matches!(*error, ResolveError::Protocol { .. }));
        }
    }
    Ok(())
}
