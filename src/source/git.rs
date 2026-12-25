use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Mutex;

use gix::object::tree::EntryKind;

use super::{Commit, Path, Refspec, SourceName, safe_component};

use super::cache::{
    FetchScope, MirrorFetch, MirrorStaging, clone_sliced, fetch_into_mirror, is_sliced,
    lock_mirror, lock_mirror_for_key, mirror_lock_path_for_key, mirror_path, mirror_path_for_key,
    open_mirror, picked_tag, reclone_mirror, sweep_orphan_staging, tag_refspec,
};
use super::fetch::{Session, fetch_objects, use_configured_username};
use super::inventory::{populate_inventory, snapshot_commit};
use super::resolve::resolve_worktree;
use super::snapshot::{
    RefreshPlan, ResolvePolicy, ResolveRequest, ResolvedRevision, ResolvedSource, RevisionSpec,
    SnapshotId, SourceDirectoryEntry, SourceDirectoryEntryKind, SourceEntry, SourceIdentity,
    SourceLocation, SourceStore, SourceTimestamp, commit_from_hex,
};
use super::version::{RangeQuery, VersionRange};
use super::{
    MirrorKey, NormalizedUrl, Result, SourceEntryKind, SourceEntryMeta, SourceError,
    SourceInventory, SourcePath, WorktreeMirrorAddress, WorktreeMirrorGuard,
    WorktreeObservationRequest, WorktreeObservationResult, physical_cache_git_root,
    verified_cache_git_root,
};

const DEFAULT_SLICE_REF: &str = "refs/phora/default";

pub struct GitBackend {
    pub(super) git_dir: PathBuf,
    opened_mirrors: Mutex<HashMap<PathBuf, gix::ThreadSafeRepository>>,
    refresh_plans: Mutex<HashMap<PathBuf, RefreshPlan>>,
    fetch_sessions: Mutex<HashMap<PathBuf, Session>>,
}

