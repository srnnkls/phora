//! A record's stored proof is consulted before sync replaces or removes what sits at its path:
//! content phora did not deploy survives every run without `--force`.
#![cfg(unix)]

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::Value;

mod common;

use common::{run_git, run_phora};

const TARGET: &str = "[targets.t]\npath = \"out\"\n";
const LINK: &str = "deploy = \"link\"\n";
const PER_LEAF: &str = "collapse = false\n";

struct Project {
    _dir: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
    source: PathBuf,
}

impl Project {
    /// A local source `s` holding `files`, committed on `main`.
    fn new(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().expect("project directory");
        let base = dir.path().canonicalize().expect("canonical base");
        let root = base.join("proj");
        let source = base.join("src");
        fs::create_dir_all(&root).expect("project root");
        for (path, body) in files {
            let file = source.join(path);
            fs::create_dir_all(file.parent().expect("source parent")).expect("source tree");
            fs::write(file, body).expect("source file");
        }
        run_git(&source, &["init", "-b", "main", "--template="]);
        run_git(&source, &["add", "-A"]);
        run_git(&source, &["commit", "-m", "fixture"]);
        Self {
            _dir: dir,
            base,
            root,
            source,
        }
    }

    fn skills() -> Self {
        Self::new(&[
            ("skills/keep/SKILL.md", "k\n"),
            ("skills/keep/notes.md", "n\n"),
            ("skills/other/x.md", "x\n"),
        ])
    }

    fn tool() -> Self {
        Self::new(&[("a.md", "a\n"), ("tool/f.txt", "f\n")])
    }

    fn configure_at(&self, source: &Path, source_extra: &str, targets: &str) {
        let config = format!(
            "version = 1\n\n[sources.s]\npath = \"{}\"\nbranch = \"main\"\n{source_extra}\n{targets}",
            source.display()
        );
        fs::write(self.root.join("phora.toml"), config).expect("config");
    }

    fn configure(&self, source_extra: &str, targets: &str) {
        self.configure_at(&self.source, source_extra, targets);
    }

    /// Binds `s` to target `t` with `binding` as the binding table's body.
    fn bind(&self, source_extra: &str, binding: &str) {
        self.configure(
            source_extra,
            &format!("{TARGET}\n[targets.t.sources.s]\n{binding}"),
        );
    }

    fn run(&self, args: &[&str]) -> Vec<Value> {
        let output = run_phora(&self.root, args);
        assert!(
            output.status.success(),
            "phora {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    fn sync(&self, args: &[&str]) -> Vec<Value> {
        let mut full = vec!["sync", "--json", "--no-hooks"];
        full.extend_from_slice(args);
        self.run(&full)
    }

    fn out(&self, relative: &str) -> PathBuf {
        self.root.join("out").join(relative)
    }

    fn outside(&self, relative: &str) -> PathBuf {
        self.base.join(relative)
    }

    fn record_files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut pending = vec![self.root.join("state")];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path
                    .components()
                    .any(|part| part.as_os_str() == "artifacts")
                {
                    found.push(path);
                }
            }
        }
        found
    }

    /// Loses every record, then has `rebuild-registry` write them again from disk.
    fn rebuild_records(&self) {
        for record in self.record_files() {
            fs::remove_file(record).expect("lose record");
        }
        self.run(&["rebuild-registry"]);
    }

    fn eject(&self, artifact: &str) {
        self.run(&["eject", artifact, "--source", "s", "--target", "t"]);
    }

    /// The artifacts target `t` holds ejection entries for.
    fn ejected(&self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut pending = vec![self.root.join("state")];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.file_name().is_some_and(|name| name == "meta.toml") {
                    let meta: toml::Table = read(&path).parse().expect("target meta");
                    let entries = meta.get("ejected").and_then(toml::Value::as_array);
                    for entry in entries.into_iter().flatten() {
                        found.insert(entry["artifact"].as_str().expect("artifact").to_owned());
                    }
                }
            }
        }
        found
    }

    /// Rewrites every record as one written before records carried `field`.
    fn strip_field(&self, field: &str) {
        let assignment = format!("{field} = ");
        for record in self.record_files() {
            let body = fs::read_to_string(&record).expect("record");
            let stripped: String = body
                .split_inclusive('\n')
                .filter(|line| !line.starts_with(&assignment))
                .collect();
            fs::write(&record, stripped).expect("legacy record");
        }
    }
}

fn artifacts(records: &[Value], kind: &str, field: &str, value: &str) -> BTreeSet<String> {
    records
        .iter()
        .filter(|record| record["type"] == kind && record[field] == value)
        .map(|record| {
            record["artifact"]
                .as_str()
                .expect("artifact name")
                .to_owned()
        })
        .collect()
}

fn applied(records: &[Value], change: &str) -> BTreeSet<String> {
    artifacts(records, "artifact_applied", "change", change)
}

fn conflicts(records: &[Value]) -> BTreeSet<String> {
    artifacts(records, "artifact_skipped", "reason", "conflict")
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

fn is_real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn relink(link: &Path, target: &Path) {
    fs::remove_file(link).expect("remove link");
    symlink(target, link).expect("re-point link");
}

#[test]
fn a_directory_that_replaced_managed_links_survives_a_sync() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("tool")).expect("remove dir link");
    fs::remove_file(project.out("a.md")).expect("remove file link");
    fs::create_dir(project.out("tool")).expect("user directory");
    fs::write(project.out("tool/mine.md"), "mine\n").expect("user file");
    fs::write(project.out("a.md"), "mine\n").expect("user file");

    let records = project.sync(&[]);

    assert_eq!(read(&project.out("tool/mine.md")), "mine\n");
    assert_eq!(read(&project.out("a.md")), "mine\n");
    assert_eq!(conflicts(&records), names(&["a.md", "tool"]));

    let forced = project.sync(&["--force"]);

    assert_eq!(applied(&forced, "overwritten"), names(&["a.md", "tool"]));
    assert!(is_symlink(&project.out("tool")));
    assert!(is_symlink(&project.out("a.md")));
}

#[test]
fn a_repointed_link_is_a_conflict_while_the_source_still_links() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let elsewhere = project.outside("elsewhere");
    fs::create_dir(&elsewhere).expect("user directory");
    relink(&project.out("tool"), &elsewhere);

    let records = project.sync(&[]);

    assert_eq!(fs::read_link(project.out("tool")).expect("link"), elsewhere);
    assert_eq!(conflicts(&records), names(&["tool"]));

    project.sync(&["--force"]);

    assert_eq!(
        fs::read_link(project.out("tool")).expect("link"),
        project.source.join("tool")
    );
}

#[test]
fn a_link_repointed_at_nothing_survives_a_sync() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let nowhere = project.outside("nowhere");
    relink(&project.out("tool"), &nowhere);

    let records = project.sync(&[]);

    assert_eq!(fs::read_link(project.out("tool")).expect("link"), nowhere);
    assert_eq!(conflicts(&records), names(&["tool"]));
}

#[test]
fn a_repointed_link_survives_the_switch_to_copy() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let elsewhere = project.outside("elsewhere");
    fs::create_dir(&elsewhere).expect("user directory");
    relink(&project.out("tool"), &elsewhere);
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));

    let records = project.sync(&[]);

    assert_eq!(fs::read_link(project.out("tool")).expect("link"), elsewhere);
    assert_eq!(conflicts(&records), names(&["tool"]));
    assert!(
        is_regular_file(&project.out("a.md")),
        "the untouched link becomes a copy"
    );
}

