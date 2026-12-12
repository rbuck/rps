use pkg::{
    PackageManager, SourcesList,
    package::SourceId,
    repository::{SourcesSnapshot, acquisition::{AcquisitionDispatcher, FileAcquirer, HttpsAcquirer}, index::{IndexInventory, IndexSet, IndexSnapshot}},
    store::{PackageStore, StoreInventory},
};
use std::{collections::BTreeMap, error::Error, fs, io::{ErrorKind, Write}, path::{Path, PathBuf}, process::Command};
use toml::value::Datetime;

pub(super) struct State {
    pub(super) directory: PathBuf,
    pub(super) manager: PackageManager,
}

impl State {
    pub(super) fn open(update: bool) -> Result<Self, Box<dyn Error>> {
        let directory = PathBuf::from(std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .ok_or("home directory unavailable")?).join(".rps");
        let sources = SourcesList::restore(toml::from_str::<SourcesSnapshot>(
            &fs::read_to_string(directory.join("sources.toml"))?,
        )?)?;
        let indexes = restore_indexes(&directory, &sources)?;
        // CLI-01 does not acquire archives or own a retained-package inventory yet.
        // Refuse to ignore an existing inventory until CLI-02 can restore its evidence.
        if directory.join("archives/inventory.toml").try_exists()? {
            return Err("retained package inventory requires CLI-02 support".into());
        }
        let store = PackageStore::open(directory.join("archives"), StoreInventory::default())?;
        let mut acquisition = AcquisitionDispatcher::default();
        if update {
            acquisition.register("file", FileAcquirer)?;
            acquisition.register("https", HttpsAcquirer::new(Default::default())?)?;
        }
        let manager = PackageManager::restore(sources, indexes, store, acquisition)?;
        Ok(Self { directory, manager })
    }
}

fn restore_indexes(directory: &Path, sources: &SourcesList) -> Result<IndexSet, Box<dyn Error>> {
    let directory = directory.join("indexes");
    let document = match fs::read_to_string(directory.join("inventory.toml")) {
        Ok(document) => document,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(IndexSet::new(sources)),
        Err(error) => return Err(error.into()),
    };
    let inventory = IndexInventory::from_toml(&document)?;
    let mut documents = BTreeMap::new();
    for entry in &inventory.indexes {
        if let Some(hash) = &entry.sha256 {
            let source = SourceId { uri: entry.repository.clone(), distribution: entry.distribution.clone() };
            if sources.sources().any(|configured| configured == source) {
                match fs::read(directory.join(format!("{hash}.toml"))) {
                    Ok(bytes) => { documents.insert(source, bytes); }
                    Err(error) if error.kind() == ErrorKind::NotFound => {},
                    Err(error) => return Err(error.into()),
                }
            }
        }
    }
    let (indexes, report) = IndexSet::restore(sources, IndexSnapshot { inventory, documents }, &[])?;
    // Fail closed rather than discarding publication integrity evidence silently.
    if !report.failures.is_empty() {
        return Err(format!("index restore failed: {:?}", report.failures).into());
    }
    Ok(indexes)
}

pub(super) fn save_indexes(directory: &Path, indexes: &IndexSet) -> Result<(), Box<dyn Error>> {
    let directory = directory.join("indexes");
    fs::create_dir_all(&directory)?;
    let snapshot = indexes.snapshot();
    // Content-addressed documents keep the previous inventory valid until commit.
    for entry in &snapshot.inventory.indexes {
        if let Some(hash) = &entry.sha256 {
            let source = SourceId { uri: entry.repository.clone(), distribution: entry.distribution.clone() };
            let bytes = snapshot.documents.get(&source).ok_or("missing snapshot document")?;
            atomic_write(&directory.join(format!("{hash}.toml")), bytes)?;
        }
    }
    atomic_write(&directory.join("inventory.toml"), snapshot.inventory.to_toml()?.as_bytes())?;
    Ok(())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    Ok(())
}

pub(super) fn utc_now() -> Result<Datetime, Box<dyn Error>> {
    let output = Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]).output()?;
    if !output.status.success() {
        return Err("could not obtain UTC timestamp".into());
    }
    Ok(std::str::from_utf8(&output.stdout)?.trim().parse()?)
}
