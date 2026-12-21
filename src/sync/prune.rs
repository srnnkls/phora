use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::config::{Config, LayoutConfig, LayoutKind};
use crate::error::{Error, Result};
use crate::sync::state::{ArtifactKey, ArtifactRecord, StateStore};

use super::confine::ProtectedPathSet;
use super::observe::Relocation;
use super::{DeployAll, persisted_manifest_relative_path, remove_orphan_path};
use crate::projection::build::projected_artifacts;
use crate::projection::model::Projection;
use crate::sync::model::{
    LocalChange, ManagedArtifact, ManagedCondition, ObservedArtifact, ObservedProjectState,
    RemovalReason, SyncChange,
};
use crate::sync::request::SyncEvents;
use crate::sync::target::{ConflictDecisions, ConflictOutcome};
use crate::sync::{AppliedChange, Resolution, SkippedChange, SyncWarning};

#[cfg(test)]
type ExpectedByBinding = BTreeMap<(String, String), Vec<String>>;
pub(super) type LivePathsBySource = BTreeMap<String, Vec<(String, PathBuf)>>;

#[cfg(test)]
fn is_still_expected(
    expected: &ExpectedByBinding,
    target: &str,
    source: &str,
    artifact: &str,
) -> bool {
    let Some(keys) = expected.get(&(target.to_owned(), source.to_owned())) else {
        return false;
    };
    keys.iter().any(|expected_key| expected_key == artifact)
}

pub(super) fn contains_live_destination(path: &Path, live: &[PathBuf]) -> bool {
    live.iter().any(|destination| destination.starts_with(path))
}

fn touches(path: &Path, dest: &Path) -> bool {
    dest.starts_with(path) || path.starts_with(dest)
}

fn overlaps_any_live_dest(path: &Path, live: &LivePathsBySource, target: &str) -> bool {
    live.get(target)
        .is_some_and(|dests| dests.iter().any(|(_, dest)| touches(path, dest)))
}

pub(super) fn overlaps_any_live_path(path: &Path, live: &LivePathsBySource) -> bool {
    live.values().flatten().any(|(_, dest)| touches(path, dest))
}

fn reconstruct_layout(record: &ArtifactRecord) -> Option<LayoutConfig> {
    let kind = LayoutKind::from_record_label(&record.layout)?;
    let separator = match kind {
        LayoutKind::Prefixed => record.layout_separator.clone()?,
        LayoutKind::Flat | LayoutKind::BySource => String::new(),
    };
    Some(LayoutConfig { kind, separator })
}

/// A record config no longer deploys: its target is gone, or a configured target no longer holds
/// the binding its key names. Composed targets are judged by the transitive graph, so only their
/// presence counts.
#[must_use]
pub(crate) fn is_orphan(config: &Config, record: &ArtifactRecord) -> bool {
    let Some(target) = config.targets.get(&record.key.target) else {
        return true;
    };
    if super::target::is_composed_target(&record.key.target) {
        return false;
    }
    !target
        .bindings()
        .any(|(identity, _)| identity == record.key.source)
}

/// Why config no longer deploys a recorded artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrphanReason {
    /// Its target is gone, or its target no longer binds its source.
    NotInConfig,
    /// Its binding stands, but no longer emits the artifact.
    Deselected,
}

impl OrphanReason {
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::NotInConfig => "no longer in config",
            Self::Deselected => RemovalReason::Pruned.describe(),
        }
    }
}

/// A registry record config no longer deploys, and why.
#[derive(Debug, Clone)]
pub(crate) struct Orphan {
    pub(crate) record: ArtifactRecord,
    pub(crate) reason: OrphanReason,
}

/// The artifacts each checked binding emits; a record of an unchecked binding is never deselected.
#[derive(Debug, Default)]
pub(crate) struct Emitted {
    artifacts: BTreeSet<(String, String, String)>,
    checked: BTreeSet<(String, String)>,
}

impl Emitted {
    pub(crate) fn from_projection(projection: &Projection) -> Self {
        let mut emitted = Self::default();
        for target in &projection.targets {
            for binding in &target.bindings {
                emitted.check(&target.target, &binding.identity);
                for artifact in &binding.artifacts {
                    emitted.emit(
                        &target.target,
                        &binding.identity,
                        artifact.materialization.published_key(),
                    );
                }
            }
        }
        emitted
    }

    pub(crate) fn check(&mut self, target: &str, identity: &str) {
        self.checked
            .insert((target.to_owned(), identity.to_owned()));
    }

    pub(crate) fn emit(&mut self, target: &str, identity: &str, artifact: &str) {
        self.artifacts
            .insert((target.to_owned(), identity.to_owned(), artifact.to_owned()));
    }

    /// Whether a checked binding of `target` emits an artifact `entry` releases.
    fn emits_under(&self, target: &str, entry: &crate::sync::state::Ejection) -> bool {
        self.artifacts.iter().any(|(emitting, source, artifact)| {
            emitting == target && entry.covers(source, artifact)
        })
    }

    fn deselects(&self, record: &ArtifactRecord) -> bool {
        let key = &record.key;
        let binding = (key.target.clone(), key.source.clone());
        self.checked.contains(&binding)
            && !self
                .artifacts
                .contains(&(binding.0, binding.1, key.artifact.clone()))
    }
}

/// Registry records config no longer deploys: binding-level orphans, plus leaves a still-bound
/// binding no longer emits. Composed-target records are judged by their target's presence alone,
/// and an ejected leaf is the user's, so it is never deselected.
pub(crate) fn orphan_records(
    config: &Config,
    registry: &dyn StateStore,
    emitted: &Emitted,
) -> Result<Vec<Orphan>> {
    let mut orphans = Vec::new();
    for record in registry.all_artifacts()? {
        let reason = if is_orphan(config, &record) {
            OrphanReason::NotInConfig
        } else if !super::target::is_composed_target(&record.key.target)
            && emitted.deselects(&record)
            && !is_ejected(&record, registry)?
        {
            OrphanReason::Deselected
        } else {
            continue;
        };
        orphans.push(Orphan { record, reason });
    }
    orphans.sort_by(|a, b| {
        let (a, b) = (&a.record.key, &b.record.key);
        (&a.target, &a.source, &a.artifact).cmp(&(&b.target, &b.source, &b.artifact))
    });
    Ok(orphans)
}

/// `None` rather than a guessed path whenever the path cannot be reconstructed exactly: legacy record without `deploy_root`, unrecognized layout label, or `Prefixed` without its persisted separator.
#[must_use]
pub(crate) fn orphan_artifact_path(record: &ArtifactRecord) -> Option<PathBuf> {
    let root = record.deploy_root.as_deref()?;
    let layout = reconstruct_layout(record)?;
    Some(
        Path::new(root)
            .join(super::target::record_relative_destination(&layout, record))
            .components()
            .collect(),
    )
}

pub(crate) fn removal_destination(
    target: &crate::config::Target,
    record: &ArtifactRecord,
) -> PathBuf {
    orphan_artifact_path(record)
        .unwrap_or_else(|| super::target::record_artifact_path(target, record))
}