#[test]
fn a_directory_that_replaced_a_link_is_a_conflict_after_the_switch_to_copy() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("tool")).expect("remove dir link");
    fs::create_dir(project.out("tool")).expect("user directory");
    fs::write(project.out("tool/mine.md"), "mine\n").expect("user file");
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));

    let records = project.sync(&[]);

    assert_eq!(read(&project.out("tool/mine.md")), "mine\n");
    assert_eq!(conflicts(&records), names(&["tool"]));

    project.sync(&["--force"]);

    assert_eq!(read(&project.out("tool/f.txt")), "f\n");
    assert!(is_regular_file(&project.out("tool/f.txt")));
}

#[test]
fn a_link_follows_its_source_to_a_new_path() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let moved = project.outside("moved");
    fs::create_dir(&moved).expect("new source root");
    run_git(
        &project.base,
        &[
            "clone",
            "--quiet",
            project.source.to_str().expect("source path"),
            moved.to_str().expect("moved path"),
        ],
    );
    project.configure_at(&moved, LINK, &format!("{TARGET}sources = [\"s\"]\n"));

    let records = project.sync(&[]);

    assert_eq!(applied(&records, "updated"), names(&["a.md", "tool"]));
    assert_eq!(
        fs::read_link(project.out("tool")).expect("link"),
        moved.join("tool")
    );
}

#[test]
fn a_link_recorded_without_its_target_is_compared_with_the_source() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.strip_field("link_target");
    let respelled = project.root.join("../src/tool");
    relink(&project.out("tool"), &respelled);

    let same_place = project.sync(&[]);

    assert!(conflicts(&same_place).is_empty(), "{same_place:?}");
    assert_eq!(fs::read_link(project.out("tool")).expect("link"), respelled);

    let elsewhere = project.outside("elsewhere");
    fs::create_dir(&elsewhere).expect("user directory");
    relink(&project.out("tool"), &elsewhere);

    let repointed = project.sync(&[]);

    assert_eq!(conflicts(&repointed), names(&["tool"]));
    assert_eq!(fs::read_link(project.out("tool")).expect("link"), elsewhere);
}

#[test]
fn leaves_replacing_a_collapsed_link_never_write_into_the_source() {
    let project = Project::skills();
    project.bind(LINK, "");
    project.sync(&[]);
    assert!(is_symlink(&project.out("skills")));
    project.bind(LINK, PER_LEAF);

    project.sync(&[]);

    for leaf in [
        "skills/keep/SKILL.md",
        "skills/keep/notes.md",
        "skills/other/x.md",
    ] {
        assert!(
            is_regular_file(&project.source.join(leaf)),
            "the source keeps {leaf} as a regular file"
        );
        assert_eq!(
            fs::read_link(project.out(leaf)).expect("leaf link"),
            project.source.join(leaf)
        );
    }
    assert!(is_real_directory(&project.out("skills")));
}

#[test]
fn a_collapsed_copy_edited_locally_survives_the_change_to_leaves() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    fs::write(project.out("skills/keep/SKILL.md"), "mine\n").expect("local edit");
    project.bind("", PER_LEAF);

    let records = project.sync(&[]);

    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "mine\n");
    assert_eq!(conflicts(&records), names(&["skills/keep/SKILL.md"]));
    assert_eq!(
        applied(&records, "updated"),
        names(&["skills/keep/notes.md", "skills/other/x.md"])
    );

    project.sync(&["--force"]);

    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "k\n");
}

#[test]
fn a_leaf_edited_locally_survives_the_change_to_a_collapsed_copy() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    fs::write(project.out("skills/keep/SKILL.md"), "mine\n").expect("local edit");
    project.bind("", "");

    let records = project.sync(&[]);

    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "mine\n");
    assert_eq!(conflicts(&records), names(&["skills"]));
}

#[test]
fn files_no_record_lists_survive_the_change_to_a_collapsed_copy() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    fs::write(project.out("skills/mine.txt"), "mine\n").expect("user file");
    fs::write(project.out("skills/keep/user.md"), "user\n").expect("user file");
    project.bind("", "");

    let records = project.sync(&[]);

    assert_eq!(read(&project.out("skills/mine.txt")), "mine\n");
    assert_eq!(read(&project.out("skills/keep/user.md")), "user\n");
    assert_eq!(conflicts(&records), names(&["skills"]));
}

#[test]
fn files_no_record_lists_survive_the_change_to_a_collapsed_link() {
    let project = Project::skills();
    project.bind(LINK, PER_LEAF);
    project.sync(&[]);
    fs::write(project.out("skills/mine.txt"), "mine\n").expect("user file");
    project.bind(LINK, "");

    let records = project.sync(&[]);

    assert_eq!(read(&project.out("skills/mine.txt")), "mine\n");
    assert_eq!(conflicts(&records), names(&["skills"]));
}

#[test]
fn an_unchanged_copy_changes_shape_in_both_directions() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    project.bind("", PER_LEAF);

    let split = project.sync(&[]);

    assert_eq!(
        applied(&split, "updated"),
        names(&[
            "skills/keep/SKILL.md",
            "skills/keep/notes.md",
            "skills/other/x.md"
        ])
    );
    project.sync(&["--prune"]);
    project.bind("", "");

    let collapsed = project.sync(&[]);

    assert_eq!(applied(&collapsed, "updated"), names(&["skills"]));
    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "k\n");
}

#[test]
fn unchanged_links_change_shape_in_both_directions() {
    let project = Project::skills();
    project.bind(LINK, "");
    project.sync(&[]);
    project.bind(LINK, PER_LEAF);

    let split = project.sync(&[]);

    assert_eq!(
        applied(&split, "updated"),
        names(&[
            "skills/keep/SKILL.md",
            "skills/keep/notes.md",
            "skills/other/x.md"
        ])
    );
    project.sync(&["--prune"]);
    project.bind(LINK, "");

    let collapsed = project.sync(&[]);

    assert_eq!(applied(&collapsed, "updated"), names(&["skills"]));
    assert_eq!(
        fs::read_link(project.out("skills")).expect("collapsed link"),
        project.source.join("skills")
    );
    assert!(is_regular_file(
        &project.source.join("skills/keep/SKILL.md")
    ));
}

#[test]
fn links_change_shape_back_and_forth_without_a_prune_between() {
    let project = Project::skills();
    project.bind(LINK, "");
    project.sync(&[]);

    for _ in 0..2 {
        project.bind(LINK, PER_LEAF);
        let split = project.sync(&[]);
        assert!(conflicts(&split).is_empty(), "split: {split:?}");
        assert!(is_real_directory(&project.out("skills")));
        assert!(is_symlink(&project.out("skills/keep/SKILL.md")));

        project.bind(LINK, "");
        let collapsed = project.sync(&[]);
        assert!(conflicts(&collapsed).is_empty(), "collapsed: {collapsed:?}");
        assert!(is_symlink(&project.out("skills")));
    }
    assert!(is_regular_file(
        &project.source.join("skills/keep/SKILL.md")
    ));
}

