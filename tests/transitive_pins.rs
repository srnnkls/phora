#![cfg(unix)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use phora::lock::{Lock, LockedSource};
use tempfile::TempDir;

mod common;

/// `project` imports `outer`, which imports `inner`, which imports `core`; each package
/// publishes one file of its own.
struct Chain {
    root: TempDir,
    project: PathBuf,
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

fn url(package: &str) -> String {
    format!("https://example.invalid/fixture/{package}.git")
}

fn import(package: &str, source: &str, binding: &str) -> String {
    format!(
        "[sources.{package}]\ngit = {:?}\ntransitive = true\n{source}\n\
         [targets.{package}]\npath = {package:?}\n[targets.{package}.sources.{package}]\n{binding}\n",
        url(package)
    )
}

impl Chain {
    /// `source` and `binding` declare the ref of both nested imports.
    fn new(source: &str, binding: &str) -> Self {
        let root = tempfile::tempdir().expect("sandbox");
        let project = root.path().join("project");
        std::fs::create_dir_all(&project).expect("mkdir");
        let chain = Self { root, project };
        chain.map(&["outer", "second", "inner", "core"]);
        chain.publish("core", "one", "");
        chain.publish("inner", "one", &import("core", source, binding));
        chain.publish("outer", "one", &import("inner", source, binding));
        chain.consume(&["outer"]);
        chain
    }

    fn map(&self, packages: &[&str]) {
        let mut config = String::new();
        for package in packages {
            let _ = writeln!(
                config,
                "[url {:?}]\n\tinsteadOf = {}",
                self.package(package).display().to_string(),
                url(package)
            );
            let repository = self.package(package);
            std::fs::create_dir_all(&repository).expect("mkdir");
            common::run_git(&repository, &["init", "-q", "-b", "main", "--template="]);
        }
        write(&self.root.path().join("gitconfig"), &config);
    }

    fn package(&self, package: &str) -> PathBuf {
        self.root.path().join(package)
    }

    /// Commits `package`, then moves its `v1` tag and `dev` branch to the commit.
    fn publish(&self, package: &str, text: &str, imports: &str) {
        let repository = self.package(package);
        write(&repository.join(format!("{package}.md")), text);
        write(
            &repository.join("phora.toml"),
            &format!("version = 1\n\n{imports}"),
        );
        common::run_git(&repository, &["add", "."]);
        common::run_git(&repository, &["commit", "-qm", text]);
        common::run_git(&repository, &["tag", "-f", "v1"]);
        common::run_git(&repository, &["branch", "-f", "dev"]);
    }

    fn advance(&self, package: &str, text: &str) {
        let manifest = std::fs::read_to_string(self.package(package).join("phora.toml"))
            .expect("published manifest");
        let imports = manifest.replace("version = 1\n\n", "");
        self.publish(package, text, &imports);
    }

    fn consume(&self, packages: &[&str]) {
        let mut config = "version = 1\n".to_owned();
        for package in packages {
            let _ = write!(
                config,
                "\n[sources.{package}]\ngit = {:?}\ntransitive = true\n\
                 [targets.{package}]\npath = \"out/{package}\"\nsources = [{package:?}]\n",
                url(package)
            );
        }
        write(&self.project.join("phora.toml"), &config);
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

    fn deployed(&self, file: &str) -> String {
        std::fs::read_to_string(self.project.join("out").join(file))
            .unwrap_or_else(|error| panic!("{file}: {error}"))
    }

    fn assert_chain(&self, outer: &str, inner: &str, core: &str) {
        assert_eq!(
            [
                self.deployed("outer/outer.md"),
                self.deployed("outer/inner/inner.md"),
                self.deployed("outer/inner/core/core.md"),
            ],
            [outer, inner, core]
        );
    }

    fn lock_text(&self) -> String {
        std::fs::read_to_string(self.project.join("phora.lock")).expect("read lock")
    }

    fn lock(&self) -> Lock {
        toml::from_str(&self.lock_text()).expect("parse lock")
    }

    fn head(&self, package: &str) -> String {
        let output = common::fixture_git()
            .current_dir(self.package(package))
            .args(["rev-parse", "HEAD"])
            .output()
            .expect("rev-parse");
        String::from_utf8(output.stdout)
            .expect("utf-8 commit")
            .trim()
            .to_owned()
    }

    fn hide(&self, packages: &[&str]) {
        for package in packages {
            std::fs::rename(
                self.package(package),
                self.root.path().join(format!("{package}-gone")),
            )
            .expect("hide the remote");
        }
    }
}

fn imports_of<'l>(lock: &'l Lock, package: &str) -> Vec<&'l LockedSource> {
    let suffix = format!("%{package}");
    lock.sources
        .iter()
        .filter(|entry| entry.name.ends_with(&suffix))
        .collect()
}

#[test]
fn sync_holds_a_nested_import_until_update() {
    for (source, binding) in [
        ("", ""),
        ("branch = \"main\"", ""),
        ("tag = \"v1\"", ""),
        ("", "branch = \"dev\""),
        ("branch = \"main\"", "tag = \"v1\""),
    ] {
        let chain = Chain::new(source, binding);
        chain.succeeds(&["sync"]);
        chain.assert_chain("one", "one", "one");
        let locked = chain.lock_text();

        chain.advance("core", "two");
        chain.advance("inner", "two");
        for policy in [&["sync"][..], &["sync", "--locked"], &["sync", "--frozen"]] {
            chain.succeeds(policy);
            chain.assert_chain("one", "one", "one");
            assert_eq!(chain.lock_text(), locked, "{source}{binding}: {policy:?}");
        }

        chain.succeeds(&["update"]);
        chain.assert_chain("one", "two", "two");
        let lock = chain.lock();
        for package in ["inner", "core"] {
            let pins = imports_of(&lock, package);
            assert_eq!(pins.len(), 1, "{pins:?}");
            assert_eq!(pins[0].commit, chain.head(package));
        }
    }
}

