use crate::Version;

/// Protocol-independent version selection policy.
pub trait VersionSelector {
    fn select<'a>(&self, requested: &Version, candidates: &'a [Version]) -> Option<&'a Version>;
}

/// Selects only an identical version, including prerelease and build metadata.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExactVersionSelector;

impl VersionSelector for ExactVersionSelector {
    fn select<'a>(&self, requested: &Version, candidates: &'a [Version]) -> Option<&'a Version> {
        candidates.iter().find(|version| *version == requested)
    }
}