#[test]
fn leaves_below_a_repointed_collapsed_link_wait_for_force() {
    let project = Project::skills();
    project.bind(LINK, "");
    project.sync(&[]);
    let elsewhere = project.outside("elsewhere");
    fs::create_dir_all(elsewhere.join("keep")).expect("user directory");
    fs::write(elsewhere.join("keep/SKILL.md"), "mine\n").expect("user file");
    relink(&project.out("skills"), &elsewhere);
    project.bind(LINK, PER_LEAF);

    let records = project.sync(&[]);

    assert_eq!(
        fs::read_link(project.out("skills")).expect("link"),
        elsewhere
    );
    assert_eq!(read(&elsewhere.join("keep/SKILL.md")), "mine\n");
    assert_eq!(
        conflicts(&records),
        names(&[
            "skills/keep/SKILL.md",
            "skills/keep/notes.md",
            "skills/other/x.md"
        ])
    );

    project.sync(&["--force"]);

    assert_eq!(read(&elsewhere.join("keep/SKILL.md")), "mine\n");
    assert!(is_real_directory(&project.out("skills")));
    assert_eq!(
        fs::read_link(project.out("skills/keep/SKILL.md")).expect("leaf link"),
        project.source.join("skills/keep/SKILL.md")
    );
}

fn history_project() -> Project {
    Project::new(&[("a.md", "a\n"), ("docs/c.md", "c\n")])
}

#[test]
fn an_edited_history_deployment_survives_a_prune_after_history_is_switched_off() {
    let project = history_project();
    project.bind("", "history = true\n");
    project.sync(&[]);
    fs::write(project.out("s/a.md"), "mine\n").expect("local edit");
    project.bind("", "");

    let records = project.sync(&["--prune"]);

    assert_eq!(read(&project.out("s/a.md")), "mine\n");
    assert!(applied(&records, "removed").is_empty());
    assert_eq!(project.record_files().len(), 1);

    project.sync(&["--prune", "--force"]);

    assert!(!project.out("s").exists());
    assert_eq!(read(&project.out("a.md")), "a\n");
}

#[test]
fn an_edited_history_deployment_survives_a_prune_under_the_by_source_layout() {
    let project = history_project();
    let by_source = format!("{TARGET}layout = \"by-source\"\n\n[targets.t.sources.s]\n");
    project.configure("", &format!("{by_source}history = true\n"));
    project.sync(&[]);
    fs::write(project.out("s/a.md"), "mine\n").expect("local edit");
    fs::write(project.out("s/untracked.txt"), "user\n").expect("user file");
    project.configure("", &by_source);

    let records = project.sync(&["--prune"]);

    assert_eq!(read(&project.out("s/a.md")), "mine\n");
    assert_eq!(read(&project.out("s/untracked.txt")), "user\n");
    assert!(project.out("s/.git").exists());
    assert!(applied(&records, "removed").is_empty());
    assert_eq!(project.record_files().len(), 1);
}

#[test]
fn an_edited_history_deployment_survives_a_prune_after_its_binding_is_removed() {
    let project = history_project();
    project.bind("", "history = true\n");
    project.sync(&[]);
    fs::write(project.out("s/a.md"), "mine\n").expect("local edit");
    project.configure("", &format!("{TARGET}sources = []\n"));

    let records = project.sync(&["--prune"]);

    assert_eq!(read(&project.out("s/a.md")), "mine\n");
    assert_eq!(conflicts(&records), names(&["s"]));
}

#[test]
fn an_unchanged_history_deployment_is_pruned_after_its_binding_is_removed() {
    let project = history_project();
    project.bind("", "history = true\n");
    project.sync(&[]);
    project.configure("", &format!("{TARGET}sources = []\n"));

    let records = project.sync(&["--prune"]);

    assert_eq!(applied(&records, "removed"), names(&["s"]));
    assert!(!project.out("s").exists());
}

#[test]
fn a_record_without_a_deploy_root_is_forgotten_and_its_files_stay() {
    let project = Project::new(&[("a.md", "a\n"), ("docs/c.md", "c\n")]);
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.strip_field("deploy_root");
    project.configure("", &format!("{TARGET}sources = []\n"));

    project.sync(&["--prune"]);

    assert_eq!(read(&project.out("a.md")), "a\n");
    assert_eq!(read(&project.out("docs/c.md")), "c\n");
    assert!(project.record_files().is_empty());
}

#[test]
fn a_file_dropped_upstream_stays_when_its_record_has_no_deploy_root() {
    let project = Project::new(&[("a.md", "a\n"), ("b.md", "b\n")]);
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.strip_field("deploy_root");
    run_git(&project.source, &["rm", "--quiet", "b.md"]);
    run_git(&project.source, &["commit", "--quiet", "-m", "drop b"]);

    project.run(&["update"]);

    assert_eq!(read(&project.out("b.md")), "b\n");
    assert_eq!(project.record_files().len(), 1);
}

fn warnings(records: &[Value], kind: &str) -> Vec<String> {
    records
        .iter()
        .filter(|record| record["type"] == "warning" && record["kind"] == kind)
        .map(|record| record["message"].as_str().expect("message").to_owned())
        .collect()
}

#[test]
fn forgetting_a_record_without_a_deploy_root_is_not_reported_as_a_removal() {
    let project = Project::new(&[("a.md", "a\n"), ("docs/c.md", "c\n")]);
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.strip_field("deploy_root");
    project.configure("", &format!("{TARGET}sources = []\n"));

    let records = project.sync(&["--prune"]);

    assert_eq!(applied(&records, "removed"), names(&[]));
    assert_eq!(warnings(&records, "orphan_record_path_unknown").len(), 2);
    assert!(warnings(&records, "orphaned_records").is_empty());
}

#[test]
fn a_prune_after_a_shape_change_reports_no_removal_for_files_that_stay() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    project.bind("", PER_LEAF);
    project.sync(&[]);

    let split = project.sync(&["--prune"]);

    assert_eq!(applied(&split, "removed"), names(&[]));
    assert_eq!(warnings(&split, "released_under_live").len(), 1);
    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "k\n");

    project.bind("", "");
    project.sync(&[]);

    let collapsed = project.sync(&["--prune"]);

    assert_eq!(applied(&collapsed, "removed"), names(&[]));
    assert_eq!(warnings(&collapsed, "released_under_live").len(), 3);
    assert!(warnings(&collapsed, "prune_kept_directory").is_empty());
    assert_eq!(read(&project.out("skills/other/x.md")), "x\n");
    assert!(warnings(&project.sync(&[]), "orphaned_records").is_empty());
}

#[test]
fn a_prune_that_keeps_an_edited_orphan_does_not_advise_another_prune() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.configure("", &format!("{TARGET}sources = []\n"));
    fs::write(project.out("a.md"), "mine\n").expect("local edit");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["tool"]));
    assert!(warnings(&pruned, "orphaned_records").is_empty());
    assert_eq!(warnings(&pruned, "orphans_kept_by_prune").len(), 1);
    assert_eq!(read(&project.out("a.md")), "mine\n");

    let plain = project.sync(&[]);

    assert_eq!(warnings(&plain, "orphaned_records").len(), 1);
    assert!(warnings(&plain, "orphans_kept_by_prune").is_empty());
}

#[test]
fn a_directory_a_kept_record_still_lists_is_not_reported_as_unmanaged() {
    let project = Project::skills();
    project.bind(
        "",
        &format!("{PER_LEAF}take = [\"skills/keep/SKILL.md\"]\n"),
    );
    project.sync(&[]);
    project.bind("", "");
    project.sync(&[]);
    project.configure("", &format!("{TARGET}sources = []\n"));
    fs::write(project.out("skills/keep/notes.md"), "mine\n").expect("local edit");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(
        applied(&pruned, "removed"),
        names(&["skills/keep/SKILL.md"])
    );
    assert_eq!(conflicts(&pruned), names(&["skills"]));
    assert!(warnings(&pruned, "prune_kept_directory").is_empty());
    assert_eq!(read(&project.out("skills/keep/notes.md")), "mine\n");
}

