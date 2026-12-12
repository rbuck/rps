use super::{GetOutcome, GetReport, ManagerError, PackageManager};
use crate::{
    Package, PackageClosure, PublicationRequest, ResolvedClosure, ResolvedPublication,
    package::artifact::{Artifact, MAX_ARCHIVE},
    repository::acquisition::AcquisitionLimits,
};

fn validate(package: &Package, selected: &ResolvedPublication) -> Result<(), Box<ManagerError>> {
    let publication = selected.publication();
    let dependencies = package
        .spec
        .dependencies
        .iter()
        .map(|c| (c.id.clone(), c.version.clone()))
        .collect::<std::collections::BTreeMap<_, _>>();
    if package.spec.coordinate != publication.coordinate
        || dependencies != publication.dependencies
        || !package
            .spec
            .categories()
            .eq(publication.categories.iter().map(String::as_str))
        || !package
            .spec
            .keywords()
            .eq(publication.keywords.iter().map(String::as_str))
        || package
            .spec
            .metadata
            .get("description")
            .and_then(toml::Value::as_str)
            != Some(publication.description.as_str())
        || package
            .spec
            .metadata
            .get("license")
            .and_then(toml::Value::as_str)
            != Some(publication.license.as_str())
    {
        return Err(Box::new(ManagerError::MetadataMismatch(Box::new(
            selected.qualified_coordinate(),
        ))));
    }
    Ok(())
}

impl PackageManager {
    pub fn get(&mut self, requests: &[PublicationRequest]) -> Result<GetReport, Box<ManagerError>> {
        let closure = self.resolve(requests)?;
        self.materialize(&closure)
    }

    pub fn materialize(
        &mut self,
        closure: &ResolvedClosure,
    ) -> Result<GetReport, Box<ManagerError>> {
        let mut report = GetReport {
            closure: closure.clone(),
            outcomes: Vec::new(),
        };
        for selected in closure.publications() {
            let coordinate = selected.qualified_coordinate();
            match self.acquire_one(selected) {
                Ok(outcome) => report.outcomes.push((coordinate, outcome)),
                Err(cause) => {
                    return Err(Box::new(ManagerError::Partial {
                        report: Box::new(report),
                        failed: Box::new(coordinate),
                        cause,
                    }));
                }
            }
        }
        Ok(report)
    }

    pub(super) fn acquire_one(
        &mut self,
        selected: &ResolvedPublication,
    ) -> Result<GetOutcome, Box<ManagerError>> {
        let coordinate = selected.qualified_coordinate();
        let publication = selected.publication();
        let integrity = &publication.integrity;
        let store_error = |e| Box::new(ManagerError::Store(Box::new(e)));
        if self.store.find(&coordinate.coordinate).any(|entry| {
            entry.coordinate.source.uri == coordinate.source.uri && &entry.artifact != integrity
        }) {
            return Err(store_error(crate::store::StoreError::PublicationConflict));
        }
        let existing = self.store.get(&coordinate).is_some();
        let shared = self
            .store
            .list()
            .find(|entry| &entry.artifact == integrity)
            .map(|entry| entry.coordinate.clone());
        if let Some(shared) = shared
            && let Ok(package) = self.store.read(&shared)
        {
            validate(&package, selected)?;
            if existing {
                return Ok(GetOutcome::Reused);
            }
            self.store
                .associate(coordinate, integrity.clone())
                .map_err(store_error)?;
            return Ok(GetOutcome::Associated);
        }
        if !self
            .sources
            .sources()
            .any(|source| source == coordinate.source)
        {
            return Err(Box::new(ManagerError::Unconfigured(Box::new(coordinate))));
        }
        let bytes = self
            .acquisition
            .acquire(
                &coordinate.source.uri,
                &publication.filename,
                &AcquisitionLimits {
                    max_bytes: integrity.size.min(MAX_ARCHIVE),
                },
            )
            .map_err(|e| Box::new(ManagerError::Acquisition(Box::new(e))))?;
        let artifact = Artifact::read_verified(&bytes, &coordinate.coordinate, integrity)
            .map_err(|e| Box::new(ManagerError::Artifact(Box::new(e))))?;
        validate(&artifact.inspect().package, selected)?;
        let repaired = self.store.contains(integrity);
        self.store
            .insert(coordinate, integrity.clone(), &bytes)
            .map_err(store_error)?;
        Ok(if repaired {
            GetOutcome::Repaired
        } else {
            GetOutcome::Acquired
        })
    }

    pub fn prepare_local(
        &self,
        closure: &ResolvedClosure,
    ) -> Result<PackageClosure, Box<ManagerError>> {
        let mut packages = std::collections::BTreeMap::new();
        for selected in closure.publications() {
            let coordinate = selected.qualified_coordinate();
            let entry = self.store.get(&coordinate).ok_or_else(|| {
                Box::new(ManagerError::Store(Box::new(
                    crate::store::StoreError::NotFound,
                )))
            })?;
            if entry.artifact != selected.publication().integrity {
                return Err(Box::new(ManagerError::MetadataMismatch(Box::new(
                    coordinate,
                ))));
            }
            let package = self
                .store
                .read(&coordinate)
                .map_err(|e| Box::new(ManagerError::Store(Box::new(e))))?;
            validate(&package, selected)?;
            packages.insert(coordinate.coordinate.id, package);
        }
        Ok(PackageClosure {
            roots: closure
                .roots()
                .map(|root| root.coordinate.clone())
                .collect(),
            packages,
        })
    }
}
