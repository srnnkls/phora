#![cfg(unix)]

use std::path::{Path, PathBuf};

use phora::lock::{Lock, LockedSource};
use tempfile::TempDir;

mod common;

const TOOL_URL: &str = "https://example.invalid/fixture/tool.git";

struct Fixture {
    root: TempDir,
    remote: PathBuf,
    project: PathBuf,
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

fn repository(path: &Path) {
    std::fs::create_dir_all(path).expect("mkdir");
    common::run_git(path, &["init", "-q", "-b", "main", "--template="]);
}

fn commit(repo: &Path, file: &str, text: &str) {
    write(&repo.join(file), text);
    common::run_git(repo, &["add", "."]);
    common::run_git(repo, &["commit", "-qm", text]);
}

fn commit_of(repo: &Path, revision: &str) -> String {
    let output = common::fixture_git()
        .current_dir(repo)
        .args(["rev-parse", &format!("{revision}^{{commit}}")])
        .output()
        .expect("rev-parse");
    assert!(output.status.success(), "no {revision} in the fixture");
    String::from_utf8(output.stdout)
        .expect("utf-8 commit")
        .trim()
        .to_owned()
}

fn short(commit: &str) -> &str {
    &commit[..8]
}

impl Fixture {
    fn new(releases: &[&str]) -> Self {
        let root = tempfile::tempdir().expect("sandbox");
        let remote = root.path().join("tool");
        let project = root.path().join("project");
        std::fs::create_dir_all(&project).expect("mkdir");
        repository(&remote);
        write(
            &root.path().join("gitconfig"),
            &format!(
                "[url {:?}]\n\tinsteadOf = {TOOL_URL}\n",
                remote.display().to_string()
            ),
        );
        let fixture = Self {
            root,
            remote,
            project,
        };
        for tag in releases {
            fixture.release(tag);
        }
        fixture
    }

    fn release(&self, tag: &str) {
        commit(&self.remote, "tool.md", tag);
        common::run_git(&self.remote, &["tag", "-am", tag, tag]);
    }

    fn move_tag(&self, tag: &str) {
        commit(&self.remote, "tool.md", &format!("{tag} again"));
        common::run_git(&self.remote, &["tag", "-fam", tag, tag]);
    }

    fn released(&self, tag: &str) -> String {
        commit_of(&self.remote, tag)
    }

    fn configure(&self, source: &str, bindings: &[(&str, &str)]) {
        use std::fmt::Write as _;
        let mut config = format!("version = 1\n\n[sources.tool]\ngit = {TOOL_URL:?}\n{source}\n");
        for (target, binding) in bindings {
            let _ = write!(
                config,
                "\n[targets.{target}]\npath = {target:?}\n[targets.{target}.sources.tool]\n\
                 {binding}\n"
            );
        }
        write(&self.project.join("phora.toml"), &config);
    }

    fn declare(&self, range: &str) {
        self.configure(&format!("version = {range:?}"), &[("out", "")]);
    }

    fn bind(&self, ranges: &[(&str, &str)]) {
        let bindings: Vec<_> = ranges
            .iter()
            .map(|(target, range)| (*target, format!("version = {range:?}")))
            .collect();
        let bindings: Vec<_> = bindings
            .iter()
            .map(|(target, binding)| (*target, binding.as_str()))
            .collect();
        self.configure("branch = \"main\"", &bindings);
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let output = common::phora_command(self.root.path())
            .args(args)
            .current_dir(&self.project)
            .env("GIT_CONFIG_GLOBAL", self.root.path().join("gitconfig"))
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .expect("run phora");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.success(), stderr)
    }

    fn succeeds(&self, args: &[&str]) -> String {
        let (success, stderr) = self.run(args);
        assert!(success, "phora {args:?} failed:\n{stderr}");
        stderr
    }

    fn fails(&self, args: &[&str]) -> String {
        let (success, stderr) = self.run(args);
        assert!(!success, "phora {args:?} succeeded:\n{stderr}");
        stderr
    }

    fn locked(&self) -> Vec<LockedSource> {
        let text = std::fs::read_to_string(self.project.join("phora.lock")).expect("read lock");
        toml::from_str::<Lock>(&text).expect("parse lock").sources
    }

    fn pins(&self) -> Vec<(String, String)> {
        let mut pins: Vec<_> = self
            .locked()
            .into_iter()
            .map(|entry| {
                let tag = entry.tag.expect("a range locks its tag");
                (entry.resolved, tag)
            })
            .collect();
        pins.sort();
        pins
    }