/// Where removing `record` deletes. A composed target's removal is confined to its anchor and
/// follows no link; any other target's stays under its recorded deploy root and follows a link
/// only at the target's configured root, which every deploy writes through too.
pub(crate) fn removal_path(
    target: &crate::config::Target,
    record: &ArtifactRecord,
    protected: &ProtectedPathSet,
) -> Result<PathBuf> {
    let dst = removal_destination(target, record);
    if target.confine.is_none() && !super::target::is_composed_target(&record.key.target) {
        return super::confine::confine_target_removal(
            &target.expanded_path(),
            record.deploy_root.as_deref().map(Path::new),
            &dst,
            protected,
        );
    }
    super::confine::confine_removal_destination(
        target.confine.as_deref(),
        record.deploy_root.as_deref().map(Path::new),
        &dst,
        super::target::is_composed_target(&record.key.target),
        protected,
    )
}

fn overlaps_foreign_live_dest(
    path: &Path,
    live: &LivePathsBySource,
    target: &str,
    source: &str,
) -> bool {
    live.get(target).is_some_and(|dests| {
        dests
            .iter()
            .any(|(dest_source, dest)| dest_source != source && touches(path, dest))
    })
}

#[cfg(test)]
pub(super) fn prune_projected(
    projection: &Projection,
    config: &Config,
    registry: &dyn StateStore,
    protected: &ProtectedPathSet,
) -> Result<()> {
    let mut expected: ExpectedByBinding = BTreeMap::new();
    let mut live_paths: LivePathsBySource = BTreeMap::new();
    for plan in &projection.targets {
        let target = config.targets.get(&plan.target);
        for binding in &plan.bindings {
            let keys: Vec<String> = projected_artifacts(binding)
                .map(|item| item.materialization.published_key().to_owned())
                .collect();
            if let Some(target) = target {
                let dests = live_paths.entry(plan.target.clone()).or_default();
                for item in projected_artifacts(binding) {
                    dests.push((
                        binding.identity.clone(),
                        target.expanded_path().join(item.destination.as_str()),
                    ));
                }
            }
            expected
                .entry((plan.target.clone(), binding.identity.clone()))
                .or_default()
                .extend(keys);
        }
    }

    let records = registry.all_artifacts()?;

    for record in records {
        if is_still_expected(
            &expected,
            &record.key.target,
            &record.key.source,
            &record.key.artifact,
        ) {
            continue;
        }
        if let Some(target) = config.targets.get(&record.key.target) {
            let dst = super::target::record_artifact_path(target, &record);
            let confined = match &target.confine {
                Some(anchor) => super::confine::confine_entry_destination(anchor, &dst, protected),
                None if super::target::is_composed_target(&record.key.target) => {
                    Err(Error::Config(format!(
                        "confinement: composed target `{}` reached prune without a confine \
                         anchor; refusing an unconfined delete",
                        record.key.target
                    )))
                }
                None => Ok(dst.clone()),
            };
            match confined {
                Ok(path) if !overlaps_any_live_dest(&path, &live_paths, &record.key.target) => {
                    remove_orphan_path(&path)
                        .map_err(|e| Error::Sync(format!("prune {}: {e}", path.display())))?;
                }
                Ok(path)
                    if path.exists()
                        && overlaps_foreign_live_dest(
                            &path,
                            &live_paths,
                            &record.key.target,
                            &record.key.source,
                        ) =>
                {
                    continue;
                }
                Ok(path) if path.exists() => {
                    prune_stale_manifest_children(&path, &record, &live_paths, &record.key.target)?;
                }
                Ok(_) => {}
                Err(_e) => {
                    // Keep the record: the file is still on disk, so it must stay tracked.
                    continue;
                }
            }
        } else {
            match orphan_artifact_path(&record) {
                Some(path) if keep_orphan(&record, &path, &live_paths)? => continue,
                Some(_) => {}
                None => diagnose_unreconstructable_orphan(&record),
            }
        }
        registry.remove_artifact(&record.key)?;
    }
    Ok(())
}

type ArtifactTriplet<'a> = (&'a str, &'a str, &'a str);

/// One planned removal: a plain one, or one waiting on a conflict decision.
struct RemovalRow<'a> {
    key: ArtifactTriplet<'a>,
    reason: RemovalReason,
    change: Option<&'a LocalChange>,
}

fn collect_removal_rows(changes: &[SyncChange]) -> Vec<RemovalRow<'_>> {
    changes
        .iter()
        .filter_map(|change| match change {
            SyncChange::Remove {
                target,
                source,
                artifact,
                reason,
            } => Some(RemovalRow {
                key: (target, source, artifact),
                reason: *reason,
                change: None,
            }),
            SyncChange::RemoveConflict {
                target,
                source,
                artifact,
                change,
                reason,
            } => Some(RemovalRow {
                key: (target, source, artifact),
                reason: *reason,
                change: Some(change),
            }),
            _ => None,
        })
        .collect()
}

/// Managed records by observed key, and the keys whose record was adopted from another binding.
fn index_observed_records(
    observed: &ObservedProjectState<ArtifactRecord>,
) -> (
    BTreeMap<ArtifactTriplet<'_>, &ArtifactRecord>,
    BTreeSet<ArtifactTriplet<'_>>,
) {
    let records: BTreeMap<ArtifactTriplet<'_>, &ArtifactRecord> = observed
        .artifacts
        .iter()
        .filter_map(|entry| match &entry.observation {
            ObservedArtifact::Managed(managed) => Some((
                (
                    entry.target.as_str(),
                    entry.source.as_str(),
                    entry.artifact.as_str(),
                ),
                &managed.record,
            )),
            _ => None,
        })
        .collect();
    let adopted = records
        .iter()
        .filter(|((target, source, _), record)| {
            (record.key.target.as_str(), record.key.source.as_str()) != (*target, *source)
        })
        .map(|(_, record)| {
            (
                record.key.target.as_str(),
                record.key.source.as_str(),
                record.key.artifact.as_str(),
            )
        })
        .collect();
    (records, adopted)
}

pub(super) fn apply_reconciled_removals<R>(
    changes: &[SyncChange],
    observed: &ObservedProjectState<ArtifactRecord>,
    projection: &Projection,
    decisions: &ConflictDecisions,
    relocations: &[Relocation],
    ctx: &DeployAll<'_, R>,
    events: &mut SyncEvents,
) -> Result<()>
where
    R: StateStore,
{
    let relocated: BTreeSet<ArtifactTriplet<'_>> = changes
        .iter()
        .filter_map(|change| match change {
            SyncChange::Relocate {
                target,
                source,
                artifact,
            } => Some((target.as_str(), source.as_str(), artifact.as_str())),
            _ => None,
        })
        .collect();
    let (records, adopted) = index_observed_records(observed);
    let mut pass = RemovalPass {
        live_paths: live_paths_by_source(projection, ctx.config),
        live: LiveArtifacts::from_projection(projection, ctx.config),
        force: crate::sync::model::ReconciliationPolicy::from(&ctx.input.options()).force,
        forgotten: Vec::new(),
        emptied: EmptiedDirectories::default(),
    };
    for row in collect_removal_rows(changes) {
        let (target, source, artifact) = row.key;
        let Some(record) = records.get(&row.key).copied() else {
            return Err(Error::Sync(format!(
                "reconciled removal {source}:{artifact} in target {target} has no managed record"
            )));
        };
        if adopted.contains(&row.key) {
            continue;
        }
        apply_removal(&row, record, decisions, ctx, &mut pass, events)?;
    }
    let emitted = Emitted::from_projection(projection);
    for key in &pass.forgotten {
        forget_ejections(key, &emitted, ctx.registry)?;
    }
    remove_relocated_copies(relocations, &relocated, ctx, &mut pass, events)?;
    pass.emptied.sweep(ctx.config, ctx.registry, events)
}

