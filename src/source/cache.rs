use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::SourceName;
use super::fetch::{Session, fetch_blobless, use_configured_username};

use super::{MIRROR_REFSPECS, MirrorKey, NormalizedUrl, Result, SourceError, WorktreeAdminId};

/// `<MirrorKey>.git` under `git_dir`; the single source of mirror-directory layout.
pub(crate) fn mirror_path(git_dir: &Path, url: &str) -> PathBuf {
    let key = MirrorKey::from_url(&NormalizedUrl::parse(url));
    mirror_path_for_key(git_dir, &key)
}

pub(super) fn mirror_path_for_key(git_dir: &Path, key: &MirrorKey) -> PathBuf {
    git_dir.join(format!("{}.git", key.as_str()))
}

pub(super) fn mirror_lock_path(git_dir: &Path, url: &str) -> PathBuf {
    let key = MirrorKey::from_url(&NormalizedUrl::parse(url));
    mirror_lock_path_for_key(git_dir, &key)
}

pub(super) fn mirror_lock_path_for_key(git_dir: &Path, key: &MirrorKey) -> PathBuf {
    let mut path = mirror_path_for_key(git_dir, key).into_os_string();
    path.push(".lock");
    PathBuf::from(path)
}

pub(super) fn lock_mirror_for_key(
    git_dir: &Path,
    source: &SourceName,
    key: &MirrorKey,
) -> Result<std::fs::File> {
    lock_mirror_at(git_dir, source, mirror_lock_path_for_key(git_dir, key))
}

pub(super) fn lock_mirror(git_dir: &Path, source: &SourceName, url: &str) -> Result<std::fs::File> {
    lock_mirror_at(git_dir, source, mirror_lock_path(git_dir, url))
}

fn lock_mirror_at(git_dir: &Path, source: &SourceName, path: PathBuf) -> Result<std::fs::File> {
    std::fs::create_dir_all(git_dir)
        .map_err(|e| SourceError::Source(format!("create git dir for lock {source}: {e}")))?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(|e| SourceError::Source(format!("open mirror lock {source}: {e}")))?;
    lock.lock()
        .map_err(|e| SourceError::Source(format!("lock mirror {source}: {e}")))?;
    Ok(lock)
}

/// Idle window above any real clone; a staging dir older than this lost its
/// owning process before `Drop` could clean it up.
const STAGING_ORPHAN_GRACE: std::time::Duration = std::time::Duration::from_hours(1);

/// Removes staging dirs abandoned by a killed clone of `url`'s mirror.
///
/// Caller must hold the per-mirror lock: it excludes a concurrent full fetch of
/// this key, and [`STAGING_ORPHAN_GRACE`] excludes the lock-free shallow clone.
/// Errors are ignored; a sweep must never fail the fetch it precedes.
pub(super) fn sweep_orphan_staging(git_dir: &Path, url: &str) {
    let key = MirrorKey::from_url(&NormalizedUrl::parse(url));
    let prefix = format!(".{}.staging-", key.as_str());
    let Ok(entries) = std::fs::read_dir(git_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !name.starts_with(&prefix) || staging_is_recent(&entry.path()) {
            continue;
        }
        let _ = std::fs::remove_dir_all(entry.path());
    }
}

/// A clone writes its pack into `objects/pack/` subdirs, so the staging root's own
/// mtime freezes early; liveness must consider the newest mtime in the whole tree.
fn staging_is_recent(path: &Path) -> bool {
    let mut saw_mtime = false;
    for entry in walkdir::WalkDir::new(path) {
        let Ok(entry) = entry else { return true };
        let Ok(meta) = entry.metadata() else {
            return true;
        };
        let Ok(modified) = meta.modified() else {
            return true;
        };
        saw_mtime = true;
        if modified
            .elapsed()
            .map_or(true, |age| age < STAGING_ORPHAN_GRACE)
        {
            return true;
        }
    }
    !saw_mtime
}