    fn pin(&self) -> LockedSource {
        let mut entries = self.locked();
        assert_eq!(entries.len(), 1, "one entry: {entries:?}");
        entries.remove(0)
    }

    fn deployed(&self, target: &str) -> String {
        std::fs::read_to_string(self.project.join(target).join("tool.md")).expect("deployed file")
    }

    fn go_offline(&self) {
        std::fs::rename(&self.remote, self.root.path().join("gone")).expect("hide the remote");
    }
}

fn pair(range: &str, tag: &str) -> (String, String) {
    (range.to_owned(), tag.to_owned())
}

#[test]
fn sync_locks_the_newest_release_the_range_allows() {
    let fixture = Fixture::new(&["v0.1.9", "v0.1.10", "v0.1.11-rc.1", "v0.2.0", "v0.1"]);
    fixture.declare("0.1");

    fixture.succeeds(&["sync"]);

    let pin = fixture.pin();
    assert_eq!(pin.resolved, "0.1");
    assert_eq!(pin.tag.as_deref(), Some("v0.1.10"));
    assert_eq!(pin.commit, fixture.released("v0.1.10"));
    assert_eq!(fixture.deployed("out"), "v0.1.10");
}

#[test]
fn sync_keeps_the_pin_and_update_moves_it_within_the_range() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.declare("0.1");
    fixture.succeeds(&["sync"]);
    fixture.release("v0.1.1");
    fixture.release("v0.2.0");

    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pin().tag.as_deref(), Some("v0.1.0"));

    let stderr = fixture.succeeds(&["update"]);
    let moved = format!(
        "updated tool: v0.1.0 ({}) → v0.1.1 ({})",
        short(&fixture.released("v0.1.0")),
        short(&fixture.released("v0.1.1"))
    );
    assert!(stderr.contains(&moved), "{moved} missing in:\n{stderr}");
    assert_eq!(fixture.pin().commit, fixture.released("v0.1.1"));
    assert_eq!(fixture.deployed("out"), "v0.1.1");
}

#[test]
fn update_takes_the_newest_remaining_release_when_the_locked_one_is_gone() {
    let fixture = Fixture::new(&["v0.1.0", "v0.1.1"]);
    fixture.declare("0.1");
    fixture.succeeds(&["sync"]);
    let deleted = fixture.released("v0.1.1");
    common::run_git(&fixture.remote, &["tag", "-d", "v0.1.1"]);

    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pin().commit, deleted);

    fixture.succeeds(&["update", "tool"]);
    assert_eq!(fixture.pin().tag.as_deref(), Some("v0.1.0"));
    assert_eq!(fixture.pin().commit, fixture.released("v0.1.0"));
}

#[test]
fn a_moved_tag_takes_effect_on_update_only() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.declare("0.1");
    fixture.succeeds(&["sync"]);
    let before = fixture.released("v0.1.0");
    fixture.move_tag("v0.1.0");
    let after = fixture.released("v0.1.0");

    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pin().commit, before);

    let stderr = fixture.succeeds(&["update"]);
    let moved = format!(
        "updated tool: v0.1.0 ({}) → v0.1.0 ({})",
        short(&before),
        short(&after)
    );
    assert!(stderr.contains(&moved), "{moved} missing in:\n{stderr}");
    assert_eq!(fixture.pin().commit, after);
}

#[test]
fn an_edited_source_range_keeps_the_pin_it_still_allows() {
    for edited in ["^0.1", ">=0.1, <0.3", "=0.1.0"] {
        let fixture = Fixture::new(&["v0.1.0"]);
        fixture.declare("0.1");
        fixture.succeeds(&["sync"]);
        let locked = fixture.released("v0.1.0");
        fixture.release("v0.1.1");
        fixture.release("v0.2.0");
        fixture.go_offline();
        fixture.declare(edited);

        fixture.succeeds(&["sync", "--locked"]);
        fixture.succeeds(&["sync", "--frozen"]);
        fixture.succeeds(&["sync"]);

        let pin = fixture.pin();
        assert_eq!(pin.resolved, edited);
        assert_eq!(pin.commit, locked, "`{edited}` moved the pin");
        assert_eq!(pin.tag.as_deref(), Some("v0.1.0"));
    }
}