/// What one removal pass carries across its rows.
struct RemovalPass {
    live_paths: LivePathsBySource,
    live: LiveArtifacts,
    /// The run overwrites and deletes without asking.
    force: bool,
    /// Records forgotten with their files left in place.
    forgotten: Vec<ArtifactKey>,
    emptied: EmptiedDirectories,
}

fn apply_removal<R>(
    row: &RemovalRow<'_>,
    record: &ArtifactRecord,
    decisions: &ConflictDecisions,
    ctx: &DeployAll<'_, R>,
    pass: &mut RemovalPass,
    events: &mut SyncEvents,
) -> Result<()>
where
    R: StateStore,
{
    let (target, source, artifact) = row.key;
    let located = locate_removal(ctx.config, record, ctx.protected);
    if let Some(change) = row.change {
        let outcome = decisions
            .get(&(target.to_owned(), source.to_owned(), artifact.to_owned()))
            .ok_or_else(|| {
                Error::Sync(format!(
                    "removal conflict {source}:{artifact} in target {target} has no decision"
                ))
            })?;
        let shown = match &located {
            Ok(Some(path)) => path.clone(),
            Ok(None) | Err(_) => PathBuf::from(artifact),
        };
        if !settle_removal_conflict(
            record,
            shown,
            change,
            row.reason,
            outcome,
            ctx.registry,
            events,
        )? {
            return Ok(());
        }
    }
    let confirmed = pass.force || row.change.is_some();
    let removal = remove_reconciled_record(record, located, confirmed, ctx, pass, events)?;
    match removal {
        Removal::Kept => {}
        Removal::Vanished => pass.emptied.record(ctx.config, record),
        Removal::Conflict(path, change) => {
            report_kept(record, path, &change, row.reason, true, events);
        }
        Removal::Forgotten => pass.forgotten.push(record.key.clone()),
        Removal::Released(path) => {
            events.push_warning(SyncWarning::ReleasedUnderLive {
                source: source.to_owned(),
                artifact: artifact.to_owned(),
                path,
                reason: row.reason,
            });
        }
        Removal::Deleted => {
            pass.emptied.record(ctx.config, record);
            events.push_applied(AppliedChange::Removed {
                target: target.to_owned(),
                source: source.to_owned(),
                artifact: artifact.to_owned(),
                reason: row.reason,
            });
        }
    }
    Ok(())
}

/// The live artifacts of every target, by destination.
#[derive(Default)]
pub(super) struct LiveArtifacts {
    keys: BTreeMap<PathBuf, Vec<ArtifactKey>>,
    /// The target path each destination lies below.
    roots: BTreeMap<PathBuf, PathBuf>,
    /// Whether every artifact at a destination has a record, once a removal pass asked.
    recorded: std::cell::RefCell<BTreeMap<PathBuf, bool>>,
    /// Destinations by the place they resolve to, read when a recorded path first asks.
    resolved: std::cell::OnceCell<BTreeMap<PathBuf, Vec<PathBuf>>>,
}

/// The entries of `paths` that are `path`, lie above it or lie below it.
fn nesting_in<'paths, 'path, V>(
    paths: &'paths BTreeMap<PathBuf, V>,
    path: &'path Path,
) -> impl Iterator<Item = (&'paths PathBuf, &'paths V)> + use<'paths, 'path, V> {
    let above = path
        .ancestors()
        .skip(1)
        .filter_map(|ancestor| paths.get_key_value(ancestor));
    let at_or_below = paths
        .range::<Path, _>((std::ops::Bound::Included(path), std::ops::Bound::Unbounded))
        .take_while(move |(below, _)| below.starts_with(path));
    above.chain(at_or_below)
}

/// Where `path` below the deploy root `root` lies once the symlinked directories on the way
/// are followed. Every other name stays as spelled, so two spellings of one name by case remain
/// two places; `None` while the root does not resolve.
fn resolved_place(root: &Path, path: &Path) -> Option<PathBuf> {
    let relative = path.strip_prefix(root).ok()?;
    let mut place = root.canonicalize().ok()?;
    let mut names = relative.components().peekable();
    while let Some(name) = names.next() {
        place.push(name);
        let is_link = |place: &Path| {
            std::fs::symlink_metadata(place).is_ok_and(|entry| entry.file_type().is_symlink())
        };
        if names.peek().is_some() && is_link(&place) {
            place = place.canonicalize().ok()?;
        }
    }
    Some(place)
}

impl LiveArtifacts {
    pub(super) fn from_projection(projection: &Projection, config: &Config) -> Self {
        let mut live = Self::default();
        for target_projection in &projection.targets {
            let Some(target) = config.targets.get(&target_projection.target) else {
                continue;
            };
            let root = target.expanded_path();
            for binding in &target_projection.bindings {
                for item in projected_artifacts(binding) {
                    let destination = root.join(item.destination.as_str());
                    live.roots.insert(destination.clone(), root.clone());
                    live.keys.entry(destination).or_default().push(ArtifactKey {
                        target: target_projection.target.clone(),
                        source: binding.identity.clone(),
                        artifact: item.materialization.published_key().to_owned(),
                    });
                }
            }
        }
        live
    }

    fn resolved(&self) -> &BTreeMap<PathBuf, Vec<PathBuf>> {
        self.resolved.get_or_init(|| {
            let mut resolved: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
            for (destination, root) in &self.roots {
                if let Some(place) = resolved_place(root, destination) {
                    resolved.entry(place).or_default().push(destination.clone());
                }
            }
            resolved
        })
    }

    /// The destinations that are `path`, lie above it or lie below it: as spelled, or else
    /// through a symlinked directory below either deploy root, where `root` is `path`'s own.
    fn nesting(&self, root: Option<&Path>, path: &Path) -> Vec<&PathBuf> {
        let spelled: Vec<&PathBuf> = nesting_in(&self.keys, path).map(|(at, _)| at).collect();
        if !spelled.is_empty() {
            return spelled;
        }
        let Some(place) = root.and_then(|root| resolved_place(root, path)) else {
            return spelled;
        };
        nesting_in(self.resolved(), &place)
            .flat_map(|(_, destinations)| destinations)
            .filter_map(|destination| self.keys.get_key_value(destination))
            .map(|(destination, _)| destination)
            .collect()
    }

    fn nests_with(&self, root: Option<&Path>, path: &Path) -> bool {
        !self.nesting(root, path).is_empty()
    }

    /// The keys of the artifacts deployed exactly at `path`, as spelled or as resolved.
    fn keys_at(&self, root: Option<&Path>, path: &Path) -> Vec<&ArtifactKey> {
        if let Some(keys) = self.keys.get(path) {
            return keys.iter().collect();
        }
        let Some(place) = root.and_then(|root| resolved_place(root, path)) else {
            return Vec::new();
        };
        self.resolved()
            .get(&place)
            .into_iter()
            .flatten()
            .filter_map(|destination| self.keys.get(destination))
            .flatten()
            .collect()
    }

