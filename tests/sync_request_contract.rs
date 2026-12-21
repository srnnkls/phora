//! Public `SyncRequest` contract: option mapping and one request flow through `sync`.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use phora::config::Config;
use phora::projection::diagnostic::ProjectionWarning;
use phora::source::GitBackend;
use phora::sync::model::{ConflictKind, ReconciliationPolicy, RemovalReason, SyncChange};
use phora::sync::state::{
    ArtifactKey, ArtifactRecord, FileStateStore, ManifestEntryKind, ManifestFile, RecordKind,
    StateStore,
};
use phora::sync::{
    AppliedChange, Concurrency, Conflict, ConflictPolicy, ConflictResolver, HookPolicy, LockSet,
    PrunePolicy, Resolution, SkippedChange, SourcePolicy, SyncOptions, SyncRequest, SyncWarning,
    sync,
};

mod common;

fn options(
    source_policy: SourcePolicy,
    conflict_policy: ConflictPolicy,
    prune_policy: PrunePolicy,
    hook_policy: HookPolicy,
    jobs: Option<NonZeroUsize>,
) -> SyncOptions {
    SyncOptions {
        source_policy,
        conflict_policy,
        prune_policy,
        hook_policy,
        concurrency: Concurrency { jobs },
    }
}

#[test]
fn sync_options_map_to_reconciliation_policy() {
    use ConflictPolicy::{Overwrite, Refuse, ResolveInteractively};
    use HookPolicy::{All, NoTransitive};
    use PrunePolicy::{KeepOrphans, RemoveOrphans};
    use SourcePolicy::{Frozen, Refresh, Reuse};

    let cases = [
        (
            "source reuse",
            options(Reuse, Refuse, KeepOrphans, All, None),
            (false, false),
        ),
        (
            "source refresh",
            options(Refresh, Refuse, KeepOrphans, All, None),
            (false, false),
        ),
        (
            "source frozen",
            options(Frozen, Refuse, KeepOrphans, All, None),
            (false, false),
        ),
        (
            "conflict interactive",
            options(Reuse, ResolveInteractively, KeepOrphans, All, None),
            (false, false),
        ),
        (
            "conflict overwrite",
            options(Reuse, Overwrite, KeepOrphans, All, None),
            (true, false),
        ),
        (
            "prune remove",
            options(Reuse, Refuse, RemoveOrphans, All, None),
            (false, true),
        ),
        (
            "hooks no transitive",
            options(Reuse, Refuse, KeepOrphans, NoTransitive, None),
            (false, false),
        ),
        (
            "hooks none",
            options(Reuse, Refuse, KeepOrphans, HookPolicy::None, None),
            (false, false),
        ),
        (
            "concurrency fixed",
            options(Reuse, Refuse, KeepOrphans, All, NonZeroUsize::new(3)),
            (false, false),
        ),
    ];
    for (name, options, expected) in cases {
        let actual = ReconciliationPolicy::from(&options);
        assert_eq!((actual.force, actual.prune), expected, "mapping row {name}");
    }
}

struct SpyResolver {
    calls: AtomicUsize,
}

impl ConflictResolver for SpyResolver {
    fn resolve(&self, _: &Conflict) -> Resolution {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Resolution::Skip
    }
}

fn orphan_record(key: ArtifactKey, deploy_root: &Path) -> ArtifactRecord {
    ArtifactRecord {
        version: 1,
        key,
        source: "old".into(),
        commit: "deadbeef".into(),
        digest: "blake3:obsolete".into(),
        projected_at: "2026-01-01T00:00:00Z".into(),
        layout: "flat".into(),
        kind: RecordKind::File,
        allow_symlinks: false,
        preserve_executable: true,
        files: vec![ManifestFile {
            path: PathBuf::from("obsolete"),
            kind: ManifestEntryKind::File,
            size: 9,
            mtime: 0,
            blake3: blake3::hash(b"obsolete\n").to_hex().to_string(),
        }],
        directories: None,
        linked: false,
        history: false,
        worktree_admin_id: None,
        mirror_key: None,
        cache_git_root: None,
        vars_digest: None,
        deploy_root: Some(deploy_root.to_string_lossy().into_owned()),
        layout_separator: None,
        link_target: None,
        provenance: phora::sync::state::Provenance::Deployed,
    }
}