/// Opens the canonical mirror, distinguishing "re-clone" from "leave untouched".
///
/// `Ok(None)` means absent or genuinely not a repository — safe to re-clone. Any
/// other open failure (I/O, permissions, unreadable config) may be transient, so it
/// propagates rather than destroying a possibly-healthy cache.
pub(super) fn open_mirror(source: &SourceName, mirror: &Path) -> Result<Option<gix::Repository>> {
    if !mirror.exists() {
        return Ok(None);
    }
    match gix::open(mirror) {
        Ok(repo) => Ok(Some(repo)),
        Err(gix::open::Error::NotARepository { .. }) => Ok(None),
        Err(e) => Err(SourceError::Source(format!("open mirror {source}: {e}"))),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MirrorFetch {
    Full,
    Slice(Vec<String>),
}

fn slice_depth() -> gix::remote::fetch::Shallow {
    gix::remote::fetch::Shallow::DepthAtRemote(std::num::NonZeroU32::MIN)
}

const SLICED_MARKER: &str = "phora-sliced";

pub(super) fn is_sliced(repo: &gix::Repository) -> bool {
    repo.path().join(SLICED_MARKER).exists()
}

#[cfg_attr(feature = "trace", tracing::instrument(skip_all, fields(source = %source)))]
pub(super) fn fetch_into_mirror(
    source: &SourceName,
    repo: &gix::Repository,
    fetch: &MirrorFetch,
) -> Result<Option<Session>> {
    match (fetch, is_sliced(repo)) {
        (MirrorFetch::Slice(refspecs), true) => {
            let refspecs: Vec<&str> = refspecs.iter().map(String::as_str).collect();
            fetch_blobless(source, repo, &refspecs, &slice_depth(), "fetch").map(Some)
        }
        (MirrorFetch::Full, true) => Err(SourceError::Source(format!(
            "sliced mirror of {source} holds no blobs outside its selections; reclone it whole"
        ))),
        (_, false) => fetch_full(source, repo).map(|()| None),
    }
}

fn fetch_full(source: &SourceName, repo: &gix::Repository) -> Result<()> {
    detach_managed_worktree_heads(source, repo)?;
    let mut remote = repo
        .find_remote("origin")
        .map_err(|e| SourceError::Source(format!("find origin in {source}: {e}")))?;
    remote
        .replace_refspecs(
            MIRROR_REFSPECS.iter().copied(),
            gix::remote::Direction::Fetch,
        )
        .map_err(|e| SourceError::Source(format!("set mirror refspec in {source}: {e}")))?;
    let mut connection = remote
        .connect(gix::remote::Direction::Fetch)
        .map_err(|e| SourceError::Source(format!("connect origin in {source}: {e}")))?;
    use_configured_username(&mut connection)
        .map_err(|e| SourceError::Source(format!("credential helpers for {source}: {e}")))?;
    let outcome = connection
        .prepare_fetch(
            gix::progress::Discard,
            gix::remote::ref_map::Options::default(),
        )
        .map_err(|e| SourceError::Source(format!("prepare fetch in {source}: {e}")))?
        .receive(gix::progress::Discard, &gix::interrupt::IS_INTERRUPTED)
        .map_err(|e| SourceError::Source(format!("receive pack in {source}: {e}")))?;
    let updates = match outcome.status {
        gix::remote::fetch::Status::NoPackReceived { update_refs, .. }
        | gix::remote::fetch::Status::Change { update_refs, .. } => update_refs,
    };
    if let Some(rejected) = updates.updates.iter().find(|update| {
        matches!(
            update.mode,
            gix::remote::fetch::refs::update::Mode::RejectedSourceObjectNotFound { .. }
                | gix::remote::fetch::refs::update::Mode::RejectedTagUpdate
                | gix::remote::fetch::refs::update::Mode::RejectedNonFastForward
                | gix::remote::fetch::refs::update::Mode::RejectedToReplaceWithUnborn
                | gix::remote::fetch::refs::update::Mode::RejectedCurrentlyCheckedOut { .. }
        )
    }) {
        return Err(SourceError::Source(format!(
            "fetch rejected ref update in {source}: {}",
            rejected.mode
        )));
    }
    Ok(())
}

fn detach_managed_worktree_heads(source: &SourceName, repo: &gix::Repository) -> Result<()> {
    let worktrees = repo.path().join("worktrees");
    let entries = match std::fs::read_dir(&worktrees) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(SourceError::Source(format!(
                "read worktree administration for {source}: {error}"
            )));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| {
            SourceError::Source(format!(
                "read worktree administration for {source}: {error}"
            ))
        })?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(id) = name.strip_prefix("ph-") else {
            continue;
        };
        if id.parse::<WorktreeAdminId>().is_err() || !entry.path().is_dir() {
            continue;
        }
        let head = entry.path().join("HEAD");
        let contents = match std::fs::read_to_string(&head) {
            Ok(contents) => contents,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(SourceError::Source(format!(
                    "read managed worktree HEAD for {source}: {error}"
                )));
            }
        };
        let Some(reference) = contents.trim().strip_prefix("ref: ") else {
            continue;
        };
        let oid = repo
            .find_reference(reference)
            .map_err(|error| {
                SourceError::Source(format!(
                    "resolve managed worktree HEAD for {source}: {error}"
                ))
            })?
            .peel_to_id()
            .map_err(|error| {
                SourceError::Source(format!("peel managed worktree HEAD for {source}: {error}"))
            })?;
        std::fs::write(&head, format!("{}\n", oid.detach())).map_err(|error| {
            SourceError::Source(format!("detach managed worktree HEAD: {error}"))
        })?;
    }
    Ok(())
}

