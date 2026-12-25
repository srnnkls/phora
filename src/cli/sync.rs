//! Mutating commands: `sync`, `update`, `rebuild-registry`, and lock I/O.

use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::lock::{Lock, merge_locks};
use crate::paths::cache_root_for;
use crate::sync::state::lifecycle;
use crate::sync::state::{FileStateStore, StateError, StateStore};
use crate::sync::{
    Concurrency, ConflictPolicy, ConflictResolver, HookPolicy, LockSet, PrunePolicy, SkippedChange,
    SourcePolicy, SyncOptions, SyncReport, SyncRequest, SyncWarning, sync_opened,
};

use super::json::JsonSink;
use super::progress::{HumanSink, ProgressMode};
use super::{
    CliOutcome, DropSources, TtyResolver, build_router, drop_sources, load_config,
    load_local_config, lock_project_registry,
};

#[expect(
    clippy::fn_params_excessive_bools,
    clippy::too_many_arguments,
    reason = "independent CLI run flags, not a state machine"
)]
pub(super) fn run_sync(
    prune: PrunePolicy,
    force: bool,
    no_hooks: bool,
    no_transitive_hooks: bool,
    source_policy: SourcePolicy,
    no_progress: bool,
    json: bool,
    drop: Option<DropSources>,
    jobs: Option<usize>,
    lock_timeout: Duration,
) -> Result<CliOutcome> {
    let cwd = std::env::current_dir()?;
    let base = load_config()?;
    let local = load_local_config(&cwd)?;
    let (mut base_lock, mut local_lock) = load_locks(&cwd)?;

    let pins_before = drop
        .is_some()
        .then(|| collect_root_pins(base_lock.as_ref(), local_lock.as_ref()));
    let command = if drop.is_some() { "update" } else { "sync" };
    if let Some(drop) = drop {
        drop_sources(base_lock.as_mut(), &drop);
        drop_sources(local_lock.as_mut(), &drop);
    }

    let effective = crate::config::merge_configs(base.clone(), local.clone());
    let cache_git = cache_root_for(effective.paths.cache.as_deref(), &cwd)?.join("git");
    let backend = build_router(&effective, cache_git)?;
    let (own, root) = super::own_state_dir(&cwd, &effective)?;
    let registry = FileStateStore::open(own.path().as_path().to_path_buf())?
        .with_lock_timeout(lock_timeout)
        .on_lock_wait(super::announce_lock_wait);
    // Only a read-only root under --frozen falls back lockless; contention (exit 75) still propagates.
    let guard = match registry.acquire_lock() {
        Ok(guard) => Some(guard),
        Err(StateError::ReadOnly(_)) if source_policy == SourcePolicy::Frozen => None,
        Err(e) => return Err(e.into()),
    };
    if let Some(held) = &guard {
        super::record_project_root(&cwd, &own, &root, held);
    }
    let lockless = guard.is_none();
    let sweep = (!lockless && source_policy != SourcePolicy::Frozen)
        .then(|| super::lexical_state_root(None, &cwd).ok())
        .flatten()
        .map(|default| lifecycle::sweep_input(default, Some(own.clone())));
    let _guard = guard.map(|held| super::OwnStateLock { own, held });
    if !lockless && let Some(advisory) = registry.lock_advisory() {
        eprintln!("{advisory}");
    }
    let interactive = std::io::stdin().is_terminal();
    let resolver = TtyResolver;
    let trust_prompt = super::TtyTrustPrompt;
    let reporter = Reporter::select(
        json,
        no_progress,
        super::render::RunContext::new(command, &effective, &cwd),
    );

    let conflict_policy = if force {
        ConflictPolicy::Overwrite
    } else if interactive {
        ConflictPolicy::ResolveInteractively
    } else {
        ConflictPolicy::Refuse
    };
    let hook_policy = if no_hooks {
        HookPolicy::None
    } else if no_transitive_hooks {
        HookPolicy::NoTransitive
    } else {
        HookPolicy::All
    };
    let jobs = jobs
        .map(|jobs| {
            NonZeroUsize::new(jobs)
                .ok_or_else(|| Error::Config("--jobs must be greater than zero".to_owned()))
        })
        .transpose()?;
    let request = SyncRequest {
        base_config: &base,
        local_config: local.as_ref(),
        locks: LockSet {
            base: base_lock,
            local: local_lock,
        },
        options: SyncOptions {
            source_policy,
            conflict_policy,
            prune_policy: prune,
            hook_policy,
            concurrency: Concurrency { jobs },
        },
        resolver: interactive.then_some(&resolver as &dyn ConflictResolver),
        sink: reporter.sink(),
        trust_prompt: interactive.then_some(&trust_prompt as &dyn crate::sync::TrustPrompt),
        sweep,
    };
    let out = sync_opened(&request, &backend, &registry, lockless).inspect_err(|error| {
        request.sink.aborted(&error.to_string());
    })?;

    let outcome = finish_sync(&cwd, &out, interactive, &reporter)?;
    if let Some(before) = pins_before {
        for line in describe_pin_moves(
            &before,
            &collect_root_pins(out.locks.base.as_ref(), out.locks.local.as_ref()),
        ) {
            eprintln!("phora: {line}");
        }
    }
    if outcome == CliOutcome::Success && !lockless {
        super::cache::auto_prune(&effective.paths, &cwd);
    }
    Ok(outcome)
}