#[test]
fn an_edited_source_range_that_refuses_the_pin_resolves_afresh() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0", "v0.2.1"]);
    fixture.declare("0.1");
    fixture.succeeds(&["sync"]);
    fixture.declare("0.2");

    for policy in ["--locked", "--frozen"] {
        let stderr = fixture.fails(&["sync", policy]);
        assert!(stderr.contains("tool"), "{policy}: {stderr}");
    }

    let stderr = fixture.succeeds(&["sync"]);
    let moved = format!(
        "0.1 ({}) → 0.2 ({})",
        short(&fixture.released("v0.1.0")),
        short(&fixture.released("v0.2.1"))
    );
    assert!(stderr.contains(&moved), "{moved} missing in:\n{stderr}");
    assert_eq!(fixture.pins(), [pair("0.2", "v0.2.1")]);
}

#[test]
fn a_binding_range_follows_the_same_pin_rule() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.bind(&[("out", "0.1")]);
    fixture.succeeds(&["sync"]);
    fixture.release("v0.1.1");
    fixture.release("v0.2.0");
    fixture.bind(&[("out", ">=0.1")]);

    fixture.succeeds(&["sync", "--locked"]);
    fixture.succeeds(&["sync", "--frozen"]);
    fixture.succeeds(&["preview"]);
    fixture.succeeds(&["verify"]);
    fixture.succeeds(&["sync"]);
    let pin = fixture.pin();
    assert_eq!(pin.r#ref.as_deref(), Some("version:>=0.1"));
    assert_eq!(pin.commit, fixture.released("v0.1.0"));

    fixture.bind(&[("out", "0.2")]);
    for policy in ["--locked", "--frozen"] {
        fixture.fails(&["sync", policy]);
    }
    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pins(), [pair("0.2", "v0.2.0")]);
}

#[test]
fn two_ranges_on_one_source_lock_separately() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0"]);
    fixture.bind(&[("canary", "0.2"), ("stable", "0.1")]);
    fixture.succeeds(&["sync"]);
    assert_eq!(
        fixture.pins(),
        [pair("0.1", "v0.1.0"), pair("0.2", "v0.2.0")]
    );
    assert_eq!(fixture.deployed("stable"), "v0.1.0");
    assert_eq!(fixture.deployed("canary"), "v0.2.0");

    fixture.release("v0.3.0");
    fixture.bind(&[("canary", ">=0.2"), ("stable", ">=0.1")]);
    fixture.succeeds(&["sync"]);
    assert_eq!(
        fixture.pins(),
        [pair(">=0.1", "v0.1.0"), pair(">=0.2", "v0.2.0")]
    );
}

#[test]
fn a_range_added_beside_another_resolves_afresh() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.bind(&[("stable", "0.1")]);
    fixture.succeeds(&["sync"]);
    fixture.release("v0.2.0");

    fixture.bind(&[("canary", ">=0.1"), ("stable", "0.1")]);
    fixture.succeeds(&["sync"]);
    assert_eq!(
        fixture.pins(),
        [pair("0.1", "v0.1.0"), pair(">=0.1", "v0.2.0")]
    );
}

#[test]
fn a_range_moving_between_source_and_binding_keeps_its_pin() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.declare("0.1");
    fixture.succeeds(&["sync"]);
    fixture.release("v0.1.1");

    fixture.bind(&[("out", "0.1")]);
    fixture.succeeds(&["sync", "--locked"]);
    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pins(), [pair("0.1", "v0.1.0")]);
}

#[test]
fn changing_the_kind_of_ref_resolves_afresh() {
    let fixture = Fixture::new(&["v0.1.0", "v0.1.1"]);
    fixture.configure("tag = \"v0.1.0\"", &[("out", "")]);
    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pin().tag, None);

    fixture.declare("0.1");
    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pin().tag.as_deref(), Some("v0.1.1"));

    fixture.configure("tag = \"v0.1.0\"", &[("out", "")]);
    fixture.succeeds(&["sync"]);
    let pin = fixture.pin();
    assert_eq!((pin.resolved.as_str(), pin.tag), ("v0.1.0", None));
    assert_eq!(pin.commit, fixture.released("v0.1.0"));
}

#[test]
fn an_unmatched_range_names_the_source_the_range_and_the_newest_release() {
    let fixture = Fixture::new(&["v0.1.0", "v0.3.0-rc.1"]);
    for (range, expected) in [
        (
            "0.2",
            "source tool: no version tag matches `0.2`; the newest is v0.3.0-rc.1\n",
        ),
        ("0.3", "a range has to name one to allow it: `0.3.0-rc.1`\n"),
    ] {
        fixture.declare(range);
        let stderr = fixture.fails(&["sync"]);
        assert!(
            stderr.contains(expected),
            "{expected} missing in:\n{stderr}"
        );
    }

    fixture.declare("0.3.0-rc.1");
    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pins(), [pair("0.3.0-rc.1", "v0.3.0-rc.1")]);
}

