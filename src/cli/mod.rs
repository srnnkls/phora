//! Command-line surface.

mod add;
mod bind;
mod cache;
mod config_edit;
mod gc;
mod json;
mod progress;
mod query;
mod render;
mod sync;
mod trust;

#[cfg(test)]
mod tests;

#[cfg(test)]
use {
    crate::config::{Host, LayoutKind},
    crate::sync::inspect::ArtifactState,
    add::{
        AddRequest, MissingTarget, MissingTargetDecider, add_to_default_target, add_with_binds,
        insert_source_with_ref, run_add,
    },
    render::state_label,
};

use config_edit::BindRefinement;

pub(crate) use query::PreviewSelectors;

#[cfg(test)]
pub(crate) use {
    query::{PreviewPlan, preview_plan},
    render::{render_preview_json, render_preview_tree},
};

pub use add::{AddTarget, insert_source, parse_add_url};
pub use config_edit::remove_source;
pub use query::{
    ArtifactStatus, CheckMatchReport, SourceResolution, SourceRow, SourceSummary, TargetDetail,
    TargetListing, TargetRow, WhereFilter, WhereMatch, check_match_cmd, list_statuses,
    source_listing, source_summary, target_detail, target_listing, targets_receiving, where_cmd,
};
pub use sync::{load_locks, write_locks};