impl GitBackend {
    #[must_use]
    pub fn new(git_dir: PathBuf) -> Self {
        Self {
            git_dir,
            opened_mirrors: Mutex::new(HashMap::new()),
            refresh_plans: Mutex::new(HashMap::new()),
            fetch_sessions: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn mirror_path(&self, url: &str) -> PathBuf {
        mirror_path(&self.git_dir, url)
    }

    fn opened_mirror(&self, snapshot: &SnapshotId) -> Result<gix::Repository> {
        let mirror = mirror_path_for_key(&self.git_dir, snapshot.mirror());
        let mut opened = self
            .opened_mirrors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(repo) = opened.get(&mirror) {
            return Ok(repo.to_thread_local());
        }
        let repo = gix::open(&mirror)
            .map_err(|e| {
                SourceError::Source(format!(
                    "open snapshot mirror {}: {e}",
                    snapshot.mirror().as_str()
                ))
            })?
            .into_sync();
        let local = repo.to_thread_local();
        opened.insert(mirror, repo);
        Ok(local)
    }

    fn forget_opened_mirror(&self, mirror: &Path) {
        self.opened_mirrors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(mirror);
    }

    /// Reads a remote's root `phora.toml` at `refspec`, reusing an existing mirror
    /// when present and otherwise fetching one. Offline if the mirror is cached.
    ///
    /// # Errors
    /// - the remote cannot be fetched, the ref cannot be resolved, or no `phora.toml` exists.
    pub fn fetch_root_manifest(
        &self,
        source: &SourceName,
        url: &str,
        refspec: &Refspec,
    ) -> Result<Vec<u8>> {
        if self.mirror_path(url).exists()
            && let Ok(commit) = self.resolve_commit(source, url, refspec)
        {
            return self.read_cached_file(source, url, &commit, Path::new("phora.toml"));
        }
        self.shallow_read_root_manifest(source, url, refspec)
    }

    /// Every path whose blob differs between `from_commit` and `to_commit` (added, removed, or
    /// modified), read from `url`'s mirror. Backs the `phora trust` inspect-before-trust diff;
    /// a commit missing from a sliced mirror is fetched by id first.
    ///
    /// # Errors
    /// - either commit cannot be fetched or resolved, or a tree cannot be walked.
    pub fn file_diff_between(
        &self,
        source: &SourceName,
        url: &str,
        from_commit: &str,
        to_commit: &str,
    ) -> Result<Vec<String>> {
        for commit in [from_commit, to_commit] {
            let revision = RevisionSpec::Commit(
                commit
                    .parse()
                    .map_err(|e| SourceError::Source(format!("parse commit {commit}: {e}")))?,
            );
            let present = open_mirror(source, &self.mirror_path(url))?
                .is_some_and(|repo| holds_revision(&repo, &revision));
            if !present {
                self.refresh_mirror(source, url, &revision)?;
            }
        }
        let mirror = self.mirror_path(url);
        let repo = gix::open(&mirror)
            .map_err(|e| SourceError::Source(format!("open mirror {source}: {e}")))?;
        let from = tree_blobs(&repo, source, from_commit)?;
        let to = tree_blobs(&repo, source, to_commit)?;
        let mut changed: BTreeSet<String> = BTreeSet::new();
        for (path, id) in &to {
            if from.get(path) != Some(id) {
                changed.insert(path.clone());
            }
        }
        for path in from.keys() {
            if !to.contains_key(path) {
                changed.insert(path.clone());
            }
        }
        Ok(changed.into_iter().collect())
    }

    /// Reads a remote's root `phora.toml` via a `--depth=1` shallow clone into an
    /// ephemeral staging dir, leaving the persistent mirror cache untouched.
    ///
    /// # Errors
    /// - the shallow clone fails, the ref cannot be resolved, or no `phora.toml` exists.
    fn shallow_read_root_manifest(
        &self,
        source: &SourceName,
        url: &str,
        refspec: &Refspec,
    ) -> Result<Vec<u8>> {
        let depth = std::num::NonZeroU32::new(1).expect("1 is non-zero");
        std::fs::create_dir_all(&self.git_dir)
            .map_err(|e| SourceError::Source(format!("source {source}: create git dir: {e}")))?;
        let staging = MirrorStaging::create(&self.git_dir, url);
        if let Refspec::Version(range) = refspec {
            let ranges = RangeQuery::new(Some(range.clone()), Vec::new());
            let (repo, _) = clone_sliced(source, url, &staging.path, &[], &ranges)?;
            let commit = resolve_in(&repo, source, refspec)?;
            return read_blob_at(&repo, source, &commit, Path::new("phora.toml"));
        }

        let mut prepare = gix::prepare_clone_bare(url, &staging.path)
            .map_err(|e| SourceError::Source(format!("prepare shallow clone {source}: {e}")))?
            .with_shallow(gix::remote::fetch::Shallow::DepthAtRemote(depth))
            .configure_connection(|connection| Ok(use_configured_username(connection)?));
        if let Some(refname) = shallow_ref_name(refspec) {
            prepare = prepare.with_ref_name(Some(refname.as_str())).map_err(|e| {
                SourceError::Source(format!("shallow ref {refname} for {source}: {e}"))
            })?;
        }
        let (repo, _) = prepare
            .fetch_only(gix::progress::Discard, &gix::interrupt::IS_INTERRUPTED)
            .map_err(|e| SourceError::Source(format!("shallow clone {source}: {e}")))?;

        let commit = resolve_in(&repo, source, refspec)?;
        read_blob_at(&repo, source, &commit, Path::new("phora.toml"))
    }

    #[cfg_attr(feature = "trace", tracing::instrument(skip_all, fields(source = %source)))]
    pub(super) fn refresh_mirror(
        &self,
        source: &SourceName,
        url: &str,
        revision: &RevisionSpec,
    ) -> Result<()> {
        let mirror = self.mirror_path(url);
        let fetch = self.mirror_fetch(&mirror, revision);
        let _lock = lock_mirror(&self.git_dir, source, url)?;
        sweep_orphan_staging(&self.git_dir, url);
        self.forget_opened_mirror(&mirror);

        let session = match open_mirror(source, &mirror)? {
            Some(repo)
                if matches!(fetch.scope, FetchScope::Slice(_))
                    && holds_revision(&repo, revision) =>
            {
                None
            }
            Some(repo) => match fetch_into_mirror(source, &repo, &fetch) {
                Ok(session) => session,
                Err(SourceError::Source(message))
                    if message.starts_with("fetch rejected ref update") =>
                {
                    return Err(SourceError::Source(message));
                }
                Err(unmatched @ SourceError::NoMatchingVersion { .. }) => return Err(unmatched),
                Err(_) => reclone_mirror(&self.git_dir, source, url, &mirror, &fetch)?,
            },
            None => reclone_mirror(&self.git_dir, source, url, &mirror, &fetch)?,
        };
        if let Some(session) = session {
            self.fetch_sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(mirror, session);
        }
        Ok(())
    }

    fn lacks_planned_history(&self, url: &str) -> bool {
        let mirror = self.mirror_path(url);
        let planned = self
            .refresh_plans
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&mirror)
            .is_some_and(|plan| plan.history);
        planned && gix::open(&mirror).is_ok_and(|repo| is_sliced(&repo))
    }

    fn mirror_fetch(&self, mirror: &Path, revision: &RevisionSpec) -> MirrorFetch {
        let plans = self
            .refresh_plans
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let plan = plans.get(mirror);
        let planned = plan
            .into_iter()
            .flat_map(|plan| &plan.revisions)
            .filter_map(requested_range)
            .cloned()
            .collect();
        let ranges = RangeQuery::new(requested_range(revision).cloned(), planned);
        if plan.is_some_and(|plan| plan.history) {
            return MirrorFetch {
                scope: FetchScope::Full,
                ranges,
            };
        }
        let mut refspecs = Vec::new();
        for revision in plan
            .into_iter()
            .flat_map(|plan| &plan.revisions)
            .chain(std::iter::once(revision))
        {
            if let Some(refspec) = slice_refspec(revision)
                && !refspecs.contains(&refspec)
            {
                refspecs.push(refspec);
            }
        }
        MirrorFetch {
            scope: FetchScope::Slice(refspecs),
            ranges,
        }
    }

    pub(super) fn resolve_commit(
        &self,
        source: &SourceName,
        url: &str,
        refspec: &Refspec,
    ) -> Result<String> {
        let mirror = self.mirror_path(url);
        let repo = gix::open(&mirror)
            .map_err(|e| SourceError::Source(format!("open mirror {source}: {e}")))?;
        resolve_in(&repo, source, refspec)
    }

    fn picked_tag(&self, source: &SourceName, url: &str, range: &VersionRange) -> Result<String> {
        let mirror = self.mirror_path(url);
        let repo = gix::open(&mirror)
            .map_err(|e| SourceError::Source(format!("open mirror {source}: {e}")))?;
        picked_tag(source, &repo, range)
    }

    pub(super) fn authored_at(&self, source: &SourceName, url: &str, commit: &str) -> Result<u64> {
        let mirror = self.mirror_path(url);
        let repo = gix::open(&mirror)
            .map_err(|e| SourceError::Source(format!("open mirror {source}: {e}")))?;
        let oid = gix::ObjectId::from_hex(commit.as_bytes())
            .map_err(|e| SourceError::Source(format!("parse commit {commit} in {source}: {e}")))?;
        let commit_obj = repo
            .find_commit(oid)
            .map_err(|e| SourceError::Source(format!("commit {commit} in {source}: {e}")))?;
        let seconds = commit_obj
            .author()
            .map_err(|e| SourceError::Source(format!("author of {commit} in {source}: {e}")))?
            .time()
            .map_err(|e| SourceError::Source(format!("author time of {commit} in {source}: {e}")))?
            .seconds;
        u64::try_from(seconds)
            .map_err(|e| SourceError::Source(format!("author time of {commit} in {source}: {e}")))
    }

    fn read_cached_file(
        &self,
        source: &SourceName,
        url: &str,
        commit: &str,
        path: &Path,
    ) -> Result<Vec<u8>> {
        let mirror = self.mirror_path(url);
        let repo = gix::open(&mirror)
            .map_err(|e| SourceError::Source(format!("open mirror {source}: {e}")))?;
        read_blob_at(&repo, source, commit, path)
    }
}

fn slice_refspec(revision: &RevisionSpec) -> Option<String> {
    Some(match revision {
        RevisionSpec::Branch(name) => format!("+refs/heads/{name}:refs/heads/{name}"),
        RevisionSpec::Tag(name) => tag_refspec(name),
        RevisionSpec::Commit(commit) => format!("+{commit}:refs/phora/commits/{commit}"),
        RevisionSpec::Default => format!("+HEAD:{DEFAULT_SLICE_REF}"),
        RevisionSpec::Version(_) | RevisionSpec::None => return None,
    })
}

fn requested_range(revision: &RevisionSpec) -> Option<&VersionRange> {
    match revision {
        RevisionSpec::Version(range) => Some(range),
        RevisionSpec::Branch(_)
        | RevisionSpec::Tag(_)
        | RevisionSpec::Commit(_)
        | RevisionSpec::Default
        | RevisionSpec::None => None,
    }
}

fn holds_revision(repo: &gix::Repository, revision: &RevisionSpec) -> bool {
    let RevisionSpec::Commit(commit) = revision else {
        return false;
    };
    gix::ObjectId::from_hex(commit.as_str().as_bytes())
        .is_ok_and(|oid| repo.find_commit(oid).is_ok())
}

fn shallow_ref_name(refspec: &Refspec) -> Option<String> {
    match refspec {
        Refspec::Branch(name) => Some(format!("refs/heads/{name}")),
        Refspec::Tag(name) => Some(format!("refs/tags/{name}")),
        Refspec::Version(_) | Refspec::Rev(_) | Refspec::Default | Refspec::None => None,
    }
}

fn resolve_in(repo: &gix::Repository, source: &SourceName, refspec: &Refspec) -> Result<String> {
    let commit = match refspec {
        Refspec::Branch(name) => repo
            .find_reference(&format!("refs/heads/{name}"))
            .map_err(|e| SourceError::Source(format!("branch {name} in {source}: {e}")))?
            .peel_to_commit()
            .map_err(|e| SourceError::Source(format!("peel branch {name} in {source}: {e}")))?,
        Refspec::Tag(name) => repo
            .find_reference(&format!("refs/tags/{name}"))
            .map_err(|e| SourceError::Source(format!("tag {name} in {source}: {e}")))?
            .peel_to_commit()
            .map_err(|e| SourceError::Source(format!("peel tag {name} in {source}: {e}")))?,
        Refspec::Version(range) => {
            let tag = picked_tag(source, repo, range)?;
            return resolve_in(repo, source, &Refspec::Tag(tag));
        }
        Refspec::Rev(rev) => {
            let commit: Commit = rev
                .parse()
                .map_err(|e| SourceError::Source(format!("parse rev {rev} in {source}: {e}")))?;
            let oid = gix::ObjectId::from_hex(commit.as_str().as_bytes())
                .map_err(|e| SourceError::Source(format!("parse rev {rev} in {source}: {e}")))?;
            repo.find_commit(oid)
                .map_err(|e| SourceError::Source(format!("rev {rev} in {source}: {e}")))?
        }
        Refspec::Default => match is_sliced(repo)
            .then(|| repo.find_reference(DEFAULT_SLICE_REF).ok())
            .flatten()
        {
            Some(mut slice) => slice.peel_to_commit().map_err(|e| {
                SourceError::Source(format!("peel default branch in {source}: {e}"))
            })?,
            None => repo.head_commit().map_err(|e| {
                SourceError::Source(format!("default branch (HEAD) in {source}: {e}"))
            })?,
        },
        Refspec::None => {
            return Err(SourceError::Source(format!(
                "source {source}: git backend cannot resolve a url source's empty refspec"
            )));
        }
    };
    Ok(commit.id().to_hex().to_string())
}

fn tree_blobs(
    repo: &gix::Repository,
    source: &SourceName,
    commit: &str,
) -> Result<BTreeMap<String, gix::ObjectId>> {
    let oid = gix::ObjectId::from_hex(commit.as_bytes())
        .map_err(|e| SourceError::Source(format!("parse commit {commit} in {source}: {e}")))?;
    let tree = repo
        .find_commit(oid)
        .map_err(|e| SourceError::Source(format!("commit {commit} in {source}: {e}")))?
        .tree()
        .map_err(|e| SourceError::Source(format!("tree of {commit} in {source}: {e}")))?;
    let mut blobs = BTreeMap::new();
    let mut recorder = gix::traverse::tree::Recorder::default();
    tree.traverse()
        .breadthfirst(&mut recorder)
        .map_err(|e| SourceError::Source(format!("walk tree of {commit} in {source}: {e}")))?;
    for entry in recorder.records {
        if entry.mode.is_blob() {
            blobs.insert(entry.filepath.to_string(), entry.oid);
        }
    }
    Ok(blobs)
}

fn read_blob_at(
    repo: &gix::Repository,
    source: &SourceName,
    commit: &str,
    path: &Path,
) -> Result<Vec<u8>> {
    let oid = gix::ObjectId::from_hex(commit.as_bytes())
        .map_err(|e| SourceError::Source(format!("parse commit {commit} in {source}: {e}")))?;
    let tree = repo
        .find_commit(oid)
        .map_err(|e| SourceError::Source(format!("commit {commit} in {source}: {e}")))?
        .tree()
        .map_err(|e| SourceError::Source(format!("tree of {commit} in {source}: {e}")))?;
    let display = path.display();
    let entry = tree
        .lookup_entry_by_path(path)
        .map_err(|e| SourceError::Source(format!("read {display} at {commit}: {e}")))?
        .ok_or_else(|| SourceError::FileAbsent {
            source_name: source.to_string(),
            commit: commit.to_owned(),
            path: path.to_owned(),
        })?;
    if !entry.mode().is_blob() {
        return Err(SourceError::Source(format!(
            "{display} at {commit} in {source} is not a regular file"
        )));
    }
    GitBackend::find_blob_data(repo, source.as_str(), entry.object_id())
}

impl GitBackend {
    /// Every blob leaf under `tree`, breadth-first into `(forward-slashed root-relative
    /// path, frame tag, oid)`. The tag distinguishes exec/link/file so the digest frames
    /// match the historical tree-walk byte stream.
    fn collect_digest_leaves(
        repo: &gix::Repository,
        source: &str,
        tree: &gix::Tree<'_>,
        rel_path: &Path,
        leaves: &mut Vec<(String, &'static [u8], gix::ObjectId)>,
    ) -> Result<()> {
        for entry in tree.iter() {
            let entry = entry
                .map_err(|e| SourceError::Source(format!("read tree entry in {source}: {e}")))?;
            let component = safe_component(&entry.filename().to_string())?.to_string();
            let entry_rel = rel_path.join(component);

            match entry.kind() {
                EntryKind::Blob | EntryKind::BlobExecutable | EntryKind::Link => {
                    let tag: &[u8] = match entry.kind() {
                        EntryKind::BlobExecutable => b"\x00exec\x00",
                        EntryKind::Link => b"\x00link\x00",
                        _ => b"\x00file\x00",
                    };
                    leaves.push((
                        entry_rel.to_string_lossy().replace('\\', "/"),
                        tag,
                        entry.object_id(),
                    ));
                }
                EntryKind::Tree => {
                    let subtree = repo
                        .find_tree(entry.object_id())
                        .map_err(|e| SourceError::Source(format!("subtree in {source}: {e}")))?;
                    Self::collect_digest_leaves(repo, source, &subtree, &entry_rel, leaves)?;
                }
                EntryKind::Commit => {}
            }
        }
        Ok(())
    }

    fn commit_tree<'repo>(
        repo: &'repo gix::Repository,
        source: &str,
        commit: &str,
    ) -> Result<gix::Tree<'repo>> {
        let oid = gix::ObjectId::from_hex(commit.as_bytes())
            .map_err(|e| SourceError::Source(format!("parse commit {commit} in {source}: {e}")))?;
        repo.find_commit(oid)
            .map_err(|e| SourceError::Source(format!("commit {commit} in {source}: {e}")))?
            .tree()
            .map_err(|e| SourceError::Source(format!("tree of {commit} in {source}: {e}")))
    }