#[test]
fn an_ejection_ends_when_its_record_is_forgotten() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.eject("a.md");
    fs::write(project.out("a.md"), "mine\n").expect("local edit");
    project.configure("", &format!("{TARGET}sources = []\n"));

    project.sync(&["--prune"]);

    assert_eq!(read(&project.out("a.md")), "mine\n");
    assert_eq!(project.ejected(), names(&[]));

    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));

    let rebound = project.sync(&[]);

    assert_eq!(conflicts(&rebound), names(&["a.md"]));
    assert_eq!(read(&project.out("a.md")), "mine\n");
}

#[test]
fn an_ejection_outlives_its_record_while_the_artifact_is_still_bound() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    project.eject("skills");
    fs::write(project.out("skills/keep/SKILL.md"), "mine\n").expect("local edit");
    project.bind("", PER_LEAF);

    project.sync(&["--prune"]);

    assert!(project.record_files().is_empty());
    assert_eq!(project.ejected(), names(&["skills"]));

    project.sync(&["--force"]);

    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "mine\n");
}

#[test]
fn an_ejected_leaf_keeps_its_file_when_the_directory_record_above_is_pruned() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    project.bind("", PER_LEAF);
    project.sync(&[]);
    project.eject("skills/keep/SKILL.md");
    project.configure("", &format!("{TARGET}sources = []\n"));

    let pruned = project.sync(&["--prune"]);

    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "k\n");
    assert!(!applied(&pruned, "removed").contains("skills"));
    assert_eq!(project.ejected(), names(&[]));
}

#[test]
fn an_edited_file_under_a_renamed_target_is_a_modified_conflict() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::write(project.out("a.md"), "mine\n").expect("local edit");
    project.configure("", "[targets.t2]\npath = \"out\"\nsources = [\"s\"]\n");

    let renamed = project.sync(&[]);

    assert_eq!(conflicts(&renamed), names(&["a.md"]));
    assert_eq!(warnings(&renamed, "conflict_modified").len(), 1);
    assert!(warnings(&renamed, "conflict_foreign").is_empty());
    assert_eq!(read(&project.out("a.md")), "mine\n");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["a.md"]));
    assert_eq!(warnings(&pruned, "orphans_kept_by_prune").len(), 1);
    assert_eq!(read(&project.out("a.md")), "mine\n");

    let forced = project.sync(&["--force"]);

    assert_eq!(applied(&forced, "overwritten"), names(&["a.md"]));
    assert_eq!(read(&project.out("a.md")), "a\n");
    assert_eq!(project.record_files().len(), 2);
    assert!(warnings(&project.sync(&[]), "orphaned_records").is_empty());
}

#[test]
fn a_target_renamed_onto_a_symlink_to_its_old_path_takes_over_the_deployment() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    symlink("out", project.root.join("alias")).expect("alias of the target path");
    project.configure("", "[targets.t2]\npath = \"alias\"\nsources = [\"s\"]\n");

    let renamed = project.sync(&[]);

    assert_eq!(conflicts(&renamed), names(&[]));
    assert_eq!(applied(&renamed, "updated"), names(&["a.md", "tool"]));

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&[]));
    assert_eq!(read(&project.out("a.md")), "a\n");
    assert_eq!(read(&project.out("tool/f.txt")), "f\n");
    assert_eq!(project.record_files().len(), 2);
}

#[test]
fn a_rebuilt_record_does_not_authorise_a_removal() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.rebuild_records();
    project.configure("", &format!("{TARGET}sources = []\n"));

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["a.md", "tool"]));
    assert_eq!(read(&project.out("a.md")), "a\n");
    assert_eq!(read(&project.out("tool/f.txt")), "f\n");

    let forced = project.sync(&["--prune", "--force"]);

    assert_eq!(applied(&forced, "removed"), names(&["a.md", "tool"]));
    assert!(!project.out("a.md").exists());
}

#[test]
fn a_deploy_over_a_rebuilt_record_restores_its_authority() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.rebuild_records();
    fs::write(project.source.join("a.md"), "a2\n").expect("upstream edit");
    run_git(&project.source, &["commit", "--quiet", "-am", "edit a"]);
    project.run(&["update"]);
    project.configure("", &format!("{TARGET}sources = []\n"));

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["a.md", "tool"]));
    assert_eq!(conflicts(&pruned), names(&[]));
}

#[test]
fn a_rebuilt_link_record_does_not_authorise_replacing_the_link() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let mine = project.outside("mine.md");
    fs::write(&mine, "mine\n").expect("user file");
    relink(&project.out("a.md"), &mine);
    project.rebuild_records();

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["a.md"]));
    assert_eq!(fs::read_link(project.out("a.md")).expect("link"), mine);
}

#[test]
fn an_edited_selection_redeploys_a_collapsed_copy_at_the_same_commit() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    project.bind("exclude = [\"skills/keep/notes.md\"]\n", "");

    let narrowed = project.sync(&[]);

    assert_eq!(applied(&narrowed, "updated"), names(&["skills"]));
    assert!(!project.out("skills/keep/notes.md").exists());
    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "k\n");
    assert!(applied(&project.sync(&[]), "updated").is_empty());

    project.bind("", "");

    let widened = project.sync(&[]);

    assert_eq!(applied(&widened, "updated"), names(&["skills"]));
    assert_eq!(read(&project.out("skills/keep/notes.md")), "n\n");
    assert!(applied(&project.sync(&[]), "updated").is_empty());
}

#[test]
fn an_edited_file_survives_an_edited_selection_of_its_collapsed_copy() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    fs::write(project.out("skills/keep/notes.md"), "mine\n").expect("local edit");
    project.bind("exclude = [\"skills/keep/notes.md\"]\n", "");

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["skills"]));
    assert_eq!(read(&project.out("skills/keep/notes.md")), "mine\n");

    project.sync(&["--force"]);

    assert!(!project.out("skills/keep/notes.md").exists());
}

#[test]
fn switching_history_on_where_a_copy_holds_its_key_deploys_the_checkout() {
    let project = Project::new(&[("a.md", "a\n"), ("s/x.md", "x\n")]);
    project.bind("", "");
    project.sync(&[]);
    assert_eq!(read(&project.out("s/x.md")), "x\n");
    project.bind("", "history = true\n");

    let records = project.sync(&[]);

    assert_eq!(applied(&records, "updated"), names(&["s"]));
    assert!(project.out("s/.git").exists());
    assert_eq!(read(&project.out("s/s/x.md")), "x\n");
    assert!(applied(&project.sync(&[]), "updated").is_empty());
}

fn remove_upstream(source: &Path, path: &str) {
    run_git(source, &["rm", "--quiet", "-r", path]);
    run_git(source, &["commit", "--quiet", "-m", "remove"]);
}