type RootPins = BTreeMap<(String, Option<String>), (String, String)>;

/// Consumer-root pins keyed by `(source, ref)`, mapped to `(ref label, commit)`.
fn collect_root_pins(base: Option<&Lock>, local: Option<&Lock>) -> RootPins {
    base.into_iter()
        .chain(local)
        .flat_map(|lock| &lock.sources)
        .filter(|entry| entry.instance.is_none())
        .map(|entry| {
            (
                (entry.name.clone(), entry.r#ref.clone()),
                (entry.label().to_owned(), entry.commit.clone()),
            )
        })
        .collect()
}

fn describe_pin_moves(before: &RootPins, after: &RootPins) -> Vec<String> {
    let label = |(resolved, commit): &(String, String)| {
        format!("{resolved} ({})", commit.get(..8).unwrap_or(commit))
    };
    after
        .iter()
        .filter_map(|(key, now)| {
            let was = before.get(key)?;
            (was.1 != now.1).then(|| format!("updated {}: {} → {}", key.0, label(was), label(now)))
        })
        .collect()
}

struct StrippedHookNotice {
    message: String,
    fail: bool,
}

fn stripped_hook_notice(stripped: usize, interactive: bool) -> Option<StrippedHookNotice> {
    (stripped > 0).then(|| StrippedHookNotice {
        message: format!(
            "{stripped} untrusted transitive hook(s) were stripped and not run — affected \
             artifacts are deployed but NOT post-processed and may be incomplete\n\
             run `phora trust <name>` to inspect and approve {stripped} hook(s)"
        ),
        fail: interactive,
    })
}

/// Machine output owns stdout under `--json`; human text never shares the stream.
enum Reporter {
    Human(Box<HumanSink>),
    Json(JsonSink),
}

impl Reporter {
    fn select(json: bool, no_progress: bool, context: super::render::RunContext) -> Self {
        if json {
            return Self::Json(JsonSink::new());
        }
        Self::Human(Box::new(HumanSink::new(
            ProgressMode::resolve(no_progress),
            context,
        )))
    }

    fn sink(&self) -> &dyn crate::sync::ProgressSink {
        match self {
            Self::Human(sink) => sink.as_ref(),
            Self::Json(sink) => sink,
        }
    }
}

fn render_applied_and_skipped(out: &SyncReport) {
    for applied in &out.applied {
        match applied {
            crate::sync::AppliedChange::Removed {
                source,
                artifact,
                reason: crate::sync::RemovalReason::Pruned,
                ..
            } => eprintln!("phora: pruning orphaned {source}:{artifact}"),
            crate::sync::AppliedChange::Removed {
                source,
                artifact,
                reason,
                ..
            } => eprintln!("phora: removed {source}:{artifact} ({})", reason.describe()),
            crate::sync::AppliedChange::OverlayRewritten {
                source, artifact, ..
            } => eprintln!("phora: rewrote history overlay {source}:{artifact}"),
            _ => {}
        }
    }
    for skipped in &out.skipped {
        match skipped {
            SkippedChange::Failed {
                source,
                artifact,
                message,
                ..
            } => eprintln!("phora: failed to deploy {source}:{artifact}: {message}"),
            SkippedChange::ReadonlyOverlayRewrite {
                source, artifact, ..
            } => eprintln!(
                "phora: skipped history overlay rewrite {source}:{artifact}: read-only state"
            ),
            SkippedChange::Conflict { .. } => {}
        }
    }
}

fn finish_sync(
    cwd: &Path,
    out: &SyncReport,
    interactive: bool,
    reporter: &Reporter,
) -> Result<CliOutcome> {
    // `update` drops pins in memory. A failed pre-sync gate must not persist that drop.
    let pre_sync_failed = out.hook_outcomes.iter().any(|hook| {
        hook.scope == crate::sync::HookScope::PreSync
            && hook.status == crate::sync::HookStatus::Failure
    });
    if !pre_sync_failed {
        let base_lock = out
            .locks
            .base
            .as_ref()
            .ok_or_else(|| Error::Lock("sync completed without a base lock".to_owned()))?;
        write_locks(cwd, base_lock, out.locks.local.as_ref())?;
    }
    match reporter {
        Reporter::Json(_) => Ok(finish_json(out, interactive)),
        Reporter::Human(sink) => Ok(finish_human(out, interactive, sink.summary())),
    }
}

/// `--json` keeps stdout for records, so the run's prose goes to stderr.
fn finish_json(out: &SyncReport, interactive: bool) -> CliOutcome {
    render_sync_warnings(out);
    render_applied_and_skipped(out);
    let report = super::render::render_hook_report(&out.hook_outcomes);
    let stripped = out
        .warnings
        .iter()
        .find_map(|warning| match warning {
            SyncWarning::UntrustedTransitiveHooks { count } => Some(*count),
            _ => None,
        })
        .unwrap_or(0);
    if let Some(notice) = stripped_hook_notice(stripped, interactive) {
        if !report.is_empty() {
            eprint!("{report}");
        }
        for line in notice.message.lines() {
            eprintln!("phora: {line}");
        }
        if notice.fail {
            return CliOutcome::Failure;
        }
    }
    if out.status == crate::sync::SyncStatus::Failed {
        if !report.is_empty() {
            eprint!("{report}");
        }
        let hooks_failed = out
            .hook_outcomes
            .iter()
            .any(|o| o.status == crate::sync::HookStatus::Failure);
        let deploy_failures = out
            .skipped
            .iter()
            .any(|skipped| matches!(skipped, SkippedChange::Failed { .. }));
        let builds_failed = out
            .warnings
            .iter()
            .any(|warning| matches!(warning, SyncWarning::BuildFailed { .. }));
        let failures: Vec<&str> = [
            (builds_failed, "one or more builds failed"),
            (deploy_failures, "some artifacts failed to deploy"),
            (hooks_failed, "one or more hooks failed"),
        ]
        .into_iter()
        .filter_map(|(failed, what)| failed.then_some(what))
        .collect();
        eprintln!("phora: {}", failures.join(" and "));
        return CliOutcome::Failure;
    }
    if !report.is_empty() {
        eprint!("{report}");
    }
    CliOutcome::Success
}

fn finish_human(
    out: &SyncReport,
    interactive: bool,
    summary: Option<crate::sync::SyncSummary>,
) -> CliOutcome {
    let palette = super::render::Palette::stderr();
    let mut block = super::render::warnings(palette, &out.warnings);
    let stripped = out
        .warnings
        .iter()
        .find_map(|warning| match warning {
            SyncWarning::UntrustedTransitiveHooks { count } => Some(*count),
            _ => None,
        })
        .unwrap_or(0);
    let stripped_fails = match stripped_hook_notice(stripped, interactive) {
        Some(notice) => {
            let line = super::render::notice(palette, &notice.message);
            block = Some(match block {
                Some(block) => format!("{block}\n{line}"),
                None => format!("\nWarnings\n{line}"),
            });
            notice.fail
        }
        None => false,
    };
    if let Some(block) = block {
        eprintln!("{block}");
    }
    let failures = super::render::Failures {
        builds: out
            .warnings
            .iter()
            .filter(|warning| matches!(warning, SyncWarning::BuildFailed { .. }))
            .count(),
        deploys: out
            .skipped
            .iter()
            .filter(|skipped| matches!(skipped, SkippedChange::Failed { .. }))
            .count(),
        hooks: out
            .hook_outcomes
            .iter()
            .filter(|o| o.status == crate::sync::HookStatus::Failure)
            .count(),
        aborted: aborted_before_deploy(out, summary.as_ref()),
    };
    if out.status == crate::sync::SyncStatus::Failed || stripped_fails {
        eprintln!();
        eprintln!("{}", super::render::failure(palette, failures));
        return CliOutcome::Failure;
    }
    let summary = summary.unwrap_or_default();
    eprintln!();
    println!(
        "{}",
        super::render::outcome(super::render::Palette::stdout(), &summary)
    );
    CliOutcome::Success
}

/// A gate abort reports zero targets; a run that reaches deploy reports every configured one.
fn aborted_before_deploy(out: &SyncReport, summary: Option<&crate::sync::SyncSummary>) -> bool {
    out.hook_outcomes.iter().any(|hook| {
        hook.status == crate::sync::HookStatus::Failure
            && match hook.scope {
                crate::sync::HookScope::PreSync => true,
                crate::sync::HookScope::PreDeploy => summary.is_some_and(|s| s.targets == 0),
                crate::sync::HookScope::OnChange | crate::sync::HookScope::PostSync => false,
            }
    })
}

fn render_sync_warnings(out: &SyncReport) {
    for warning in &out.warnings {
        if let Some(rendered) = super::render::format_sync_warning(warning) {
            eprintln!("phora: {rendered}");
        }
    }
}

pub(super) fn run_rebuild_registry(lock_timeout: Duration) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let base = load_config()?;
    let local = load_local_config(&cwd)?;
    let mut config = crate::config::merge_configs(base, local);
    config.validate()?;

    let (registry, _guard) = lock_project_registry(&config, lock_timeout)?;

    let (base_lock, local_lock) = load_locks(&cwd)?;
    let mut lock = match base_lock {
        Some(base) => merge_locks(&base, local_lock.as_ref()),
        None => local_lock
            .ok_or_else(|| Error::Lock("no lock file found; run sync first".to_owned()))?,
    };

    let cache_git = cache_root_for(config.paths.cache.as_deref(), &cwd)?.join("git");
    let backend = build_router(&config, cache_git)?;
    let mut parsed = config.parsed_sources()?;
    let mut remotes = crate::sync::resolved_remotes(&config, &parsed)?;
    crate::sync::inject_composed_graph(
        &mut config,
        &mut parsed,
        &mut remotes,
        &backend,
        Some(&mut lock),
    );
    let report =
        crate::sync::rebuild_registry_with(&config, &parsed, &remotes, &lock, &backend, &registry)?;

    println!("reconstructed {}", report.reconstructed.len());
    if !report.forgotten.is_empty() {
        let forgotten: Vec<String> = report
            .forgotten
            .iter()
            .map(|k| format!("{}/{}", k.source, k.artifact))
            .collect();
        println!("forgot [{}]", forgotten.join(", "));
    }
    if !report.modified.is_empty() {
        let modified: Vec<String> = report
            .modified
            .iter()
            .map(|k| format!("{}/{}", k.source, k.artifact))
            .collect();
        println!("modified [{}]", modified.join(", "));
    }
    if !report.foreign.is_empty() {
        let foreign: Vec<String> = report
            .foreign
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        println!("foreign [{}]", foreign.join(", "));
    }
    Ok(())
}

