use std::path::Path;

use crate::config::transitive::TransitiveManifest;
use crate::config::{ParsedSource, Refspec, Remote, SourceMode};

use super::{
    Commit, ResolvePolicy, ResolveRequest, ResolvedRevision, Result, RevisionSpec, SourceError,
    SourceLocation, SourceName, SourcePath, SourceStore, is_local_path,
};

/// The commit a manifest was read at, and the tag when this read picked it by version range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ManifestPin {
    pub(crate) commit: String,
    pub(crate) tag: Option<String>,
}

/// Acquires and decodes a dependency's `phora.toml` at either its pinned commit
/// or a freshly resolved commit. Pinned reads prefer the cache; `Refresh` permits
/// fetching a missing mirror without changing the selected commit.
pub(crate) fn acquire_dependency_manifest(
    store: &(dyn SourceStore + Sync),
    source_name: &SourceName,
    parsed_source: &ParsedSource,
    remote: &str,
    pinned_commit: Option<&str>,
    policy: ResolvePolicy,
) -> Result<(ManifestPin, TransitiveManifest)> {
    let revision = if let Some(commit) = pinned_commit {
        RevisionSpec::Commit(parse_commit(commit)?)
    } else {
        revision_spec(&parsed_source.refspec())?
    };
    let location = match parsed_source.mode() {
        SourceMode::Git | SourceMode::Host => SourceLocation::Git {
            url: remote.to_owned(),
        },
        SourceMode::Url => SourceLocation::Url {
            url: remote.to_owned(),
        },
        SourceMode::Build => SourceLocation::Build {
            output: None,
            follow_symlinks: false,
        },
    };
    let request = ResolveRequest {
        name: source_name.clone(),
        location,
        revision,
    };
    let resolved = if pinned_commit.is_some() {
        match store.resolve(&request, ResolvePolicy::CachedOnly) {
            Ok(resolved) => resolved,
            Err(error) if policy == ResolvePolicy::CachedOnly => return Err(error),
            Err(_) => store.resolve(&request, ResolvePolicy::Refresh)?,
        }
    } else {
        store.resolve(&request, policy)?
    };
    let pin = match &resolved.revision {
        ResolvedRevision::Commit(commit) => ManifestPin {
            commit: commit.to_string(),
            tag: None,
        },
        ResolvedRevision::Version { tag, commit } => ManifestPin {
            commit: commit.to_string(),
            tag: Some(tag.clone()),
        },
        ResolvedRevision::WorktreeHead(_) => {
            return Err(SourceError::Source(format!(
                "transitive source {source_name} resolved to a worktree"
            )));
        }
    };
    let manifest_path = SourcePath::new("phora.toml")?;
    let bytes = store
        .read(&resolved.snapshot, &manifest_path)
        .map(|entry| entry.bytes)
        .map_err(|error| match error {
            absent @ SourceError::FileAbsent { .. } => SourceError::DependencyManifestMissing {
                remote: remote.to_owned(),
                source: Box::new(absent),
            },
            other => other,
        })?;
    Ok((pin, decode_manifest(remote, bytes)?))
}

/// Reads a linked package's `phora.toml` from its working tree, uncommitted edits included.
pub(crate) fn read_worktree_manifest(root: &str) -> Result<TransitiveManifest> {
    let bytes = super::worktree::read_worktree_manifest_bytes(Path::new(root))?;
    decode_manifest(root, bytes)
}

fn decode_manifest(remote: &str, bytes: Vec<u8>) -> Result<TransitiveManifest> {
    let manifest_text =
        String::from_utf8(bytes).map_err(|source| SourceError::DependencyManifestUtf8 {
            remote: remote.to_owned(),
            source,
        })?;
    TransitiveManifest::parse_toml(&manifest_text)
        .map_err(|source| SourceError::DependencyManifestParse { source })
}