/// Binds a second link source `s2`, holding `b.md`, to target `t` beside `s`, both linked.
fn second_link_source(project: &Project) -> PathBuf {
    let other = project.outside("other");
    fs::create_dir_all(&other).expect("second source");
    fs::write(other.join("b.md"), "b\n").expect("second source file");
    run_git(&other, &["init", "-b", "main", "--template="]);
    run_git(&other, &["add", "-A"]);
    run_git(&other, &["commit", "-m", "fixture"]);
    let config = format!(
        "version = 1\n\n[sources.s]\npath = \"{}\"\nbranch = \"main\"\n{LINK}\n\
         [sources.s2]\npath = \"{}\"\nbranch = \"main\"\n{LINK}\n{TARGET}sources = [\"s\", \"s2\"]\n",
        project.source.display(),
        other.display()
    );
    fs::write(project.root.join("phora.toml"), config).expect("config");
    other
}

fn move_upstream(from: &Path, to: &Path, path: &str) {
    let body = read(&from.join(path));
    remove_upstream(from, path);
    fs::write(to.join(path), body).expect("moved file");
    run_git(to, &["add", "-A"]);
    run_git(to, &["commit", "-m", "move"]);
}

#[test]
fn a_repointed_link_of_a_removed_leaf_is_a_conflict_until_forced() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let mine = project.outside("mine.md");
    fs::write(&mine, "mine\n").expect("user file");
    relink(&project.out("a.md"), &mine);
    remove_upstream(&project.source, "a.md");

    for args in [&[][..], &["--prune"]] {
        let records = project.sync(args);

        assert_eq!(conflicts(&records), names(&["a.md"]), "{args:?}");
        assert_eq!(fs::read_link(project.out("a.md")).expect("link"), mine);
    }

    let forced = project.sync(&["--force"]);

    assert_eq!(applied(&forced, "removed"), names(&["a.md"]));
    assert!(fs::symlink_metadata(project.out("a.md")).is_err());
    assert_eq!(read(&mine), "mine\n");
    assert_eq!(project.record_files().len(), 1);
}

#[test]
fn a_file_in_place_of_a_removed_leaf_s_link_is_a_conflict() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("a.md")).expect("remove link");
    fs::write(project.out("a.md"), "mine\n").expect("user file");
    remove_upstream(&project.source, "a.md");

    let records = project.sync(&["--prune"]);

    assert_eq!(conflicts(&records), names(&["a.md"]));
    assert_eq!(read(&project.out("a.md")), "mine\n");
}

#[test]
fn a_link_the_user_removed_is_forgotten_with_its_leaf() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("a.md")).expect("remove link");
    remove_upstream(&project.source, "a.md");

    let records = project.sync(&[]);

    assert!(conflicts(&records).is_empty(), "{records:?}");
    assert_eq!(project.record_files().len(), 1);
    assert!(conflicts(&project.sync(&[])).is_empty());
}

#[test]
fn a_clean_link_moving_between_two_link_bindings_follows_the_move() {
    let project = Project::tool();
    let other = second_link_source(&project);
    project.sync(&[]);
    move_upstream(&project.source, &other, "a.md");

    let records = project.sync(&[]);

    assert!(conflicts(&records).is_empty(), "{records:?}");
    assert_eq!(
        fs::read_link(project.out("a.md")).expect("link"),
        other.join("a.md")
    );
    let again = project.sync(&[]);
    assert!(conflicts(&again).is_empty(), "{again:?}");
    assert!(applied(&again, "updated").is_empty(), "{again:?}");
}

#[test]
fn a_rebuilt_record_of_a_repointed_link_keeps_it_when_its_leaf_is_removed() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    let mine = project.outside("mine.md");
    fs::write(&mine, "mine\n").expect("user file");
    relink(&project.out("a.md"), &mine);
    project.run(&["rebuild-registry"]);
    remove_upstream(&project.source, "a.md");

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["a.md"]), "{records:?}");
    assert_eq!(fs::read_link(project.out("a.md")).expect("link"), mine);
}

#[test]
fn a_rebuilt_record_of_its_own_link_lets_the_link_go_with_its_leaf() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.rebuild_records();
    remove_upstream(&project.source, "a.md");

    let records = project.sync(&[]);

    assert!(conflicts(&records).is_empty(), "{records:?}");
    assert_eq!(applied(&records, "removed"), names(&["a.md"]));
    assert!(fs::symlink_metadata(project.out("a.md")).is_err());
}

#[test]
fn a_rebuilt_record_of_a_repointed_link_keeps_it_when_its_leaf_moves_to_another_source() {
    let project = Project::tool();
    let other = second_link_source(&project);
    project.sync(&[]);
    let mine = project.outside("mine.md");
    fs::write(&mine, "mine\n").expect("user file");
    relink(&project.out("a.md"), &mine);
    project.run(&["rebuild-registry"]);
    move_upstream(&project.source, &other, "a.md");

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["a.md"]), "{records:?}");
    assert_eq!(fs::read_link(project.out("a.md")).expect("link"), mine);
}

#[test]
fn a_rebuilt_record_of_its_own_link_follows_its_leaf_to_another_source() {
    let project = Project::tool();
    let other = second_link_source(&project);
    project.sync(&[]);
    project.rebuild_records();
    move_upstream(&project.source, &other, "a.md");

    let records = project.sync(&[]);

    assert!(conflicts(&records).is_empty(), "{records:?}");
    assert_eq!(
        fs::read_link(project.out("a.md")).expect("link"),
        other.join("a.md")
    );
}

fn commit_upstream(project: &Project, path: &str, body: &str) {
    fs::write(project.source.join(path), body).expect("upstream edit");
    run_git(&project.source, &["add", "-A"]);
    run_git(&project.source, &["commit", "--quiet", "-m", "upstream"]);
}

/// A second local source `s2` holding one file; returns the config up to target `t`'s table.
fn with_second_source(project: &Project, path: &str, body: &str) -> String {
    let other = project.outside("other");
    let file = other.join(path);
    fs::create_dir_all(file.parent().expect("source parent")).expect("second source");
    fs::write(file, body).expect("second source file");
    run_git(&other, &["init", "-b", "main", "--template="]);
    run_git(&other, &["add", "-A"]);
    run_git(&other, &["commit", "-m", "fixture"]);
    format!(
        "version = 1\n\n[sources.s]\npath = \"{}\"\nbranch = \"main\"\n\n\
         [sources.s2]\npath = \"{}\"\nbranch = \"main\"\n\n{TARGET}",
        project.source.display(),
        other.display()
    )
}

fn unbind(project: &Project, source_extra: &str) {
    project.configure(source_extra, &format!("{TARGET}sources = []\n"));
}

/// Rewrites `path` the way an edit inside the second it was staged in looks to a stat.
fn rewrite_keeping_mtime(path: &Path, body: &str) {
    let staged = fs::metadata(path).expect("deployed file");
    let mtime = filetime::FileTime::from_last_modification_time(&staged);
    fs::write(path, body).expect("local edit");
    filetime::set_file_mtime(path, mtime).expect("restore mtime");
}

#[test]
fn entries_no_record_lists_survive_an_update_of_a_copied_directory() {
    let project = Project::skills();
    project.bind("allow_symlinks = true\n", "");
    project.sync(&[]);
    fs::create_dir(project.out("skills/mine")).expect("user directory");
    symlink(project.outside("elsewhere"), project.out("skills/link")).expect("user link");
    commit_upstream(&project, "skills/other/x.md", "x2\n");
    project.run(&["update"]);

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["skills"]));
    assert!(is_real_directory(&project.out("skills/mine")));
    assert!(is_symlink(&project.out("skills/link")));
    assert_eq!(read(&project.out("skills/other/x.md")), "x\n");
}

