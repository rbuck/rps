use pkg::{
    PackageCoordinate, PackageId, Url, Version,
    package::{QualifiedCoordinate, SourceId, artifact::ArtifactIntegrity},
    store::{StoreInventory, StoredPackage},
};
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, io::ErrorKind, path::Path};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    schema_version: String,
    packages: Vec<Entry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    version: String,
    repository: String,
    distribution: String,
    size: u64,
    sha256: String,
}

pub(super) fn restore(directory: &Path) -> Result<StoreInventory, Box<dyn Error>> {
    let document = match fs::read_to_string(directory.join("archives/inventory.toml")) {
        Ok(document) => document,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(StoreInventory::default()),
        Err(error) => return Err(error.into()),
    };
    let inventory: Inventory = toml::from_str(&document)?;
    if inventory.schema_version != "1.0.0" {
        return Err("unsupported archive inventory schema version".into());
    }
    let mut packages = Vec::new();
    for entry in inventory.packages {
        if entry.sha256.len() != 64 || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid archive inventory SHA-256".into());
        }
        let mut sha256 = [0; 32];
        for (i, byte) in sha256.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&entry.sha256[i * 2..i * 2 + 2], 16)?;
        }
        packages.push(StoredPackage {
            coordinate: QualifiedCoordinate {
                coordinate: PackageCoordinate {
                    id: PackageId(entry.name),
                    version: Version::parse(&entry.version)?,
                },
                source: SourceId {
                    uri: Url::parse(&entry.repository)?,
                    distribution: entry.distribution,
                },
            },
            artifact: ArtifactIntegrity { size: entry.size, sha256 },
        });
    }
    Ok(StoreInventory { packages })
}

pub(super) fn save(directory: &Path, snapshot: &StoreInventory) -> Result<(), Box<dyn Error>> {
    let inventory = Inventory {
        schema_version: "1.0.0".into(),
        packages: snapshot.packages.iter().map(|entry| Entry {
            name: entry.coordinate.coordinate.id.0.clone(),
            version: entry.coordinate.coordinate.version.to_string(),
            repository: entry.coordinate.source.uri.to_string(),
            distribution: entry.coordinate.source.distribution.clone(),
            size: entry.artifact.size,
            sha256: entry.artifact.sha256.iter().map(|byte| format!("{byte:02x}")).collect(),
        }).collect(),
    };
    super::consumer_state::atomic_write(
        &directory.join("archives/inventory.toml"),
        toml::to_string_pretty(&inventory)?.as_bytes(),
    )
}
