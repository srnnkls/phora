#![allow(dead_code)]

use std::path::Path;

/// Refuse fixture git outside the temp sandbox, so it can never write a real repo.
pub fn assert_sandboxed(cwd: &Path) {
    let sandbox = std::env::temp_dir();
    let sandbox = sandbox.canonicalize().unwrap_or(sandbox);
    let target = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    assert!(
        target.starts_with(&sandbox),
        "fixture git refused outside temp sandbox: {} not under {}",
        target.display(),
        sandbox.display(),
    );
}

/// Removes the repository variables a git hook exports, such as `GIT_DIR`, from `command`.
pub fn clear_git_repository(command: &mut std::process::Command) -> &mut std::process::Command {
    static LOCAL_ENV_VARS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let local_env_vars = LOCAL_ENV_VARS.get_or_init(|| {
        let output = std::process::Command::new("git")
            .args(["rev-parse", "--local-env-vars"])
            .output()
            .expect("git lists its repository variables");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect()
    });
    for variable in local_env_vars {
        command.env_remove(variable);
    }
    command
}

/// Fixture `git` without git hook repository variables or user and system git config.
pub fn fixture_git() -> std::process::Command {
    let mut command = std::process::Command::new("git");
    clear_git_repository(&mut command)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

/// Runs fixture git in `directory` with an isolated config and a fixed identity.
pub fn run_git(directory: &Path, args: &[&str]) {
    assert_sandboxed(directory);
    let output = fixture_git()
        .current_dir(directory)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .expect("run fixture git");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The phora binary with home, cache, state, and git's user config under `root`, never the user's.
pub fn phora_command(root: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_phora"));
    command
        .env("HOME", root.join("home"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CONFIG_HOME", root.join("config"));
    command
}

/// Runs the phora binary in `directory`, with home, cache, and state under it.
pub fn run_phora(directory: &Path, args: &[&str]) -> std::process::Output {
    phora_command(directory)
        .current_dir(directory)
        .args(args)
        .output()
        .expect("run phora")
}

/// Runs phora like [`run_phora`], asserts success, and returns its stderr.
pub fn run_phora_ok(directory: &Path, args: &[&str]) -> String {
    let output = run_phora(directory, args);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "phora {args:?} failed:\n{stderr}");
    stderr
}

/// Replace each space-led duration token (`90ms`, `1.0s`) and its padding with ` <T>`.
pub fn scrub_durations(text: &str) -> String {
    text.split_inclusive('\n').map(scrub_line).collect()
}

fn scrub_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find(' ') {
        out.push_str(&rest[..start]);
        let after_spaces = rest[start..].trim_start_matches(' ');
        if let Some(len) = duration_len(after_spaces) {
            out.push_str(" <T>");
            rest = &after_spaces[len..];
        } else {
            out.push(' ');
            rest = &rest[start + 1..];
        }
    }
    out.push_str(rest);
    out
}

fn duration_len(text: &str) -> Option<usize> {
    let digits = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    if digits == 0 || !text.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let unit = ["ms", "s"]
        .into_iter()
        .find(|unit| text[digits..].starts_with(unit))?;
    let end = digits + unit.len();
    text[end..]
        .chars()
        .next()
        .is_none_or(char::is_whitespace)
        .then_some(end)
}
