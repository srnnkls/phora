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