use std::collections::{BTreeMap, BTreeSet};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use crate::config::{Config, ParsedSource, merge_configs};
use crate::error::{Error, Result};
use crate::mount::NormalPath;
use crate::paths::state_root_for;
use crate::projection::model::TargetName;
use crate::source::{GitBackend, HttpBackend, RouterBackend};
use crate::source::{SourceName, VersionRange};
use crate::sync::state::lifecycle::{self, ProjectRoot, StateDirPath, StateRoot};
use crate::sync::state::{FileStateStore, StateError, StateLock, StateStore};
use crate::sync::{
    Conflict, ConflictKind, ConflictResolver, PrunePolicy, PruneScope, Resolution, SourcePolicy,
};
use std::str::FromStr;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(
    name = "phora",
    version,
    about = "A git-based artifact package manager and multiplexer for content-addressed file distribution"
)]
pub struct Cli {
    /// Run in this project directory, including relative paths and hooks.
    #[arg(short = 'C', long, global = true, value_name = "DIRECTORY")]
    pub directory: Option<PathBuf>,
    /// Wait this long for another phora process holding the project lock; 0 fails at once.
    #[arg(
        long,
        global = true,
        value_name = "SECONDS",
        env = "PHORA_LOCK_TIMEOUT",
        default_value = "120",
        value_parser = parse_seconds
    )]
    pub lock_timeout: Duration,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Parse a URL, add a source, and optionally bind it to one or more targets.
    Add {
        url: String,
        #[arg(long = "to")]
        to: Vec<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        /// Follow the newest version tag a Cargo-style range allows, such as `0.1`.
        #[arg(long, value_name = "RANGE")]
        version: Option<VersionRange>,
        /// Scope the NEW source's offer to `root` (source-owned, not a binding).
        #[arg(long)]
        root: Option<String>,
        /// Keep only matching paths in the NEW source's offer (repeatable; source-owned).
        #[arg(long = "include")]
        include: Vec<String>,
        /// Drop matching paths from the NEW source's offer (repeatable; source-owned).
        #[arg(long = "exclude")]
        exclude: Vec<String>,
        /// Create a missing `--to` target without confirming.
        #[arg(long = "yes", short = 'y')]
        assume_yes: bool,
        #[arg(long)]
        local: bool,
        #[arg(long)]
        symlink: bool,
        #[arg(long, conflicts_with_all = ["local", "symlink", "root", "include", "exclude"])]
        history: bool,
        #[arg(long = "as")]
        r#as: Option<String>,
    },
    /// Remove a source, unbind it everywhere, and remove what it deployed (alias for `source rm`).
    Rm { name: String },
    /// Fetch sources and project them to targets.
    Sync {
        #[arg(long)]
        prune: bool,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        no_hooks: bool,
        #[arg(long)]
        no_transitive_hooks: bool,
        /// Refuse a source the lock does not pin; locked pins are still fetched when missing.
        #[arg(long, conflicts_with = "frozen")]
        locked: bool,
        /// Like `--locked`, and fetch nothing: every pin must already be cached.
        #[arg(long)]
        frozen: bool,
        /// Never draw live progress, even on a terminal.
        #[arg(long)]
        no_progress: bool,
        /// Emit one NDJSON record per event on stdout instead of human output.
        #[arg(long)]
        json: bool,
        #[arg(long, short = 'j')]
        jobs: Option<usize>,
    },
    /// Bump the lock to latest, then sync.
    Update {
        source: Option<String>,
        /// Remove managed artifacts absent after updating, including generated links.
        #[arg(long)]
        prune: bool,
    },
    /// Show sources and deployment state.
    List {
        #[arg(long)]
        plan: bool,
        /// Report registry records whose target left config, with their on-disk paths.
        #[arg(long)]
        orphans: bool,
    },
    /// Verify deployed files by hashing contents.
    Verify,
    /// Query the global registry.
    Where {
        #[arg(long)]
        digest: Option<String>,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        artifact: Option<String>,
        #[arg(long)]
        commit: Option<String>,
    },
    /// Permanently stop managing an artifact, keeping its files.
    Eject {
        artifact: String,
        #[arg(long)]
        source: String,
        #[arg(long)]
        target: String,
    },
    /// Resume managing a previously ejected artifact.
    Uneject {
        artifact: String,
        #[arg(long)]
        source: String,
        #[arg(long)]
        target: String,
    },
    /// Rebuild the global registry from lock and on-disk targets.
    RebuildRegistry,
    /// Debug include/exclude matching for a path.
    CheckMatch {
        #[arg(long)]
        source: String,
        path: String,
    },
    /// Manage sources (`add`, `rm`, `list`, `show`).
    Source {
        #[command(subcommand)]
        cmd: SourceCmd,
    },
    /// Manage targets (`add`, `rm`, `list`, `show`).
    Target {
        #[command(subcommand)]
        cmd: TargetCmd,
    },
    /// Maintain the shared cache (`prune`).
    Cache {
        #[command(subcommand)]
        cmd: cache::CacheCmd,
    },
    /// Review state dirs that are not live: drop the dead ones, release their dangling links and prune the content store.
    Gc(gc::GcArgs),
    /// Bind one or more sources to a target, optionally refining each binding.
    Bind {
        #[arg(required = true)]
        sources: Vec<String>,
        #[arg(long, required = true)]
        to: Vec<String>,
        #[arg(long)]
        local: bool,
        #[arg(long, conflicts_with_all = ["root", "take"])]
        history: bool,
        #[arg(long = "as")]
        r#as: Option<String>,
        #[arg(long)]
        root: Option<String>,
        #[arg(long = "take")]
        take: Vec<String>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        rev: Option<String>,
        /// Follow the newest version tag a Cargo-style range allows, such as `0.1`.
        #[arg(long, value_name = "RANGE")]
        version: Option<VersionRange>,
        /// Offer of a transitive source to bind; `default` when omitted.
        #[arg(long)]
        offer: Option<String>,
    },
    /// Remove one or more bindings from a target by their identity.
    Unbind {
        #[arg(required = true)]
        sources: Vec<String>,
        #[arg(long)]
        from: String,
        #[arg(long)]
        local: bool,
    },
    /// Inspect and approve transitive (composed-dep) hooks before they run.
    Trust {
        source: Option<String>,
        #[arg(long)]
        list: bool,
        #[arg(long)]
        revoke: bool,
        /// Print a dep file (or list a dep directory) at the recorded commit, offline.
        #[arg(long, value_name = "PATH")]
        show: Option<String>,
    },
    /// Show an offline deployment preview from the lock.
    Preview {
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        target: Option<String>,
        #[arg(long)]
        files: bool,
        #[arg(long)]
        json: bool,
    },
    /// Attribute a path's offer/take decision under a target, offline.
    Explain {
        target: String,
        source: String,
        path: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum SourceCmd {
    /// Parse a URL and add a source to the config (same as top-level `add`).
    Add {
        url: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        /// Follow the newest version tag a Cargo-style range allows, such as `0.1`.
        #[arg(long, value_name = "RANGE")]
        version: Option<VersionRange>,
        /// Scope the NEW source's offer to `root` (source-owned, not a binding).
        #[arg(long)]
        root: Option<String>,
        /// Keep only matching paths in the NEW source's offer (repeatable; source-owned).
        #[arg(long = "include")]
        include: Vec<String>,
        /// Drop matching paths from the NEW source's offer (repeatable; source-owned).
        #[arg(long = "exclude")]
        exclude: Vec<String>,
        #[arg(long)]
        local: bool,
        #[arg(long)]
        symlink: bool,
    },
    /// Remove a source, unbind it everywhere, and remove what it deployed.
    Rm { name: String },
    /// List sources over the merged config.
    List,
    /// Show one source's effective config and the targets that deploy it.
    Show { name: String },
}

#[derive(Subcommand, Debug)]
pub enum TargetCmd {
    /// Add a target with a path and optional layout.
    Add {
        name: String,
        #[arg(long)]
        path: String,
        #[arg(long)]
        layout: Option<String>,
        #[arg(long)]
        local: bool,
    },
    /// Remove a target.
    Rm {
        name: String,
        #[arg(long)]
        local: bool,
        /// Remove the target block even while it still has deployed artifacts.
        #[arg(long)]
        force: bool,
    },
    /// List targets over the merged config.
    List,
    /// Show one target's effective config, bound sources, and deployment state.
    Show { name: String },
}

/// 75 is `EX_TEMPFAIL` (sysexits.h): a contended lock is "busy, retry", not a hard failure.
#[must_use]
pub fn exit_code(err: &Error) -> i32 {
    match err {
        Error::StateCtx(StateError::Lock(_)) => 75,
        _ => 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliOutcome {
    Success,
    Failure,
}

impl CliOutcome {
    #[must_use]
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Success => 0,
            Self::Failure => 1,
        }
    }
}

fn parse_seconds(raw: &str) -> std::result::Result<Duration, std::num::ParseIntError> {
    raw.parse().map(Duration::from_secs)
}

fn completed(result: Result<()>) -> Result<CliOutcome> {
    result.map(|()| CliOutcome::Success)
}

pub fn run(cli: Cli) -> Result<()> {
    run_with_outcome(cli).map(drop)
}

#[expect(clippy::too_many_lines, reason = "one arm per subcommand")]
pub fn run_with_outcome(cli: Cli) -> Result<CliOutcome> {
    if let Some(directory) = cli.directory {
        std::env::set_current_dir(&directory).map_err(|error| {
            Error::Config(format!("enter project {}: {error}", directory.display()))
        })?;
    }
    match cli.command {
        cmd @ Command::Add { .. } => completed(dispatch_add(cmd)),
        Command::Rm { name }
        | Command::Source {
            cmd: SourceCmd::Rm { name },
        } => run_source_rm(&name, cli.lock_timeout),
        cmd @ (Command::Sync { .. } | Command::Update { .. }) => {
            dispatch_sync(cmd, cli.lock_timeout)
        }
        Command::List { plan, orphans } => {
            completed(query::run_list(query::ListView::from_flags(plan, orphans)))
        }
        Command::Verify => run_verify(),
        Command::Where {
            digest,
            source,
            artifact,
            commit,
        } => {
            let filter = WhereFilter {
                digest,
                source,
                artifact,
                commit,
            };
            let config = load_config()?;
            let matches = where_cmd(&open_project_registry(&config)?, &filter)?;
            render::print_where_matches(&matches, &filter);
            Ok(CliOutcome::Success)
        }
        Command::Eject {
            artifact,
            source,
            target,
        } => {
            let (config, cache_git) = load_composed_config()?;
            let (registry, _guard) = lock_project_registry(&config, cli.lock_timeout)?;
            let backend = GitBackend::new(cache_git);
            match crate::sync::eject(&config, &registry, &artifact, &source, &target, &backend)? {
                Some(clone) => println!(
                    "ejected {source}/{artifact} from {target} into a standalone clone at {}; \
                     add it to .gitignore or make it a submodule",
                    clone.display()
                ),
                None => println!("ejected {source}/{artifact} from {target} (files kept)"),
            }
            Ok(CliOutcome::Success)
        }
        Command::Uneject {
            artifact,
            source,
            target,
        } => {
            let (config, _) = load_composed_config()?;
            let (registry, _guard) = lock_project_registry(&config, cli.lock_timeout)?;
            crate::sync::uneject(&config, &registry, &artifact, &source, &target)?;
            println!("unejected {source}/{artifact} in {target}");
            Ok(CliOutcome::Success)
        }
        Command::RebuildRegistry => completed(sync::run_rebuild_registry(cli.lock_timeout)),
        Command::CheckMatch { source, path } => {
            let source = load_source(&source)?;
            let report = check_match_cmd(&source, &path);
            render::print_check_match(&source, &path, &report);
            Ok(CliOutcome::Success)
        }
        Command::Source { cmd } => completed(run_source(cmd)),
        Command::Target { cmd } => completed(run_target(cmd)),
        Command::Cache { cmd } => completed(cache::run_cache(cmd)),
        Command::Gc(args) => gc::run_gc(args),
        cmd @ Command::Bind { .. } => completed(dispatch_bind(cmd)),
        Command::Unbind {
            sources,
            from,
            local,
        } => completed(bind::run_unbind(&sources, &from, local)),
        cmd @ Command::Trust { .. } => completed(dispatch_trust(cmd, cli.lock_timeout)),
        Command::Preview {
            source,
            target,
            files,
            json,
        } => completed(query::run_preview(
            &PreviewSelectors {
                source,
                target,
                files,
            },
            json,
        )),
        Command::Explain {
            target,
            source,
            path,
        } => completed(query::run_explain(&target, &source, path.as_deref())),
    }
}

/// The merged config with the offline-composed transitive targets, and the git cache it read.
fn load_composed_config() -> Result<(Config, PathBuf)> {
    let cwd = std::env::current_dir()?;
    let mut config = merge_configs(load_config()?, load_local_config(&cwd)?);
    let cache_git = crate::paths::cache_root_for(config.paths.cache.as_deref(), &cwd)?.join("git");
    query::inject_offline_graph(&mut config, &cwd, cache_git.clone())?;
    Ok((config, cache_git))
}

fn dispatch_sync(cmd: Command, lock_timeout: Duration) -> Result<CliOutcome> {
    match cmd {
        Command::Sync {
            prune,
            force,
            no_hooks,
            no_transitive_hooks,
            locked,
            frozen,
            no_progress,
            json,
            jobs,
        } => sync::run_sync(
            sync::prune_policy(prune),
            force,
            no_hooks,
            no_transitive_hooks,
            match (locked, frozen) {
                (_, true) => SourcePolicy::Frozen,
                (true, false) => SourcePolicy::Locked,
                (false, false) => SourcePolicy::Reuse,
            },
            no_progress,
            json,
            None,
            jobs,
            lock_timeout,
        ),
        Command::Update { source, prune } => {
            sync::run_update(source.as_deref(), prune, lock_timeout)
        }
        _ => unreachable!("dispatch_sync only receives Sync or Update"),
    }
}

fn dispatch_add(cmd: Command) -> Result<()> {
    let Command::Add {
        url,
        to,
        name,
        branch,
        tag,
        version,
        root,
        include,
        exclude,
        assume_yes,
        local,
        symlink,
        history,
        r#as,
    } = cmd
    else {
        unreachable!("dispatch_add only handles Command::Add")
    };
    let refinement = BindRefinement {
        r#as,
        history,
        ..BindRefinement::default()
    };
    add::run_add(add::AddRequest {
        url: &url,
        targets: &to,
        name,
        branch,
        tag,
        version,
        root,
        include,
        exclude,
        local,
        symlink,
        assume_yes,
        refinement: &refinement,
    })
}

fn run_verify() -> Result<CliOutcome> {
    let cwd = std::env::current_dir()?;
    let base = load_config()?;
    let local = load_local_config(&cwd)?;
    let mut config = crate::config::merge_configs(base, local);

    let registry = open_project_registry(&config)?;
    let (base_lock, local_lock) = load_locks(&cwd)?;
    let mut lock = base_lock.map_or_else(
        || local_lock.clone(),
        |base| Some(crate::lock::merge_locks(&base, local_lock.as_ref())),
    );

    let cache_git = crate::paths::cache_root_for(config.paths.cache.as_deref(), &cwd)?.join("git");
    let backend = build_router(&config, cache_git)?;
    let mut parsed = config.parsed_sources()?;
    let mut remotes = crate::sync::resolved_remotes(&config, &parsed)?;
    crate::sync::inject_composed_graph(
        &mut config,
        &mut parsed,
        &mut remotes,
        &backend,
        lock.as_mut(),
    );

    let report = crate::sync::verify(&config, &registry, lock.as_ref(), &backend)?;
    render::print_verify(&report);
    if report.is_clean() {
        Ok(CliOutcome::Success)
    } else {
        Ok(CliOutcome::Failure)
    }
}

fn dispatch_trust(cmd: Command, lock_timeout: Duration) -> Result<()> {
    let Command::Trust {
        source,
        list,
        revoke,
        show,
    } = cmd
    else {
        unreachable!("dispatch_trust only handles Command::Trust")
    };
    trust::run_trust(
        source.as_deref(),
        list,
        revoke,
        show.as_deref(),
        lock_timeout,
    )
}

fn dispatch_bind(cmd: Command) -> Result<()> {
    let Command::Bind {
        sources,
        to,
        local,
        history,
        r#as,
        root,
        take,
        branch,
        tag,
        rev,
        version,
        offer,
    } = cmd
    else {
        unreachable!("dispatch_bind only handles Command::Bind")
    };
    bind::run_bind(
        &sources,
        &to,
        local,
        &BindRefinement {
            r#as,
            root,
            branch,
            tag,
            rev,
            version,
            take: take
                .iter()
                .map(|t| config_edit::TakeArg::parse(t))
                .collect(),
            history,
            offer,
        },
    )
}

fn run_source(cmd: SourceCmd) -> Result<()> {
    match cmd {
        SourceCmd::Add {
            url,
            name,
            branch,
            tag,
            version,
            root,
            include,
            exclude,
            local,
            symlink,
        } => add::run_add(add::AddRequest {
            url: &url,
            targets: &[],
            name,
            branch,
            tag,
            version,
            root,
            include,
            exclude,
            local,
            symlink,
            assume_yes: false,
            refinement: &BindRefinement::default(),
        }),
        SourceCmd::Rm { .. } => unreachable!("source rm dispatches before run_source"),
        SourceCmd::List => {
            render::print_source_rows(&source_listing(&load_config()?)?);
            Ok(())
        }
        SourceCmd::Show { name } => {
            render::print_source_summary(&source_summary(&load_config()?, &name)?);
            Ok(())
        }
    }
}

fn read_config_text(path: &str) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("version = 1\n".to_owned()),
        Err(e) => Err(Error::Config(format!("read {path}: {e}"))),
    }
}