    fn subtree_at_root<'repo>(
        repo: &'repo gix::Repository,
        source: &str,
        commit: &str,
        root: Option<&Path>,
    ) -> Result<gix::Tree<'repo>> {
        let tree = Self::commit_tree(repo, source, commit)?;
        match root {
            Some(r) => {
                let entry = tree
                    .lookup_entry_by_path(r)
                    .map_err(|e| {
                        SourceError::Source(format!("lookup root {} in {source}: {e}", r.display()))
                    })?
                    .ok_or_else(|| SourceError::RootNotFound {
                        root: r.to_path_buf(),
                    })?;
                repo.find_tree(entry.object_id()).map_err(|e| {
                    SourceError::Source(format!("root tree {} in {source}: {e}", r.display()))
                })
            }
            None => Ok(tree),
        }
    }

    pub(super) fn find_blob_data(
        repo: &gix::Repository,
        source: &str,
        oid: gix::ObjectId,
    ) -> Result<Vec<u8>> {
        if is_sliced(repo) && !repo.has_object(oid) {
            fetch_objects(&SourceName::trusted(source.to_owned()), repo, &[oid], None)?;
        }
        let blob = repo
            .find_blob(oid)
            .map_err(|e| SourceError::Source(format!("blob {oid} in {source}: {e}")))?;
        Ok(blob.data.clone())
    }
}

