use pkg::repository::{
    acquisition::{AcquisitionDispatcher, MemoryAcquirer},
    index::{IndexSet, IndexStatus},
    index_uri,
};
use pkg::{
    PackageCatalog, PackageCoordinate, PackageId, PublicationRequest, RepositorySpec, SourcesList,
    Url, Version, resolve_catalog,
};

fn record(
    name: &str,
    version: &str,
    description: &str,
    dependency: Option<(&str, &str)>,
) -> String {
    let mut result = format!(
        "\n[[packages]]\nname = '{name}'\nversion = '{version}'\ndescription = '{description}'\nlicense = 'MIT'\nfilename = 'pool/{name}_{version}.tar.gz'\nsize = 100\nsha256 = '{}'\n",
        "a".repeat(64)
    );
    if let Some((name, version)) = dependency {
        result.push_str(&format!("[packages.dependencies]\n{name} = '{version}'\n"));
    }
    result
}

fn fixture() -> (SourcesList, IndexSet) {
    let mut sources = SourcesList::new();
    for host in ["a", "b"] {
        sources
            .add_repository(RepositorySpec {
                uri: Url::parse(&format!("memory://{host}/repo/")).unwrap(),
                distributions: vec!["stable".into()],
            })
            .unwrap();
    }
    let a = format!(
        "schema_version = '1.0.0'\n{}{}{}",
        record("square", "1.0.0", "Square", None),
        record("root", "1.0.0", "Root", Some(("square", "1.0.0"))),
        record("square", "3.0.0-beta.1", "Preview", None)
    );
    let b = format!(
        "schema_version = '1.0.0'\n{}{}",
        record("square", "1.0.0", "Other square", None),
        record("square", "2.0.0", "New square", None)
    );
    let mut memory = MemoryAcquirer::default();
    for (source, document) in sources.sources().zip([a, b]) {
        memory
            .insert(index_uri(&source).unwrap(), document.into_bytes())
            .unwrap();
    }
    let mut acquisition = AcquisitionDispatcher::default();
    acquisition.register("memory", memory).unwrap();
    let mut indexes = IndexSet::new(&sources);
    assert_eq!(
        indexes
            .refresh(
                &sources,
                &acquisition,
                &[],
                "2026-12-11T10:00:00Z".parse().unwrap()
            )
            .updated_count(),
        2
    );
    (sources, indexes)
}

fn coordinate(name: &str, version: &str) -> PackageCoordinate {
    PackageCoordinate {
        id: PackageId(name.into()),
        version: Version::parse(version).unwrap(),
    }
}

#[test]
fn catalog_queries_and_owned_resolution() {
    let (sources, indexes) = fixture();
    let catalog = PackageCatalog::build(&sources, &indexes).unwrap();
    let square = PackageId("square".into());
    assert_eq!(catalog.len(), 2);
    assert_eq!(catalog.search(" OTHER ").collect::<Vec<_>>(), vec![&square]);
    assert_eq!(catalog.search(" ").count(), 2);
    assert_eq!(catalog.versions(&square).count(), 3);
    assert_eq!(catalog.candidates(&square).count(), 4);
    let exact = coordinate("square", "1.0.0");
    let entries: Vec<_> = catalog.publications(&exact).collect();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].precedence(), 0);
    let qualified = entries[1].qualified_coordinate();
    assert_eq!(catalog.publication(&qualified).unwrap().precedence(), 1);
    let latest = resolve_catalog(&catalog, &[PublicationRequest::Latest(square.clone())]).unwrap();
    assert_eq!(
        latest.get(&square).unwrap().coordinate(),
        &coordinate("square", "2.0.0")
    );
    let closure = resolve_catalog(
        &catalog,
        &[
            PublicationRequest::Exact(coordinate("root", "1.0.0")),
            PublicationRequest::Qualified(qualified.clone()),
        ],
    )
    .unwrap();
    assert_eq!(closure.len(), 2);
    drop(catalog);
    assert_eq!(
        closure.get(&square).unwrap().qualified_coordinate(),
        qualified
    );
}

#[test]
fn stale_and_removed_sources() {
    let (mut sources, mut indexes) = fixture();
    let first = sources.sources().next().unwrap();
    let mut acquisition = AcquisitionDispatcher::default();
    acquisition
        .register("memory", MemoryAcquirer::default())
        .unwrap();
    assert_eq!(
        indexes
            .refresh(
                &sources,
                &acquisition,
                &[],
                "2026-12-11T11:00:00Z".parse().unwrap()
            )
            .stale_count(),
        2
    );
    let catalog = PackageCatalog::build(&sources, &indexes).unwrap();
    assert!(
        catalog
            .candidates(&PackageId("square".into()))
            .all(|entry| entry.freshness() == IndexStatus::Stale)
    );
    sources.remove_repository(&first.uri).unwrap();
    let replacement = PackageCatalog::build(&sources, &indexes).unwrap();
    assert_eq!(replacement.len(), 1);
    assert_eq!(
        replacement.candidates(&PackageId("square".into())).count(),
        2
    );
    assert_eq!(catalog.len(), 2);
}

#[test]
fn incompatible_roots_and_empty_requests_fail() {
    let (sources, indexes) = fixture();
    let catalog = PackageCatalog::build(&sources, &indexes).unwrap();
    assert!(resolve_catalog(&catalog, &[]).is_err());
    assert!(
        resolve_catalog(
            &catalog,
            &[
                PublicationRequest::Exact(coordinate("root", "1.0.0")),
                PublicationRequest::Exact(coordinate("square", "2.0.0"))
            ]
        )
        .is_err()
    );
    let exact = coordinate("square", "1.0.0");
    let requests: Vec<_> = catalog
        .publications(&exact)
        .map(|entry| PublicationRequest::Qualified(entry.qualified_coordinate()))
        .collect();
    assert!(resolve_catalog(&catalog, &requests).is_err());
}