/// Removes the source from config, then prunes what it deployed with a sync scoped to its records,
/// to the binding identities it held before the edit, and to the composed targets it rooted.
fn run_source_rm(name: &str, lock_timeout: Duration) -> Result<CliOutcome> {
    let cwd = std::env::current_dir()?;
    let before = merge_configs(load_config()?, load_local_config(&cwd)?);
    let scope = PruneScope {
        sources: BTreeSet::from([name.to_owned()]),
        bindings: bindings_of(&before, name),
        targets: composed_targets_rooted_at(before, &cwd, name)?,
    };
    let main = read_config_text("phora.toml")?;
    let local = read_config_text("phora.local.toml")?;
    let result = config_edit::remove_source(&main, &local, name)?;
    if result.main != main {
        std::fs::write("phora.toml", &result.main)?;
    }
    if result.local != local {
        std::fs::write("phora.local.toml", &result.local)?;
    }
    render::print_source_removed(name);
    let config = merge_configs(load_config()?, load_local_config(Path::new("."))?);
    let deployed = open_project_registry(&config)?
        .all_artifacts()?
        .iter()
        .any(|record| scope.covers(record));
    if !deployed {
        return Ok(CliOutcome::Success);
    }
    sync::run_sync(
        PrunePolicy::RemoveOrphansOf(scope),
        false,
        false,
        false,
        SourcePolicy::Reuse,
        false,
        false,
        None,
        None,
        lock_timeout,
    )
}

