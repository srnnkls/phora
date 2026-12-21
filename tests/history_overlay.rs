use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use phora::config::Config;
use phora::source::GitBackend;
use phora::sync::state::{ArtifactRecord, FileStateStore, StateStore};
use phora::sync::{
    Concurrency, ConflictPolicy, HookPolicy, LockSet, PrunePolicy, SourcePolicy, SyncOptions,
    SyncRequest,
};

mod common;

fn git_output(cwd: &Path, args: &[&str]) -> Output {
    common::assert_sandboxed(cwd);
    common::fixture_git()
        .current_dir(cwd)
        .args(args)
        .env("GIT_AUTHOR_DATE", "@1700000000 +0000")
        .env("GIT_COMMITTER_DATE", "@1800000000 +0000")
        .output()
        .expect("git runs")
}

fn git(cwd: &Path, args: &[&str]) {
    let output = git_output(cwd, args);
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn git_stdout(cwd: &Path, args: &[&str]) -> String {
    let output = git_output(cwd, args);
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("git emits utf-8")
        .trim()
        .to_owned()
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create fixture parent");
    }
    std::fs::write(path, bytes).expect("write fixture file");
}

fn fixture_repository(fixture: &TempDir) -> (PathBuf, String) {
    let source = fixture.path().join("source");
    std::fs::create_dir(&source).expect("create source");
    git(&source, &["init", "-b", "main"]);
    git(&source, &["config", "user.email", "test@example.com"]);
    git(&source, &["config", "user.name", "Test"]);
    git(&source, &["config", "core.autocrlf", "false"]);
    write(&source.join("plain.txt"), b"one\n");
    git(&source, &["add", "plain.txt"]);
    git(&source, &["commit", "-m", "base"]);
    let base = git_stdout(&source, &["rev-parse", "HEAD"]);

    git(
        &source,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{base},vendor"),
        ],
    );
    let tree = git_stdout(&source, &["write-tree"]);
    let pin_one = git_stdout(
        &source,
        &["commit-tree", &tree, "-p", &base, "-m", "gitlink"],
    );
    git(&source, &["update-ref", "refs/heads/main", &pin_one]);
    git(&source, &["reset", "--hard", &pin_one]);

    write(&source.join("second.txt"), b"two\n");
    git(&source, &["add", "second.txt"]);
    git(&source, &["commit", "-m", "plain second"]);

    write(&source.join(".gitattributes"), b"* text=auto eol=crlf\n");
    git(&source, &["add", ".gitattributes"]);
    git(&source, &["commit", "-m", "attributes"]);
    write(&source.join("filtered.txt"), b"filtered\r\n");
    let filtered_blob = git_stdout(
        &source,
        &["hash-object", "-w", "--no-filters", "filtered.txt"],
    );
    git(
        &source,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{filtered_blob},filtered.txt"),
        ],
    );
    git(&source, &["commit", "-m", "filtered"]);

    let mirror = fixture.path().join("mirror.git");
    git(
        fixture.path(),
        &[
            "clone",
            "--bare",
            source.to_str().expect("utf-8 path"),
            mirror.to_str().expect("utf-8 path"),
        ],
    );
    (mirror, pin_one)
}

fn sync_options() -> SyncOptions {
    SyncOptions {
        source_policy: SourcePolicy::Refresh,
        conflict_policy: ConflictPolicy::Refuse,
        prune_policy: PrunePolicy::KeepOrphans,
        hook_policy: HookPolicy::None,
        concurrency: Concurrency::default(),
    }
}

fn sync_history(
    config: &Config,
    registry: &FileStateStore,
    backend: &GitBackend,
    options: SyncOptions,
) {
    phora::sync::sync(
        &SyncRequest {
            base_config: config,
            local_config: None,
            locks: LockSet::default(),
            options,
            resolver: None,
            sink: phora::sync::progress::SILENT,
            trust_prompt: None,
            sweep: None,
        },
        backend,
        registry,
    )
    .expect("history sync succeeds");
}

fn assert_record_without_history_address_defaults() {
    let record: ArtifactRecord = toml::from_str(
        "version = 1\n\
         key = { target = \"home\", source = \"ordinary\", artifact = \"artifact\" }\n\
         source = \"ordinary\"\n\
         commit = \"abc\"\n\
         digest = \"blake3:abc\"\n\
         projected_at = \"2026-01-01T00:00:00Z\"\n\
         layout = \"flat\"\n\
         allow_symlinks = false\n\
         preserve_executable = true\n\
         files = []\n",
    )
    .expect("record without history fields deserializes");
    assert!(
        !record.history
            && record.worktree_admin_id.is_none()
            && record.mirror_key.is_none()
            && record.cache_git_root.is_none(),
        "a record written without history fields leaves the history address absent"
    );
}