fn kind_of_tag(tag: &[u8]) -> SourceEntryKind {
    match tag {
        b"\x00exec\x00" => SourceEntryKind::Executable,
        b"\x00link\x00" => SourceEntryKind::Symlink,
        _ => SourceEntryKind::File,
    }
}

fn kind_of_entry(kind: EntryKind) -> Option<SourceEntryKind> {
    match kind {
        EntryKind::Blob => Some(SourceEntryKind::File),
        EntryKind::BlobExecutable => Some(SourceEntryKind::Executable),
        EntryKind::Link => Some(SourceEntryKind::Symlink),
        EntryKind::Tree | EntryKind::Commit => None,
    }
}

impl SourceStore for GitBackend {
    fn plan_refresh(&self, plan: &RefreshPlan) {
        let SourceLocation::Git { url } = &plan.location else {
            return;
        };
        self.refresh_plans
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(self.mirror_path(url), plan.clone());
    }

    fn resolve(&self, request: &ResolveRequest, policy: ResolvePolicy) -> Result<ResolvedSource> {
        match &request.location {
            SourceLocation::Git { url } => {
                if policy == ResolvePolicy::Refresh {
                    self.refresh_mirror(&request.name, url, &request.revision)?;
                } else if self.lacks_planned_history(url) {
                    return Err(SourceError::Source(format!(
                        "source {}: a history binding needs the full mirror, which holds only slices",
                        request.name
                    )));
                }
                let tag = requested_range(&request.revision)
                    .map(|range| self.picked_tag(&request.name, url, range))
                    .transpose()?;
                let refspec = match &tag {
                    Some(tag) => Refspec::Tag(tag.clone()),
                    None => legacy_refspec(&request.revision),
                };
                let commit = self.resolve_commit(&request.name, url, &refspec)?;
                let authored_at = self.authored_at(&request.name, url, &commit)?;
                let commit = commit_from_hex(&commit)?;
                let normalized = NormalizedUrl::parse(url);
                Ok(ResolvedSource {
                    name: request.name.clone(),
                    snapshot: SnapshotId::Git {
                        mirror: MirrorKey::from_url(&normalized),
                        commit: commit.clone(),
                    },
                    revision: match tag {
                        Some(tag) => ResolvedRevision::Version { tag, commit },
                        None => ResolvedRevision::Commit(commit),
                    },
                    authored_at: SourceTimestamp::from_unix_seconds(authored_at),
                    normalized_location: SourceIdentity::Git(normalized),
                })
            }
            SourceLocation::Worktree {
                root,
                follow_symlinks,
            } => {
                if !matches!(request.revision, RevisionSpec::Default | RevisionSpec::None) {
                    return Err(SourceError::Source(format!(
                        "worktree source {} cannot select a git revision",
                        request.name
                    )));
                }
                let resolved =
                    resolve_worktree(&self.git_dir, &request.name, root, *follow_symlinks)?;
                self.forget_opened_mirror(&mirror_path_for_key(
                    &self.git_dir,
                    resolved.snapshot.mirror(),
                ));
                Ok(resolved)
            }
            SourceLocation::Url { .. } | SourceLocation::Build { .. } => {
                Err(SourceError::Source(format!(
                    "url source {} requires the url source adapter",
                    request.name
                )))
            }
        }
    }