    /// Whether every live artifact nesting with `path` has a record. One that was skipped as a
    /// conflict, or is ejected, has none, and the retiring record is then the only one that
    /// names the files below it. A removal pass forgets retiring records only, so the answer
    /// for a destination holds for the whole pass.
    fn records_all_at(
        &self,
        root: Option<&Path>,
        path: &Path,
        registry: &dyn StateStore,
    ) -> Result<bool> {
        for destination in self.nesting(root, path) {
            let known = self.recorded.borrow().get(destination).copied();
            let recorded = if let Some(recorded) = known {
                recorded
            } else {
                let mut recorded = true;
                for key in self.keys.get(destination).into_iter().flatten() {
                    recorded &= registry.artifact(key)?.is_some();
                }
                self.recorded
                    .borrow_mut()
                    .insert(destination.clone(), recorded);
                recorded
            };
            if !recorded {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn remove_relocated_copies<R>(
    relocations: &[Relocation],
    relocated: &BTreeSet<ArtifactTriplet<'_>>,
    ctx: &DeployAll<'_, R>,
    pass: &mut RemovalPass,
    events: &mut SyncEvents,
) -> Result<()>
where
    R: StateStore,
{
    for relocation in relocations {
        let key = &relocation.record.key;
        if relocation.clean
            && !relocated.contains(&(
                key.target.as_str(),
                key.source.as_str(),
                key.artifact.as_str(),
            ))
        {
            continue;
        }
        remove_relocated_copy(relocation, ctx, pass, events)?;
    }
    Ok(())
}

/// Removes what a relocated artifact's previous record lists at its old destination once the
/// registry records the artifact elsewhere; a copy modified since deploy stays in place with a
/// warning.
fn remove_relocated_copy<R>(
    relocation: &Relocation,
    ctx: &DeployAll<'_, R>,
    pass: &mut RemovalPass,
    events: &mut SyncEvents,
) -> Result<()>
where
    R: StateStore,
{
    let Relocation {
        record,
        from,
        clean,
    } = relocation;
    let Some(current) = ctx.registry.artifact(&record.key)? else {
        return Ok(());
    };
    if orphan_artifact_path(&current).as_ref() == Some(from) {
        return Ok(());
    }
    let kept = || SyncWarning::RelocatedCopyKept {
        source: record.key.source.clone(),
        artifact: record.key.artifact.clone(),
        path: from.clone(),
    };
    if !clean {
        events.push_warning(kept());
        return Ok(());
    }
    let path = match locate_removal(ctx.config, record, ctx.protected) {
        Ok(Some(path)) => path,
        Ok(None) => return Ok(()),
        Err(error) => {
            events.push_warning(SyncWarning::PruneRefused {
                path: from.clone(),
                reason: error.to_string(),
            });
            return Ok(());
        }
    };
    if !record.linked {
        if let Removal::Conflict(..) = remove_listed_leaves(record, &path, false, ctx, pass)? {
            events.push_warning(kept());
        }
        return Ok(());
    }
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| !meta.is_symlink())
        || overlaps_any_live_path(&path, &pass.live_paths)
    {
        return Ok(());
    }
    remove_orphan_path(&path)
        .map_err(|error| Error::Sync(format!("relocate {}: {error}", path.display())))?;
    super::detach_history_overlay(record, &path, ctx.backend)?;
    pass.emptied.record(ctx.config, record);
    Ok(())
}

pub(super) fn live_paths_by_source(projection: &Projection, config: &Config) -> LivePathsBySource {
    let mut live_paths = LivePathsBySource::new();
    for target_projection in &projection.targets {
        let Some(target) = config.targets.get(&target_projection.target) else {
            continue;
        };
        let paths = live_paths
            .entry(target_projection.target.clone())
            .or_default();
        for binding in &target_projection.bindings {
            for item in projected_artifacts(binding) {
                paths.push((
                    binding.identity.clone(),
                    target.expanded_path().join(item.destination.as_str()),
                ));
            }
        }
    }
    live_paths
}

/// How the artifact at `path` differs from what phora deployed there; `None` while it is
/// unchanged or already gone. A link is unchanged while it is a symlink reading the target a
/// deploy recorded; a record without one vouches for a link that points inside `source_root`,
/// and for any symlink once its source left config. A copy is unchanged while its files match.
pub(super) fn detect_local_change(
    record: &ArtifactRecord,
    path: &Path,
    source_root: Option<&Path>,
    registry: &dyn StateStore,
) -> Result<Option<LocalChange>> {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return Ok(None);
    };
    if record.linked {
        let recorded = deployed_link_target(record);
        let change = super::inspect::link_change(path, &metadata, recorded);
        let strayed = change.is_none()
            && recorded.is_none()
            && source_root.is_some_and(|root| !links_within(path, root));
        return Ok(if strayed {
            Some(LocalChange::Repointed)
        } else {
            change
        });
    }
    let ejected = registry.ejections(&record.key.target)?;
    let observation = super::inspect::inspect(
        path,
        &record.key.source,
        &record.commit,
        &ejected,
        registry,
        &record.key,
        record.vars_digest.as_deref(),
    )?;
    let observation = super::inspect::with_content_proof(observation, path)?;
    Ok(match observation {
        ObservedArtifact::Managed(ManagedArtifact {
            condition: ManagedCondition::Modified { changed },
            ..
        }) => Some(LocalChange::Modified { changed }),
        ObservedArtifact::Foreign(_) | ObservedArtifact::Ejected => Some(LocalChange::Replaced),
        ObservedArtifact::Missing | ObservedArtifact::Managed(_) => None,
    })
}

/// The target a deploy wrote for a linked record. `rebuild-registry` reads its target from
/// whatever link stood at the path, so a rebuilt record names none.
pub(super) fn deployed_link_target(record: &ArtifactRecord) -> Option<&Path> {
    if record.provenance == crate::sync::state::Provenance::Rebuilt {
        return None;
    }
    record.link_target.as_deref().map(Path::new)
}

/// Whether the symlink at `link` points inside `root`, also once what it points at is gone.
pub(super) fn links_within(link: &Path, root: &Path) -> bool {
    let physical = |path: &Path| {
        std::path::absolute(path)
            .ok()
            .and_then(|path| super::confine::normalize_physical(&path).ok())
    };
    let Ok(target) = std::fs::read_link(link) else {
        return false;
    };
    let target = link.parent().unwrap_or(Path::new("")).join(target);
    match (physical(&target), physical(root)) {
        (Some(reached), Some(root)) => reached.starts_with(root),
        _ => false,
    }
}

/// Reports an artifact a removal leaves in place; its record stays, so the next sync asks again.
fn report_kept(
    record: &ArtifactRecord,
    path: PathBuf,
    change: &LocalChange,
    reason: RemovalReason,
    warn: bool,
    events: &mut SyncEvents,
) {
    if warn {
        events.push_warning(SyncWarning::KeptLocalChange {
            source: record.key.source.clone(),
            artifact: record.key.artifact.clone(),
            path,
            change: change.clone(),
            reason,
        });
    }
    events.push_skipped(SkippedChange::Conflict {
        target: record.key.target.clone(),
        source: record.key.source.clone(),
        artifact: record.key.artifact.clone(),
        kind: change.to_conflict_kind(),
    });
}

/// Applies the decision on a removal conflict; returns whether the caller deletes the artifact.
/// Skip keeps it, overwrite deletes it, eject forgets its record and keeps its files.
fn settle_removal_conflict(
    record: &ArtifactRecord,
    path: PathBuf,
    change: &LocalChange,
    reason: RemovalReason,
    outcome: &ConflictOutcome,
    registry: &dyn StateStore,
    events: &mut SyncEvents,
) -> Result<bool> {
    match outcome.resolution() {
        Resolution::Skip => {
            report_kept(record, path, change, reason, outcome.warns(), events);
            Ok(false)
        }
        Resolution::Eject => {
            registry.remove_artifact(&record.key)?;
            events.push_applied(AppliedChange::Ejected {
                target: record.key.target.clone(),
                source: record.key.source.clone(),
                artifact: record.key.artifact.clone(),
            });
            Ok(false)
        }
        Resolution::Overwrite => Ok(true),
        Resolution::Abort => Err(Error::Aborted),
    }
}

/// Where removing `record` deletes: its confined recorded destination. `Ok(None)` for a record
/// whose path cannot be reconstructed; `Err` when the path escapes its anchor.
pub(super) fn locate_removal(
    config: &Config,
    record: &ArtifactRecord,
    protected: &ProtectedPathSet,
) -> Result<Option<PathBuf>> {
    let Some(path) = orphan_artifact_path(record) else {
        return Ok(None);
    };
    if let Some(target) = config.targets.get(&record.key.target) {
        return removal_path(target, record, protected).map(Some);
    }
    if super::target::is_composed_target(&record.key.target) {
        return confine_orphan(config, record, &path, protected).map(Some);
    }
    Ok(Some(path))
}

/// What a removal did with an artifact.
enum Removal {
    /// The record is gone and nothing phora deployed for it remains at its path.
    Deleted,
    /// The record is gone; nothing of it was on disk to delete.
    Vanished,
    /// The record stays: the artifact at the path changed after it was observed.
    Conflict(PathBuf, LocalChange),
    /// The record was forgotten; its path belongs to a live destination and stays.
    Released(PathBuf),
    /// The record was forgotten; its files are ejected or cannot be located, and stay.
    Forgotten,
    Kept,
}

/// Whether the user ejected `record`'s artifact, so its files are no longer phora's to touch.
pub(super) fn is_ejected(record: &ArtifactRecord, registry: &dyn StateStore) -> Result<bool> {
    Ok(registry
        .ejections(&record.key.target)?
        .iter()
        .any(|ejection| ejection.covers(&record.key.source, &record.key.artifact)))
}

/// Hands a retiring ejected record to the live artifacts deployed at its path. Their binding or
/// target was renamed in config, and what the user released stays released under the new key.
fn carry_ejection(
    record: &ArtifactRecord,
    path: &Path,
    config: &Config,
    live: &LiveArtifacts,
    registry: &dyn StateStore,
) -> Result<()> {
    let released = registry.ejections(&record.key.target)?;
    let Some(released) = released
        .iter()
        .find(|entry| entry.covers(&record.key.source, &record.key.artifact))
    else {
        return Ok(());
    };
    let base = deploy_root(config, record);
    for key in live.keys_at(base.as_deref(), path) {
        if *key == record.key {
            continue;
        }
        if registry.artifact(key)?.is_none() {
            let mut carried = record.clone();
            carried.key = key.clone();
            registry.put_artifact(&carried)?;
        }
        let mut entries = registry.ejections(&key.target)?;
        if !entries
            .iter()
            .any(|entry| entry.covers(&key.source, &key.artifact))
        {
            entries.push(crate::sync::state::Ejection {
                source: key.source.clone(),
                artifact: key.artifact.clone(),
                ejected_at: released.ejected_at.clone(),
            });
            registry.save_ejections(&key.target, &entries)?;
        }
    }
    Ok(())
}

/// Drops the entries that released the forgotten record `key`, keeping those a desired artifact
/// of its binding still matches.
fn forget_ejections(key: &ArtifactKey, emitted: &Emitted, registry: &dyn StateStore) -> Result<()> {
    let entries = registry.ejections(&key.target)?;
    let kept: Vec<_> = entries
        .iter()
        .filter(|entry| {
            !entry.covers(&key.source, &key.artifact) || emitted.emits_under(&key.target, entry)
        })
        .cloned()
        .collect();
    if kept.len() != entries.len() {
        registry.save_ejections(&key.target, &kept)?;
    }
    Ok(())
}

fn remove_reconciled_record<R>(
    record: &ArtifactRecord,
    located: Result<Option<PathBuf>>,
    confirmed: bool,
    ctx: &DeployAll<'_, R>,
    pass: &mut RemovalPass,
    events: &mut SyncEvents,
) -> Result<Removal>
where
    R: StateStore,
{
    let (config, backend) = (ctx.config, ctx.backend);
    let registry: &dyn StateStore = ctx.registry;
    let live_paths = &pass.live_paths;
    if is_ejected(record, registry)? {
        if let Ok(Some(path)) = &located {
            carry_ejection(record, path, config, &pass.live, registry)?;
        }
        registry.remove_artifact(&record.key)?;
        return Ok(Removal::Forgotten);
    }
    let path = match located {
        Ok(Some(path)) => path,
        Ok(None) => {
            events.push_warning(SyncWarning::OrphanRecordPathUnknown {
                source: record.key.source.clone(),
                artifact: record.key.artifact.clone(),
                layout: record.layout.clone(),
            });
            registry.remove_artifact(&record.key)?;
            return Ok(Removal::Forgotten);
        }
        Err(error) => {
            let path = recorded_destination(config, record).unwrap_or_default();
            if overlaps_any_live_path(&path, live_paths)
                && release_under_live_destination(record, &path, live_paths, config, registry)?
            {
                return Ok(Removal::Released(path));
            }
            events.push_warning(SyncWarning::PruneRefused {
                path,
                reason: error.to_string(),
            });
            return Ok(Removal::Kept);
        }
    };
    let target = record.key.target.as_str();
    let configured = config.targets.contains_key(target);
    if !configured && registry.artifact(&record.key)?.is_none() {
        return Ok(Removal::Kept);
    }
    if !record.linked {
        let removal = remove_listed_leaves(record, &path, confirmed, ctx, pass)?;
        if matches!(
            removal,
            Removal::Deleted | Removal::Released(_) | Removal::Vanished
        ) {
            registry.remove_artifact(&record.key)?;
        }
        return Ok(removal);
    }
    if configured && overlaps_any_live_dest(&path, live_paths, target) {
        if path.exists()
            && overlaps_foreign_live_dest(&path, live_paths, target, &record.key.source)
        {
            return Ok(Removal::Kept);
        }
        let stays = std::fs::symlink_metadata(&path).is_ok()
            && !prune_stale_manifest_children(&path, record, live_paths, target)?;
        super::detach_history_overlay(record, &path, backend)?;
        registry.remove_artifact(&record.key)?;
        return Ok(if stays {
            Removal::Released(path)
        } else {
            Removal::Deleted
        });
    }
    if overlaps_any_live_path(&path, live_paths) {
        return Ok(
            if release_under_live_destination(record, &path, live_paths, config, registry)? {
                Removal::Released(path)
            } else {
                Removal::Kept
            },
        );
    }
    let entry = std::fs::symlink_metadata(&path);
    if record.linked && entry.as_ref().is_ok_and(std::fs::Metadata::is_dir) {
        pass.emptied.keep_or_sweep(config, record, [path]);
        registry.remove_artifact(&record.key)?;
        return Ok(Removal::Vanished);
    }
    remove_orphan_path(&path)
        .map_err(|error| Error::Sync(format!("prune {}: {error}", path.display())))?;
    super::detach_history_overlay(record, &path, backend)?;
    registry.remove_artifact(&record.key)?;
    Ok(if entry.is_ok() {
        Removal::Deleted
    } else {
        Removal::Vanished
    })
}

/// One entry a copy record lists, and what sits at its path.
struct ListedLeaf {
    path: PathBuf,
    relative: PathBuf,
    state: LeafState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeafState {
    Absent,
    /// It nests with a live destination, so it is that artifact's to keep or replace.
    UnderLive,
    /// A symlink or a file sits where a directory above it was deployed.
    Blocked,
    Matches,
    Differs,
}

/// What sits at the root of a copy record.
enum RecordedRoot {
    Absent,
    /// The entry a file record lists, or anything but a directory where one was deployed.
    Entry,
    Directory,
}

fn recorded_root(record: &ArtifactRecord, root: &Path) -> Result<RecordedRoot> {
    match std::fs::symlink_metadata(root) {
        Ok(metadata) if record.kind == crate::sync::state::RecordKind::Dir && metadata.is_dir() => {
            Ok(RecordedRoot::Directory)
        }
        Ok(_) => Ok(RecordedRoot::Entry),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(RecordedRoot::Absent)
        }
        Err(error) => Err(Error::Sync(format!(
            "inspect recorded root {}: {error}",
            root.display()
        ))),
    }
}

/// Every entry a copy record lists below its directory `root`, compared with the disk. An entry
/// the record does not list is never part of the answer.
fn survey_listed_leaves(
    record: &ArtifactRecord,
    root: &Path,
    base: Option<&Path>,
    live: &LiveArtifacts,
) -> Result<Vec<ListedLeaf>> {
    let mut leaves = Vec::with_capacity(record.files.len());
    for file in &record.files {
        let relative = persisted_manifest_relative_path(&file.path)?;
        let path = root.join(relative.as_str());
        let entry = match std::fs::symlink_metadata(&path) {
            Ok(metadata) => Some(metadata),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                None
            }
            Err(error) => {
                return Err(Error::Sync(format!(
                    "inspect recorded leaf {}: {error}",
                    path.display()
                )));
            }
        };
        let state = if live.nests_with(base, &path) {
            if entry.is_some() {
                LeafState::UnderLive
            } else {
                LeafState::Absent
            }
        } else if has_symlink_ancestor(root, &path)? {
            LeafState::Blocked
        } else {
            match &entry {
                None => LeafState::Absent,
                Some(metadata) if super::inspect::matches_manifest(&path, metadata, file)? => {
                    LeafState::Matches
                }
                Some(_) => LeafState::Differs,
            }
        };
        leaves.push(ListedLeaf {
            path,
            relative: file.path.clone(),
            state,
        });
    }
    Ok(leaves)
}

/// How a retiring copy record's entries differ from what phora deployed, judged entry by entry.
/// An absent entry is no change, nor is one a live artifact holds; an entry the record does not
/// list is not looked at, since a removal never touches it.
pub(super) fn retiring_copy_change(
    record: &ArtifactRecord,
    root: &Path,
    base: Option<&Path>,
    live: &LiveArtifacts,
) -> Result<Option<LocalChange>> {
    let rebuilt = record.provenance == crate::sync::state::Provenance::Rebuilt;
    let modified = |changed| Some(LocalChange::Modified { changed });
    match recorded_root(record, root)? {
        RecordedRoot::Absent => Ok(None),
        RecordedRoot::Entry if live.nests_with(base, root) => Ok(None),
        RecordedRoot::Entry => {
            let kept = match (record.kind, record.files.first()) {
                (crate::sync::state::RecordKind::File, Some(file)) => {
                    let metadata = std::fs::symlink_metadata(root).map_err(|error| {
                        Error::Sync(format!("inspect recorded leaf {}: {error}", root.display()))
                    })?;
                    super::inspect::matches_manifest(root, &metadata, file)?
                }
                _ => false,
            };
            Ok(if !kept {
                modified(vec![root.to_path_buf()])
            } else if rebuilt {
                Some(LocalChange::Unproven)
            } else {
                None
            })
        }
        RecordedRoot::Directory => {
            let leaves = survey_listed_leaves(record, root, base, live)?;
            let changed: Vec<PathBuf> = leaves
                .iter()
                .filter(|leaf| matches!(leaf.state, LeafState::Differs | LeafState::Blocked))
                .map(|leaf| leaf.relative.clone())
                .collect();
            Ok(if !changed.is_empty() {
                modified(changed)
            } else if rebuilt && leaves.iter().any(|leaf| leaf.state == LeafState::Matches) {
                Some(LocalChange::Unproven)
            } else {
                None
            })
        }
    }
}

/// The directories a removal of `record` may have emptied: those its entries named, those it
/// stamped, and a checkout's submodule directories. One behind a symlink that replaced a
/// directory is the user's and is left out.
fn sweepable_directories(
    record: &ArtifactRecord,
    root: &Path,
    mut named: BTreeSet<PathBuf>,
    backend: &dyn crate::source::SourceStore,
) -> Result<Vec<PathBuf>> {
    for stamp in record.directories.iter().flatten() {
        named.insert(root.join(&stamp.path).components().collect());
    }
    if record.history && named.contains(root) {
        match super::observe::checkout_gitlinks(record, backend)? {
            Some(gitlinks) => {
                for gitlink in gitlinks {
                    let directory = root.join(gitlink);
                    named.extend(
                        directory
                            .ancestors()
                            .take_while(|dir| dir.starts_with(root))
                            .map(Path::to_path_buf),
                    );
                }
            }
            None => named.extend(checkout_directories(root)?),
        }
    }
    let mut reachable = Vec::with_capacity(named.len());
    for dir in named {
        if dir == root || !has_symlink_ancestor(root, &dir)? {
            reachable.push(dir);
        }
    }
    Ok(reachable)
}

/// Every directory of a history checkout whose mirror is gone. Git leaves an empty one per
/// submodule that no manifest entry and no stamp names, and only the mirror knows which; without
/// it the sweep is offered them all and removes the empty ones.
fn checkout_directories(root: &Path) -> Result<Vec<PathBuf>> {
    let mut directories = Vec::new();
    for entry in walkdir::WalkDir::new(root).min_depth(1) {
        let entry =
            entry.map_err(|error| Error::Sync(format!("walk {}: {error}", root.display())))?;
        if entry.file_type().is_dir() {
            directories.push(entry.into_path());
        }
    }
    Ok(directories)
}

/// Removes what a copy record lists and nothing else: an entry that still matches goes, one that
/// differs goes once the removal was `confirmed`, and a directory in an entry's place stays. The
/// outcome is `Conflict` while an entry changed unasked, and `Kept` while one lies under a live
/// artifact that has no record to answer for it; the caller drops the record on any other. A
/// history deployment loses its Git metadata with its files.
fn remove_listed_leaves<R>(
    record: &ArtifactRecord,
    root: &Path,
    confirmed: bool,
    ctx: &DeployAll<'_, R>,
    pass: &mut RemovalPass,
) -> Result<Removal>
where
    R: StateStore,
{
    let config = ctx.config;
    let registry: &dyn StateStore = ctx.registry;
    let base = deploy_root(config, record);
    let base = base.as_deref();
    let mut named: BTreeSet<PathBuf> = BTreeSet::new();
    let leaves = match recorded_root(record, root)? {
        RecordedRoot::Absent => Vec::new(),
        RecordedRoot::Directory => {
            named.insert(root.to_path_buf());
            survey_listed_leaves(record, root, base, &pass.live)?
        }
        RecordedRoot::Entry => vec![ListedLeaf {
            path: root.to_path_buf(),
            relative: root.to_path_buf(),
            state: if pass.live.nests_with(base, root) {
                LeafState::UnderLive
            } else {
                match retiring_copy_change(record, root, base, &pass.live)? {
                    Some(LocalChange::Modified { .. }) => LeafState::Differs,
                    _ => LeafState::Matches,
                }
            },
        }],
    };
    if !confirmed {
        let changed: Vec<PathBuf> = leaves
            .iter()
            .filter(|leaf| leaf.state == LeafState::Differs)
            .map(|leaf| leaf.relative.clone())
            .collect();
        if !changed.is_empty() {
            return Ok(Removal::Conflict(
                root.to_path_buf(),
                LocalChange::Modified { changed },
            ));
        }
    }
    let mut deleted = false;
    let mut under_live = false;
    let mut answered = true;
    // Directories a live artifact's entry lies in: not emptied, whatever path reaches them.
    let mut held: BTreeSet<PathBuf> = BTreeSet::new();
    for leaf in &leaves {
        match leaf.state {
            LeafState::Absent | LeafState::Blocked => {}
            LeafState::UnderLive => {
                under_live = true;
                answered &= pass.live.records_all_at(base, &leaf.path, registry)?;
                held.extend(
                    leaf.path
                        .ancestors()
                        .skip(1)
                        .take_while(|dir| dir.starts_with(root))
                        .map(Path::to_path_buf),
                );
                continue;
            }
            LeafState::Matches | LeafState::Differs => {
                let is_directory =
                    std::fs::symlink_metadata(&leaf.path).is_ok_and(|metadata| metadata.is_dir());
                if is_directory {
                    named.insert(leaf.path.clone());
                } else {
                    std::fs::remove_file(&leaf.path).map_err(|error| {
                        Error::Sync(format!("prune {}: {error}", leaf.path.display()))
                    })?;
                    deleted = true;
                }
            }
        }
        named.extend(
            leaf.path
                .ancestors()
                .skip(1)
                .take_while(|dir| dir.starts_with(root))
                .map(Path::to_path_buf),
        );
    }
    let mut reachable = sweepable_directories(record, root, named, ctx.backend)?;
    reachable.retain(|dir| !held.contains(dir));
    pass.emptied.keep_or_sweep(config, record, reachable);
    if !answered {
        return Ok(Removal::Kept);
    }
    super::detach_history_overlay(record, root, ctx.backend)?;
    Ok(if deleted {
        Removal::Deleted
    } else if under_live {
        Removal::Released(root.to_path_buf())
    } else {
        Removal::Vanished
    })
}

fn release_under_live_destination(
    record: &ArtifactRecord,
    path: &Path,
    live_paths: &LivePathsBySource,
    config: &Config,
    registry: &dyn StateStore,
) -> Result<bool> {
    if !tracked_by_live_record(path, live_paths, config, registry)? {
        return Ok(false);
    }
    registry.remove_artifact(&record.key)?;
    Ok(true)
}

fn tracked_by_live_record(
    path: &Path,
    live_paths: &LivePathsBySource,
    config: &Config,
    registry: &dyn StateStore,
) -> Result<bool> {
    for (name, destinations) in live_paths {
        let Some(target) = config.targets.get(name) else {
            continue;
        };
        if !destinations.iter().any(|(_, dest)| touches(path, dest)) {
            continue;
        }
        if registry
            .target_artifacts(name)?
            .iter()
            .any(|record| touches(path, &removal_destination(target, record)))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A composed target dropped from the graph prunes inside the consumer anchor still holding
/// it, or inside its recorded deploy root once the importing target is gone too.
fn confine_orphan(
    config: &Config,
    record: &ArtifactRecord,
    path: &Path,
    protected: &ProtectedPathSet,
) -> Result<PathBuf> {
    let anchor = config
        .targets
        .values()
        .filter_map(|target| target.confine.as_deref())
        .find(|anchor| super::confine::within_anchor(anchor, path));
    super::confine::confine_removal_destination(
        anchor,
        record.deploy_root.as_deref().map(Path::new),
        path,
        true,
        protected,
    )
}

/// Deletes the files of a directory record no live artifact holds; returns whether any went.
fn prune_stale_manifest_children(
    artifact_root: &Path,
    record: &ArtifactRecord,
    live_paths: &LivePathsBySource,
    target: &str,
) -> Result<bool> {
    if record.linked || record.kind != crate::sync::state::RecordKind::Dir {
        return Ok(false);
    }
    let root_metadata = match std::fs::symlink_metadata(artifact_root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(Error::Sync(format!(
                "inspect stale artifact root {}: {error}",
                artifact_root.display()
            )));
        }
    };
    if !root_metadata.is_dir() || root_metadata.file_type().is_symlink() {
        return Ok(false);
    }
    let mut deleted = false;
    let mut empty_dir_candidates = BTreeSet::new();
    for file in &record.files {
        let relative = persisted_manifest_relative_path(&file.path)?;
        let stale_path = artifact_root.join(relative.as_str());
        if overlaps_any_live_dest(&stale_path, live_paths, target) {
            continue;
        }
        if has_symlink_ancestor(artifact_root, &stale_path)? {
            continue;
        }
        match std::fs::symlink_metadata(&stale_path) {
            Ok(metadata) if metadata.is_dir() => continue,
            Ok(metadata) if !super::inspect::matches_manifest(&stale_path, &metadata, file)? => {
                continue;
            }
            Ok(_) => {
                remove_orphan_path(&stale_path).map_err(|error| {
                    Error::Sync(format!("prune {}: {error}", stale_path.display()))
                })?;
                deleted = true;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(Error::Sync(format!(
                    "inspect stale manifest child {}: {error}",
                    stale_path.display()
                )));
            }
        }
        let mut parent = stale_path.parent();
        while let Some(dir) = parent {
            if dir == artifact_root || !dir.starts_with(artifact_root) {
                break;
            }
            empty_dir_candidates.insert(dir.to_path_buf());
            parent = dir.parent();
        }
    }
    let mut empty_dir_candidates: Vec<PathBuf> = empty_dir_candidates.into_iter().collect();
    empty_dir_candidates.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for dir in empty_dir_candidates {
        match std::fs::remove_dir(&dir) {
            Ok(()) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
                ) => {}
            Err(error) => {
                return Err(Error::Sync(format!(
                    "remove empty stale directory {}: {error}",
                    dir.display()
                )));
            }
        }
    }
    Ok(deleted)
}

pub(super) fn recorded_destination(config: &Config, record: &ArtifactRecord) -> Option<PathBuf> {
    match config.targets.get(&record.key.target) {
        Some(target) => Some(removal_destination(target, record)),
        None => orphan_artifact_path(record),
    }
}

pub(super) fn deploy_root(config: &Config, record: &ArtifactRecord) -> Option<PathBuf> {
    match record.deploy_root.as_deref() {
        Some(root) => Some(PathBuf::from(root)),
        None => config
            .targets
            .get(&record.key.target)
            .map(crate::config::Target::expanded_path),
    }
}

#[derive(Default)]
pub(super) struct EmptiedDirectories {
    candidates: BTreeSet<PathBuf>,
}

impl EmptiedDirectories {
    pub(super) fn record(&mut self, config: &Config, record: &ArtifactRecord) {
        let Some(removed) = recorded_destination(config, record) else {
            return;
        };
        let Some(root) = deploy_root(config, record) else {
            return;
        };
        let mut parent = removed.parent();
        while let Some(dir) = parent {
            if dir == root || !dir.starts_with(&root) {
                break;
            }
            self.candidates.insert(dir.to_path_buf());
            parent = dir.parent();
        }
    }

