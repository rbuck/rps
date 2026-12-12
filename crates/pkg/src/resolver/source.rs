use crate::{Package, PackageCoordinate};

/// Protocol-independent package acquisition boundary.
pub trait PackageSource {
    type Error: std::error::Error;

    fn acquire(&self, coordinate: &PackageCoordinate) -> Result<Package, Self::Error>;
}