#[test]
fn an_edit_of_equal_length_and_mtime_survives_an_update_and_a_prune() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    rewrite_keeping_mtime(&project.out("a.md"), "b\n");
    rewrite_keeping_mtime(&project.out("tool/f.txt"), "g\n");
    commit_upstream(&project, "a.md", "a2\n");
    project.run(&["update"]);

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["a.md", "tool"]));
    assert_eq!(read(&project.out("a.md")), "b\n");

    unbind(&project, "");
    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["a.md", "tool"]));
    assert_eq!(read(&project.out("a.md")), "b\n");
    assert_eq!(read(&project.out("tool/f.txt")), "g\n");
}

#[test]
fn a_dangling_link_in_a_retired_file_s_place_survives_a_prune() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("a.md")).expect("remove file");
    symlink(project.outside("nowhere"), project.out("a.md")).expect("user link");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["a.md"]));
    assert_eq!(applied(&pruned, "removed"), names(&["tool"]));
    assert!(is_symlink(&project.out("a.md")));
}

#[test]
fn a_repointed_link_recorded_without_its_target_survives_a_prune() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.strip_field("link_target");
    let mine = project.outside("mine.md");
    fs::write(&mine, "mine\n").expect("user file");
    relink(&project.out("a.md"), &mine);
    unbind(&project, LINK);

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["a.md"]));
    assert_eq!(applied(&pruned, "removed"), names(&["tool"]));
    assert_eq!(fs::read_link(project.out("a.md")).expect("link"), mine);
}

#[test]
fn a_repointed_link_recorded_without_its_target_survives_the_switch_to_copy() {
    let project = Project::tool();
    project.configure(LINK, &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    project.strip_field("link_target");
    let elsewhere = project.outside("elsewhere");
    fs::create_dir(&elsewhere).expect("user directory");
    relink(&project.out("tool"), &elsewhere);
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["tool"]));
    assert_eq!(fs::read_link(project.out("tool")).expect("link"), elsewhere);
    assert!(
        is_regular_file(&project.out("a.md")),
        "the untouched link becomes a copy"
    );
}

#[test]
fn a_link_in_a_copied_subdirectory_s_place_survives_a_prune() {
    let allow = "allow_symlinks = true\n";
    let project = Project::skills();
    project.bind(allow, "");
    project.sync(&[]);
    let moved = project.outside("moved");
    fs::rename(project.out("skills/keep"), &moved).expect("move subdirectory");
    symlink(&moved, project.out("skills/keep")).expect("link in its place");
    unbind(&project, allow);

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["skills"]));
    assert_eq!(read(&project.out("skills/other/x.md")), "x\n");

    let forced = project.sync(&["--prune", "--force"]);

    assert_eq!(applied(&forced, "removed"), names(&["skills"]));
    assert!(is_symlink(&project.out("skills/keep")));
    assert_eq!(read(&moved.join("SKILL.md")), "k\n");
    assert!(!project.out("skills/other").exists());
    assert_eq!(warnings(&forced, "prune_kept_directory").len(), 1);
}

#[test]
fn a_prune_removes_what_a_copied_directory_listed_and_keeps_the_rest() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    fs::write(project.out("skills/keep/mine.md"), "mine\n").expect("user file");
    fs::create_dir(project.out("skills/empty")).expect("user directory");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["skills"]));
    assert_eq!(conflicts(&pruned), names(&[]));
    assert_eq!(read(&project.out("skills/keep/mine.md")), "mine\n");
    assert!(is_real_directory(&project.out("skills/empty")));
    assert!(!project.out("skills/keep/SKILL.md").exists());
    assert!(!project.out("skills/other").exists());
    assert_eq!(warnings(&pruned, "prune_kept_directory").len(), 1);
    assert!(project.record_files().is_empty());
}

#[test]
fn a_prune_removes_a_copied_directory_the_user_took_a_file_from() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    fs::remove_file(project.out("skills/other/x.md")).expect("user removal");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["skills"]));
    assert_eq!(conflicts(&pruned), names(&[]));
    assert!(!project.out("skills").exists());
}

#[test]
fn a_file_the_user_already_removed_is_not_reported_as_removed() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("a.md")).expect("user removal");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["tool"]));
    assert!(project.record_files().is_empty());
}

#[test]
fn a_directory_in_a_retired_file_s_place_survives_a_forced_prune() {
    let project = Project::tool();
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    fs::remove_file(project.out("a.md")).expect("remove file");
    fs::create_dir(project.out("a.md")).expect("user directory");
    fs::write(project.out("a.md/mine.md"), "mine\n").expect("user file");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["a.md"]));

    let forced = project.sync(&["--prune", "--force"]);

    assert_eq!(read(&project.out("a.md/mine.md")), "mine\n");
    assert_eq!(applied(&forced, "removed"), names(&[]));
    assert_eq!(warnings(&forced, "prune_kept_directory").len(), 1);
    assert!(project.record_files().is_empty());
}

#[test]
fn a_retired_directory_gives_up_its_files_around_another_source_s_leaf() {
    let project = Project::skills();
    let sources = with_second_source(&project, "skills/y/g.md", "g\n");
    let config = project.root.join("phora.toml");
    fs::write(&config, format!("{sources}sources = [\"s\"]\n")).expect("config");
    project.sync(&[]);
    fs::write(
        &config,
        format!("{sources}\n[targets.t.sources.s2]\n{PER_LEAF}"),
    )
    .expect("config");
    project.sync(&[]);

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["skills"]));
    assert_eq!(read(&project.out("skills/y/g.md")), "g\n");
    assert!(!project.out("skills/keep").exists());
    assert!(!project.out("skills/other").exists());
    assert!(warnings(&pruned, "orphans_kept_by_prune").is_empty());
}

#[test]
fn retiring_leaves_stay_recorded_under_a_directory_that_did_not_deploy() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    fs::write(project.out("skills/other/x.md"), "mine\n").expect("local edit");
    project.bind("", "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["skills"]));
    assert!(warnings(&pruned, "released_under_live").is_empty());
    assert_eq!(project.record_files().len(), 3);

    let again = project.sync(&[]);

    assert_eq!(conflicts(&again), names(&["skills"]));
    assert_eq!(read(&project.out("skills/other/x.md")), "mine\n");
}

#[test]
fn a_rebuilt_record_does_not_authorise_a_removal_beside_a_live_leaf() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    project.rebuild_records();
    project.bind(
        "",
        &format!("{PER_LEAF}take = [\"skills/keep/SKILL.md\"]\n"),
    );
    project.sync(&[]);

    let pruned = project.sync(&["--prune"]);

    assert_eq!(read(&project.out("skills/other/x.md")), "x\n");
    assert_eq!(read(&project.out("skills/keep/notes.md")), "n\n");
    assert_eq!(applied(&pruned, "removed"), names(&[]));
}

#[test]
fn a_directory_the_user_added_survives_the_change_to_a_collapsed_copy() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    fs::create_dir_all(project.out("skills/mine/deeper")).expect("user directories");
    project.bind("", "");

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["skills"]));
    assert!(is_real_directory(&project.out("skills/mine/deeper")));
}

#[test]
fn a_socket_the_user_added_survives_an_update_and_a_prune_of_a_history_deployment() {
    let project = history_project();
    project.bind("", "history = true\n");
    project.sync(&[]);
    let socket = project.out("s/docs/sock");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).expect("user socket");
    commit_upstream(&project, "a.md", "a2\n");
    project.run(&["update"]);

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["s"]));
    assert!(fs::symlink_metadata(&socket).is_ok());

    unbind(&project, "");
    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["s"]));
    assert!(fs::symlink_metadata(&socket).is_ok());
}