#[test]
fn request_flow_returns_conflict_warning_and_remove_outcomes() {
    let temp = tempfile::TempDir::new().expect("temp fixture");
    let source = temp.path().join("source");
    let target = temp.path().join("target");
    let orphan_root = temp.path().join("orphan-root");
    std::fs::create_dir_all(source.join("editor")).expect("source tree");
    std::fs::write(source.join("editor/init.lua"), b"-- upstream\n").expect("source file");
    common::run_git(&source, &["init", "-b", "main", "."]);
    common::run_git(&source, &["add", "-A"]);
    common::run_git(&source, &["commit", "-m", "fixture"]);

    std::fs::create_dir_all(target.join("editor")).expect("foreign target tree");
    std::fs::write(target.join("editor/init.lua"), b"-- foreign\n").expect("foreign file");
    std::fs::create_dir_all(&orphan_root).expect("orphan root");
    let orphan_path = orphan_root.join("obsolete");
    std::fs::write(&orphan_path, b"obsolete\n").expect("orphan file");

    let config = Config::parse(&format!(
        "version = 1\n\n[sources.editor-src]\ngit = \"{}\"\nbranch = \"main\"\n\n\
         [targets.dest]\npath = \"{}\"\nlayout = \"flat\"\n\
         sources = {{ editor-src = {{ take = [\"editor/**\", \"*.nomatch\"] }} }}\n",
        source.display(),
        target.display(),
    ))
    .expect("config parses");
    let registry = FileStateStore::open(temp.path().join("state")).expect("registry");
    let orphan_key = ArtifactKey {
        target: "gone".into(),
        source: "old".into(),
        artifact: "obsolete".into(),
    };
    registry
        .put_artifact(&orphan_record(orphan_key.clone(), &orphan_root))
        .expect("seed orphan record");

    let spy = SpyResolver {
        calls: AtomicUsize::new(0),
    };
    let request = SyncRequest {
        base_config: &config,
        local_config: None,
        locks: LockSet::default(),
        options: options(
            SourcePolicy::Refresh,
            ConflictPolicy::ResolveInteractively,
            PrunePolicy::RemoveOrphans,
            HookPolicy::None,
            None,
        ),
        resolver: Some(&spy),
        sink: phora::sync::progress::SILENT,
        trust_prompt: None,
        sweep: None,
    };
    let backend = GitBackend::new(temp.path().join("cache"));
    let report = sync(&request, &backend, &registry).expect("request flow succeeds");

    assert_eq!(
        spy.calls.load(Ordering::SeqCst),
        1,
        "request resolver must be consulted"
    );
    assert!(
        matches!(report.skipped.as_slice(), [
            SkippedChange::Conflict { target, source, artifact, kind: ConflictKind::Foreign }
        ] if target == "dest" && source == "editor-src" && artifact == "editor"),
        "the foreign editor conflict must be the resolver-skipped outcome: {:?}",
        report.skipped
    );
    assert!(
        matches!(report.warnings.as_slice(), [
            SyncWarning::Projection(ProjectionWarning::TakeNoMatchGlob(pattern))
        ] if pattern == "*.nomatch"),
        "the unmatched take pattern must be a structured projection warning: {:?}",
        report.warnings
    );
    assert!(
        report.changes.changes.iter().any(|change| matches!(change,
            SyncChange::Remove { target, source, artifact, .. }
                if target == "gone" && source == "old" && artifact == "obsolete"
        )),
        "reconciliation must expose the orphan Remove row"
    );
    assert!(
        matches!(report.applied.as_slice(), [
            AppliedChange::Removed { target, source, artifact, reason: RemovalReason::Pruned }
        ] if target == "gone" && source == "old" && artifact == "obsolete"),
        "the orphan Remove must be the sole applied mutation: {:?}",
        report.applied
    );
    assert!(
        !orphan_path.exists(),
        "the apply pass must execute the Remove row"
    );
    assert!(
        registry
            .artifact(&orphan_key)
            .expect("read orphan record")
            .is_none(),
        "Remove drops state"
    );
}
