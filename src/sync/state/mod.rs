use std::ffi::OsStr;
use std::path::Path;

use crate::mount::NormalPath;

mod durable;
pub mod file;
pub(crate) mod lifecycle;
pub mod locking;

pub(crate) use durable::fsync_barrier;
pub use file::{
    ArtifactKey, ArtifactRecord, DirectoryStamp, Ejection, FileStateStore, HookState,
    ManifestEntryKind, ManifestFile, NewArtifactRecord, NewHistoryRecord, Provenance, RecordKind,
    ScannedFile, StateError, ejected_index, readonly_root_error,
};
pub use lifecycle::{Reason, SweepInput};
pub use locking::StateLock;

pub trait StateStore {
    fn artifact(&self, key: &ArtifactKey) -> Result<Option<ArtifactRecord>, StateError>;
    fn put_artifact(&self, record: &ArtifactRecord) -> Result<(), StateError>;
    /// Save under a completed journal intent. The caller must retain that intent
    /// until a full journal barrier after this write succeeds.
    fn put_artifact_journaled(
        &self,
        record: &ArtifactRecord,
        _journal_dir: &Path,
    ) -> Result<(), StateError> {
        self.put_artifact(record)
    }
    fn remove_artifact(&self, key: &ArtifactKey) -> Result<(), StateError>;
    fn target_artifacts(&self, target: &str) -> Result<Vec<ArtifactRecord>, StateError>;
    fn all_artifacts(&self) -> Result<Vec<ArtifactRecord>, StateError>;
    fn ejections(&self, target: &str) -> Result<Vec<Ejection>, StateError>;
    fn save_ejections(&self, target: &str, entries: &[Ejection]) -> Result<(), StateError>;
    fn hook_state(&self, target: &str) -> Result<Vec<HookState>, StateError>;
    fn record_hook_success(
        &self,
        target: &str,
        hook_id: &str,
        digest_set: &std::collections::BTreeSet<String>,
    ) -> Result<(), StateError>;
    fn acquire_lock(&self) -> Result<StateLock, StateError>;
    fn journal_root(&self) -> std::path::PathBuf;
}

const ID_HEX_LEN: usize = 16;

/// Per-project registry identity: BLAKE3 of the canonical project root.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    /// Path-hash identity: BLAKE3 of the canonical project root, first 16 hex chars.
    pub fn for_path(root: &Path) -> crate::error::Result<Self> {
        Ok(Self::hash(&root.canonicalize()?))
    }

    pub(crate) fn of_canonical(root: &NormalPath) -> Self {
        Self::hash(root.as_path())
    }

    fn hash(canonical: &Path) -> Self {
        let hash = blake3::hash(canonical.to_string_lossy().as_bytes());
        Self(hash.to_hex()[..ID_HEX_LEN].to_string())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ProjectId {
    /// Exactly 16 lowercase hex chars.
    pub(crate) fn parse(name: &OsStr) -> Option<Self> {
        let name = name.to_str()?;
        (name.len() == ID_HEX_LEN
            && name
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
        .then(|| Self(name.to_owned()))
    }
}

impl std::fmt::Display for ProjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Submit data and metadata to the device without forcing its entire cache.
/// Only use when a subsequent journal full flush covers these writes.
#[cfg(target_os = "macos")]
pub(super) fn sync_to_device(file: &std::fs::File) -> std::io::Result<()> {
    rustix::io::retry_on_intr(|| rustix::fs::fsync(file)).map_err(Into::into)
}