/// The binding identities each target gives `name`, by target.
fn bindings_of(config: &Config, name: &str) -> BTreeMap<String, BTreeSet<String>> {
    config
        .targets
        .iter()
        .map(|(target_name, target)| {
            let identities: BTreeSet<String> = target
                .bindings()
                .filter(|(identity, binding)| binding.effective_source(identity) == name)
                .map(|(identity, _)| identity.to_owned())
                .collect();
            (target_name.clone(), identities)
        })
        .filter(|(_, identities)| !identities.is_empty())
        .collect()
}

/// The composed targets that `name`'s bindings root, resolved offline from `config`.
fn composed_targets_rooted_at(
    mut config: Config,
    cwd: &Path,
    name: &str,
) -> Result<BTreeSet<String>> {
    let identities: BTreeSet<String> = config
        .targets
        .values()
        .flat_map(|target| target.offer_bindings.iter().flatten())
        .filter(|offer| offer.source() == name)
        .map(|offer| offer.identity.clone())
        .collect();
    if identities.is_empty() {
        return Ok(BTreeSet::new());
    }
    let cache_git = crate::paths::cache_root_for(config.paths.cache.as_deref(), cwd)?.join("git");
    Ok(query::inject_offline_graph(&mut config, cwd, cache_git)?
        .into_iter()
        .filter(|composed| identities.contains(&composed.import))
        .map(|composed| composed.name)
        .collect())
}

