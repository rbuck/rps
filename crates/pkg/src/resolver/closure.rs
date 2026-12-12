use crate::{Package, PackageCoordinate, PackageId};
use std::collections::BTreeMap;

/// Requested packages and their complete transitive dependency closure.
/// The loader must enforce one exact version per package identity.
#[derive(Debug, Clone)]
pub struct PackageClosure {
    pub roots: Vec<PackageCoordinate>,
    pub packages: BTreeMap<PackageId, Package>,
}