/// The policy of the `--prune` flag: every orphan, or none.
pub(super) fn prune_policy(prune: bool) -> PrunePolicy {
    if prune {
        PrunePolicy::RemoveOrphans
    } else {
        PrunePolicy::KeepOrphans
    }
}

pub(super) fn run_update(
    source: Option<&str>,
    prune: bool,
    lock_timeout: Duration,
) -> Result<CliOutcome> {
    let drop = source.map_or(DropSources::All, |s| DropSources::One(s.to_owned()));
    run_sync(
        prune_policy(prune),
        false,
        false,
        false,
        SourcePolicy::Reuse,
        false,
        false,
        Some(drop),
        None,
        lock_timeout,
    )
}

/// Writes the base lock to `<dir>/phora.lock` and, when `local` is `Some`, the
/// local lock to `<dir>/phora.local.lock`; when `local` is `None`, removes any
/// stale `<dir>/phora.local.lock`.
///
/// # Errors
///
/// Returns an error if serialization or filesystem I/O fails.
pub fn write_locks(dir: &Path, base: &Lock, local: Option<&Lock>) -> Result<()> {
    let base_path = dir.join("phora.lock");
    let base_text =
        toml::to_string(base).map_err(|e| Error::Lock(format!("serialize phora.lock: {e}")))?;
    std::fs::write(&base_path, base_text)
        .map_err(|e| Error::Lock(format!("write {}: {e}", base_path.display())))?;

    let local_path = dir.join("phora.local.lock");
    match local {
        Some(local) => {
            let local_text = toml::to_string(local)
                .map_err(|e| Error::Lock(format!("serialize phora.local.lock: {e}")))?;
            std::fs::write(&local_path, local_text)
                .map_err(|e| Error::Lock(format!("write {}: {e}", local_path.display())))?;
        }
        None => match std::fs::remove_file(&local_path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(Error::Lock(format!(
                    "remove stale {}: {e}",
                    local_path.display()
                )));
            }
        },
    }
    Ok(())
}