fn run_target(cmd: TargetCmd) -> Result<()> {
    match cmd {
        TargetCmd::Add {
            name,
            path,
            layout,
            local,
        } => run_target_add(&name, &path, layout.as_deref(), local),
        TargetCmd::Rm { name, local, force } => run_target_rm(&name, local, force),
        TargetCmd::List => {
            render::print_target_rows(&target_listing(&load_config()?));
            Ok(())
        }
        TargetCmd::Show { name } => {
            let config = load_config()?;
            let cwd = std::env::current_dir()?;
            let cache_git =
                crate::paths::cache_root_for(config.paths.cache.as_deref(), &cwd)?.join("git");
            let backend = GitBackend::new(cache_git);
            render::print_target_detail(&target_detail(
                &config,
                &open_project_registry(&config)?,
                &backend,
                &name,
            )?);
            Ok(())
        }
    }
}

fn target_config_file(local: bool) -> &'static str {
    if local {
        "phora.local.toml"
    } else {
        "phora.toml"
    }
}

fn run_target_add(name: &str, path: &str, layout: Option<&str>, local: bool) -> Result<()> {
    TargetName::from_str(name)?;
    let file = target_config_file(local);
    let text = read_config_text(file)?;
    let updated = config_edit::upsert_target(&text, name, path, layout)?;
    std::fs::write(file, &updated)?;
    render::print_target_added(name, path);
    Ok(())
}