#[test]
fn history_whole_root_sync_publishes_the_overlay_and_complete_record_address() {
    let fixture = TempDir::new().expect("fixture tempdir");
    let (mirror, _) = fixture_repository(&fixture);
    let deploy_root = fixture.path().join("deployment");
    let config = Config::parse(&format!(
        "version = 1\n\
         [sources.history]\n\
         git = \"{}\"\n\n\
         [targets.home]\n\
         path = \"{}\"\n\n\
         [targets.home.sources]\n\
         history = {{ history = true }}\n",
        mirror.display(),
        deploy_root.display()
    ))
    .expect("history config parses");
    config.validate().expect("history config validates");
    let registry = FileStateStore::open(fixture.path().join("state")).expect("open registry");
    let backend = GitBackend::new(fixture.path().join("cache"));

    sync_history(&config, &registry, &backend, sync_options());

    let history_root = deploy_root.join("history");
    assert!(
        history_root.join(".git").is_file(),
        "history root has a gitlink"
    );
    assert!(
        history_root.join("vendor").is_dir(),
        "history gitlinks materialize as empty directories"
    );
    let record = registry
        .all_artifacts()
        .expect("read history records")
        .pop()
        .expect("history sync persists one record");
    assert!(
        record.history,
        "history deployment persists a history record"
    );
    assert!(
        record.worktree_admin_id.is_some()
            && record.mirror_key.is_some()
            && record.cache_git_root.is_some(),
        "a history record persists its complete linked-worktree address"
    );
    assert_eq!(
        git_stdout(&history_root, &["status", "--porcelain=v1"]),
        "",
        "a phora-deployed history root is clean to real git"
    );
    assert_eq!(
        git_stdout(&history_root, &["log", "-1", "--format=%H"]),
        record.commit,
        "the deployed history root exposes the recorded pin"
    );

    std::fs::write(history_root.join("plain.txt"), b"edited\n").expect("edit deployed content");
    std::fs::remove_file(history_root.join(".git")).expect("remove overlay gitlink");

    let verification =
        phora::sync::verify(&config, &registry, None, &backend).expect("verify runs");
    assert!(
        verification
            .mismatches
            .iter()
            .any(|mismatch| mismatch.path.ends_with("plain.txt")),
        "verify hashes an edited history deployment file"
    );
    assert_eq!(
        verification.overlay_findings.len(),
        1,
        "verify separately reports the damaged history overlay"
    );

    let mut forced_options = sync_options();
    forced_options.conflict_policy = ConflictPolicy::Overwrite;
    sync_history(&config, &registry, &backend, forced_options);
    assert_eq!(
        std::fs::read(history_root.join("plain.txt")).expect("read repaired content"),
        b"one\n"
    );
    assert_eq!(
        git_stdout(&history_root, &["status", "--porcelain=v1"]),
        "",
        "forced sync restores a clean real-git worktree"
    );
    assert_eq!(
        git_stdout(&history_root, &["log", "-1", "--format=%H"]),
        record.commit,
        "forced sync restores the recorded pin"
    );

    assert_record_without_history_address_defaults();
}

#[test]
fn history_overlay_head_moved_off_the_pin_fails_verify_until_sync_restores_it() {
    let fixture = TempDir::new().expect("fixture tempdir");
    let (mirror, _) = fixture_repository(&fixture);
    let deploy_root = fixture.path().join("deployment");
    let config = Config::parse(&format!(
        "version = 1\n\
         [sources.history]\n\
         git = \"{}\"\n\n\
         [targets.home]\n\
         path = \"{}\"\n\n\
         [targets.home.sources]\n\
         history = {{ history = true }}\n",
        mirror.display(),
        deploy_root.display()
    ))
    .expect("history config parses");
    let registry = FileStateStore::open(fixture.path().join("state")).expect("open registry");
    let backend = GitBackend::new(fixture.path().join("cache"));
    sync_history(&config, &registry, &backend, sync_options());
    let record = registry
        .all_artifacts()
        .expect("read history records")
        .pop()
        .expect("history sync persists one record");
    let history_root = deploy_root.join("history");

    git_stdout(
        &history_root,
        &[
            "-c",
            "user.name=phora",
            "-c",
            "user.email=phora@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "local",
        ],
    );
    let verification =
        phora::sync::verify(&config, &registry, None, &backend).expect("verify runs");
    assert!(
        !verification.is_clean() && verification.overlay_findings.iter().any(|f| f.stale),
        "verify fails on an overlay whose HEAD moved off the pin"
    );
    sync_history(&config, &registry, &backend, sync_options());
    assert_eq!(
        git_stdout(&history_root, &["log", "-1", "--format=%H"]),
        record.commit,
        "sync puts a moved HEAD back on the pin"
    );
    assert!(
        phora::sync::verify(&config, &registry, None, &backend)
            .expect("verify runs")
            .is_clean(),
        "a restored overlay verifies clean"
    );
}