    fn inventory(
        &self,
        snapshot: &SnapshotId,
        root: Option<&SourcePath>,
    ) -> Result<SourceInventory> {
        let name = snapshot.mirror().as_str();
        let commit = snapshot_commit(snapshot).as_str();
        let repo = self.opened_mirror(snapshot)?;
        let tree = Self::subtree_at_root(
            &repo,
            name,
            commit,
            root.map(|path| Path::new(path.as_str())),
        )?;
        let mut leaves = Vec::new();
        Self::collect_digest_leaves(&repo, name, &tree, Path::new(""), &mut leaves)?;
        populate_inventory(
            leaves
                .into_iter()
                .map(|(path, tag, _)| (path, kind_of_tag(tag))),
        )
    }

    fn read(&self, snapshot: &SnapshotId, path: &SourcePath) -> Result<SourceEntry> {
        let name = snapshot.mirror().as_str();
        let commit = snapshot_commit(snapshot).as_str();
        let repo = self.opened_mirror(snapshot)?;
        let tree = Self::commit_tree(&repo, name, commit)?;
        let entry = tree
            .lookup_entry_by_path(Path::new(path.as_str()))
            .map_err(|e| SourceError::Source(format!("read {path} at {commit} in {name}: {e}")))?
            .ok_or_else(|| SourceError::FileAbsent {
                source_name: name.to_owned(),
                commit: commit.to_owned(),
                path: PathBuf::from(path.as_str()),
            })?;
        let kind =
            kind_of_entry(entry.mode().kind()).ok_or_else(|| SourceError::MappedKeyNotALeaf {
                key: PathBuf::from(path.as_str()),
            })?;
        let bytes = Self::find_blob_data(&repo, name, entry.object_id())?;
        Ok(SourceEntry {
            meta: SourceEntryMeta {
                path: path.clone(),
                kind,
            },
            bytes,
        })
    }

