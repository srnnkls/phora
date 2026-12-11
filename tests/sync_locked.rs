#![cfg(unix)]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

mod common;

use common::{run_git, run_phora, run_phora_ok};

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    /// Two local git sources; `editor` is synced into `dest` and pinned, `extra` is not declared yet.
    fn synced() -> Self {
        let dir = tempfile::tempdir().expect("fixture directory");
        let root = dir.path().to_path_buf();
        for name in ["editor", "extra"] {
            let source = root.join(name);
            fs::create_dir_all(source.join(name)).expect("source tree");
            fs::write(source.join(name).join("init.lua"), format!("-- {name}\n"))
                .expect("source file");
            run_git(&source, &["init", "-b", "main", "--template="]);
            run_git(&source, &["add", name]);
            run_git(&source, &["commit", "-m", "fixture"]);
        }
        let fixture = Self { _dir: dir, root };
        fixture.write_config(&["editor"]);
        run_phora_ok(&fixture.root, &["sync", "--no-hooks"]);
        fixture
    }

    fn write_config(&self, sources: &[&str]) {
        let mut declared = String::new();
        for name in sources {
            let path = self.root.join(name);
            let path = path.to_str().expect("source path");
            writeln!(
                declared,
                "[sources.{name}]\npath = {path:?}\nbranch = \"main\""
            )
            .expect("write to string");
        }
        fs::write(
            self.root.join("phora.toml"),
            format!(
                "version = 1\n[paths]\ncache = \"cache\"\nstate = \"state\"\n{declared}\
                 [targets.dest]\npath = {:?}\nsources = {sources:?}\n",
                self.root.join("dest").to_str().expect("dest path"),
            ),
        )
        .expect("config");
    }

    fn lock(&self) -> String {
        fs::read_to_string(self.root.join("phora.lock")).expect("lock")
    }

    fn empty_cache(&self) {
        fs::rename(self.root.join("cache"), self.root.join("cache-before")).expect("move cache");
    }

    fn deployed(&self, name: &str) -> PathBuf {
        self.root.join("dest").join(name)
    }
}

fn stderr_of(root: &Path, args: &[&str]) -> String {
    let output = run_phora(root, args);
    assert!(!output.status.success(), "phora {args:?} must fail");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn locked_sync_fetches_a_pinned_commit_missing_from_the_cache() {
    let fixture = Fixture::synced();
    let lock = fixture.lock();
    fixture.empty_cache();

    run_phora_ok(&fixture.root, &["sync", "--locked", "--no-hooks"]);

    assert_eq!(
        fixture.lock(),
        lock,
        "--locked fetches the pin without moving it"
    );
}

#[test]
fn frozen_sync_refuses_a_pinned_commit_missing_from_the_cache() {
    let fixture = Fixture::synced();
    fixture.empty_cache();

    stderr_of(&fixture.root, &["sync", "--frozen", "--no-hooks"]);
}

#[test]
fn locked_sync_refuses_a_source_the_lock_does_not_pin() {
    let fixture = Fixture::synced();
    let lock = fixture.lock();
    fixture.write_config(&["editor", "extra"]);

    let stderr = stderr_of(&fixture.root, &["sync", "--locked", "--no-hooks"]);

    assert!(
        stderr.contains(
            "source `extra` is not pinned in the lock; --locked requires every source to be pinned"
        ),
        "the refusal names the source and the flag; got:\n{stderr}"
    );
    assert_eq!(fixture.lock(), lock, "a refused sync writes no lock");
    assert!(
        !fixture.deployed("extra").exists(),
        "nothing of the unpinned source deploys"
    );

    run_phora_ok(&fixture.root, &["sync", "--no-hooks"]);
    assert!(
        fixture.deployed("extra").exists(),
        "a plain sync resolves it"
    );
}

/// A local source `s` holding `a.md` on `main`, bound to `dest` by the config `configure` writes.
struct LinkSource {
    _dir: tempfile::TempDir,
    root: PathBuf,
    source: PathBuf,
}

impl LinkSource {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("fixture directory");
        let root = dir.path().to_path_buf();
        let source = root.join("s");
        fs::create_dir_all(&source).expect("source tree");
        fs::write(source.join("a.md"), "main\n").expect("source file");
        run_git(&source, &["init", "-b", "main", "--template="]);
        run_git(&source, &["add", "a.md"]);
        run_git(&source, &["commit", "-m", "fixture"]);
        Self {
            _dir: dir,
            root,
            source,
        }
    }

    fn configure(&self, source_extra: &str) {
        fs::write(
            self.root.join("phora.toml"),
            format!(
                "version = 1\n[paths]\ncache = \"cache\"\nstate = \"state\"\n\
                 [sources.s]\npath = {:?}\n{source_extra}\
                 [targets.dest]\npath = {:?}\nsources = [\"s\"]\n",
                self.source.to_str().expect("source path"),
                self.root.join("dest").to_str().expect("dest path"),
            ),
        )
        .expect("config");
    }

    fn commit(&self, body: &str) {
        fs::write(self.source.join("a.md"), body).expect("source edit");
        run_git(&self.source, &["commit", "-q", "-am", "edit"]);
    }

    fn sync(&self, flags: &[&str]) {
        let mut args = vec!["sync", "--no-hooks"];
        args.extend_from_slice(flags);
        run_phora_ok(&self.root, &args);
    }

    fn lock(&self) -> String {
        fs::read_to_string(self.root.join("phora.lock")).expect("lock")
    }

    fn deployed(&self) -> PathBuf {
        self.root.join("dest/a.md")
    }
}