/// Clones a fresh mirror into staging, then replaces `mirror`. The canonical mirror
/// is removed only after the clone succeeds, so a failed clone (unreachable remote)
/// leaves an existing mirror intact rather than trading it for nothing.
#[cfg_attr(feature = "trace", tracing::instrument(skip_all, fields(source = %source)))]
pub(super) fn reclone_mirror(
    git_dir: &Path,
    source: &SourceName,
    url: &str,
    mirror: &Path,
    fetch: &MirrorFetch,
) -> Result<Option<Session>> {
    let staging = MirrorStaging::create(git_dir, url);
    let (repo, session) = match fetch {
        MirrorFetch::Full => (clone_full(source, url, &staging.path)?, None),
        MirrorFetch::Slice(refspecs) => {
            let (repo, session) = clone_sliced(source, url, &staging.path, refspecs)?;
            (repo, Some(session))
        }
    };
    carry_managed_worktrees(mirror, &staging.path, &repo, source)?;
    staging.commit_to(mirror, source.as_str())?;
    Ok(session)
}

/// Atomically swap two existing paths so a reader never finds `dst` missing. Returns
/// `Ok(false)` when the platform or filesystem cannot exchange; `new` then holds the prior
/// `dst` on success.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn exchange_paths(new: &Path, dst: &Path) -> std::io::Result<bool> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    match renameat_with(CWD, new, CWD, dst, RenameFlags::EXCHANGE) {
        Ok(()) => Ok(true),
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => Ok(false),
        Err(errno) => Err(errno.into()),
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "matches the fallible exchange on macOS and Linux"
)]
pub(super) fn exchange_paths(_new: &Path, _dst: &Path) -> std::io::Result<bool> {
    Ok(false)
}

fn clone_full(source: &SourceName, url: &str, path: &Path) -> Result<gix::Repository> {
    let (repo, _) = gix::prepare_clone_bare(url, path)
        .map_err(|e| SourceError::Source(format!("prepare clone {source}: {e}")))?
        .configure_remote(|mut remote| {
            remote.replace_refspecs(
                MIRROR_REFSPECS.iter().copied(),
                gix::remote::Direction::Fetch,
            )?;
            Ok(remote)
        })
        .configure_connection(|connection| Ok(use_configured_username(connection)?))
        .fetch_only(gix::progress::Discard, &gix::interrupt::IS_INTERRUPTED)
        .map_err(|e| SourceError::Source(format!("clone bare {source}: {e}")))?;
    Ok(repo)
}