    fn prefetch(&self, snapshot: &SnapshotId, leaves: &[SourcePath]) -> Result<()> {
        let name = snapshot.mirror().as_str();
        let repo = self.opened_mirror(snapshot)?;
        if !is_sliced(&repo) {
            return Ok(());
        }
        let commit = snapshot_commit(snapshot).as_str();
        let tree = Self::commit_tree(&repo, name, commit)?;
        let mut missing = Vec::new();
        for leaf in leaves {
            let Some(entry) = tree
                .lookup_entry_by_path(Path::new(leaf.as_str()))
                .map_err(|e| {
                    SourceError::Source(format!("read {leaf} at {commit} in {name}: {e}"))
                })?
            else {
                continue;
            };
            let id = entry.object_id();
            if kind_of_entry(entry.mode().kind()).is_some() && !repo.has_object(id) {
                missing.push(id);
            }
        }
        let session = self
            .fetch_sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&mirror_path_for_key(&self.git_dir, snapshot.mirror()));
        fetch_objects(
            &SourceName::trusted(name.to_owned()),
            &repo,
            &missing,
            session,
        )
    }

    fn list_directory(
        &self,
        snapshot: &SnapshotId,
        path: Option<&SourcePath>,
    ) -> Result<Vec<SourceDirectoryEntry>> {
        let name = snapshot.mirror().as_str();
        let commit = snapshot_commit(snapshot).as_str();
        let repo = self.opened_mirror(snapshot)?;
        let subtree = Self::subtree_at_root(
            &repo,
            name,
            commit,
            path.map(|path| Path::new(path.as_str())),
        )?;
        let mut entries = Vec::new();
        for entry in subtree.iter() {
            let entry = entry
                .map_err(|e| SourceError::Source(format!("read tree entry in {name}: {e}")))?;
            let filename = entry.filename().to_string();
            let component = safe_component(&filename)?;
            let child = path.map_or_else(
                || component.to_owned(),
                |parent| format!("{}/{component}", parent.as_str()),
            );
            let kind = match entry.kind() {
                EntryKind::Blob => SourceDirectoryEntryKind::File,
                EntryKind::BlobExecutable => SourceDirectoryEntryKind::Executable,
                EntryKind::Link => SourceDirectoryEntryKind::Symlink,
                EntryKind::Tree => SourceDirectoryEntryKind::Directory,
                EntryKind::Commit => {
                    return Err(SourceError::Source(format!(
                        "gitlink {child} in {name} is not a supported source entry"
                    )));
                }
            };
            entries.push(SourceDirectoryEntry {
                path: SourcePath::new(&child)?,
                kind,
            });
        }
        entries.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(entries)
    }

    fn lock_worktree_mirror(
        &self,
        source: &SourceName,
        key: &MirrorKey,
    ) -> Result<WorktreeMirrorGuard> {
        let cache_git_root = if self.git_dir.is_absolute() {
            self.git_dir.clone()
        } else {
            std::env::current_dir()
                .map_err(|error| {
                    SourceError::Source(format!("resolve project root for git cache: {error}"))
                })?
                .join(&self.git_dir)
        };
        std::fs::create_dir_all(&cache_git_root).map_err(|error| {
            SourceError::Source(format!(
                "create git cache root {}: {error}",
                cache_git_root.display()
            ))
        })?;
        let cache_git_root = cache_git_root.canonicalize().map_err(|error| {
            SourceError::Source(format!(
                "canonicalize git cache root {}: {error}",
                cache_git_root.display()
            ))
        })?;
        let address = WorktreeMirrorAddress {
            cache_git_root,
            key: key.clone(),
        };
        self.lock_worktree_mirror_at(source, &address)
    }

    fn lock_worktree_mirror_at(
        &self,
        source: &SourceName,
        address: &WorktreeMirrorAddress,
    ) -> Result<WorktreeMirrorGuard> {
        let cache_root = verified_cache_git_root(&address.cache_git_root)?;
        let address = WorktreeMirrorAddress {
            cache_git_root: cache_root,
            key: address.key.clone(),
        };
        let lock = lock_mirror_for_key(&address.cache_git_root, source, &address.key)?;
        let mirror = mirror_path_for_key(&address.cache_git_root, &address.key);
        let mirror = gix::open(&mirror).map_err(|error| {
            SourceError::Source(format!(
                "open worktree mirror {} for {source}: {error}",
                address.key.as_str()
            ))
        })?;
        Ok(WorktreeMirrorGuard::new(address.clone(), mirror, lock))
    }

    fn observe_worktree(
        &self,
        request: &WorktreeObservationRequest,
    ) -> Result<WorktreeObservationResult> {
        observe_worktree(request)
    }
}