#[test]
fn a_range_resolves_beside_a_history_binding() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0"]);
    fixture.configure(
        "version = \"0.1\"",
        &[("out", ""), ("clone", "history = true")],
    );
    fixture.succeeds(&["sync"]);
    assert_eq!(fixture.pins(), [pair("0.1", "v0.1.0")]);
    assert_eq!(fixture.deployed("clone/tool"), "v0.1.0");

    fixture.release("v0.1.1");
    fixture.succeeds(&["update"]);
    assert_eq!(fixture.pins(), [pair("0.1", "v0.1.1")]);
    assert_eq!(fixture.deployed("clone/tool"), "v0.1.1");
}

#[test]
fn update_reads_refs_afresh_beside_a_pinned_revision() {
    let fixture = Fixture::new(&["v0.1.0"]);
    let config = [
        ("held", format!("rev = {:?}", fixture.released("v0.1.0"))),
        ("range", "version = \"0.1\"".to_owned()),
        ("tip", "branch = \"main\"".to_owned()),
    ]
    .map(|(name, declared)| {
        format!(
            "[sources.{name}]\ngit = {TOOL_URL:?}\n{declared}\n\
             [targets.{name}]\npath = {name:?}\nsources = [{name:?}]\n"
        )
    })
    .concat();
    write(&fixture.project.join("phora.toml"), &config);
    fixture.succeeds(&["sync"]);
    fixture.release("v0.1.1");

    fixture.succeeds(&["update"]);
    assert_eq!(fixture.deployed("held"), "v0.1.0");
    assert_eq!(fixture.deployed("range"), "v0.1.1");
    assert_eq!(fixture.deployed("tip"), "v0.1.1");
}

fn moves(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|line| line.contains("moved for target"))
        .map(|line| line.trim_start_matches([' ', '!']))
        .collect()
}

#[test]
fn a_binding_warns_when_its_new_ref_moves_its_commit() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0", "v0.3.0"]);
    let at = |label: &str, tag: &str| format!("{label} ({})", short(&fixture.released(tag)));
    let moved = |target: &str, from: String, to: String| {
        format!("tool moved for target {target}: {from} → {to}")
    };
    let steps = [
        (["", ""], vec![]),
        (
            ["", "tag = \"v0.1.0\""],
            vec![moved("b", at("default", "v0.3.0"), at("v0.1.0", "v0.1.0"))],
        ),
        (
            ["tag = \"v0.2.0\"", "tag = \"v0.2.0\""],
            vec![
                moved("a", at("default", "v0.3.0"), at("v0.2.0", "v0.2.0")),
                moved("b", at("v0.1.0", "v0.1.0"), at("v0.2.0", "v0.2.0")),
            ],
        ),
        (
            ["version = \"0.1\"", "tag = \"v0.2.0\""],
            vec![moved("a", at("v0.2.0", "v0.2.0"), at("0.1", "v0.1.0"))],
        ),
        (["version = \">=0.1, <0.3\"", "tag = \"v0.2.0\""], vec![]),
        (
            ["version = \"0.3\"", "tag = \"v0.2.0\""],
            vec![moved("a", at(">=0.1, <0.3", "v0.1.0"), at("0.3", "v0.3.0"))],
        ),
        (["", "tag = \"v0.2.0\""], vec![]),
        (
            ["", ""],
            vec![moved("b", at("v0.2.0", "v0.2.0"), at("default", "v0.3.0"))],
        ),
        (["branch = \"main\"", ""], vec![]),
    ];

    for ([a, b], expected) in steps {
        fixture.configure("", &[("a", a), ("b", b)]);
        let stderr = fixture.succeeds(&["sync"]);
        assert_eq!(moves(&stderr), expected, "a: {a:?}, b: {b:?}");
        assert!(moves(&fixture.succeeds(&["sync"])).is_empty());
    }
}

