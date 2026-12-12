use pkg::package::SourceId;
use pkg::{
    RepositorySpec, SourcesList, Url,
    repository::{
        acquisition::{AcquisitionDispatcher, MemoryAcquirer},
        index::{IndexInventory, IndexSet, RepositoryIndex, SourceIndexState, index_filename},
        index_uri,
    },
};

const EMPTY: &str = "schema_version = '1.0.0'\npackages = []\n";
fn document(digest: char) -> String {
    format!(
        "schema_version = '1.0.0'\n[[packages]]\nname = 'square'\nversion = '1.0.0'\ndescription = 'Square'\nlicense = 'MIT'\nfilename = 'pool/square_1.0.0.tar.gz'\nsize = 100\nsha256 = '{}'\n",
        digest.to_string().repeat(64)
    )
}

fn config() -> SourcesList {
    let mut sources = SourcesList::new();
    sources
        .add_repository(RepositorySpec {
            uri: Url::parse("memory://test/repo/").unwrap(),
            distributions: vec!["stable".into(), "development".into()],
        })
        .unwrap();
    sources
}

fn dispatcher(entries: &[(&SourceId, &str)]) -> AcquisitionDispatcher {
    let mut memory = MemoryAcquirer::default();
    for (source, doc) in entries {
        memory
            .insert(index_uri(source).unwrap(), doc.as_bytes().to_vec())
            .unwrap();
    }
    let mut dispatcher = AcquisitionDispatcher::default();
    dispatcher.register("memory", memory).unwrap();
    dispatcher
}

#[test]
fn parser_accepts_only_valid_documents() {
    let source = config().sources().next().unwrap();
    let valid = document('a');
    let parse = |text: &str| RepositoryIndex::parse(source.clone(), text.as_bytes().to_vec());
    assert_eq!(parse(&valid).unwrap().len(), 1);
    assert!(parse(EMPTY).unwrap().is_empty());
    for bad in [
        String::new(),
        "schema_version = '1.0.0'".into(),
        EMPTY.replace("1.0.0", "2.0.0"),
        valid.replace("size = 100", "size = 0"),
        valid.replace("pool/", "../"),
        valid.replace("MIT", " "),
        document('z'),
        valid.replace("name = 'square'", "name = '1square'"),
        valid.replace("size = 100", "size = 100\nunknown = true"),
    ] {
        assert!(parse(&bad).is_err(), "{bad}");
    }
    assert!(RepositoryIndex::parse(source.clone(), vec![255]).is_err());
    assert!(RepositoryIndex::parse(source, vec![0; 16 * 1024 * 1024 + 1]).is_err());
}

#[test]
fn refresh_retains_and_restores() {
    let sources = config();
    let ids: Vec<_> = sources.sources().collect();
    let doc = document('a');
    let acquirer = dispatcher(&[(&ids[0], &doc), (&ids[1], EMPTY)]);
    let mut indexes = IndexSet::new(&sources);
    let t = "2026-12-11T10:00:00Z".parse().unwrap();
    assert_eq!(
        indexes.refresh(&sources, &acquirer, &[], t).updated_count(),
        2
    );
    assert_eq!(
        indexes
            .refresh(&sources, &acquirer, &[], t)
            .unchanged_count(),
        2
    );
    let failure = dispatcher(&[(&ids[1], EMPTY)]);
    assert_eq!(indexes.refresh(&sources, &failure, &[], t).stale_count(), 1);
    let snapshot = indexes.snapshot();
    let encoded = snapshot.inventory.to_toml().unwrap();
    assert_eq!(
        IndexInventory::from_toml(&encoded).unwrap(),
        snapshot.inventory
    );
    let (mut restored, report) = IndexSet::restore(&sources, snapshot, &[]).unwrap();
    assert!(report.failures.is_empty());
    assert!(matches!(
        restored.get(&ids[0]).unwrap().state(),
        SourceIndexState::Stale(_)
    ));
    assert_eq!(
        restored.get(&ids[0]).unwrap().index().unwrap().document(),
        doc.as_bytes()
    );
    assert_eq!(
        restored
            .refresh(&sources, &acquirer, &[], t)
            .unchanged_count(),
        2
    );
    restored.discard(&ids[0]).unwrap();
    assert!(!restored.snapshot().documents.contains_key(&ids[0]));
}

#[test]
fn conflicting_candidates_are_not_selected_by_order() {
    let sources = config();
    let ids: Vec<_> = sources.sources().collect();
    let a = document('a');
    let b = document('b');
    let mut indexes = IndexSet::new(&sources);
    let t = "2026-12-11T10:00:00Z".parse().unwrap();
    let both = dispatcher(&[(&ids[0], &a), (&ids[1], &b)]);
    assert_eq!(
        indexes.refresh(&sources, &both, &[], t).unavailable_count(),
        2
    );
    let first = dispatcher(&[(&ids[0], &a)]);
    assert_eq!(indexes.refresh(&sources, &first, &[], t).updated_count(), 1);
    assert_eq!(
        indexes.refresh(&sources, &both, &[], t).unavailable_count(),
        1
    );
    assert_eq!(
        indexes.get(&ids[0]).unwrap().index().unwrap().document(),
        a.as_bytes()
    );
}

#[test]
fn snapshot_rejects_modified_bytes_independently() {
    let sources = config();
    let ids: Vec<_> = sources.sources().collect();
    let mut indexes = IndexSet::new(&sources);
    let acquirer = dispatcher(&[(&ids[0], EMPTY), (&ids[1], EMPTY)]);
    indexes.refresh(
        &sources,
        &acquirer,
        &[],
        "2026-12-11T10:00:00Z".parse().unwrap(),
    );
    let mut snapshot = indexes.snapshot();
    snapshot.documents.get_mut(&ids[0]).unwrap().push(b' ');
    let (restored, report) = IndexSet::restore(&sources, snapshot, &[]).unwrap();
    assert!(report.failures.contains_key(&ids[0]));
    assert!(restored.get(&ids[0]).unwrap().index().is_none());
    assert!(restored.get(&ids[1]).unwrap().index().is_some());
    assert_ne!(index_filename(&ids[0]), index_filename(&ids[1]));
}

#[test]
fn discovery_metadata_round_trips() {
    let source = config().sources().next().unwrap();
    let parse = |text: &str| RepositoryIndex::parse(source.clone(), text.as_bytes().to_vec());
    let old = parse(&document('a')).unwrap();
    let publication = old.publications().next().unwrap();
    assert!(publication.categories.is_empty());
    assert!(publication.keywords.is_empty());
    let text = document('a') + "categories = ['Mathematics']\nkeywords = ['Power law']\n";
    let index = parse(&text).unwrap();
    let publication = index.publications().next().unwrap();
    assert_eq!(publication.categories, vec!["Mathematics"]);
    assert_eq!(publication.keywords, vec!["Power law"]);
    let round_trip = RepositoryIndex::from_publications(
        source.clone(),
        index.publications().cloned(),
    )
    .unwrap();
    assert_eq!(round_trip.publications().next(), Some(publication));
    for key in ["categories", "keywords"] {
        for value in ["'math'", "[1]", "['']", "['  ']"] {
            assert!(parse(&(document('a') + &format!("{key} = {value}\n"))).is_err());
        }
    }
}