fn observe_worktree(request: &WorktreeObservationRequest) -> Result<WorktreeObservationResult> {
    let Some(cache_root) = physical_cache_git_root(&request.address.cache_git_root)? else {
        return Ok(WorktreeObservationResult::Stale);
    };
    let lock_path = mirror_lock_path_for_key(&cache_root, &request.address.key);
    let lock = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock_path)
    {
        Ok(lock) => lock,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(WorktreeObservationResult::Stale);
        }
        Err(error) => {
            return Err(SourceError::Source(format!(
                "open worktree observation lock: {error}"
            )));
        }
    };
    match request.lock {
        super::WorktreeObservationLock::Try => match lock.try_lock_shared() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Ok(WorktreeObservationResult::Unknown);
            }
            Err(std::fs::TryLockError::Error(error)) => {
                return Err(SourceError::Source(format!(
                    "observe worktree lock: {error}"
                )));
            }
        },
        super::WorktreeObservationLock::Wait => lock
            .lock_shared()
            .map_err(|error| SourceError::Source(format!("lock worktree observation: {error}")))?,
    }
    let admin_dir = mirror_path_for_key(&cache_root, &request.address.key)
        .join("worktrees")
        .join(format!("ph-{}", request.admin_id.as_str()));
    Ok(
        if worktree_is_conformant(
            &mirror_path_for_key(&cache_root, &request.address.key),
            &admin_dir,
            request,
        )? {
            WorktreeObservationResult::Conformant
        } else {
            WorktreeObservationResult::Stale
        },
    )
}

fn worktree_is_conformant(
    mirror_path: &Path,
    admin_dir: &Path,
    request: &WorktreeObservationRequest,
) -> Result<bool> {
    if !metadata_is_dir(admin_dir, "observe worktree administration")? {
        return Ok(false);
    }
    let Some(gitlink) = super::worktree_deploy::physical_gitlink_path(&request.deploy_root)? else {
        return Ok(false);
    };
    if !gitlink_targets_admin(&gitlink, admin_dir)? {
        return Ok(false);
    }
    if read_trimmed(&admin_dir.join("gitdir"))? != Some(gitlink.display().to_string())
        || read_trimmed(&admin_dir.join("commondir"))? != Some("../..".to_owned())
        || !metadata_is_file(&admin_dir.join("index"), "observe worktree index")?
    {
        return Ok(false);
    }
    let mirror = gix::open(mirror_path)
        .map_err(|error| SourceError::Source(format!("open worktree mirror: {error}")))?;
    let Some(head) = worktree_head(&mirror, admin_dir)? else {
        return Ok(false);
    };
    if head != request.expected_commit.as_str() {
        return Ok(false);
    }
    let pin = mirror_path
        .join("refs/phora/worktrees")
        .join(request.admin_id.as_str());
    if read_trimmed(&pin)? != Some(request.expected_commit.as_str().to_owned()) {
        return Ok(false);
    }
    let Ok(oid) = gix::ObjectId::from_hex(request.expected_commit.as_str().as_bytes()) else {
        return Ok(false);
    };
    match mirror.find_commit(oid) {
        Ok(_) => {}
        Err(gix::object::find::existing::with_conversion::Error::Find(
            gix::object::find::existing::Error::NotFound { .. },
        )) => return Ok(false),
        Err(error) => {
            return Err(SourceError::Source(format!(
                "find worktree commit: {error}"
            )));
        }
    }
    let actual = match gix::index::File::at(
        admin_dir.join("index"),
        mirror.object_hash(),
        false,
        gix::index::decode::Options::default(),
    ) {
        Ok(index) => index,
        Err(gix::index::file::init::Error::Io(error)) if error.kind() == ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(gix::index::file::init::Error::Io(error)) => {
            return Err(SourceError::Source(format!(
                "open worktree index {}: {error}",
                admin_dir.join("index").display()
            )));
        }
        Err(
            gix::index::file::init::Error::Decode(_)
            | gix::index::file::init::Error::LinkExtension(_),
        ) => return Ok(false),
    };
    match request.level {
        super::WorktreeObservationLevel::Cheap => Ok(true),
        super::WorktreeObservationLevel::Semantic => {
            worktree_index_matches_tree(&mirror, actual, &request.deploy_root, oid)
        }
    }
}