#[test]
fn history_prune_removes_deployment_and_overlay_administration() {
    let fixture = TempDir::new().expect("fixture tempdir");
    let (mirror, _) = fixture_repository(&fixture);
    let deploy_root = fixture.path().join("deployment");
    let config = Config::parse(&format!(
        "version = 1\n\
         [sources.history]\n\
         git = \"{}\"\n\n\
         [targets.home]\n\
         path = \"{}\"\n\n\
         [targets.home.sources]\n\
         history = {{ history = true }}\n",
        mirror.display(),
        deploy_root.display()
    ))
    .expect("history config parses");
    let registry = FileStateStore::open(fixture.path().join("state")).expect("open registry");
    let backend = GitBackend::new(fixture.path().join("cache"));
    sync_history(&config, &registry, &backend, sync_options());

    let record = registry
        .all_artifacts()
        .expect("read history records")
        .pop()
        .expect("history sync persists one record");
    let history_root = deploy_root.join("history");
    let gitlink = std::fs::read_to_string(history_root.join(".git")).expect("read gitlink");
    let admin = PathBuf::from(
        gitlink
            .strip_prefix("gitdir: ")
            .expect("gitlink prefix")
            .trim(),
    );
    let mirror = admin
        .parent()
        .and_then(Path::parent)
        .expect("admin directory belongs to a mirror")
        .to_path_buf();
    let pin_ref = format!(
        "refs/phora/worktrees/{}",
        record
            .worktree_admin_id
            .as_ref()
            .expect("history record has admin id")
    );
    assert!(
        git_output(&mirror, &["show-ref", "--verify", pin_ref.as_str()])
            .status
            .success(),
        "a deployed history overlay keeps its pin ref"
    );

    let pruned_config = Config::parse(&format!(
        "version = 1\n\n[targets.home]\npath = \"{}\"\n",
        deploy_root.display()
    ))
    .expect("pruned config parses");
    let mut prune_options = sync_options();
    prune_options.prune_policy = PrunePolicy::RemoveOrphans;
    sync_history(&pruned_config, &registry, &backend, prune_options);

    assert!(
        !history_root.exists(),
        "prune removes the retired history deployment directory"
    );
    assert!(
        !admin.exists(),
        "prune removes the retired history worktree administration"
    );
    assert!(
        !git_output(&mirror, &["show-ref", "--verify", pin_ref.as_str()])
            .status
            .success(),
        "prune removes the retired history pin ref"
    );
}

#[test]
fn ejecting_a_history_overlay_leaves_a_standalone_clone_of_the_upstream() {
    let fixture = TempDir::new().expect("fixture tempdir");
    let (mirror, pin_one) = fixture_repository(&fixture);
    let deploy_root = fixture.path().join("deployment");
    let config = Config::parse(&format!(
        "version = 1\n\
         [sources.history]\n\
         git = \"{}\"\n\n\
         [targets.home]\n\
         path = \"{}\"\n\n\
         [targets.home.sources]\n\
         history = {{ history = true }}\n",
        mirror.display(),
        deploy_root.display()
    ))
    .expect("history config parses");
    let registry = FileStateStore::open(fixture.path().join("state")).expect("open registry");
    let cache = fixture.path().join("cache");
    let backend = GitBackend::new(cache.clone());
    sync_history(&config, &registry, &backend, sync_options());
    let record = registry
        .all_artifacts()
        .expect("read history records")
        .pop()
        .expect("history sync persists one record");
    let history_root = deploy_root.join("history");
    std::fs::write(history_root.join("plain.txt"), b"edited\n").expect("edit deployed content");

    let clone = phora::sync::eject(
        &config,
        &registry,
        &record.key.artifact,
        "history",
        "home",
        &backend,
    )
    .expect("eject succeeds");

    assert_eq!(clone.as_deref(), Some(history_root.as_path()));
    assert!(
        history_root.join(".git").is_dir(),
        "the gitlink is replaced by a repository"
    );
    let leftover_admin = walkdir::WalkDir::new(&cache)
        .into_iter()
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().starts_with("ph-"));
    assert!(!leftover_admin, "eject drops the overlay's administration");
    std::fs::remove_dir_all(&cache).expect("clear the cache");
    assert_eq!(
        git_stdout(&history_root, &["rev-parse", "HEAD"]),
        record.commit,
        "the clone is detached at the pin"
    );
    assert_eq!(
        git_stdout(&history_root, &["status", "--porcelain=v1"]),
        "M plain.txt",
        "the clone sees exactly the local edit"
    );
    assert_eq!(
        git_stdout(&history_root, &["remote", "get-url", "origin"]),
        mirror
            .canonicalize()
            .expect("canonical upstream")
            .display()
            .to_string(),
        "origin is the upstream, not the cache"
    );
    assert_eq!(
        git_stdout(
            &history_root,
            &["rev-parse", "--verify", "refs/remotes/origin/main"]
        ),
        git_stdout(&mirror, &["rev-parse", "refs/heads/main"]),
        "upstream branches become remote-tracking refs"
    );
    git(
        &history_root,
        &["fsck", "--connectivity-only", "--no-dangling"],
    );
    git(&history_root, &["cat-file", "-e", &pin_one]);

    let refused = phora::sync::uneject(&config, &registry, &record.key.artifact, "history", "home");
    assert!(
        refused.is_err(),
        "uneject refuses to put a standalone clone back under management"
    );
}