#[test]
fn leaves_below_a_file_that_replaced_their_directory_are_forgotten() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    fs::remove_dir_all(project.out("skills")).expect("remove directory");
    fs::write(project.out("skills"), "mine\n").expect("user file");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&[]));
    assert_eq!(read(&project.out("skills")), "mine\n");
    assert!(project.record_files().is_empty());
}

#[test]
fn a_forced_prune_leaves_directories_behind_a_link_alone() {
    let project = Project::new(&[("skills/sub/c.md", "c\n"), ("skills/sub/deep/x.md", "x\n")]);
    project.bind("", "");
    project.sync(&[]);
    let moved = project.outside("moved");
    fs::rename(project.out("skills/sub"), &moved).expect("move subdirectory");
    symlink(&moved, project.out("skills/sub")).expect("link in its place");
    fs::remove_file(moved.join("deep/x.md")).expect("user removal");
    unbind(&project, "");

    project.sync(&["--prune", "--force"]);

    assert!(is_real_directory(&moved.join("deep")));
    assert_eq!(read(&moved.join("c.md")), "c\n");
    assert!(is_symlink(&project.out("skills/sub")));
}

#[test]
fn a_file_the_user_added_to_a_history_deployment_survives_a_forced_prune() {
    let project = history_project();
    project.bind("", "history = true\n");
    project.sync(&[]);
    fs::write(project.out("s/docs/mine.md"), "mine\n").expect("user file");
    unbind(&project, "");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(conflicts(&pruned), names(&["s"]));
    assert_eq!(read(&project.out("s/a.md")), "a\n");

    let forced = project.sync(&["--prune", "--force"]);

    assert_eq!(applied(&forced, "removed"), names(&["s"]));
    assert_eq!(read(&project.out("s/docs/mine.md")), "mine\n");
    assert!(!project.out("s/a.md").exists());
    assert!(!project.out("s/docs/c.md").exists());
    assert!(!project.out("s/.git").exists());
    assert_eq!(warnings(&forced, "prune_kept_directory").len(), 1);
    assert!(project.record_files().is_empty());
}

#[test]
fn a_directory_the_sweep_cannot_remove_is_reported_and_the_prune_succeeds() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);
    unbind(&project, "");
    let out = project.root.join("out");
    fs::set_permissions(&out, fs::Permissions::from_mode(0o555)).expect("read-only target");

    let pruned = project.sync(&["--prune"]);

    fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).expect("restore target");
    assert_eq!(applied(&pruned, "removed"), names(&["skills"]));
    assert_eq!(warnings(&pruned, "prune_left_directory").len(), 1);
    assert!(is_real_directory(&project.out("skills")));
    assert!(!project.out("skills/keep").exists());
    assert!(project.record_files().is_empty());
}

#[test]
fn a_live_file_reached_through_a_link_in_the_target_survives_a_prune() {
    let project = Project::new(&[("real/x.md", "x\n")]);
    let sources = with_second_source(&project, "alias/x.md", "x\n");
    fs::create_dir_all(project.out("real")).expect("user directory");
    symlink("real", project.out("alias")).expect("user link");
    let config = project.root.join("phora.toml");
    let leaves = |bound: &str| format!("{sources}\n{bound}");
    let s = format!("[targets.t.sources.s]\n{PER_LEAF}");
    let s2 = format!("[targets.t.sources.s2]\n{PER_LEAF}");
    fs::write(&config, leaves(&format!("{s}\n{s2}"))).expect("config");
    project.sync(&[]);
    fs::write(&config, leaves(&s2)).expect("config");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(read(&project.out("real/x.md")), "x\n");
    assert_eq!(applied(&pruned, "removed"), names(&[]));
    assert_eq!(warnings(&pruned, "released_under_live").len(), 1);
    assert!(warnings(&pruned, "prune_kept_directory").is_empty());
    assert!(warnings(&project.sync(&[]), "orphaned_records").is_empty());
}

#[test]
fn an_ejected_file_stays_released_when_its_binding_is_renamed() {
    let project = Project::tool();
    project.bind("", "");
    project.sync(&[]);
    project.eject("a.md");
    fs::write(project.out("a.md"), "mine\n").expect("local edit");
    project.configure(
        "",
        &format!("{TARGET}\n[targets.t.sources.x]\nsource = \"s\"\n"),
    );

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&[]));
    assert_eq!(read(&project.out("a.md")), "mine\n");

    project.sync(&["--prune"]);

    assert_eq!(project.ejected(), names(&["a.md"]));
    commit_upstream(&project, "a.md", "a2\n");
    project.run(&["update"]);
    assert_eq!(read(&project.out("a.md")), "mine\n");
    assert_eq!(conflicts(&project.sync(&[])), names(&[]));
    project.run(&["uneject", "a.md", "--source", "x", "--target", "t"]);
    project.sync(&["--force"]);
    assert_eq!(read(&project.out("a.md")), "a2\n");
}

#[test]
fn an_empty_directory_the_user_added_to_a_history_deployment_survives() {
    let project = history_project();
    project.bind("", "history = true\n");
    project.sync(&[]);
    fs::create_dir_all(project.out("s/mine/deeper")).expect("user directories");
    commit_upstream(&project, "a.md", "a2\n");
    project.run(&["update"]);

    let records = project.sync(&[]);

    assert_eq!(conflicts(&records), names(&["s"]));
    assert!(is_real_directory(&project.out("s/mine/deeper")));

    unbind(&project, "");
    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["s"]));
    assert!(is_real_directory(&project.out("s/mine/deeper")));
    assert!(!project.out("s/a.md").exists());
    assert!(!project.out("s/.git").exists());
}

#[test]
fn a_directory_holding_a_file_another_path_manages_is_not_reported_as_unmanaged() {
    let project = Project::new(&[("real/d/a.md", "a\n")]);
    let sources = with_second_source(&project, "alias/d/x.md", "x\n");
    let config = project.root.join("phora.toml");
    let s2 = format!("[targets.t.sources.s2]\n{PER_LEAF}");
    fs::write(&config, format!("{sources}sources = [\"s\"]\n")).expect("config");
    project.sync(&[]);
    symlink("real", project.out("alias")).expect("user link");
    fs::write(&config, format!("{sources}\n[targets.t.sources.s]\n\n{s2}")).expect("config");
    project.sync(&[]);
    fs::write(&config, format!("{sources}\n{s2}")).expect("config");

    let pruned = project.sync(&["--prune"]);

    assert_eq!(applied(&pruned, "removed"), names(&["real"]));
    assert_eq!(read(&project.out("real/d/x.md")), "x\n");
    assert!(!project.out("real/d/a.md").exists());
    assert!(warnings(&pruned, "prune_kept_directory").is_empty());
}

/// Makes the project's `out` a link to a directory outside it, and returns that directory.
fn link_target_root(project: &Project) -> PathBuf {
    let real = project.outside("real");
    fs::create_dir(&real).expect("real target directory");
    symlink(&real, project.root.join("out")).expect("linked target root");
    real
}