fn worktree_head(mirror: &gix::Repository, admin_dir: &Path) -> Result<Option<String>> {
    let Some(head) = read_trimmed(&admin_dir.join("HEAD"))? else {
        return Ok(None);
    };
    if let Some(reference) = head.strip_prefix("ref: ") {
        let mut reference = match mirror.find_reference(reference) {
            Ok(reference) => reference,
            Err(gix::reference::find::existing::Error::NotFound { .. }) => return Ok(None),
            Err(error) => {
                return Err(SourceError::Source(format!(
                    "find worktree HEAD reference: {error}"
                )));
            }
        };
        return match reference.peel_to_commit() {
            Ok(commit) => Ok(Some(commit.id.to_hex().to_string())),
            Err(gix::reference::peel::to_kind::Error::FindObject(
                gix::object::find::existing::Error::NotFound { .. },
            )) => Ok(None),
            Err(error) => Err(SourceError::Source(format!(
                "peel worktree HEAD reference: {error}"
            ))),
        };
    }
    match gix::ObjectId::from_hex(head.as_bytes()) {
        Ok(_) => Ok(Some(head)),
        Err(_) => Ok(None),
    }
}

fn read_trimmed(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(value) => Ok(Some(value.trim().to_owned())),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound
                    | ErrorKind::NotADirectory
                    | ErrorKind::InvalidData
                    | ErrorKind::IsADirectory
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(SourceError::Source(format!(
            "read worktree administration {}: {error}",
            path.display()
        ))),
    }
}

fn gitlink_targets_admin(gitlink: &Path, admin: &Path) -> Result<bool> {
    let Some(value) = read_trimmed(gitlink)? else {
        return Ok(false);
    };
    let Some(path) = value.strip_prefix("gitdir: ") else {
        return Ok(false);
    };
    Ok(Path::new(path) == admin)
}

fn worktree_index_matches_tree(
    mirror: &gix::Repository,
    actual: gix::index::File,
    deploy_root: &Path,
    commit: gix::ObjectId,
) -> Result<bool> {
    let commit = match mirror.find_commit(commit) {
        Ok(commit) => commit,
        Err(gix::object::find::existing::with_conversion::Error::Find(
            gix::object::find::existing::Error::NotFound { .. },
        )) => return Ok(false),
        Err(error) => {
            return Err(SourceError::Source(format!(
                "find worktree commit: {error}"
            )));
        }
    };
    let Ok(tree) = commit.tree_id() else {
        return Ok(false);
    };
    match mirror.find_tree(tree) {
        Ok(_) => {}
        Err(gix::object::find::existing::with_conversion::Error::Find(
            gix::object::find::existing::Error::NotFound { .. },
        )) => return Ok(false),
        Err(error) => {
            return Err(SourceError::Source(format!("find worktree tree: {error}")));
        }
    }
    let expected = mirror
        .index_from_tree(&tree)
        .map_err(|error| SourceError::Source(format!("index worktree tree: {error}")))?;
    let mut actual = actual;
    let mut expected = expected;
    let actual_entries: Vec<_> = actual
        .entries_mut_with_paths()
        .map(|(entry, path)| (entry.id, entry.mode, entry.flags.stage(), path.to_owned()))
        .collect();
    let expected_entries: Vec<_> = expected
        .entries_mut_with_paths()
        .map(|(entry, path)| {
            (
                entry.id,
                entry.mode,
                entry.flags.stage(),
                path.to_owned(),
                entry.mode.is_submodule(),
            )
        })
        .collect();
    if actual_entries
        != expected_entries
            .iter()
            .map(|(id, mode, stage, path, _)| (*id, *mode, *stage, path.clone()))
            .collect::<Vec<_>>()
    {
        return Ok(false);
    }
    for (_, _, _, path, is_submodule) in expected_entries {
        if !is_submodule {
            continue;
        }
        let Ok(path) = std::str::from_utf8(path.as_ref()) else {
            return Ok(false);
        };
        let placeholder = deploy_root.join(path);
        let metadata = match std::fs::symlink_metadata(&placeholder) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => {
                return Err(SourceError::Source(format!(
                    "inspect worktree gitlink placeholder {}: {error}",
                    placeholder.display()
                )));
            }
        };
        if !metadata.file_type().is_dir() {
            return Ok(false);
        }
        let mut entries = match std::fs::read_dir(&placeholder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => {
                return Err(SourceError::Source(format!(
                    "read worktree gitlink placeholder {}: {error}",
                    placeholder.display()
                )));
            }
        };
        match entries.next() {
            None => {}
            Some(Ok(_)) => return Ok(false),
            Some(Err(error)) => {
                return Err(SourceError::Source(format!(
                    "read worktree gitlink placeholder {}: {error}",
                    placeholder.display()
                )));
            }
        }
    }
    Ok(true)
}

fn metadata_is_dir(path: &std::path::Path, action: &str) -> Result<bool> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(false)
        }
        Err(error) => Err(SourceError::Source(format!("{action}: {error}"))),
    }
}

fn metadata_is_file(path: &std::path::Path, action: &str) -> Result<bool> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(SourceError::Source(format!("{action}: {error}"))),
    }
}

fn legacy_refspec(revision: &RevisionSpec) -> Refspec {
    match revision {
        RevisionSpec::Branch(name) => Refspec::Branch(name.clone()),
        RevisionSpec::Tag(name) => Refspec::Tag(name.clone()),
        RevisionSpec::Version(range) => Refspec::Version(range.clone()),
        RevisionSpec::Commit(commit) => Refspec::Rev(commit.to_string()),
        RevisionSpec::Default => Refspec::Default,
        RevisionSpec::None => Refspec::None,
    }
}
