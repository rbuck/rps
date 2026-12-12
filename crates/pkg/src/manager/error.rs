use super::GetReport;
use crate::{
    CatalogError, PublicationResolveError,
    package::{QualifiedCoordinate, artifact::ArtifactError},
    repository::{ConfigurationError, acquisition::AcquisitionError},
    store::StoreError,
};
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum ManagerError {
    Configuration(ConfigurationError),
    Catalog(Box<CatalogError>),
    Resolution(Box<PublicationResolveError>),
    Store(Box<StoreError>),
    Artifact(Box<ArtifactError>),
    Acquisition(Box<AcquisitionError>),
    MetadataMismatch(Box<QualifiedCoordinate>),
    Unconfigured(Box<QualifiedCoordinate>),
    RepairUnavailable(Box<QualifiedCoordinate>),
    ProtectedDependent(Box<QualifiedCoordinate>),
    Partial {
        report: Box<GetReport>,
        failed: Box<QualifiedCoordinate>,
        cause: Box<ManagerError>,
    },
}
impl fmt::Display for ManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "package manager: {self:?}")
    }
}
impl Error for ManagerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Configuration(e) => Some(e),
            Self::Catalog(e) => Some(e.as_ref()),
            Self::Resolution(e) => Some(e.as_ref()),
            Self::Store(e) => Some(e.as_ref()),
            Self::Artifact(e) => Some(e.as_ref()),
            Self::Acquisition(e) => Some(e.as_ref()),
            Self::Partial { cause, .. } => Some(cause.as_ref()),
            _ => None,
        }
    }
}
