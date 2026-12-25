#![cfg(unix)]

use std::str::FromStr as _;

use phora::source::{
    GitBackend, RefreshPlan, ResolvePolicy, ResolveRequest, ResolvedRevision, RevisionSpec,
    SourceError, SourceLocation, SourceName, SourceStore, Unmatched, VersionRange,
};
use tempfile::TempDir;

mod common;

struct Fixture {
    remote: TempDir,
    _cache: TempDir,
    backend: GitBackend,
}

fn range(declared: &str) -> VersionRange {
    declared.parse().expect("valid range")
}

impl Fixture {
    fn new(releases: &[&str]) -> Self {
        let remote = tempfile::tempdir().expect("remote");
        let cache = tempfile::tempdir().expect("cache");
        common::run_git(remote.path(), &["init", "-q", "-b", "main", "--template="]);
        let backend = GitBackend::new(cache.path().join("git"));
        let fixture = Self {
            remote,
            _cache: cache,
            backend,
        };
        for tag in releases {
            fixture.commit(tag);
            fixture.git(&["tag", "-am", tag, tag]);
        }
        fixture
    }

    fn git(&self, args: &[&str]) {
        common::run_git(self.remote.path(), args);
    }

    fn commit(&self, message: &str) {
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    fn commit_of(&self, revision: &str) -> String {
        let output = common::fixture_git()
            .current_dir(self.remote.path())
            .args(["rev-parse", &format!("{revision}^{{commit}}")])
            .output()
            .expect("rev-parse");
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .expect("utf-8")
            .trim()
            .to_owned()
    }

    fn location(&self) -> SourceLocation {
        SourceLocation::Git {
            url: self.remote.path().display().to_string(),
        }
    }

    fn resolve(
        &self,
        declared: &str,
        policy: ResolvePolicy,
    ) -> Result<(String, String), SourceError> {
        let resolved = self.backend.resolve(
            &ResolveRequest {
                name: SourceName::from_str("loqui").expect("valid name"),
                location: self.location(),
                revision: RevisionSpec::Version(range(declared)),
            },
            policy,
        )?;
        match resolved.revision {
            ResolvedRevision::Version { tag, commit } => {
                assert_eq!(commit.as_str(), resolved.snapshot.commit().as_str());
                Ok((tag, commit.to_string()))
            }
            other @ (ResolvedRevision::Commit(_) | ResolvedRevision::WorktreeHead(_)) => {
                panic!("a range resolves to a version, got {other:?}")
            }
        }
    }

    fn picks(&self, declared: &str, policy: ResolvePolicy, tag: &str) {
        assert_eq!(
            self.resolve(declared, policy).expect("the range resolves"),
            (tag.to_owned(), self.commit_of(tag))
        );
    }
}

#[test]
fn a_range_resolves_to_a_tag_and_the_commit_it_points_at() {
    let fixture = Fixture::new(&["v0.1.0", "v0.1.1", "v0.2.0"]);
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.1");
    fixture.picks("0.1", ResolvePolicy::CachedOnly, "v0.1.1");
    fixture.picks("*", ResolvePolicy::Refresh, "v0.2.0");
    fixture.picks("0.1", ResolvePolicy::CachedOnly, "v0.1.1");
}

#[test]
fn a_cached_range_needs_an_earlier_refresh_of_that_range() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture
        .resolve("0.1", ResolvePolicy::CachedOnly)
        .expect_err("nothing is cached yet");
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.0");
    fixture
        .resolve(">=0.1", ResolvePolicy::CachedOnly)
        .expect_err("no refresh has picked a tag for `>=0.1`");
}

#[test]
fn a_refresh_follows_new_moved_and_deleted_tags() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.0");

    fixture.commit("release");
    fixture.git(&["tag", "-am", "v0.1.1", "v0.1.1"]);
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.1");

    fixture.commit("again");
    fixture.git(&["tag", "-fam", "v0.1.1", "v0.1.1"]);
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.1");

    fixture.git(&["tag", "-d", "v0.1.1"]);
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.0");
}

#[test]
fn an_unmatched_range_leaves_the_mirror_as_it_was() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.0");
    let error = fixture
        .resolve("0.2", ResolvePolicy::Refresh)
        .expect_err("no release matches");
    match error {
        SourceError::NoMatchingVersion {
            source_name,
            range: declared,
            reason,
        } => {
            assert_eq!(source_name, "loqui");
            assert_eq!(declared, range("0.2"));
            assert_eq!(
                *reason,
                Unmatched::OutOfRange {
                    newest: "v0.1.0".to_owned()
                }
            );
        }
        other => panic!("expected an unmatched range, got {other}"),
    }
    fixture.picks("0.1", ResolvePolicy::CachedOnly, "v0.1.0");
}

#[test]
fn one_planned_refresh_covers_every_range_of_a_mirror() {
    for history in [false, true] {
        let fixture = Fixture::new(&["v0.1.0", "v0.2.0"]);
        fixture.backend.plan_refresh(&RefreshPlan {
            location: fixture.location(),
            revisions: ["0.1", "0.2", "0.3"]
                .map(|declared| RevisionSpec::Version(range(declared)))
                .to_vec(),
            history,
        });
        fixture.picks("0.1", ResolvePolicy::Refresh, "v0.1.0");
        fixture.picks("0.2", ResolvePolicy::CachedOnly, "v0.2.0");
        fixture
            .resolve("0.3", ResolvePolicy::CachedOnly)
            .expect_err("a planned range that matches nothing stays unpicked");
    }
}

#[test]
fn a_version_tag_and_a_branch_of_one_name_stay_apart() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.commit("later");
    fixture.git(&["branch", "v0.1.0"]);
    let tagged = fixture.commit_of("refs/tags/v0.1.0");
    assert_eq!(
        fixture
            .resolve("0.1", ResolvePolicy::Refresh)
            .expect("the range resolves"),
        ("v0.1.0".to_owned(), tagged)
    );
}

#[test]
fn a_range_reads_a_manifest_without_a_mirror() {
    let fixture = Fixture::new(&[]);
    for (tag, body) in [("v0.1.0", "# one\n"), ("v0.2.0", "# two\n")] {
        std::fs::write(fixture.remote.path().join("phora.toml"), body).expect("write manifest");
        fixture.git(&["add", "."]);
        fixture.commit(tag);
        fixture.git(&["tag", tag]);
    }
    let manifest = fixture
        .backend
        .fetch_root_manifest(
            &SourceName::from_str("loqui").expect("valid name"),
            &fixture.remote.path().display().to_string(),
            &phora::config::Refspec::Version(range("0.1")),
        )
        .expect("the manifest reads");
    assert_eq!(manifest, b"# one\n");
}
