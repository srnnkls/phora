//! The orphans sync reports agree with what `--prune` removes, including leaves a still-bound
//! binding no longer emits.
#![cfg(unix)]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

mod common;

use common::{run_git, run_phora, run_phora_ok};

type Key = (String, String, String);

const BASE: &str = "[targets.t]\npath = \"out\"\nlayout = \"flat\"\n\n\
                    [targets.t.sources.s]\ncollapse = false\n";

struct Project {
    _dir: tempfile::TempDir,
    root: PathBuf,
    source: PathBuf,
}

impl Project {
    /// A local source `s` offering `a.md`, `b.md` and `docs/c.md`.
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("project directory");
        let root = dir.path().join("proj");
        let source = dir.path().join("src");
        fs::create_dir_all(&root).expect("project root");
        fs::create_dir_all(source.join("docs")).expect("source tree");
        for (path, body) in [("a.md", "a\n"), ("b.md", "b\n"), ("docs/c.md", "c\n")] {
            fs::write(source.join(path), body).expect("source file");
        }
        run_git(&source, &["init", "-b", "main", "--template="]);
        run_git(&source, &["add", "-A"]);
        run_git(&source, &["commit", "-m", "fixture"]);
        Self {
            _dir: dir,
            root,
            source,
        }
    }

    fn configure(&self, source_extra: &str, targets: &str) {
        let config = format!(
            "version = 1\n\n[sources.s]\npath = \"{}\"\nbranch = \"main\"\n{source_extra}\n{targets}",
            self.source.display()
        );
        fs::write(self.root.join("phora.toml"), config).expect("config");
    }

    fn sync_ok(&self, args: &[&str]) -> Vec<Value> {
        let mut full = vec!["sync", "--json"];
        full.extend_from_slice(args);
        let output = run_phora(&self.root, &full);
        assert!(
            output.status.success(),
            "phora {full:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).expect("NDJSON record"))
            .collect()
    }

    fn listed_orphans(&self) -> BTreeSet<Key> {
        let output = run_phora(&self.root, &["list", "--orphans"]);
        assert!(output.status.success(), "list --orphans failed");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let row = line.strip_prefix("  ")?;
                let (key, rest) = row.split_once("  ")?;
                let target = rest.split("[was ").nth(1)?.split(']').next()?;
                let (source, artifact) = key.split_once('/')?;
                Some((target.to_owned(), source.to_owned(), artifact.to_owned()))
            })
            .collect()
    }
}

fn orphan_warning_count(records: &[Value]) -> usize {
    records
        .iter()
        .filter(|record| record["type"] == "warning" && record["kind"] == "orphaned_records")
        .map(|record| {
            record["message"]
                .as_str()
                .and_then(|message| message.split_whitespace().next())
                .and_then(|count| count.parse::<usize>().ok())
                .expect("the orphan warning leads with its count")
        })
        .sum()
}

fn pruned(records: &[Value]) -> BTreeSet<Key> {
    records
        .iter()
        .filter(|record| {
            record["type"] == "artifact_applied"
                && record["change"] == "removed"
                && record["reason"] == "pruned"
        })
        .map(|record| {
            let field = |name: &str| record[name].as_str().expect("string field").to_owned();
            (field("target"), field("source"), field("artifact"))
        })
        .collect()
}