fn revision_spec(refspec: &Refspec) -> Result<RevisionSpec> {
    Ok(match refspec {
        Refspec::Branch(branch) => RevisionSpec::Branch(branch.clone()),
        Refspec::Tag(tag) => RevisionSpec::Tag(tag.clone()),
        Refspec::Version(range) => RevisionSpec::Version(range.clone()),
        Refspec::Rev(commit) => RevisionSpec::Commit(parse_commit(commit)?),
        Refspec::Default => RevisionSpec::Default,
        Refspec::None => RevisionSpec::None,
    })
}

fn parse_commit(commit: &str) -> Result<Commit> {
    commit
        .parse::<Commit>()
        .map_err(|error| SourceError::Source(error.to_string()))
}

/// Rejects a transitive remote that could escape into the consumer's local filesystem.
pub(crate) fn validate_dependency_remote(
    name: &str,
    parsed_source: &ParsedSource,
    remote: &str,
    depth: usize,
) -> Result<()> {
    if depth == 1 && matches!(parsed_source.remote, Remote::Path(_)) {
        return Ok(());
    }
    let escapes = matches!(parsed_source.remote, Remote::Path(_))
        || remote.starts_with("file://")
        || is_relative_fs_remote(remote)
        || (depth > 1 && is_local_path(remote));
    if escapes {
        return Err(SourceError::TransitiveRemoteRejected {
            name: name.to_owned(),
            remote: remote.to_owned(),
        });
    }
    Ok(())
}

/// True for a relative filesystem path; false for URL/scp remotes and absolute paths.
fn is_relative_fs_remote(remote: &str) -> bool {
    if remote.contains("://") {
        return false;
    }
    if let Some(colon) = remote.find(':') {
        let first_slash = remote.find('/');
        if first_slash.is_none_or(|slash| colon < slash) {
            return false;
        }
    }
    !Path::new(remote).is_absolute()
}

#[cfg(test)]
mod tests {
    use std::error::Error as StdError;
    use std::path::Path;

    use super::*;
    use crate::config::Source;
    use crate::source::{
        GitBackend, MirrorKey, NormalizedUrl, ResolvedSource, SnapshotId, SourceDirectoryEntry,
        SourceEntry, SourceEntryKind, SourceEntryMeta, SourceIdentity, SourceInventory,
        SourceTimestamp, mirror_path,
    };

    enum ManifestRead {
        Bytes(Vec<u8>),
        Absent,
        BackendFailure,
    }

    struct ManifestBackend {
        read: ManifestRead,
        fail_fetch: bool,
    }

    impl SourceStore for ManifestBackend {
        fn resolve(
            &self,
            request: &ResolveRequest,
            policy: ResolvePolicy,
        ) -> super::super::Result<ResolvedSource> {
            if self.fail_fetch && policy == ResolvePolicy::Refresh {
                Err(SourceError::Source("backend sentinel".to_owned()))
            } else {
                let commit = match &request.revision {
                    RevisionSpec::Commit(commit) => commit.clone(),
                    _ => "a".repeat(40).parse().expect("fixture commit is valid"),
                };
                let url = match &request.location {
                    SourceLocation::Git { url } | SourceLocation::Url { url } => url,
                    SourceLocation::Worktree { .. } | SourceLocation::Build { .. } => {
                        unreachable!("manifest tests use only Git sources")
                    }
                };
                let normalized = NormalizedUrl::parse(url);
                Ok(ResolvedSource {
                    name: request.name.clone(),
                    snapshot: SnapshotId::Git {
                        mirror: MirrorKey::from_url(&normalized),
                        commit: commit.clone(),
                    },
                    revision: ResolvedRevision::Commit(commit),
                    authored_at: SourceTimestamp::from_unix_seconds(0),
                    normalized_location: SourceIdentity::Git(normalized),
                })
            }
        }