fn clone_sliced(
    source: &SourceName,
    url: &str,
    path: &Path,
    refspecs: &[String],
) -> Result<(gix::Repository, Session)> {
    let fail = |action: &str, error: &dyn std::fmt::Display| {
        SourceError::Source(format!("{action} for sliced mirror of {source}: {error}"))
    };
    let repo = gix::init_bare(path).map_err(|e| fail("init", &e))?;
    let config_path = repo.path().join("config");
    let mut config =
        gix::config::File::from_path_no_includes(config_path.clone(), gix::config::Source::Local)
            .map_err(|e| fail("read config", &e))?;
    repo.remote_at(url)
        .map_err(|e| fail("remote", &e))?
        .save_as_to("origin", &mut config)
        .map_err(|e| fail("save origin", &e))?;
    std::fs::write(&config_path, config.to_bstring()).map_err(|e| fail("write config", &e))?;
    std::fs::write(repo.path().join(SLICED_MARKER), b"").map_err(|e| fail("mark", &e))?;
    let repo = gix::open(path).map_err(|e| fail("open", &e))?;
    let refspecs: Vec<&str> = refspecs.iter().map(String::as_str).collect();
    let session = fetch_blobless(source, &repo, &refspecs, &slice_depth(), "clone bare")?;
    Ok((repo, session))
}

fn carry_managed_worktrees(
    mirror: &Path,
    staging: &Path,
    repo: &gix::Repository,
    source: &SourceName,
) -> Result<()> {
    let Some(previous) = open_mirror(source, mirror)? else {
        return Ok(());
    };
    let references = previous.references().map_err(|error| {
        SourceError::Source(format!("read carried worktree pins for {source}: {error}"))
    })?;
    let pins = references
        .prefixed("refs/phora/worktrees/")
        .map_err(|error| {
            SourceError::Source(format!("read carried worktree pins for {source}: {error}"))
        })?
        .peeled()
        .map_err(|error| {
            SourceError::Source(format!("read carried worktree pins for {source}: {error}"))
        })?;
    for pin in pins {
        let mut pin = pin.map_err(|error| {
            SourceError::Source(format!("read carried worktree pin for {source}: {error}"))
        })?;
        let name = pin.name().to_string();
        let Some(id) = name.strip_prefix("refs/phora/worktrees/") else {
            continue;
        };
        if id.parse::<WorktreeAdminId>().is_err() {
            continue;
        }
        let oid = pin.peel_to_id().map_err(|error| {
            SourceError::Source(format!("peel carried worktree pin for {source}: {error}"))
        })?;
        let oid = oid.detach();
        if repo.find_commit(oid).is_err() {
            continue;
        }
        let admin = mirror.join("worktrees").join(format!("ph-{id}"));
        if !admin_metadata_is_dir(&admin, source)? {
            continue;
        }
        copy_overlay_tree(
            &admin,
            &staging.join("worktrees").join(format!("ph-{id}")),
            source,
        )?;
        let pin_path = staging.join("refs/phora/worktrees").join(id);
        let parent = pin_path.parent().ok_or_else(|| {
            SourceError::Source(format!(
                "carried worktree pin has no parent: {}",
                pin_path.display()
            ))
        })?;
        std::fs::create_dir_all(parent).map_err(|error| {
            SourceError::Source(format!(
                "create carried worktree pins for {source}: {error}"
            ))
        })?;
        std::fs::write(pin_path, format!("{oid}\n")).map_err(|error| {
            SourceError::Source(format!("write carried worktree pin for {source}: {error}"))
        })?;
    }
    Ok(())
}