    /// Adds the directories a removal may have emptied below the deploy root, and whatever
    /// directory it left in an entry's place: the sweep removes the empty ones and reports the
    /// rest.
    fn keep_or_sweep(
        &mut self,
        config: &Config,
        record: &ArtifactRecord,
        directories: impl IntoIterator<Item = PathBuf>,
    ) {
        let Some(root) = deploy_root(config, record) else {
            return;
        };
        self.candidates.extend(
            directories
                .into_iter()
                .filter(|dir| *dir != root && dir.starts_with(&root)),
        );
    }

    pub(super) fn sweep(
        self,
        config: &Config,
        registry: &dyn StateStore,
        events: &mut SyncEvents,
    ) -> Result<()> {
        if self.candidates.is_empty() {
            return Ok(());
        }
        let tracked: Vec<PathBuf> = registry
            .all_artifacts()?
            .iter()
            .filter_map(|record| recorded_destination(config, record))
            .collect();
        let mut candidates: Vec<PathBuf> = self.candidates.into_iter().collect();
        candidates.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
        let mut kept: Vec<PathBuf> = Vec::new();
        let mut reached: Option<Vec<PathBuf>> = None;
        for dir in candidates {
            if tracked.iter().any(|path| path.starts_with(&dir)) {
                kept.push(dir);
                continue;
            }
            let left = |error: std::io::Error| SyncWarning::PruneLeftDirectory {
                path: dir.clone(),
                reason: error.to_string(),
            };
            match std::fs::symlink_metadata(&dir) {
                Ok(metadata) if metadata.is_dir() => {}
                Ok(_) => continue,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) =>
                {
                    continue;
                }
                Err(error) => {
                    events.push_warning(left(error));
                    kept.push(dir);
                    continue;
                }
            }
            match std::fs::remove_dir(&dir) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) if error.kind() == std::io::ErrorKind::DirectoryNotEmpty => {
                    let managed = tracked.iter().any(|path| dir.starts_with(path));
                    if !managed
                        && !kept.iter().any(|path| path.starts_with(&dir))
                        && !holds_reached_record(&dir, &tracked, &mut reached)
                    {
                        events.push_warning(SyncWarning::PruneKeptDirectory { path: dir.clone() });
                    }
                    kept.push(dir);
                }
                Err(error) => {
                    events.push_warning(left(error));
                    kept.push(dir);
                }
            }
        }
        Ok(())
    }
}