#[test]
fn locked_and_frozen_leave_the_lock_of_a_link_source_as_it_is() {
    let fixture = LinkSource::new();
    fixture.configure("branch = \"main\"\n");
    fixture.sync(&[]);
    let pinned = fixture.lock();
    fixture.configure("branch = \"main\"\ndeploy = \"link\"\n");

    fixture.sync(&["--frozen"]);

    assert_eq!(fixture.lock(), pinned, "--frozen keeps the pin on a switch");
    assert!(
        fs::symlink_metadata(fixture.deployed())
            .expect("deployed link")
            .is_symlink()
    );
    fixture.commit("b\n");
    fixture.sync(&["--locked"]);
    assert_eq!(
        fixture.lock(),
        pinned,
        "--locked keeps the pin of a link source"
    );

    fixture.sync(&[]);
    let linked = fixture.lock();
    assert!(linked.contains("resolved = \"link\""), "{linked}");
    fixture.commit("c\n");
    fixture.sync(&["--frozen"]);
    fixture.sync(&["--locked"]);

    assert_eq!(
        fixture.lock(),
        linked,
        "a new working-tree commit moves no pin"
    );
    assert_eq!(fs::read_to_string(fixture.deployed()).expect("link"), "c\n");
}

#[test]
fn a_link_source_on_a_branch_named_link_syncs_again() {
    let fixture = LinkSource::new();
    run_git(&fixture.source, &["branch", "link"]);
    fixture.configure("branch = \"link\"\ndeploy = \"link\"\n");

    fixture.sync(&[]);
    fixture.sync(&[]);

    assert_eq!(
        fs::read_to_string(fixture.deployed()).expect("link"),
        "main\n"
    );
}

#[test]
fn a_copy_source_never_takes_the_pin_of_a_link_entry() {
    let fixture = LinkSource::new();
    run_git(&fixture.source, &["checkout", "-q", "-b", "link"]);
    fixture.commit("tip\n");
    run_git(&fixture.source, &["checkout", "-q", "main"]);
    fixture.configure("branch = \"link\"\ndeploy = \"link\"\n");
    fixture.sync(&[]);
    fixture.configure("branch = \"link\"\n");

    fixture.sync(&[]);

    assert_eq!(
        fs::read_to_string(fixture.deployed()).expect("copy"),
        "tip\n",
        "the copy deploys the branch tip, not the working tree's HEAD"
    );
}

#[test]
fn rebuild_registry_admits_a_link_source_the_lock_does_not_hold() {
    let fixture = LinkSource::new();
    fixture.configure("branch = \"main\"\ndeploy = \"link\"\n");
    fixture.sync(&["--locked"]);
    assert!(
        !fixture.lock().contains("name = \"s\""),
        "{}",
        fixture.lock()
    );
    fs::remove_dir_all(fixture.root.join("state")).expect("lose the registry");
    run_phora_ok(&fixture.root, &["rebuild-registry"]);

    let output = run_phora(&fixture.root, &["sync", "--no-hooks", "--json"]);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("artifact_skipped"), "{stdout}");
    assert!(
        fs::symlink_metadata(fixture.deployed())
            .expect("deployed link")
            .is_symlink()
    );
}

#[test]
fn locked_and_frozen_write_no_local_lock_for_an_override_to_link() {
    let fixture = LinkSource::new();
    fixture.configure("branch = \"main\"\n");
    fixture.sync(&[]);
    let pinned = fixture.lock();
    fs::write(
        fixture.root.join("phora.local.toml"),
        format!(
            "[sources.s]\npath = {:?}\ndeploy = \"link\"\n",
            fixture.source.to_str().expect("source path")
        ),
    )
    .expect("local config");

    for flag in ["--locked", "--frozen"] {
        fixture.sync(&[flag]);

        assert!(
            !fixture.root.join("phora.local.lock").exists(),
            "{flag} writes no local lock"
        );
        assert_eq!(fixture.lock(), pinned, "{flag} keeps the base pin");
    }
    assert!(
        fs::symlink_metadata(fixture.deployed())
            .expect("deployed link")
            .is_symlink()
    );
}
