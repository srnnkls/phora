//! Public request and report values for a synchronization run.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::PathBuf;

use crate::config::Config;
use crate::lock::Lock;
use crate::projection::diagnostic::ProjectionWarning;
use crate::sync::state::{ArtifactRecord, Reason, SweepInput};

use super::ConflictResolver;
use super::hooks::HookOutcome;
use super::model::{ChangeSet, ConflictKind, LocalChange, ReconciliationPolicy, RemovalReason};
use super::progress::{self, ProgressSink};

/// The base and optional local lock carried into or returned from synchronization.
#[derive(Debug, Clone, Default)]
pub struct LockSet {
    pub base: Option<Lock>,
    pub local: Option<Lock>,
}

/// One unpinned transitive hook awaiting a trust decision.
#[derive(Debug, Clone)]
pub struct TrustRequest<'a> {
    pub dep_instance: &'a str,
    pub hook_id: &'a str,
    pub command: String,
}

/// Decides whether an unpinned transitive hook may run.
pub trait TrustPrompt: Sync {
    fn confirm(&self, request: &TrustRequest<'_>) -> bool;
}

/// Declines every unpinned transitive hook.
pub struct DeclineAll;

impl TrustPrompt for DeclineAll {
    fn confirm(&self, _request: &TrustRequest<'_>) -> bool {
        false
    }
}

/// All caller-controlled inputs to a synchronization run.
pub struct SyncRequest<'a> {
    pub base_config: &'a Config,
    pub local_config: Option<&'a Config>,
    pub locks: LockSet,
    pub options: SyncOptions,
    pub resolver: Option<&'a dyn ConflictResolver>,
    pub sink: &'a dyn ProgressSink,
    pub trust_prompt: Option<&'a dyn TrustPrompt>,
    /// Present on a locked, non-frozen run, which sweeps the state roots before it finishes.
    pub sweep: Option<SweepInput>,
}

/// Explicit policies controlling synchronization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOptions {
    pub source_policy: SourcePolicy,
    pub conflict_policy: ConflictPolicy,
    pub prune_policy: PrunePolicy,
    pub hook_policy: HookPolicy,
    pub concurrency: Concurrency,
}

/// How source snapshots are selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourcePolicy {
    /// Deploy each locked pin; resolve only what the lock does not pin yet.
    Reuse,
    /// Resolve every source to its ref's current tip.
    Refresh,
    /// Like `Reuse`, but a source the lock does not pin is an error.
    Locked,
    /// Like `Locked`, and nothing is fetched: every pin must already be cached.
    Frozen,
}

impl SourcePolicy {
    #[must_use]
    pub fn refreshes(self) -> bool {
        matches!(self, Self::Refresh)
    }

    #[must_use]
    pub fn requires_pins(self) -> bool {
        matches!(self, Self::Locked | Self::Frozen)
    }

    #[must_use]
    pub fn offline(self) -> bool {
        matches!(self, Self::Frozen)
    }

    /// The error for `subject` missing from the lock under a pin-requiring policy.
    pub(crate) fn unpinned(self, subject: &str) -> crate::error::Error {
        debug_assert!(
            self.requires_pins(),
            "only a pin-requiring policy reports a missing pin"
        );
        let flag = match self {
            Self::Frozen => "--frozen",
            Self::Locked | Self::Reuse | Self::Refresh => "--locked",
        };
        crate::error::Error::Lock(format!(
            "{subject} is not pinned in the lock; {flag} requires every source to be pinned"
        ))
    }
}

/// How desired changes that collide with local content are handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    Refuse,
    ResolveInteractively,
    Overwrite,
}

/// Whether managed records absent from the projection are retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrunePolicy {
    KeepOrphans,
    RemoveOrphans,
    /// Remove only the orphans this scope covers.
    RemoveOrphansOf(PruneScope),
}

/// The records a scoped prune may remove: those deployed from `sources`, those keyed by a binding
/// identity `bindings` lists for their target, and every record under `targets` (the composed
/// targets a removed transitive source rooted).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PruneScope {
    pub sources: BTreeSet<String>,
    pub bindings: BTreeMap<String, BTreeSet<String>>,
    pub targets: BTreeSet<String>,
}

impl PruneScope {
    #[must_use]
    pub fn covers(&self, record: &ArtifactRecord) -> bool {
        let key = &record.key;
        self.sources.contains(record.source_name())
            || self
                .bindings
                .get(&key.target)
                .is_some_and(|identities| identities.contains(&key.source))
            || self.targets.contains(&key.target)
    }
}

impl PrunePolicy {
    #[must_use]
    pub fn prunes(&self) -> bool {
        !matches!(self, Self::KeepOrphans)
    }

    /// Whether this policy removes `record` once it is an orphan.
    #[must_use]
    pub fn removes(&self, record: &ArtifactRecord) -> bool {
        match self {
            Self::KeepOrphans => false,
            Self::RemoveOrphans => true,
            Self::RemoveOrphansOf(scope) => scope.covers(record),
        }
    }
}

/// Which hook families participate in the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookPolicy {
    All,
    NoTransitive,
    None,
}

/// Optional fixed worker count; `None` derives the pool size from the work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Concurrency {
    pub jobs: Option<NonZeroUsize>,
}

impl From<&SyncOptions> for ReconciliationPolicy {
    fn from(options: &SyncOptions) -> Self {
        Self {
            force: matches!(options.conflict_policy, ConflictPolicy::Overwrite),
            prune: options.prune_policy.prunes(),
        }
    }
}

