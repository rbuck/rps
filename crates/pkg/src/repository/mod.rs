pub mod acquisition;
mod error;
pub mod index;
mod layout;
mod memory;
mod protocol;
mod resolver;
mod sources;
mod types;

pub use error::ConfigurationError;
pub use error::{RepositoryError, ResolveError};
pub use layout::{artifact_uri, index_uri, normalize_uri, resource_uri};
pub use protocol::Resolver;
pub use types::{
    MemoryPackageSource, MemoryResolver, PackageLocation, RepositorySpec, SourcesList,
    SourcesResolver, SourcesSnapshot,
};
pub use url::Url;