struct Change {
    name: &'static str,
    before: (&'static str, String),
    after: (&'static str, String),
}

fn changes() -> Vec<Change> {
    let take = |entries: &str| format!("{BASE}take = [{entries}]\n");
    vec![
        Change {
            name: "removed target",
            before: (
                "",
                format!(
                    "{}\n[targets.u]\npath = \"u\"\nsources = [\"s\"]\n",
                    take("\"a.md\"")
                ),
            ),
            after: ("", take("\"a.md\"")),
        },
        Change {
            name: "removed binding",
            before: ("", take("\"a.md\"")),
            after: ("", "[targets.t]\npath = \"out\"\nsources = []\n".to_owned()),
        },
        Change {
            name: "changed rename",
            before: ("", take("{ \"a.md\" = \"x.md\" }, \"b.md\"")),
            after: ("", take("{ \"a.md\" = \"y.md\" }, \"b.md\"")),
        },
        Change {
            name: "narrowed include",
            before: ("include = [\"a.md\", \"docs\"]", BASE.to_owned()),
            after: ("include = [\"a.md\"]", BASE.to_owned()),
        },
    ]
}

#[test]
fn every_record_a_prune_removes_is_an_orphan_a_plain_sync_reports() {
    for change in changes() {
        let project = Project::new();
        project.configure(change.before.0, &change.before.1);
        project.sync_ok(&[]);
        project.configure(change.after.0, &change.after.1);

        let plain = project.sync_ok(&[]);
        let listed = project.listed_orphans();
        let removed = pruned(&project.sync_ok(&["--prune"]));

        assert!(
            !removed.is_empty(),
            "{}: the fixture must leave something to prune",
            change.name
        );
        assert!(
            removed.is_subset(&listed),
            "{}: pruned {removed:?} but list --orphans showed {listed:?}",
            change.name
        );
        assert_eq!(
            orphan_warning_count(&plain),
            listed.len(),
            "{}: the plain sync warning counts every listed orphan",
            change.name
        );
    }
}

#[test]
fn the_json_orphan_warning_counts_deselected_artifacts() {
    let project = Project::new();
    project.configure("", &format!("{BASE}take = [\"a.md\", \"b.md\"]\n"));
    project.sync_ok(&[]);
    project.configure("", &format!("{BASE}take = [\"a.md\"]\n"));

    assert_eq!(orphan_warning_count(&project.sync_ok(&[])), 1);
}

#[test]
fn a_prune_reports_no_orphans_once_it_removed_them_all() {
    let project = Project::new();
    project.configure("", &format!("{BASE}take = [\"a.md\", \"b.md\"]\n"));
    project.sync_ok(&[]);
    project.configure("", &format!("{BASE}take = [\"a.md\"]\n"));

    assert_eq!(orphan_warning_count(&project.sync_ok(&["--prune"])), 0);
    assert!(!project.root.join("out/b.md").exists());
}

#[test]
fn a_prune_releases_leaves_a_take_moved_under_another_targets_collapsed_link() {
    let project = Project::new();
    let link = "deploy = \"link\"\n";
    project.configure(link, &format!("{BASE}take = [\"a.md\", \"docs/\"]\n"));
    project.sync_ok(&[]);
    project.configure(
        link,
        &format!(
            "{BASE}take = [\"a.md\"]\n\n[targets.d]\npath = \"out\"\n\n\
             [targets.d.sources.s]\ncollapse = true\ntake = [\"docs/\"]\n"
        ),
    );
    project.sync_ok(&["--force"]);
    assert!(
        fs::symlink_metadata(project.root.join("out/docs"))
            .expect("collapsed docs")
            .file_type()
            .is_symlink(),
        "the fixture must collapse docs/ into a symlink"
    );

    let records = project.sync_ok(&["--prune"]);

    let refused: Vec<&Value> = records
        .iter()
        .filter(|record| record["type"] == "warning" && record["kind"] == "prune_refused")
        .collect();
    assert!(refused.is_empty(), "prune refused {refused:?}");
    assert!(project.source.join("docs/c.md").exists());
    assert_eq!(orphan_warning_count(&project.sync_ok(&["--prune"])), 0);
}

#[test]
fn a_scoped_prune_keeps_reporting_orphans_outside_its_scope() {
    let project = Project::new();
    let other = project.root.join("other");
    fs::create_dir_all(&other).expect("second source tree");
    fs::write(other.join("o.md"), "o\n").expect("second source file");
    run_git(&other, &["init", "-b", "main", "--template="]);
    run_git(&other, &["add", "-A"]);
    run_git(&other, &["commit", "-m", "fixture"]);
    let with_other = |take: &str| {
        format!(
            "{BASE}take = [{take}]\n\n[sources.o]\npath = \"{}\"\nbranch = \"main\"\n\n\
             [targets.t.sources.o]\n",
            other.display()
        )
    };
    project.configure("", &with_other("\"a.md\", \"b.md\""));
    project.sync_ok(&[]);
    project.configure("", &with_other("\"a.md\""));

    let stderr = run_phora_ok(&project.root, &["source", "rm", "o"]);

    assert!(
        stderr.contains("1 orphaned record(s)"),
        "the deselected b.md lies outside the `o` scope and stays reported:\n{stderr}"
    );
    assert!(project.root.join("out/b.md").exists());
    assert!(!project.root.join("out/o.md").exists());
}

#[test]
fn list_orphans_without_the_pinned_commit_reports_binding_orphans_and_warns() {
    let project = Project::new();
    project.configure(
        "",
        &format!(
            "{BASE}take = [\"a.md\", \"b.md\"]\n\n[targets.u]\npath = \"u\"\nsources = [\"s\"]\n"
        ),
    );
    project.sync_ok(&[]);
    project.configure("", &format!("{BASE}take = [\"a.md\"]\n"));
    fs::remove_dir_all(project.root.join("cache")).expect("drop the cache");

    let output = run_phora(&project.root, &["list", "--orphans"]);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "list --orphans failed:\n{stderr}");
    assert!(
        stderr.contains("source `s`") && stderr.contains("run `phora sync`"),
        "names the unchecked source and the fix:\n{stderr}"
    );
    let listed = project.listed_orphans();
    assert!(
        listed.iter().any(|(target, ..)| target == "u"),
        "the removed target's records still list: {listed:?}"
    );
    assert!(
        listed.iter().all(|(target, ..)| target != "t"),
        "nothing of the unchecked binding is judged: {listed:?}"
    );
}