#[test]
fn a_binding_warns_from_the_lock_in_a_fresh_checkout() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0"]);
    fixture.bind(&[("out", "0.1")]);
    fixture.succeeds(&["sync"]);
    for deployed in [
        fixture.root.path().join("state"),
        fixture.project.join("out"),
    ] {
        std::fs::remove_dir_all(deployed).expect("forget the deployment");
    }

    fixture.bind(&[("out", "0.2")]);
    assert_eq!(
        moves(&fixture.succeeds(&["sync"])),
        [format!(
            "tool moved for target out: 0.1 ({}) → 0.2 ({})",
            short(&fixture.released("v0.1.0")),
            short(&fixture.released("v0.2.0"))
        )]
    );
}

#[test]
fn a_new_binding_is_not_reported_as_moved() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0"]);
    fixture.bind(&[("kept", "0.1"), ("removed", "=0.1.0")]);
    fixture.succeeds(&["sync"]);

    fixture.bind(&[("kept", "0.1"), ("added", "0.2")]);
    assert!(moves(&fixture.succeeds(&["sync"])).is_empty());
}

#[test]
fn an_import_warns_under_the_name_its_binding_has() {
    let package = Package::new();
    package.fixture.release("v0.2.0");
    package.release("v1.0.0", "", "tag = \"v0.1.0\"");
    package.release("v1.1.0", "", "tag = \"v0.2.0\"");
    package.import("tag = \"v1.0.0\"", "");
    package.fixture.succeeds(&["sync"]);

    package.import("tag = \"v1.0.0\"", "tag = \"v1.1.0\"");
    let stderr = package.fixture.succeeds(&["sync"]);
    let commit = |tag: &str| commit_of(&package.package, tag)[..8].to_owned();
    let of_import = format!(
        "package moved for target out: v1.0.0 ({}) → v1.1.0 ({})",
        commit("v1.0.0"),
        commit("v1.1.0")
    );
    let of_tool = format!(
        "v0.1.0 ({}) → v0.2.0 ({})",
        short(&package.fixture.released("v0.1.0")),
        short(&package.fixture.released("v0.2.0"))
    );
    let moves = moves(&stderr);
    assert_eq!(moves.len(), 2, "{moves:?}");
    assert!(moves.contains(&of_import.as_str()), "{moves:?}");
    assert!(
        moves
            .iter()
            .any(|line| line.starts_with("tool moved") && line.ends_with(&of_tool)),
        "{moves:?}"
    );
}

struct Package {
    fixture: Fixture,
    package: PathBuf,
}

impl Package {
    fn new() -> Self {
        let fixture = Fixture::new(&["v0.1.0"]);
        let package = fixture.root.path().join("package");
        repository(&package);
        Self { fixture, package }
    }

    fn release(&self, tag: &str, source: &str, binding: &str) {
        let manifest = format!(
            "# {tag}\nversion = 1\n\n[sources.tool]\ngit = {TOOL_URL:?}\n{source}\n\n[targets.tool]\n\
             path = \"tool\"\n[targets.tool.sources.tool]\n{binding}\n"
        );
        commit(&self.package, "phora.toml", &manifest);
        common::run_git(&self.package, &["tag", tag]);
    }

    fn import(&self, source: &str, binding: &str) {
        write(
            &self.fixture.project.join("phora.toml"),
            &format!(
                "version = 1\n\n[sources.package]\npath = {:?}\ntransitive = true\n{source}\n\n\
                 [targets.out]\npath = \"out\"\n[targets.out.sources.package]\n{binding}\n",
                self.package.display().to_string()
            ),
        );
    }

    fn tag_of(&self, source: &str) -> Option<String> {
        let suffix = format!("%{source}");
        self.fixture
            .locked()
            .into_iter()
            .find(|entry| entry.name == source || entry.name.ends_with(&suffix))
            .unwrap_or_else(|| panic!("{source} is locked"))
            .tag
    }

    fn deployed(&self) -> String {
        self.fixture.deployed("out/tool")
    }
}

