use super::ResourceAcquirer;
use crate::Url;
use std::{collections::BTreeMap, time::Duration};

#[derive(Debug, Clone, Copy)]
pub struct AcquisitionLimits {
    pub max_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct HttpsConfig {
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
}

pub struct HttpsAcquirer {
    pub(super) client: reqwest::blocking::Client,
}
pub struct FileAcquirer;
#[derive(Default)]
pub struct MemoryAcquirer {
    pub(super) resources: BTreeMap<Url, Vec<u8>>,
}
#[derive(Default)]
pub struct AcquisitionDispatcher {
    pub(super) protocols: BTreeMap<String, Box<dyn ResourceAcquirer>>,
}
