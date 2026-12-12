mod dispatcher;
mod error;
mod filesystem;
mod https;
mod memory;
mod protocol;
mod types;
pub use error::AcquisitionError;
pub use protocol::ResourceAcquirer;
pub use types::{
    AcquisitionDispatcher, AcquisitionLimits, FileAcquirer, HttpsAcquirer, HttpsConfig,
    MemoryAcquirer,
};