        fn inventory(
            &self,
            _snapshot: &SnapshotId,
            _root: Option<&SourcePath>,
        ) -> super::super::Result<SourceInventory> {
            Ok(SourceInventory::default())
        }

        fn read(
            &self,
            snapshot: &SnapshotId,
            path: &SourcePath,
        ) -> super::super::Result<SourceEntry> {
            match &self.read {
                ManifestRead::Bytes(bytes) => Ok(SourceEntry {
                    meta: SourceEntryMeta {
                        path: path.clone(),
                        kind: SourceEntryKind::File,
                    },
                    bytes: bytes.clone(),
                }),
                ManifestRead::Absent => Err(SourceError::FileAbsent {
                    source_name: "dep".to_owned(),
                    commit: snapshot.commit().to_string(),
                    path: Path::new(path.as_str()).to_path_buf(),
                }),
                ManifestRead::BackendFailure => {
                    Err(SourceError::Source("backend sentinel".to_owned()))
                }
            }
        }

        fn list_directory(
            &self,
            _snapshot: &SnapshotId,
            _path: Option<&SourcePath>,
        ) -> super::super::Result<Vec<SourceDirectoryEntry>> {
            Ok(Vec::new())
        }
    }

    fn parsed_git_source(remote: &str) -> ParsedSource {
        let raw: Source = toml::from_str(&format!("git = {remote:?}\ntransitive = true\n"))
            .expect("source DTO parses");
        ParsedSource::parse("dep", &raw).expect("source parses")
    }

