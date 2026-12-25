use std::path::{Path, PathBuf};

use super::{
    Commit, MirrorKey, NormalizedUrl, SourceError, SourceName, WorktreeMirrorAddress,
    WorktreeMirrorGuard, WorktreeObservationRequest, WorktreeObservationResult,
};

use super::model::{SourceEntryKind, SourceEntryMeta, SourceInventory, SourcePath};
use super::version::VersionRange;
use super::{Result, hash_framed_entry};

pub(super) fn frame_tag(kind: SourceEntryKind) -> &'static [u8] {
    match kind {
        SourceEntryKind::File => b"\x00file\x00",
        SourceEntryKind::Executable => b"\x00exec\x00",
        SourceEntryKind::Symlink => b"\x00link\x00",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotId {
    Git {
        mirror: MirrorKey,
        commit: Commit,
    },
    Worktree {
        root: CanonicalSourceRoot,
        head: Option<Commit>,
        mirror: MirrorKey,
        capture_digest: Commit,
    },
}

impl SnapshotId {
    #[must_use]
    pub fn mirror(&self) -> &MirrorKey {
        match self {
            Self::Git { mirror, .. } | Self::Worktree { mirror, .. } => mirror,
        }
    }

    #[must_use]
    pub fn commit(&self) -> &Commit {
        match self {
            Self::Git { commit, .. } => commit,
            Self::Worktree { capture_digest, .. } => capture_digest,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalSourceRoot(PathBuf);

impl CanonicalSourceRoot {
    /// # Errors
    /// Returns an I/O error when the source root cannot be canonicalized.
    pub fn new(root: &Path) -> Result<Self> {
        Ok(Self(root.canonicalize()?))
    }

    pub(super) fn from_canonical(root: PathBuf) -> Self {
        Self(root)
    }

    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceLocation {
    Git {
        url: String,
    },
    Url {
        url: String,
    },
    /// `follow_symlinks` captures a symlink's target content at the link's logical path.
    Worktree {
        root: PathBuf,
        follow_symlinks: bool,
    },
    /// A generator's output. `Some` imports that directory on refresh; `None` reads a pinned commit.
    Build {
        output: Option<PathBuf>,
        follow_symlinks: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevisionSpec {
    Branch(String),
    Tag(String),
    /// The newest version tag the range allows. A refresh picks it; a cached read repeats the
    /// last refresh's pick.
    Version(VersionRange),
    Commit(Commit),
    Default,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvePolicy {
    Refresh,
    CachedOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolveRequest {
    pub name: SourceName,
    pub location: SourceLocation,
    pub revision: RevisionSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedRevision {
    Commit(Commit),
    /// The tag a [`RevisionSpec::Version`] picked and the commit it points at.
    Version {
        tag: String,
        commit: Commit,
    },
    WorktreeHead(Option<Commit>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceIdentity {
    Git(NormalizedUrl),
    Url(NormalizedUrl),
    Worktree(CanonicalSourceRoot),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceTimestamp(u64);

impl SourceTimestamp {
    #[must_use]
    pub fn from_unix_seconds(seconds: u64) -> Self {
        Self(seconds)
    }

    #[must_use]
    pub fn unix_seconds(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSource {
    pub name: SourceName,
    pub snapshot: SnapshotId,
    pub revision: ResolvedRevision,
    pub authored_at: SourceTimestamp,
    pub normalized_location: SourceIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEntry {
    pub meta: SourceEntryMeta,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceDirectoryEntryKind {
    File,
    Executable,
    Symlink,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceDirectoryEntry {
    pub path: SourcePath,
    pub kind: SourceDirectoryEntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshPlan {
    pub location: SourceLocation,
    pub revisions: Vec<RevisionSpec>,
    pub history: bool,
}

pub trait SourceStore: Send + Sync {
    fn resolve(&self, request: &ResolveRequest, policy: ResolvePolicy) -> Result<ResolvedSource>;

    fn plan_refresh(&self, _plan: &RefreshPlan) {}

    fn inventory(
        &self,
        snapshot: &SnapshotId,
        root: Option<&SourcePath>,
    ) -> Result<SourceInventory>;

    fn read(&self, snapshot: &SnapshotId, path: &SourcePath) -> Result<SourceEntry>;

    fn prefetch(&self, _snapshot: &SnapshotId, _leaves: &[SourcePath]) -> Result<()> {
        Ok(())
    }

    fn list_directory(
        &self,
        snapshot: &SnapshotId,
        path: Option<&SourcePath>,
    ) -> Result<Vec<SourceDirectoryEntry>>;

    fn lock_worktree_mirror(
        &self,
        source: &SourceName,
        key: &MirrorKey,
    ) -> Result<WorktreeMirrorGuard> {
        Err(SourceError::Source(format!(
            "source {source} does not support worktree mirror administration for {}",
            key.as_str()
        )))
    }

    fn lock_worktree_mirror_at(
        &self,
        source: &SourceName,
        address: &WorktreeMirrorAddress,
    ) -> Result<WorktreeMirrorGuard> {
        Err(SourceError::Source(format!(
            "source {source} does not support worktree mirror administration for {}",
            address.key.as_str()
        )))
    }

    fn observe_worktree(
        &self,
        request: &WorktreeObservationRequest,
    ) -> Result<WorktreeObservationResult> {
        Err(SourceError::Source(format!(
            "source {} does not support worktree observation for {}",
            request.source,
            request.address.key.as_str()
        )))
    }
}

/// # Errors
/// Returns the first source-read error, including directory and missing-leaf errors.
pub fn digest_snapshot(
    store: &dyn SourceStore,
    snapshot: &SnapshotId,
    leaves: &[SourcePath],
) -> Result<String> {
    let mut sorted: Vec<&SourcePath> = leaves.iter().collect();
    sorted.sort_unstable();
    sorted.dedup();

    let mut hasher = blake3::Hasher::new();
    for path in sorted {
        let entry = store.read(snapshot, path)?;
        hash_framed_entry(
            &mut hasher,
            path.as_str().as_bytes(),
            frame_tag(entry.meta.kind),
            &entry.bytes,
        );
    }
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

pub(super) fn commit_from_hex(value: &str) -> Result<Commit> {
    value
        .parse()
        .map_err(|error| SourceError::Source(format!("{error}")))
}
