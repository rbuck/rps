use pkg::{
    Url,
    package::{QualifiedCoordinate, SourceId, artifact::Artifact},
    store::{PackageStore, StoreError, StoreInventory},
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "pkg-store-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("{error}"),
            }
        }
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn artifact(source: &[u8]) -> Artifact {
    Artifact::build_bytes(
        br#"schema_version = "1.0.0"
[package]
name = "demo"
version = "1.0.0"
[exports]
this = "A"
[metadata]
description = "Example"
license = "MIT"
"#,
        source,
        b"readme",
        b"license",
    )
    .unwrap()
}

fn coordinate(artifact: &Artifact, uri: &str, distribution: &str) -> QualifiedCoordinate {
    QualifiedCoordinate {
        source: SourceId {
            uri: Url::parse(uri).unwrap(),
            distribution: distribution.into(),
        },
        coordinate: artifact.inspect().package.spec.coordinate.clone(),
    }
}

#[test]
fn promotion_conflict_restore_and_removal() {
    let directory = Directory::new();
    let a = artifact(b"LBL A\nRTN\n");
    let b = artifact(b"LBL A\n1\nRTN\n");
    let stable = coordinate(&a, "https://example.org/", "stable");
    let staging = coordinate(&a, "https://example.org/", "staging");
    let local = coordinate(&b, "file:///development/", "development");
    let mut store = PackageStore::open(&directory.0, StoreInventory::default()).unwrap();
    store
        .insert(stable.clone(), a.integrity().clone(), a.bytes())
        .unwrap();
    assert!(matches!(
        store.insert(staging.clone(), b.integrity().clone(), b.bytes()),
        Err(StoreError::PublicationConflict)
    ));
    store
        .associate(staging.clone(), a.integrity().clone())
        .unwrap();
    store
        .insert(local.clone(), b.integrity().clone(), b.bytes())
        .unwrap();
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 2);
    let snapshot = store.snapshot();
    let mut store = PackageStore::open(&directory.0, snapshot.clone()).unwrap();
    assert_eq!(store.snapshot(), snapshot);
    assert_eq!(store.read(&stable).unwrap().source, "LBL A\nRTN\n");
    let receipt = store.remove(&stable).unwrap();
    store.abort_removal(receipt).unwrap();
    assert_eq!(store.snapshot(), snapshot);
    let receipt = store.remove(&stable).unwrap();
    store.finalize_removal(receipt).unwrap();
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 2);
    let receipt = store.remove(&staging).unwrap();
    store.finalize_removal(receipt).unwrap();
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
    store.verify(&local).unwrap();
}

#[test]
fn corruption_and_invalid_inventory() {
    let directory = Directory::new();
    let a = artifact(b"LBL A\nRTN\n");
    let stable = coordinate(&a, "https://example.org/", "stable");
    let mut store = PackageStore::open(&directory.0, StoreInventory::default()).unwrap();
    let mut wrong = a.integrity().clone();
    wrong.sha256[0] ^= 1;
    assert!(store.insert(stable.clone(), wrong, a.bytes()).is_err());
    assert_eq!(store.list().count(), 0);
    store
        .insert(stable.clone(), a.integrity().clone(), a.bytes())
        .unwrap();
    let path = fs::read_dir(&directory.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&path, b"corrupt").unwrap();
    assert!(store.read(&stable).is_err());
    store
        .insert(stable.clone(), a.integrity().clone(), a.bytes())
        .unwrap();
    store.verify(&stable).unwrap();
    fs::remove_file(path).unwrap();
    assert!(store.verify(&stable).is_err());
    let mut snapshot = store.snapshot();
    snapshot.packages[0].coordinate.coordinate.id.0 = "../escape".into();
    assert!(PackageStore::open(&directory.0, snapshot).is_err());
}

#[test]
fn local_resolution_uses_only_retained_publications() {
    use pkg::{PackageId, PublicationRequest, RepositorySpec, SourcesList, resolve_local};
    let directory = Directory::new();
    let artifact = artifact(b"LBL A\nRTN\n");
    let qualified = coordinate(&artifact, "https://example.org/", "stable");
    let mut store = PackageStore::open(&directory.0, StoreInventory::default()).unwrap();
    store
        .insert(
            qualified.clone(),
            artifact.integrity().clone(),
            artifact.bytes(),
        )
        .unwrap();
    let mut sources = SourcesList::new();
    sources
        .add_repository(RepositorySpec {
            uri: qualified.source.uri.clone(),
            distributions: vec!["stable".into()],
        })
        .unwrap();
    let request = PublicationRequest::Latest(PackageId("demo".into()));
    let closure = resolve_local(&store, &sources, std::slice::from_ref(&request)).unwrap();
    assert_eq!(closure.roots().next(), Some(&qualified));
    sources.remove_repository(&qualified.source.uri).unwrap();
    assert!(resolve_local(&store, &sources, &[request]).is_err());
    assert!(
        resolve_local(
            &store,
            &sources,
            &[PublicationRequest::Qualified(qualified)]
        )
        .is_ok()
    );
}