    fn assert_source_error_type<E>(error: &E)
    where
        E: StdError + 'static,
    {
        assert_eq!(
            std::any::type_name::<E>(),
            std::any::type_name::<SourceError>(),
            "source::transitive fallible boundaries must return the source-local SourceError"
        );
        assert!(
            (error as &(dyn StdError + 'static)).is::<SourceError>(),
            "the concrete boundary error must remain downcastable to SourceError"
        );
    }

    fn concrete_source_error<E>(error: &E) -> &SourceError
    where
        E: StdError + 'static,
    {
        (error as &(dyn StdError + 'static))
            .downcast_ref::<SourceError>()
            .expect("the boundary error must be the concrete source-local SourceError")
    }

    fn chain_has_source_error<E, F>(error: &E, predicate: F) -> bool
    where
        E: StdError + 'static,
        F: Fn(&SourceError) -> bool,
    {
        let mut current: Option<&(dyn StdError + 'static)> = Some(error);
        while let Some(item) = current {
            if item.downcast_ref::<SourceError>().is_some_and(&predicate) {
                return true;
            }
            current = item.source();
        }
        false
    }

    fn chain_has_error<E, T>(error: &E) -> bool
    where
        E: StdError + 'static,
        T: StdError + 'static,
    {
        let mut current: Option<&(dyn StdError + 'static)> = Some(error);
        while let Some(item) = current {
            if item.is::<T>() {
                return true;
            }
            current = item.source();
        }
        false
    }

    fn pinned_manifest(
        read: ManifestRead,
    ) -> std::result::Result<(ManifestPin, TransitiveManifest), impl StdError> {
        let backend = ManifestBackend {
            read,
            fail_fetch: false,
        };
        let remote = "https://example.test/dep.git";
        acquire_dependency_manifest(
            &backend,
            &SourceName::trusted("dep"),
            &parsed_git_source(remote),
            remote,
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            ResolvePolicy::CachedOnly,
        )
    }

    #[test]
    fn manifest_boundary_returns_structured_missing_error() {
        let error = pinned_manifest(ManifestRead::Absent)
            .expect_err("a dependency without phora.toml must fail");
        assert_source_error_type(&error);
        assert!(
            error
                .to_string()
                .contains("dependency at `https://example.test/dep.git` has no phora.toml"),
            "missing-manifest diagnostic changed: {error}"
        );
        assert!(
            chain_has_source_error(
                &error,
                |source| matches!(source, SourceError::FileAbsent { path, .. } if path == Path::new("phora.toml"))
            ),
            "mapping a missing manifest must retain the structured FileAbsent source in its chain: {error}"
        );
    }

    #[test]
    fn manifest_boundary_returns_structured_utf8_error() {
        let error = pinned_manifest(ManifestRead::Bytes(vec![0xff]))
            .expect_err("a non-UTF-8 dependency manifest must fail");
        assert_source_error_type(&error);
        assert!(
            error
                .to_string()
                .contains("phora.toml at `https://example.test/dep.git` is not utf-8"),
            "invalid-UTF-8 diagnostic changed: {error}"
        );
        assert!(
            chain_has_error::<_, std::string::FromUtf8Error>(&error),
            "invalid UTF-8 must remain available as a structured source: {error}"
        );
    }

    #[test]
    fn manifest_boundary_returns_structured_parse_error() {
        let error = pinned_manifest(ManifestRead::Bytes(b"version = [\n".to_vec()))
            .expect_err("an invalid dependency manifest must fail");
        assert_source_error_type(&error);
        let diagnostic = error.to_string();
        assert!(
            diagnostic.contains("config error") && diagnostic.contains("unclosed array"),
            "manifest-parse diagnostic changed: {diagnostic}"
        );
        assert!(
            chain_has_error::<_, toml::de::Error>(&error),
            "manifest parse failures must retain the structured TOML source error: {error}"
        );
    }

    #[test]
    fn manifest_boundary_preserves_backend_source_error_variant() {
        let error = pinned_manifest(ManifestRead::BackendFailure)
            .expect_err("a backend manifest-read failure must fail");
        assert_source_error_type(&error);
        assert!(
            chain_has_source_error(
                &error,
                |source| matches!(source, SourceError::Source(message) if message == "backend sentinel")
            ),
            "backend SourceError::Source must remain in the structured chain instead of being stringified: {error}"
        );

        let backend = ManifestBackend {
            read: ManifestRead::Bytes(b"version = 1\n".to_vec()),
            fail_fetch: true,
        };
        let remote = "https://example.test/dep.git";
        let fetch_error = acquire_dependency_manifest(
            &backend,
            &SourceName::trusted("dep"),
            &parsed_git_source(remote),
            remote,
            None,
            ResolvePolicy::Refresh,
        )
        .expect_err("a backend fetch failure must fail");
        assert_source_error_type(&fetch_error);
        assert!(
            chain_has_source_error(
                &fetch_error,
                |source| matches!(source, SourceError::Source(message) if message == "backend sentinel")
            ),
            "backend fetch variants must propagate without stringification: {fetch_error}"
        );
    }

    #[test]
    fn remote_boundary_returns_structured_source_error() {
        let raw: Source =
            toml::from_str("path = \"/etc\"\ntransitive = true\n").expect("path source DTO parses");
        let parsed = ParsedSource::parse("escape", &raw).expect("path source parses");
        let error = validate_dependency_remote("escape", &parsed, "/etc", 2)
            .expect_err("a transitive local path must fail");
        assert_source_error_type(&error);
        assert!(
            error
                .to_string()
                .contains("source `escape`: transitive remote not allowed"),
            "remote-confinement diagnostic changed: {error}"
        );
    }

    #[test]
    fn source_failure_categories_use_distinct_error_variants() {
        let missing = pinned_manifest(ManifestRead::Absent)
            .expect_err("a missing dependency manifest must fail");
        let utf8 = pinned_manifest(ManifestRead::Bytes(vec![0xff]))
            .expect_err("a non-UTF-8 dependency manifest must fail");
        let parse = pinned_manifest(ManifestRead::Bytes(b"version = [\n".to_vec()))
            .expect_err("an invalid dependency manifest must fail");
        let raw: Source =
            toml::from_str("path = \"/etc\"\ntransitive = true\n").expect("path DTO parses");
        let parsed = ParsedSource::parse("escape", &raw).expect("path source parses");
        let remote = validate_dependency_remote("escape", &parsed, "/etc", 2)
            .expect_err("a transitive local path must fail");

        let categories = [
            (
                "missing manifest",
                std::mem::discriminant(concrete_source_error(&missing)),
            ),
            (
                "invalid UTF-8",
                std::mem::discriminant(concrete_source_error(&utf8)),
            ),
            (
                "manifest parse",
                std::mem::discriminant(concrete_source_error(&parse)),
            ),
            (
                "remote confinement",
                std::mem::discriminant(concrete_source_error(&remote)),
            ),
        ];
        for (index, (left_name, left)) in categories.iter().enumerate() {
            for (right_name, right) in &categories[index + 1..] {
                assert_ne!(
                    left, right,
                    "{left_name} and {right_name} must have distinct SourceError variant classes; a generic string variant is not structured ownership"
                );
            }
        }
    }

    fn git(cwd: &Path, args: &[&str]) {
        crate::sync::state::locking::assert_git_sandboxed(cwd);
        let _serial = crate::sync::state::locking::guard_git_fork();
        let output = crate::sync::state::locking::fixture_git()
            .current_dir(cwd)
            .args(args)
            .env("GIT_AUTHOR_DATE", "@1700000000 +0000")
            .env("GIT_COMMITTER_DATE", "@1800000000 +0000")
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn manifest_boundary_reads_only_phora_toml_and_ignores_dep_lock() {
        let src = tempfile::TempDir::new().expect("source repo");
        git(src.path(), &["init", "-b", "main", "."]);
        git(src.path(), &["config", "user.email", "t@example.com"]);
        git(src.path(), &["config", "user.name", "T"]);
        std::fs::write(
            src.path().join("phora.toml"),
            b"version = 1\n\n[sources.nvim]\ngit = \"https://github.com/dep/nvim.git\"\n",
        )
        .expect("write manifest");
        std::fs::write(
            src.path().join("phora.lock"),
            b"version = 2\n\n[[trusted_hooks]]\npreimage = \"blake3:evil\"\n",
        )
        .expect("write dep lock");
        git(src.path(), &["add", "-A"]);
        git(src.path(), &["commit", "-m", "dep with self-trusting lock"]);

        let mirror_root = tempfile::TempDir::new().expect("mirror root");
        let remote = src.path().to_string_lossy().into_owned();
        let mirror = mirror_path(mirror_root.path(), &remote);
        std::fs::create_dir_all(mirror.parent().expect("mirror parent"))
            .expect("create mirror parent");
        git(
            mirror_root.path(),
            &[
                "clone",
                "--mirror",
                &remote,
                mirror.to_str().expect("mirror path"),
            ],
        );
        let commit_output = {
            let _serial = crate::sync::state::locking::guard_git_fork();
            crate::sync::state::locking::fixture_git()
                .args([
                    "-C",
                    mirror.to_str().expect("mirror path"),
                    "rev-parse",
                    "HEAD",
                ])
                .output()
                .expect("resolve mirror head")
        };
        assert!(commit_output.status.success(), "resolve mirror head");
        let commit = String::from_utf8(commit_output.stdout)
            .expect("commit is UTF-8")
            .trim()
            .to_owned();
        let backend = GitBackend::new(mirror_root.path().to_path_buf());
        let (_, manifest) = acquire_dependency_manifest(
            &backend,
            &SourceName::trusted("dep"),
            &parsed_git_source(&remote),
            &remote,
            Some(&commit),
            ResolvePolicy::CachedOnly,
        )
        .expect("source boundary reads and parses only phora.toml");
        assert!(manifest.sources.contains_key("nvim"));
        assert!(
            !format!("{manifest:?}").contains("blake3:evil"),
            "a dep-shipped lock must be unreachable from manifest acquisition"
        );
    }
}