#[test]
fn a_transitive_source_resolves_and_keeps_its_range() {
    for binding in [false, true] {
        let package = Package::new();
        let import = |range: &str| {
            let range = format!("version = {range:?}");
            if binding {
                package.import("branch = \"main\"", &range);
            } else {
                package.import(&range, "");
            }
        };
        package.release("v1.0.0", "version = \"0.1\"", "");
        import("1");
        package.fixture.succeeds(&["sync"]);
        assert_eq!(package.tag_of("package").as_deref(), Some("v1.0.0"));
        assert_eq!(package.tag_of("tool").as_deref(), Some("v0.1.0"));

        package.fixture.release("v0.1.1");
        package.release("v1.1.0", "version = \"0.1\"", "");
        import(">=1");
        package.fixture.succeeds(&["sync", "--locked"]);
        package.fixture.succeeds(&["sync", "--frozen"]);
        package.fixture.succeeds(&["sync"]);
        assert_eq!(package.tag_of("package").as_deref(), Some("v1.0.0"));
        assert_eq!(package.tag_of("tool").as_deref(), Some("v0.1.0"));
        assert_eq!(package.deployed(), "v0.1.0");

        package.fixture.succeeds(&["update"]);
        assert_eq!(package.tag_of("package").as_deref(), Some("v1.1.0"));
        assert_eq!(package.tag_of("tool").as_deref(), Some("v0.1.1"));
        assert_eq!(package.deployed(), "v0.1.1");
    }
}

#[test]
fn a_range_edited_inside_a_dependency_keeps_its_pin() {
    let declared = |binding: bool, range: &str| {
        let range = format!("version = {range:?}");
        if binding {
            ("branch = \"main\"".to_owned(), range)
        } else {
            (range, String::new())
        }
    };
    for binding in [false, true] {
        let package = Package::new();
        let (source, bound) = declared(binding, "0.1");
        package.release("v1.0.0", &source, &bound);
        package.import("tag = \"v1.0.0\"", "");
        package.fixture.succeeds(&["sync"]);
        assert_eq!(package.tag_of("tool").as_deref(), Some("v0.1.0"));

        package.fixture.release("v0.1.1");
        let (source, bound) = declared(binding, ">=0.1");
        package.release("v1.1.0", &source, &bound);
        package.import("tag = \"v1.1.0\"", "");
        package.fixture.succeeds(&["sync"]);
        assert_eq!(package.tag_of("tool").as_deref(), Some("v0.1.0"));
        assert_eq!(package.deployed(), "v0.1.0");
    }
}

#[test]
fn the_cli_declares_a_range_on_a_source_and_on_a_binding() {
    let fixture = Fixture::new(&["v0.1.0", "v0.2.0"]);
    let config = fixture.project.join("phora.toml");
    let declared = || std::fs::read_to_string(&config).expect("read config");

    write(&config, "version = 1\n\n[targets.next]\npath = \"next\"\n");
    fixture.succeeds(&["add", TOOL_URL, "--to", "out", "--version", "0.1", "--yes"]);
    assert!(declared().contains("version = \"0.1\""), "{}", declared());
    fixture.succeeds(&["bind", "tool", "--to", "next", "--version", "0.2"]);
    fixture.succeeds(&["sync"]);
    assert_eq!(
        fixture.pins(),
        [pair("0.1", "v0.1.0"), pair("0.2", "v0.2.0")]
    );

    write(&config, "version = 1\n");
    fixture.succeeds(&["source", "add", TOOL_URL, "--version", "^0.2"]);
    assert!(declared().contains("version = \"^0.2\""), "{}", declared());

    for command in [
        &["add", TOOL_URL, "--to", "out", "--yes", "--version", "v0.1"][..],
        &["bind", "tool", "--to", "out", "--version", "v0.1"],
        &["source", "add", TOOL_URL, "--version", "v0.1"],
    ] {
        let before = declared();
        let stderr = fixture.fails(command);
        assert!(stderr.contains("invalid version range `v0.1`"), "{stderr}");
        assert_eq!(declared(), before);
    }
}

#[test]
fn the_cli_refuses_a_range_beside_another_ref() {
    let fixture = Fixture::new(&["v0.1.0"]);
    fixture.declare("0.1");
    let config = fixture.project.join("phora.toml");
    let before = std::fs::read_to_string(&config).expect("read config");
    for command in [
        &[
            "add",
            TOOL_URL,
            "--to",
            "out",
            "--name",
            "two",
            "--version",
            "0.1",
            "--tag",
            "v0.1.0",
        ][..],
        &[
            "bind",
            "tool",
            "--to",
            "out",
            "--as",
            "two",
            "--version",
            "0.1",
            "--branch",
            "main",
        ],
        &[
            "source",
            "add",
            TOOL_URL,
            "--name",
            "two",
            "--version",
            "0.1",
            "--tag",
            "v0.1.0",
        ],
    ] {
        let stderr = fixture.fails(command);
        assert!(
            stderr.contains("branch/tag/rev/version"),
            "{command:?}: {stderr}"
        );
        assert_eq!(
            std::fs::read_to_string(&config).expect("read config"),
            before
        );
    }
}