/// Whether a recorded destination lies in `dir` once symlinks on the way to it are followed:
/// the directory then holds a managed file that another path names. `reached` keeps the
/// resolved destinations across calls.
fn holds_reached_record(
    dir: &Path,
    tracked: &[PathBuf],
    reached: &mut Option<Vec<PathBuf>>,
) -> bool {
    let Ok(dir) = dir.canonicalize() else {
        return false;
    };
    let reached = reached.get_or_insert_with(|| {
        tracked
            .iter()
            .filter_map(|path| {
                let parent = path.parent()?.canonicalize().ok()?;
                Some(parent.join(path.file_name()?))
            })
            .collect()
    });
    reached.iter().any(|path| path.starts_with(&dir))
}

fn has_symlink_ancestor(artifact_root: &Path, path: &Path) -> Result<bool> {
    let Some(parent) = path.parent() else {
        return Ok(false);
    };
    let Ok(relative_parent) = parent.strip_prefix(artifact_root) else {
        return Ok(true);
    };
    let mut ancestor = artifact_root.to_path_buf();
    for component in relative_parent.components() {
        ancestor.push(component);
        match std::fs::symlink_metadata(&ancestor) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Ok(true);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => {
                return Err(Error::Sync(format!(
                    "inspect stale manifest ancestor {}: {error}",
                    ancestor.display()
                )));
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
fn keep_orphan(
    record: &ArtifactRecord,
    path: &Path,
    live_paths: &LivePathsBySource,
) -> Result<bool> {
    if super::target::is_composed_target(&record.key.target) {
        return Ok(true);
    }
    if overlaps_any_live_path(path, live_paths) {
        return Ok(true);
    }
    remove_orphan_path(path).map_err(|e| Error::Sync(format!("prune {}: {e}", path.display())))?;
    Ok(false)
}

#[cfg(test)]
fn diagnose_unreconstructable_orphan(record: &ArtifactRecord) {
    let _ = record;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::state::RecordKind;

    fn orphan_record(layout: &str, separator: Option<&str>) -> ArtifactRecord {
        ArtifactRecord {
            version: 1,
            key: ArtifactKey {
                target: "gone".to_owned(),
                source: "my-src".to_owned(),
                artifact: "conf".to_owned(),
            },
            source: "my-src".to_owned(),
            commit: "def456789abc123".to_owned(),
            digest: "blake3:d4e5f6".to_owned(),
            projected_at: "2026-01-31T12:34:56Z".to_owned(),
            layout: layout.to_owned(),
            kind: RecordKind::File,
            allow_symlinks: false,
            preserve_executable: true,
            files: vec![],
            directories: None,
            linked: false,
            history: false,
            worktree_admin_id: None,
            mirror_key: None,
            cache_git_root: None,
            vars_digest: None,
            deploy_root: Some("/deploy".to_owned()),
            layout_separator: separator.map(str::to_owned),
            link_target: None,
            provenance: crate::sync::state::Provenance::Deployed,
        }
    }

    #[test]
    fn prefixed_orphan_reconstructs_with_the_persisted_custom_separator() {
        let record = orphan_record("prefixed", Some("_"));
        assert_eq!(
            orphan_artifact_path(&record),
            Some(PathBuf::from("/deploy/my-src_conf")),
            "a prefixed orphan must join <source><persisted-sep><artifact>, honoring the stored \
             `_` separator — never a hardcoded dash that would strand the real file and delete a \
             guessed one"
        );
    }

    #[test]
    fn prefixed_orphan_without_persisted_separator_refuses_to_guess() {
        let record = orphan_record("prefixed", None);
        assert_eq!(
            orphan_artifact_path(&record),
            None,
            "a prefixed record missing its persisted separator cannot be reconstructed exactly, so \
             the path must be None rather than a dash-guessed path that could feed a delete"
        );
    }

    #[test]
    fn unrecognized_layout_label_refuses_to_guess() {
        let record = orphan_record("nonsense", None);
        assert_eq!(
            orphan_artifact_path(&record),
            None,
            "an unparseable layout label must yield None, never silently coerced to Flat and fed \
             to a delete"
        );
    }

    #[test]
    fn legacy_bysource_label_still_reconstructs() {
        let record = orphan_record("bysource", None);
        assert_eq!(
            orphan_artifact_path(&record),
            Some(PathBuf::from("/deploy/my-src/conf")),
            "a record written by a pre-hardening build (Debug-lowercased `bysource`) must still \
             reconstruct as by-source so its orphan stays prunable"
        );
    }
}