fn run_target_rm(name: &str, local: bool, force: bool) -> Result<()> {
    if !force {
        let config = merge_configs(load_config()?, load_local_config(Path::new("."))?);
        let registry = open_project_registry(&config)?;
        let deployed = registry.target_artifacts(name)?;
        if !deployed.is_empty() {
            return Err(Error::Config(render::target_rm_refusal(name, &deployed)));
        }
    }
    let file = target_config_file(local);
    let text = read_config_text(file)?;
    let updated = config_edit::remove_target(&text, name)?;
    std::fs::write(file, &updated)?;
    render::print_target_removed(name);
    Ok(())
}

/// Builds the typed source router, parsing each URL source's `digest`.
fn build_router(
    config: &Config,
    git_dir: std::path::PathBuf,
) -> Result<RouterBackend<GitBackend, HttpBackend>> {
    std::fs::create_dir_all(&git_dir)
        .map_err(|e| Error::Config(format!("create mirror dir {}: {e}", git_dir.display())))?;
    let mut digests = BTreeMap::new();
    for (name, source) in &config.parsed_sources()? {
        if let Some(digest) = source.digest() {
            digests.insert(SourceName::trusted(name.clone()), digest);
        }
    }
    let git = GitBackend::new(git_dir.clone());
    let http = HttpBackend::new(git_dir, digests);
    Ok(RouterBackend::new(git, http))
}