/// Reads `<dir>/phora.lock` and `<dir>/phora.local.lock`, returning `None` for
/// either file that is absent.
///
/// # Errors
///
/// Returns an error if a present lock file cannot be read or parsed.
pub fn load_locks(dir: &Path) -> Result<(Option<Lock>, Option<Lock>)> {
    Ok((
        read_lock(&dir.join("phora.lock"))?,
        read_lock(&dir.join("phora.local.lock"))?,
    ))
}

fn read_lock(path: &Path) -> Result<Option<Lock>> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map(Some)
            .map_err(|e| Error::Lock(format!("parse {}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Lock(format!("read {}: {e}", path.display()))),
    }
}

#[cfg(test)]
mod tests {
    use super::stripped_hook_notice;

    #[test]
    fn no_stripped_hooks_yields_no_notice() {
        assert!(stripped_hook_notice(0, true).is_none());
        assert!(stripped_hook_notice(0, false).is_none());
    }

    #[test]
    fn stripped_hooks_under_a_tty_fail_the_command() {
        let notice = stripped_hook_notice(2, true).expect("a notice when hooks are stripped");
        assert!(
            notice.fail,
            "a TTY sync must fail so a human acts on the stripped hooks"
        );
        assert!(notice.message.contains("phora trust") && notice.message.contains("approve"));
        assert!(notice.message.contains("incomplete"));
    }

    #[test]
    fn stripped_hooks_under_non_tty_surface_but_do_not_fail() {
        let notice = stripped_hook_notice(1, false).expect("a notice when hooks are stripped");
        assert!(
            !notice.fail,
            "non-TTY/CI must stay green; the gap is surfaced, not fatal"
        );
        assert!(notice.message.contains("phora trust") && notice.message.contains("approve"));
    }
}
