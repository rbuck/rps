use pkg::{LoadError, LoadRequest, Loader, MemoryPackageSource, RepositoryError};
use pkg::{Package, PackageCoordinate, PackageId, PackageSpec, Version};

fn coordinate(name: &str, major: u64) -> PackageCoordinate {
    PackageCoordinate {
        id: PackageId(name.into()),
        version: Version::new(major, 0, 0),
    }
}

fn package(name: &str, dependencies: Vec<PackageCoordinate>) -> Package {
    Package {
        spec: PackageSpec {
            schema_version: Version::new(1, 0, 0),
            metadata: Default::default(),
            coordinate: coordinate(name, 1),
            dependencies,
            relocatable: true,
            imports: Default::default(),
            exports: Default::default(),
        },
        source: String::new(),
        manifest: String::new(),
    }
}

#[test]
fn shared_dependencies_and_cycles() -> Result<(), Box<dyn std::error::Error>> {
    let primary = coordinate("demo", 1);
    let mut source = MemoryPackageSource::new();
    source.insert(package(
        "demo",
        vec![coordinate("a", 1), coordinate("b", 1)],
    ))?;
    source.insert(package("a", vec![coordinate("shared", 1)]))?;
    source.insert(package("b", vec![coordinate("shared", 1)]))?;
    source.insert(package("shared", vec![primary.clone()]))?;
    let closure = Loader::new(source).load(&LoadRequest {
        programs: vec![primary.clone()],
    })?;
    assert_eq!(closure.roots, vec![primary]);
    assert_eq!(closure.packages.len(), 4);
    Ok(())
}

#[test]
fn conflicting_versions_report_both_parents() -> Result<(), RepositoryError> {
    let mut source = MemoryPackageSource::new();
    source.insert(package(
        "demo",
        vec![coordinate("a", 1), coordinate("b", 1)],
    ))?;
    source.insert(package("a", vec![coordinate("shared", 1)]))?;
    source.insert(package("b", vec![coordinate("shared", 2)]))?;
    source.insert(package("shared", vec![]))?;
    let error = Loader::new(source)
        .load(&LoadRequest {
            programs: vec![coordinate("demo", 1)],
        })
        .unwrap_err();
    match *error {
        LoadError::VersionConflict {
            selected,
            selected_by,
            requested,
            required_by,
        } => {
            assert_eq!(selected, coordinate("shared", 1));
            assert_eq!(selected_by, Some(coordinate("a", 1)));
            assert_eq!(requested, coordinate("shared", 2));
            assert_eq!(required_by, Some(coordinate("b", 1)));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    Ok(())
}

#[test]
fn missing_dependency_reports_parent() -> Result<(), RepositoryError> {
    let mut source = MemoryPackageSource::new();
    source.insert(package("demo", vec![coordinate("missing", 1)]))?;
    let error = Loader::new(source)
        .load(&LoadRequest {
            programs: vec![coordinate("demo", 1)],
        })
        .unwrap_err();
    assert!(
        matches!(*error, LoadError::Acquisition { requested, required_by: Some(parent), source: RepositoryError::NotFound(_) } if requested == coordinate("missing", 1) && parent == coordinate("demo", 1))
    );
    Ok(())
}

#[test]
fn multiple_roots_share_dependencies_and_preserve_order() {
    let mut source = MemoryPackageSource::new();
    source
        .insert(package("a", vec![coordinate("shared", 1)]))
        .unwrap();
    source
        .insert(package("b", vec![coordinate("shared", 1)]))
        .unwrap();
    source.insert(package("shared", vec![])).unwrap();
    let closure = Loader::new(source)
        .load(&LoadRequest {
            programs: vec![coordinate("b", 1), coordinate("a", 1), coordinate("b", 1)],
        })
        .unwrap();
    assert_eq!(closure.roots, vec![coordinate("b", 1), coordinate("a", 1)]);
    assert_eq!(closure.packages.len(), 3);
}

#[test]
fn conflicting_root_versions() {
    let mut source = MemoryPackageSource::new();
    source.insert(package("a", vec![])).unwrap();
    let error = Loader::new(source)
        .load(&LoadRequest {
            programs: vec![coordinate("a", 1), coordinate("a", 2)],
        })
        .unwrap_err();
    assert!(matches!(
        *error,
        LoadError::VersionConflict {
            selected_by: None,
            required_by: None,
            ..
        }
    ));
}

#[test]
fn empty_request_is_rejected() {
    let error = Loader::new(MemoryPackageSource::new())
        .load(&LoadRequest { programs: vec![] })
        .unwrap_err();
    assert!(matches!(*error, LoadError::EmptyRequest));
}