#[test]
fn an_unchanged_sync_reaches_no_nested_remote() {
    let chain = Chain::new("branch = \"main\"", "");
    chain.succeeds(&["sync"]);
    chain.hide(&["outer", "inner", "core"]);

    chain.succeeds(&["sync"]);
    chain.assert_chain("one", "one", "one");
}

#[test]
fn a_nested_import_that_is_new_or_names_a_new_ref_resolves_afresh() {
    let chain = Chain::new("branch = \"main\"", "");
    chain.succeeds(&["sync"]);
    chain.advance("core", "two");
    chain.advance("inner", "two");

    chain.publish("outer", "two", &import("inner", "tag = \"v1\"", ""));
    chain.succeeds(&["sync"]);
    chain.assert_chain("one", "one", "one");
    write(
        &chain.project.join("phora.toml"),
        &std::fs::read_to_string(chain.project.join("phora.toml"))
            .expect("config")
            .replace("transitive = true", "transitive = true\ntag = \"v1\""),
    );

    for policy in ["--locked", "--frozen"] {
        let (success, stderr) = chain.run(&["sync", policy]);
        assert!(!success && stderr.contains("outer"), "{policy}: {stderr}");
    }
    chain.succeeds(&["sync"]);
    chain.assert_chain("two", "two", "one");
}

#[test]
fn a_nested_import_the_lock_does_not_pin_is_refused_by_name() {
    let chain = Chain::new("branch = \"main\"", "");
    chain.succeeds(&["sync"]);
    let mut lock = chain.lock();
    lock.sources.retain(|entry| !entry.name.ends_with("%core"));
    let text = toml::to_string(&lock).expect("serialize lock");
    write(&chain.project.join("phora.lock"), &text);

    for policy in ["--locked", "--frozen"] {
        let (success, stderr) = chain.run(&["sync", policy]);
        assert!(!success, "{policy} accepted an unpinned import");
        assert!(
            stderr.contains("`core` at depth 3") && stderr.contains(policy),
            "{policy}: {stderr}"
        );
    }
}

#[test]
fn two_parents_hold_their_own_pin_of_one_package() {
    let chain = Chain::new("branch = \"main\"", "");
    chain.succeeds(&["sync"]);
    chain.advance("inner", "two");
    chain.publish("second", "one", &import("inner", "branch = \"main\"", ""));
    chain.consume(&["outer", "second"]);

    for policy in [&["sync"][..], &["sync", "--locked"], &["sync", "--frozen"]] {
        chain.succeeds(policy);
        assert_eq!(chain.deployed("outer/inner/inner.md"), "one", "{policy:?}");
        assert_eq!(chain.deployed("second/inner/inner.md"), "two", "{policy:?}");
    }
}

#[test]
fn a_build_reads_nested_imports_at_their_pins() {
    let chain = Chain::new("branch = \"main\"", "");
    write(
        &chain.project.join("phora.toml"),
        &format!(
            "version = 1\n\n[sources.outer]\ngit = {:?}\ntransitive = true\n\n\
             [sources.built]\nbuild = {{ inputs = [\"outer\"], \
             run = \"cp -R $PHORA_INPUT/outer $PHORA_OUTPUT/\" }}\n\n\
             [targets.built]\npath = \"out\"\nsources = [\"built\"]\n",
            url("outer")
        ),
    );
    chain.succeeds(&["sync"]);
    chain.advance("core", "two");
    chain.advance("inner", "two");

    for policy in [&["sync"][..], &["sync", "--locked"], &["sync", "--frozen"]] {
        chain.succeeds(policy);
        chain.assert_chain("one", "one", "one");
    }
    chain.succeeds(&["update"]);
    chain.assert_chain("one", "two", "two");
}

/// Phora 0.9.0 and older moved a nested import's files and left its own entry behind.
#[test]
fn a_lock_whose_import_entry_fell_behind_keeps_the_deployed_commit() {
    for policy in [&["sync"][..], &["sync", "--locked"], &["sync", "--frozen"]] {
        let chain = Chain::new("branch = \"main\"", "");
        chain.succeeds(&["sync"]);
        let behind = chain.head("inner");
        chain.advance("inner", "two");
        chain.succeeds(&["update"]);
        let mut lock = chain.lock();
        for entry in &mut lock.sources {
            if entry.name.ends_with("%inner") {
                entry.commit.clone_from(&behind);
            }
        }
        let text = toml::to_string(&lock).expect("serialize lock");
        write(&chain.project.join("phora.lock"), &text);
        chain.advance("inner", "three");

        let stderr = chain.succeeds(policy);
        assert!(!stderr.contains("moved for target"), "{stderr}");
        chain.assert_chain("one", "two", "one");
        let lock = chain.lock();
        let [entry] = imports_of(&lock, "inner")[..] else {
            panic!("one entry for inner");
        };
        assert_ne!(entry.commit, behind, "{policy:?}");
    }
}
