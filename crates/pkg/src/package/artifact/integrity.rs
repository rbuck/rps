use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactIntegrity {
    pub size: u64,
    pub sha256: [u8; 32],
}

impl ArtifactIntegrity {
    pub fn calculate(bytes: &[u8]) -> Self {
        Self {
            size: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
        }
    }
}