fn admin_metadata_is_dir(path: &Path, source: &SourceName) -> Result<bool> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(SourceError::Source(format!(
            "stat carried worktree administration for {source}: {error}"
        ))),
    }
}

fn copy_overlay_tree(source: &Path, destination: &Path, label: &SourceName) -> Result<()> {
    std::fs::create_dir_all(destination).map_err(|error| {
        SourceError::Source(format!("create carried mirror state for {label}: {error}"))
    })?;
    for entry in std::fs::read_dir(source).map_err(|error| {
        SourceError::Source(format!("read carried mirror state for {label}: {error}"))
    })? {
        let entry = entry.map_err(|error| {
            SourceError::Source(format!(
                "read carried mirror state entry for {label}: {error}"
            ))
        })?;
        let destination = destination.join(entry.file_name());
        if entry
            .file_type()
            .map_err(|error| {
                SourceError::Source(format!("stat carried mirror state for {label}: {error}"))
            })?
            .is_dir()
        {
            copy_overlay_tree(&entry.path(), &destination, label)?;
        } else {
            std::fs::copy(entry.path(), destination).map_err(|error| {
                SourceError::Source(format!("copy carried mirror state for {label}: {error}"))
            })?;
        }
    }
    Ok(())
}

pub(super) struct MirrorStaging {
    pub(super) path: PathBuf,
    armed: bool,
}

impl MirrorStaging {
    pub(super) fn create(git_dir: &Path, url: &str) -> Self {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nonce = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let key = MirrorKey::from_url(&NormalizedUrl::parse(url));
        let name = format!(".{}.staging-{}-{nonce}", key.as_str(), std::process::id());
        Self {
            path: git_dir.join(name),
            armed: true,
        }
    }

    /// Replace `mirror` with the staged clone. An exchange keeps the mirror path valid
    /// throughout, so linked worktrees never point into a missing directory; the prior
    /// mirror is then removed from the staging path by `Drop`.
    pub(super) fn commit_to(mut self, mirror: &Path, label: &str) -> Result<()> {
        let publish =
            |e: std::io::Error| SourceError::Source(format!("publish mirror {label}: {e}"));
        if mirror.exists() {
            if exchange_paths(&self.path, mirror).map_err(publish)? {
                return Ok(());
            }
            std::fs::remove_dir_all(mirror)
                .map_err(|e| SourceError::Source(format!("remove corrupt mirror {label}: {e}")))?;
        }
        std::fs::rename(&self.path, mirror).map_err(publish)?;
        self.armed = false;
        Ok(())
    }
}

impl Drop for MirrorStaging {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        std::fs::write(path, bytes).expect("write file");
    }

    #[test]
    fn commit_to_replaces_an_existing_mirror_and_removes_the_prior_one() {
        let git_dir = tempfile::TempDir::new().expect("cache tempdir");
        let mirror = git_dir.path().join("mirror.git");
        write(&mirror.join("prior"), b"prior");
        let staging = MirrorStaging::create(git_dir.path(), "https://example.invalid/repo.git");
        write(&staging.path.join("fresh"), b"fresh");
        let staged = staging.path.clone();

        staging.commit_to(&mirror, "repo").expect("publish mirror");

        assert!(
            mirror.join("fresh").is_file(),
            "the staged clone is the mirror"
        );
        assert!(!mirror.join("prior").exists(), "the prior mirror is gone");
        assert!(!staged.exists(), "no staging directory is left behind");
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn exchange_paths_swaps_two_directories() {
        let root = tempfile::TempDir::new().expect("tempdir");
        let new = root.path().join("new");
        let dst = root.path().join("dst");
        write(&new.join("fresh"), b"fresh");
        write(&dst.join("prior"), b"prior");

        assert!(exchange_paths(&new, &dst).expect("exchange"));

        assert!(dst.join("fresh").is_file() && new.join("prior").is_file());
    }
}
