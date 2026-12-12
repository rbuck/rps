//! Coordinated, calculator-independent package management.
mod acquisition;
mod error;
mod maintenance;
mod operations;
mod types;

pub use error::ManagerError;
pub use types::{
    CheckIssue, GetOutcome, GetReport, PackageManager, RemovePolicy, RemoveRequest, RemoveTarget,
    RepairReport,
};