#[test]
fn removals_follow_a_target_root_that_is_a_link() {
    let project = Project::new(&[("a.md", "a\n"), ("b.md", "b\n"), ("tool/f.txt", "f\n")]);
    let real = link_target_root(&project);
    project.configure("", &format!("{TARGET}sources = [\"s\"]\n"));
    project.sync(&[]);
    run_git(&project.source, &["rm", "--quiet", "b.md"]);
    run_git(&project.source, &["commit", "--quiet", "-m", "drop b"]);

    project.run(&["update"]);

    assert!(!real.join("b.md").exists());
    assert_eq!(read(&real.join("a.md")), "a\n");

    project.run(&["rm", "s"]);

    assert!(!real.join("a.md").exists());
    assert!(!real.join("tool").exists());
    assert!(project.record_files().is_empty());
}

/// Asserts that a prune run with `args` removed nothing and refused all three skill files for
/// `reason`.
fn assert_skill_prune_refused(project: &Project, args: &[&str], reason: &str) {
    let pruned = project.sync(args);

    assert!(applied(&pruned, "removed").is_empty());
    let refused = warnings(&pruned, "prune_refused");
    assert_eq!(refused.len(), 3);
    assert!(
        refused.iter().all(|message| message.contains(reason)),
        "{refused:?}"
    );
    assert_eq!(project.record_files().len(), 3);
}

const LINK_BELOW_ROOT: &str = "anchor ancestor is a symlink";

/// Moves the deployed `skills` directory under `root` aside and links `skills` to `to`.
fn replace_skills_with_link(project: &Project, root: &Path, to: &Path) {
    fs::rename(root.join("skills"), project.outside("moved")).expect("move deployed skills");
    symlink(to, root.join("skills")).expect("replacing link");
}

#[test]
fn a_prune_refuses_a_linked_directory_below_the_target_root() {
    let project = Project::skills();
    let real = project.outside("real");
    fs::create_dir(&real).expect("user directory");
    fs::create_dir(project.root.join("out")).expect("target directory");
    symlink(&real, project.out("skills")).expect("user link");
    project.bind("", PER_LEAF);
    project.sync(&[]);
    assert_eq!(read(&real.join("keep/SKILL.md")), "k\n");
    unbind(&project, "");

    assert_skill_prune_refused(&project, &["--prune"], LINK_BELOW_ROOT);
    assert_skill_prune_refused(&project, &["--prune", "--force"], LINK_BELOW_ROOT);

    assert_eq!(read(&real.join("keep/SKILL.md")), "k\n");
    assert_eq!(read(&real.join("keep/notes.md")), "n\n");
    assert_eq!(read(&real.join("other/x.md")), "x\n");
    assert!(is_symlink(&project.out("skills")));
}

#[test]
fn a_deployed_directory_replaced_by_a_link_into_the_source_is_not_pruned_through() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    replace_skills_with_link(
        &project,
        &project.root.join("out"),
        &project.source.join("skills"),
    );
    unbind(&project, "");

    assert_skill_prune_refused(&project, &["--prune"], LINK_BELOW_ROOT);

    assert_eq!(read(&project.source.join("skills/keep/SKILL.md")), "k\n");
    assert_eq!(read(&project.source.join("skills/keep/notes.md")), "n\n");
    assert_eq!(read(&project.source.join("skills/other/x.md")), "x\n");
}

#[test]
fn a_deployed_directory_replaced_by_a_link_to_user_files_survives_a_forced_prune() {
    let project = Project::skills();
    let real = link_target_root(&project);
    project.bind("", PER_LEAF);
    project.sync(&[]);
    let notes = project.outside("notes");
    fs::create_dir_all(notes.join("keep")).expect("user notes");
    fs::write(notes.join("keep/SKILL.md"), "mine\n").expect("user skill");
    fs::write(notes.join("keep/notes.md"), "my notes\n").expect("user notes file");
    replace_skills_with_link(&project, &real, &notes);
    unbind(&project, "");

    assert_skill_prune_refused(&project, &["--prune", "--force"], LINK_BELOW_ROOT);

    assert_eq!(read(&notes.join("keep/SKILL.md")), "mine\n");
    assert_eq!(read(&notes.join("keep/notes.md")), "my notes\n");
}

#[test]
fn a_target_root_linked_into_a_source_checkout_is_not_pruned_through() {
    let project = Project::skills();
    project.bind("", PER_LEAF);
    project.sync(&[]);
    fs::rename(project.root.join("out"), project.outside("moved")).expect("move deployed root");
    symlink(&project.source, project.root.join("out")).expect("root linked into the source");
    unbind(&project, "");

    assert_skill_prune_refused(
        &project,
        &["--prune"],
        "target root is a link into a source checkout",
    );

    assert_eq!(read(&project.source.join("skills/keep/SKILL.md")), "k\n");
    assert_eq!(read(&project.source.join("skills/keep/notes.md")), "n\n");
    assert_eq!(read(&project.source.join("skills/other/x.md")), "x\n");
}

#[test]
fn an_ejection_holds_the_name_of_the_record_it_found() {
    let project = Project::skills();
    project.bind("", "");
    project.sync(&[]);

    project.eject("./skills");

    assert_eq!(project.ejected(), names(&["skills"]));
    commit_upstream(&project, "skills/keep/SKILL.md", "k2\n");
    project.run(&["update"]);
    assert_eq!(read(&project.out("skills/keep/SKILL.md")), "k\n");
    project.run(&["uneject", "./skills", "--source", "s", "--target", "t"]);
    assert_eq!(project.ejected(), names(&[]));
}

#[test]
fn unejecting_a_name_no_entry_holds_fails() {
    let project = Project::tool();
    project.bind("", "");
    project.sync(&[]);
    project.eject("a.md");

    let output = run_phora(
        &project.root,
        &["uneject", "nothing.md", "--source", "s", "--target", "t"],
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("s/nothing.md is not ejected in target t"),
        "{stderr}"
    );
    assert_eq!(project.ejected(), names(&["a.md"]));
}

fn list_orphans(project: &Project) -> String {
    let output = run_phora(&project.root, &["list", "--orphans"]);
    assert!(output.status.success(), "phora list --orphans failed");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_removed_binding_beside_another_of_its_source_is_an_orphan() {
    let project = Project::tool();
    let a = "[targets.t.sources.a]\nsource = \"s\"\ntake = [\"a.md\"]\n";
    let b = "[targets.t.sources.b]\nsource = \"s\"\ntake = [\"tool/f.txt\"]\n";
    project.configure("", &format!("{TARGET}\n{a}\n{b}"));
    project.sync(&[]);
    project.configure("", &format!("{TARGET}\n{a}"));

    let plain = project.sync(&[]);

    assert_eq!(warnings(&plain, "orphaned_records").len(), 1);
    let listed = list_orphans(&project);
    assert!(listed.contains("b/tool  out/tool"), "{listed}");
    assert!(!listed.contains("a/a.md"), "{listed}");
}

#[test]
fn removing_a_renamed_source_removes_what_its_binding_deployed() {
    let project = Project::tool();
    project.bind("", "");
    project.sync(&[]);
    let renamed = format!(
        "version = 1\n\n[sources.s2]\npath = \"{}\"\nbranch = \"main\"\n\n\
         {TARGET}\n[targets.t.sources.s]\nsource = \"s2\"\n",
        project.source.display()
    );
    fs::write(project.root.join("phora.toml"), renamed).expect("config");

    project.run(&["rm", "s2"]);

    assert!(!project.out("a.md").exists());
    assert!(!project.out("tool").exists());
    assert!(project.record_files().is_empty());
}