/// Which locked source entries to drop before a sync so they get re-resolved.
enum DropSources {
    All,
    One(String),
}

fn drop_sources(lock: Option<&mut crate::lock::Lock>, drop: &DropSources) {
    let Some(lock) = lock else { return };
    match drop {
        DropSources::All => lock.sources.clear(),
        // Drop the named consumer source plus every transitive node, forcing the subtree to re-resolve.
        DropSources::One(name) => lock
            .sources
            .retain(|s| &s.name != name && s.instance.is_none()),
    }
}

fn load_local_config(cwd: &Path) -> Result<Option<Config>> {
    let path = cwd.join("phora.local.toml");
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let config = Config::parse_local(&text)?;
            for warning in config.migration_warnings(cwd) {
                eprintln!("phora: phora.local.toml: {warning}");
            }
            Ok(Some(config))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Config(format!("read {}: {e}", path.display()))),
    }
}

/// Effective `[defaults] auto_target` over the merged base+local config, or `true`
/// when no `phora.toml` exists yet.
pub(super) fn effective_auto_target() -> bool {
    let cwd = Path::new(".");
    let Ok(base) = load_config_from(cwd) else {
        return true;
    };
    let local = load_local_config(cwd).ok().flatten();
    merge_configs(base, local).defaults.auto_target()
}

/// Confirms on stderr before phora creates a directory for a missing `--to` target.
pub(super) struct TtyMissingTarget {
    pub(super) assume_yes: bool,
}

impl add::MissingTargetDecider for TtyMissingTarget {
    fn decide(&self, name: &str, path: &str) -> add::MissingTarget {
        add::missing_target_decision(
            Path::new(path).is_dir(),
            self.assume_yes,
            std::io::stdin().is_terminal(),
            || prompt_yes_on_stdin(&format!("phora: create target '{name}' at {path}? "), true),
        )
    }
}

/// Reads a yes/no answer from stdin; an empty line takes `default_yes`, EOF and
/// errors always decline.
pub(crate) fn prompt_yes_on_stdin(prompt: &str, default_yes: bool) -> bool {
    use std::io::Write as _;
    eprint!("{prompt}{} ", if default_yes { "[Y/n]" } else { "[y/N]" });
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) | Err(_) => false,
        Ok(_) => match line.trim() {
            "" => default_yes,
            typed => typed.eq_ignore_ascii_case("y") || typed.eq_ignore_ascii_case("yes"),
        },
    }
}

pub(crate) struct TtyTrustPrompt;

impl crate::sync::TrustPrompt for TtyTrustPrompt {
    fn confirm(&self, request: &crate::sync::TrustRequest<'_>) -> bool {
        prompt_yes_on_stdin(
            &format!(
                "phora: composed dep `{}` wants to run on_change hook `{}` — trust it? ",
                request.dep_instance, request.command
            ),
            false,
        )
    }
}

/// Prompts on stderr and reads a resolution character from stdin for each conflict.
struct TtyResolver;

impl ConflictResolver for TtyResolver {
    fn resolve(&self, conflict: &Conflict) -> Resolution {
        let parse = if conflict.removal.is_some() {
            parse_removal_resolution
        } else {
            resolution_from_char
        };
        loop {
            eprint!("{}", format_conflict_prompt(conflict));
            let _ = std::io::stderr().flush();
            let mut line = String::new();
            match std::io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => return Resolution::Skip,
                Ok(_) => {
                    if let Some(resolution) = line.chars().next().and_then(parse) {
                        return resolution;
                    }
                }
            }
        }
    }
}

fn open_project_registry(config: &Config) -> Result<FileStateStore> {
    let (own, _) = own_state_dir(&std::env::current_dir()?, config)?;
    Ok(FileStateStore::open(own.path().as_path().to_path_buf())?)
}

/// Opens the project registry and takes its `state.lock`, announcing a wait on stderr.
fn lock_project_registry(
    config: &Config,
    lock_timeout: Duration,
) -> Result<(FileStateStore, OwnStateLock)> {
    let cwd = std::env::current_dir()?;
    let (own, root) = own_state_dir(&cwd, config)?;
    let registry = FileStateStore::open(own.path().as_path().to_path_buf())?
        .with_lock_timeout(lock_timeout)
        .on_lock_wait(announce_lock_wait);
    let guard = registry.acquire_lock()?;
    record_project_root(&cwd, &own, &root, &guard);
    Ok((registry, OwnStateLock { own, held: guard }))
}

