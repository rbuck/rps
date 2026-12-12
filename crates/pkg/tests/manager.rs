use pkg::{
    GetOutcome, PackageId, PackageManager, PublicationRequest, RepositorySpec, SourcesList, Url,
    package::artifact::Artifact,
    repository::{
        acquisition::{AcquisitionDispatcher, MemoryAcquirer},
        artifact_uri, index_uri,
    },
    store::{PackageStore, StoreInventory},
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
                "pkg-manager-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture(directory: &Directory, description: &str) -> PackageManager {
    let artifact = Artifact::build_bytes(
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
        b"LBL A\nRTN\n",
        b"readme",
        b"license",
    )
    .unwrap();
    let mut sources = SourcesList::new();
    sources
        .add_repository(RepositorySpec {
            uri: Url::parse("memory://test/").unwrap(),
            distributions: vec!["stable".into()],
        })
        .unwrap();
    let source = sources.sources().next().unwrap();
    let digest: String = artifact
        .integrity()
        .sha256
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("");
    let index = format!(
        "schema_version = '1.0.0'\n[[packages]]\nname = 'demo'\nversion = '1.0.0'\ndescription = '{description}'\nlicense = 'MIT'\nfilename = 'pool/demo_1.0.0.tar.gz'\nsize = {}\nsha256 = '{digest}'\n",
        artifact.integrity().size
    );
    let mut memory = MemoryAcquirer::default();
    memory
        .insert(index_uri(&source).unwrap(), index.into_bytes())
        .unwrap();
    memory
        .insert(
            artifact_uri(&source.uri, "pool/demo_1.0.0.tar.gz").unwrap(),
            artifact.bytes().to_vec(),
        )
        .unwrap();
    let mut acquisition = AcquisitionDispatcher::default();
    acquisition.register("memory", memory).unwrap();
    PackageManager::new(
        sources,
        PackageStore::open(&directory.0, StoreInventory::default()).unwrap(),
        acquisition,
    )
    .unwrap()
}

#[test]
fn refresh_get_prepare_and_withdraw_source() {
    let directory = Directory::new();
    let mut manager = fixture(&directory, "Example");
    let requests = [PublicationRequest::Latest(PackageId("demo".into()))];
    assert!(manager.resolve(&requests).is_err());
    assert_eq!(
        manager
            .update("2026-12-11T10:00:00Z".parse().unwrap())
            .unwrap()
            .updated_count(),
        1
    );
    let report = manager.get(&requests).unwrap();
    assert_eq!(report.outcomes[0].1, GetOutcome::Acquired);
    assert_eq!(
        manager.get(&requests).unwrap().outcomes[0].1,
        GetOutcome::Reused
    );
    let local = manager.resolve_local(&requests).unwrap();
    assert_eq!(manager.prepare_local(&local).unwrap().packages.len(), 1);
    let uri = manager.repositories().next().unwrap().uri.clone();
    manager.remove_repository(&uri).unwrap();
    assert!(manager.resolve(&requests).is_err());
    assert!(manager.resolve_local(&requests).is_err());
    assert_eq!(manager.list().count(), 1);
    assert_eq!(
        manager.materialize(&report.closure).unwrap().outcomes[0].1,
        GetOutcome::Reused
    );
    assert_eq!(
        manager
            .prepare_local(&report.closure)
            .unwrap()
            .packages
            .len(),
        1
    );
}

#[test]
fn inconsistent_metadata_is_not_retained() {
    let directory = Directory::new();
    let mut manager = fixture(&directory, "Incorrect description");
    manager
        .update("2026-12-11T10:00:00Z".parse().unwrap())
        .unwrap();
    assert!(
        manager
            .get(&[PublicationRequest::Latest(PackageId("demo".into()))])
            .is_err()
    );
    assert_eq!(manager.list().count(), 0);
}

#[test]
fn staged_removal_abort_and_finalize() {
    use pkg::{RemovePolicy, RemoveRequest, RemoveTarget};
    let directory = Directory::new();
    let mut manager = fixture(&directory, "Example");
    let timestamp = "2026-12-11T10:00:00Z";
    manager.update(timestamp.parse().unwrap()).unwrap();
    manager
        .get(&[PublicationRequest::Latest(PackageId("demo".into()))])
        .unwrap();
    let coordinate = manager.list().next().unwrap().coordinate.clone();
    let request = RemoveRequest {
        targets: vec![
            RemoveTarget::Qualified(coordinate.clone()),
            RemoveTarget::Package(PackageId("demo".into())),
        ],
        policy: RemovePolicy::default(),
    };
    assert!(manager.check().is_empty());
    let receipt = manager.remove(&request).unwrap();
    assert_eq!(receipt.packages().len(), 1);
    assert_eq!(manager.list().count(), 0);
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
    manager.abort_removal(receipt).unwrap();
    manager.verify(&coordinate).unwrap();
    let receipt = manager.remove(&request).unwrap();
    // This fixture has no persistent inventory; its empty snapshot is authoritative.
    assert!(manager.store().snapshot().packages.is_empty());
    manager.finalize_removal(receipt).unwrap();
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 0);
    manager.purge_indexes().unwrap();
    assert!(manager.catalog().is_empty());
    manager.rebuild(timestamp.parse().unwrap()).unwrap();
    assert!(!manager.catalog().is_empty());
}

#[test]
fn repair_and_purge_retained_archives() {
    let directory = Directory::new();
    let mut manager = fixture(&directory, "Example");
    manager
        .update("2026-12-11T10:00:00Z".parse().unwrap())
        .unwrap();
    manager
        .get(&[PublicationRequest::Latest(PackageId("demo".into()))])
        .unwrap();
    let coordinate = manager.list().next().unwrap().coordinate.clone();
    let path = fs::read_dir(&directory.0)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&path, b"damaged").unwrap();
    assert!(manager.verify(&coordinate).is_err());
    let report = manager.repair();
    assert_eq!(report.outcomes.len(), 1);
    assert_eq!(
        *report.outcomes[0].1.as_ref().unwrap(),
        GetOutcome::Repaired
    );
    manager.verify(&coordinate).unwrap();
    assert!(manager.repair().outcomes.is_empty());
    let orphan = directory
        .0
        .join(format!("orphan_1.0.0_{}.tar.gz", "0".repeat(64)));
    fs::copy(&path, &orphan).unwrap();
    let unrelated = directory.0.join("notes.tar.gz");
    fs::write(&unrelated, b"keep").unwrap();
    let receipt = manager.purge_archives().unwrap();
    assert!(manager.purge_orphans().is_err());
    assert!(path.exists());
    manager.abort_removal(receipt).unwrap();
    assert_eq!(
        manager.purge_orphans().unwrap(),
        vec![
            fs::canonicalize(&directory.0)
                .unwrap()
                .join(orphan.file_name().unwrap())
        ]
    );
    assert!(path.exists());
    let receipt = manager.purge_archives().unwrap();
    // No durable inventory in this fixture.
    manager.finalize_removal(receipt).unwrap();
    assert!(!path.exists());
    assert!(unrelated.exists());
    assert!(!manager.catalog().is_empty());
}