/// One state mutation completed by the normal workspace apply pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppliedChange {
    Deployed {
        target: String,
        source: String,
        artifact: String,
    },
    Updated {
        target: String,
        source: String,
        artifact: String,
    },
    Overwritten {
        target: String,
        source: String,
        artifact: String,
    },
    OverlayRewritten {
        target: String,
        source: String,
        artifact: String,
    },
    Ejected {
        target: String,
        source: String,
        artifact: String,
    },
    Removed {
        target: String,
        source: String,
        artifact: String,
        reason: RemovalReason,
    },
}

/// One reconciled change deliberately left unapplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkippedChange {
    Conflict {
        target: String,
        source: String,
        artifact: String,
        kind: ConflictKind,
    },
    Failed {
        target: String,
        source: String,
        artifact: String,
        message: String,
    },
    ReadonlyOverlayRewrite {
        target: String,
        source: String,
        artifact: String,
    },
}

/// A non-fatal diagnostic returned to the rendering boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncWarning {
    Projection(ProjectionWarning),
    MalformedTransitiveHooks {
        target: String,
        detail: String,
    },
    LinkPathNotPortable {
        source: String,
        path: PathBuf,
    },
    UnboundSource {
        source: String,
    },
    ReferenceMoved {
        source: String,
        target: String,
        from: String,
        to: String,
    },
    OrphanedRecords {
        count: usize,
    },
    /// Orphans the run's prune covered and did not remove.
    OrphansKeptByPrune {
        count: usize,
    },
    RemovalsSkippedAfterFailures,
    PruneRefused {
        path: PathBuf,
        reason: String,
    },
    /// A directory emptied of its pruned artifacts still holds unmanaged entries.
    PruneKeptDirectory {
        path: PathBuf,
    },
    /// A directory emptied of its pruned artifacts could not be removed.
    PruneLeftDirectory {
        path: PathBuf,
        reason: String,
    },
    OrphanRecordPathUnknown {
        source: String,
        artifact: String,
        layout: String,
    },
    /// A dropped record was forgotten without deleting its path, which a live artifact holds.
    ReleasedUnderLive {
        source: String,
        artifact: String,
        path: PathBuf,
        reason: RemovalReason,
    },
    KeptLocalChange {
        source: String,
        artifact: String,
        path: PathBuf,
        change: LocalChange,
        reason: RemovalReason,
    },
    /// A relocated artifact's previous copy was modified, so it stays where it was.
    RelocatedCopyKept {
        source: String,
        artifact: String,
        path: PathBuf,
    },
    CrossDeviceFallback {
        destination: PathBuf,
    },
    ConflictModified {
        source: String,
        artifact: String,
        changed: Vec<PathBuf>,
    },
    ConflictForeign {
        path: PathBuf,
    },
    UntrustedTransitiveHooks {
        count: usize,
    },
    HistoryContentFilter {
        source: String,
        attributes: bool,
        autocrlf: bool,
    },
    /// A rebuild failed; the source keeps deploying its previous output.
    BuildFailed {
        source: String,
        detail: String,
    },
    /// A content-store object no longer held its bytes and was rewritten.
    ContentStoreRepaired {
        object: PathBuf,
    },
    /// State dirs the sweep left for `phora gc`, and what it could not finish.
    StateNeedsAttention {
        reasons: BTreeMap<Reason, NonZeroUsize>,
        released_links: usize,
        busy: usize,
        leftovers: usize,
        faults: Vec<String>,
    },
}

/// Overall synchronization outcome used by callers to choose an exit code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SyncStatus {
    #[default]
    Success,
    Failed,
}

/// Complete synchronization result; rendering and exit mapping happen at the CLI edge.
#[derive(Debug)]
pub struct SyncReport {
    pub locks: LockSet,
    pub changes: ChangeSet,
    pub applied: Vec<AppliedChange>,
    pub skipped: Vec<SkippedChange>,
    pub warnings: Vec<SyncWarning>,
    pub hook_outcomes: Vec<HookOutcome>,
    pub status: SyncStatus,
}

/// Accumulates the run's report and forwards each entry to the observation port.
pub(super) struct SyncEvents<'a> {
    sink: &'a dyn ProgressSink,
    pub(super) applied: Vec<AppliedChange>,
    pub(super) skipped: Vec<SkippedChange>,
    pub(super) warnings: Vec<SyncWarning>,
    pub(super) unchanged: usize,
}

impl std::fmt::Debug for SyncEvents<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncEvents")
            .field("applied", &self.applied)
            .field("skipped", &self.skipped)
            .field("warnings", &self.warnings)
            .finish()
    }
}

impl<'a> SyncEvents<'a> {
    pub(super) fn new(sink: &'a dyn ProgressSink) -> Self {
        Self {
            sink,
            applied: Vec::new(),
            skipped: Vec::new(),
            warnings: Vec::new(),
            unchanged: 0,
        }
    }

    /// For a walk whose report is thrown away; observers must not see it either.
    pub(super) fn discarding() -> SyncEvents<'static> {
        SyncEvents::new(progress::SILENT)
    }

    pub(super) fn sink(&self) -> &'a dyn ProgressSink {
        self.sink
    }

    pub(super) fn push_applied(&mut self, change: AppliedChange) {
        self.sink.artifact_applied(&change);
        self.applied.push(change);
    }

    pub(super) fn push_skipped(&mut self, change: SkippedChange) {
        self.sink.artifact_skipped(&change);
        self.skipped.push(change);
    }

    pub(super) fn push_warning(&mut self, warning: SyncWarning) {
        self.sink.warning(&warning);
        self.warnings.push(warning);
    }

    pub(super) fn push_unchanged(&mut self, artifact: &progress::ArtifactId) {
        self.sink.artifact_unchanged(artifact);
        self.unchanged += 1;
    }
}