/// The run's own `state.lock`; at release it removes the state dir when it holds no state.
struct OwnStateLock {
    own: StateDirPath,
    held: StateLock,
}

impl Drop for OwnStateLock {
    fn drop(&mut self) {
        if let Err(error) = lifecycle::remove_stateless(&self.own, &self.held) {
            eprintln!("phora: removing the empty state dir: {error}");
        }
    }
}

/// The run's own state dir, lexically normalized, and its project root.
fn own_state_dir(cwd: &Path, config: &Config) -> Result<(StateDirPath, ProjectRoot)> {
    let root = ProjectRoot::canonicalize(cwd)?;
    let own = StateDirPath::new(
        lexical_state_root(config.paths.state.as_deref(), cwd)?,
        root.id(),
    );
    Ok((own, root))
}

/// Records the project's root and state root under the `state.lock` held on `own`; failures only warn.
fn record_project_root(cwd: &Path, own: &StateDirPath, root: &ProjectRoot, held: &StateLock) {
    let warnings = lexical_state_root(None, cwd).map_or_else(
        |error| vec![StateError::StateStore(error.to_string())],
        |default| lifecycle::record_own_run(own, &default, root, held),
    );
    for warning in warnings {
        eprintln!("phora: recording the project root: {warning}");
    }
}

fn lexical_state_root(override_: Option<&Path>, cwd: &Path) -> Result<StateRoot> {
    let path = state_root_for(override_, cwd)?;
    NormalPath::lexical(&path)
        .map(StateRoot::new)
        .ok_or_else(|| Error::Config(format!("state root {} is not absolute", path.display())))
}

fn announce_lock_wait() {
    eprintln!("phora: waiting for another phora process (state.lock held)");
}

fn load_config() -> Result<Config> {
    load_config_from(Path::new("."))
}

fn load_config_from(dir: &Path) -> Result<Config> {
    let path = dir.join("phora.toml");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| Error::Config(format!("read {}: {e}", path.display())))?;
    let config = Config::parse(&text)?;
    for warning in config.migration_warnings(dir) {
        eprintln!("phora: {warning}");
    }
    Ok(config)
}

fn load_source(name: &str) -> Result<ParsedSource> {
    let source = load_config()?
        .sources
        .remove(name)
        .ok_or_else(|| Error::Config(format!("source `{name}` not found in phora.toml")))?;
    ParsedSource::parse(name, &source)
}

/// Maps an interactive prompt character to a [`Resolution`]: `s`→Skip, `o`→Overwrite,
/// `e`→Eject, `a`→Abort; any other character yields `None`.
#[must_use]
fn format_conflict_prompt(conflict: &Conflict) -> String {
    let Conflict {
        target,
        source,
        artifact,
        kind,
        removal,
    } = conflict;
    let Some(cause) = removal else {
        return format!(
            "phora: conflict at {source}/{artifact} in {target} — [s]kip/[o]verwrite/[e]ject/[a]bort? "
        );
    };
    let why = cause.describe();
    let what = match kind {
        ConflictKind::Modified { .. } => "you modified it",
        ConflictKind::Foreign => "something phora did not deploy is in its place",
    };
    format!(
        "phora: {source}/{artifact} in {target} is {why}, but {what} — [s]kip/[d]elete/[e]ject/[a]bort? "
    )
}

/// Parses a removal prompt answer; delete is the removal's overwrite.
fn parse_removal_resolution(c: char) -> Option<Resolution> {
    match c {
        'd' => Some(Resolution::Overwrite),
        'o' => None,
        other => resolution_from_char(other),
    }
}

#[must_use]
pub fn resolution_from_char(c: char) -> Option<Resolution> {
    match c {
        's' => Some(Resolution::Skip),
        'o' => Some(Resolution::Overwrite),
        'e' => Some(Resolution::Eject),
        'a' => Some(Resolution::Abort),
        _ => None,
    }
}
