use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::config::DeployMode;
use crate::error::{Error, Result};
use crate::projection::model::{Materialization, Projection};
use crate::source::{
    SourceStore, WorktreeAdminId, WorktreeMirrorAddress, WorktreeObservationLevel,
    WorktreeObservationLock, WorktreeObservationRequest, WorktreeObservationResult,
};
use crate::sync::inspect::inspect;
use crate::sync::model::{
    LocalChange, ManagedArtifact, ManagedCondition, ObservedArtifact, ObservedEntry,
    ObservedProjectState,
};
use crate::sync::state::{ArtifactKey, ArtifactRecord, RecordKind, StateStore};

use super::target::{self, ArtifactEntry, TargetRun};
use super::{DeployAll, PrunePolicy, target_run};

type ObservationKey = (String, String, String);

pub(super) fn observe_workspace<R>(
    ctx: &DeployAll<'_, R>,
    projection: &Projection,
) -> Result<ObservedProjectState<ArtifactRecord>>
where
    R: StateStore,
{
    let registry: &dyn StateStore = ctx.registry;
    let store: &dyn StateStore = ctx.registry;
    let mut observations: BTreeMap<ObservationKey, ObservedEntry<ArtifactRecord>> = BTreeMap::new();
    let mut recorded = RecordedPlaces::default();
    let mut desired: Option<BTreeSet<ObservationKey>> = None;
    for (target_name, target) in &ctx.config.targets {
        let Some(target_projection) = projection
            .targets
            .iter()
            .find(|tp| &tp.target == target_name)
        else {
            continue;
        };
        let run = target_run(ctx, target_name, target);
        target::walk_projection_target(run, target_projection, registry, |run, entry| {
            let mut observation = observe_entry(run, entry, registry, store, ctx.backend)?;
            if matches!(observation, ObservedArtifact::Foreign(_)) {
                let candidates = recorded.at(ctx, entry.artifact_dst)?;
                let desired =
                    desired.get_or_insert_with(|| super::reconcile::desired_keys(projection));
                let binding = (run.target_name, entry.identity);
                if let Some(adopted) = adopt_undesired_record(
                    binding,
                    entry,
                    &candidates,
                    desired,
                    store,
                    ctx.remotes,
                )? {
                    observation = adopted;
                }
            }
            let published_key = entry.item.materialization.published_key().to_owned();
            let triplet = (
                run.target_name.to_owned(),
                entry.identity.to_owned(),
                published_key.clone(),
            );
            let record = ObservedEntry {
                target: run.target_name.to_owned(),
                source: entry.identity.to_owned(),
                artifact: published_key,
                observation,
            };
            if observations.insert(triplet.clone(), record).is_some() {
                return Err(Error::Sync(format!(
                    "duplicate observed artifact {}:{} in target {}",
                    triplet.1, triplet.2, triplet.0
                )));
            }
            Ok(false)
        })?;
    }
    let list_all = || recorded.into_records().map_or_else(|| ctx.records(), Ok);
    let dropped = ctx
        .dropped
        .iter()
        .map(|drop| (drop.record.clone(), Some(drop.reason)));
    let pruned = registry_only_records(&ctx.input.options().prune_policy, list_all)?
        .into_iter()
        .map(|record| (record, None));
    let live_paths = super::prune::live_paths_by_source(projection, ctx.config);
    let live = super::prune::LiveArtifacts::from_projection(projection, ctx.config);
    for (record, dropped) in dropped.chain(pruned) {
        let triplet = (
            record.key.target.clone(),
            record.key.source.clone(),
            record.key.artifact.clone(),
        );
        if observations.contains_key(&triplet) {
            continue;
        }
        if retires_history(ctx, &record) && !super::prune::is_ejected(&record, registry)? {
            continue;
        }
        let condition = observe_orphan_condition(ctx, &record, &live_paths, &live)?;
        observations.insert(
            triplet,
            ObservedEntry {
                target: record.key.target.clone(),
                source: record.key.source.clone(),
                artifact: record.key.artifact.clone(),
                observation: ObservedArtifact::Managed(ManagedArtifact {
                    record,
                    condition,
                    overlay_stale: false,
                    dropped,
                }),
            },
        );
    }
    Ok(ObservedProjectState {
        artifacts: observations.into_values().collect(),
    })
}

pub(super) fn observe_history_retirements<R>(
    ctx: &DeployAll<'_, R>,
) -> Result<Vec<ObservedEntry<ArtifactRecord>>>
where
    R: StateStore,
{
    let mut retirements = Vec::new();
    for record in ctx.records()? {
        let Some(target) = ctx.config.targets.get(&record.key.target) else {
            continue;
        };
        if !retires_history(ctx, &record) {
            continue;
        }
        let path = super::prune::removal_destination(target, &record);
        let ejected = ctx.registry.ejections(&record.key.target)?;
        let observation = inspect(
            &path,
            &record.key.source,
            &record.commit,
            &ejected,
            ctx.registry,
            &record.key,
            None,
        )?;
        let observation = super::inspect::with_content_proof(observation, &path)?;
        let observation = flag_bare_checkout_directories(observation, &path, ctx.backend)?;
        retirements.push(ObservedEntry {
            target: record.key.target.clone(),
            source: record.key.source.clone(),
            artifact: record.key.artifact.clone(),
            observation,
        });
    }
    Ok(retirements)
}

/// A desired artifact whose record still places it at an older destination, left behind by a
/// `layout` or target `path` change. `clean` is observed before deploy, against the old record.
pub(super) struct Relocation {
    pub(super) record: ArtifactRecord,
    pub(super) from: PathBuf,
    pub(super) clean: bool,
}

impl Relocation {
    pub(super) fn key(&self) -> (String, String, String) {
        (
            self.record.key.target.clone(),
            self.record.key.source.clone(),
            self.record.key.artifact.clone(),
        )
    }
}

pub(super) fn observe_relocations<R>(ctx: &DeployAll<'_, R>) -> Result<Vec<Relocation>>
where
    R: StateStore,
{
    let desired = super::reconcile::desired_keys(ctx.projection);
    let mut relocations = Vec::new();
    for record in ctx.records()? {
        if target::is_composed_target(&record.key.target) {
            continue;
        }
        let Some(target) = ctx.config.targets.get(&record.key.target) else {
            continue;
        };
        let key = (
            record.key.target.clone(),
            record.key.source.clone(),
            record.key.artifact.clone(),
        );
        if !desired.contains(&key) {
            continue;
        }
        let Some(from) = super::prune::orphan_artifact_path(&record) else {
            continue;
        };
        let to: PathBuf = target::record_artifact_path(target, &record)
            .components()
            .collect();
        if from == to || std::fs::symlink_metadata(&from).is_err() {
            continue;
        }
        let ejected = ctx.registry.ejections(&record.key.target)?;
        let observation = inspect(
            &from,
            &record.key.source,
            &record.commit,
            &ejected,
            ctx.registry,
            &record.key,
            None,
        )?;
        let clean = match observation {
            ObservedArtifact::Managed(ManagedArtifact { condition, .. }) => matches!(
                condition,
                ManagedCondition::Clean
                    | ManagedCondition::MetadataChangedButContentClean { .. }
                    | ManagedCondition::Linked
            ),
            ObservedArtifact::Foreign(_) => false,
            ObservedArtifact::Missing | ObservedArtifact::Ejected => continue,
        };
        relocations.push(Relocation {
            record,
            from,
            clean,
        });
    }
    Ok(relocations)
}

/// Whether `record` is a history deployment whose binding still stands without history; its
/// retirement, not a removal, decides what happens to it.
fn retires_history<R>(ctx: &DeployAll<'_, R>, record: &ArtifactRecord) -> bool {
    record.history
        && ctx
            .config
            .targets
            .get(&record.key.target)
            .is_some_and(|target| {
                target
                    .resolve_sources(ctx.parsed)
                    .into_iter()
                    .any(|binding| binding.identity == record.key.source && !binding.history)
            })
}

/// A retiring copy is compared entry by entry, also under a live destination. A link there is
/// only released, never deleted, so it is not compared; a history deployment, which loses its
/// Git metadata even there, and any other link report how the artifact changed since phora
/// recorded it.
fn observe_orphan_condition<R>(
    ctx: &DeployAll<'_, R>,
    record: &ArtifactRecord,
    live_paths: &super::prune::LivePathsBySource,
    live: &super::prune::LiveArtifacts,
) -> Result<ManagedCondition>
where
    R: StateStore,
{
    if super::prune::is_ejected(record, ctx.registry)? {
        return Ok(ManagedCondition::Clean);
    }
    let Ok(Some(path)) = super::prune::locate_removal(ctx.config, record, ctx.protected) else {
        return Ok(ManagedCondition::Clean);
    };
    if !record.linked && !record.history {
        let base = super::prune::deploy_root(ctx.config, record);
        let change = super::prune::retiring_copy_change(record, &path, base.as_deref(), live)?;
        return Ok(change.map_or(ManagedCondition::Clean, ManagedCondition::from));
    }
    if !record.history && super::prune::overlaps_any_live_path(&path, live_paths) {
        return Ok(ManagedCondition::Clean);
    }
    let source_root = ctx.remotes.get(record.source_name()).map(Path::new);
    Ok(
        match super::prune::detect_local_change(record, &path, source_root, ctx.registry)? {
            Some(change) => change.into(),
            None if record.provenance == crate::sync::state::Provenance::Rebuilt
                && !record.linked
                && std::fs::symlink_metadata(&path).is_ok() =>
            {
                ManagedCondition::Unproven
            }
            None => ManagedCondition::Clean,
        },
    )
}

fn registry_only_records(
    prune: &PrunePolicy,
    list_all: impl FnOnce() -> Result<Vec<ArtifactRecord>>,
) -> Result<Vec<ArtifactRecord>> {
    if !prune.prunes() {
        return Ok(Vec::new());
    }
    Ok(list_all()?
        .into_iter()
        .filter(|record| prune.removes(record))
        .collect())
}

/// Every record beside the physical place of its recorded destination, read when the first
/// foreign destination asks which records sat there.
#[derive(Default)]
struct RecordedPlaces {
    read: Option<(Vec<ArtifactRecord>, Vec<Option<PathBuf>>)>,
    identities: super::confine::EntryIdentities,
}

impl RecordedPlaces {
    /// The records whose recorded destination is physically `path`.
    fn at<R: StateStore>(
        &mut self,
        ctx: &DeployAll<'_, R>,
        path: &Path,
    ) -> Result<Vec<&ArtifactRecord>> {
        let Self { read, identities } = self;
        let (records, places) = if let Some(read) = read {
            read
        } else {
            let records = ctx.records()?;
            let places = records
                .iter()
                .map(|record| recorded_destination(ctx, record).map(|at| identities.of(&at)))
                .collect();
            read.insert((records, places))
        };
        let place = identities.of(path);
        Ok(records
            .iter()
            .zip(places.iter())
            .filter(|(_, recorded)| recorded.as_ref() == Some(&place))
            .map(|(record, _)| record)
            .collect())
    }

    fn into_records(self) -> Option<Vec<ArtifactRecord>> {
        self.read.map(|(records, _)| records)
    }
}

/// The prior state a desired artifact takes from a record of another binding: `at_destination`
/// holds the records whose recorded destination is physically the artifact's own. A record the
/// user ejected keeps the destination released under the artifact's own key.
fn adopt_undesired_record(
    (target_name, identity): (&str, &str),
    entry: &ArtifactEntry<'_>,
    at_destination: &[&ArtifactRecord],
    desired: &BTreeSet<ObservationKey>,
    store: &dyn StateStore,
    remotes: &BTreeMap<String, String>,
) -> Result<Option<ObservedArtifact<ArtifactRecord>>> {
    let managed = |orphan: &ArtifactRecord, condition| {
        ObservedArtifact::Managed(ManagedArtifact {
            record: orphan.clone(),
            condition,
            overlay_stale: false,
            dropped: None,
        })
    };
    let retiring: Vec<&ArtifactRecord> = at_destination
        .iter()
        .copied()
        .filter(|record| {
            (record.key.target.as_str(), record.key.source.as_str()) != (target_name, identity)
                && !desired.contains(&(
                    record.key.target.clone(),
                    record.key.source.clone(),
                    record.key.artifact.clone(),
                ))
        })
        .collect();
    for record in &retiring {
        if super::prune::is_ejected(record, store)? {
            return Ok(Some(ObservedArtifact::Ejected));
        }
    }
    let mut edited = None;
    for orphan in retiring.into_iter().filter(|record| !record.history) {
        match orphan_condition_at_destination(orphan, entry, store, remotes)? {
            Some(ManagedCondition::Outdated) => {
                return Ok(Some(managed(orphan, ManagedCondition::Outdated)));
            }
            Some(condition) if edited.is_none() => edited = Some(managed(orphan, condition)),
            _ => {}
        }
    }
    Ok(edited)
}

/// How the destination compares with what `orphan` recorded there: `Outdated` while it still
/// holds that deployment, a link reading the target `orphan`'s deploy recorded, or for a record
/// without one a link into `orphan`'s source, included; `Modified` once its files were edited,
/// `None` for anything else.
fn orphan_condition_at_destination(
    orphan: &ArtifactRecord,
    entry: &ArtifactEntry<'_>,
    store: &dyn StateStore,
    remotes: &BTreeMap<String, String>,
) -> Result<Option<ManagedCondition>> {
    if orphan.linked {
        let linked = entry.source.deploy_mode() == DeployMode::Link
            && std::fs::read_link(entry.artifact_dst).is_ok_and(|link| {
                link == target::link_target(entry)
                    || match super::prune::deployed_link_target(orphan) {
                        Some(recorded) => recorded == link,
                        None => remotes.get(orphan.source_name()).is_some_and(|root| {
                            super::prune::links_within(entry.artifact_dst, Path::new(root))
                        }),
                    }
            });
        return Ok(linked.then_some(ManagedCondition::Outdated));
    }
    let observation = inspect(
        entry.artifact_dst,
        &orphan.key.source,
        &orphan.commit,
        &[],
        store,
        &orphan.key,
        None,
    )?;
    let observation = super::inspect::with_content_proof(observation, entry.artifact_dst)?;
    Ok(match observation {
        ObservedArtifact::Managed(ManagedArtifact {
            condition:
                ManagedCondition::Clean
                | ManagedCondition::MetadataChangedButContentClean { .. }
                | ManagedCondition::Outdated,
            ..
        }) => Some(ManagedCondition::Outdated),
        ObservedArtifact::Managed(ManagedArtifact {
            condition: condition @ ManagedCondition::Modified { .. },
            ..
        }) => Some(condition),
        _ => None,
    })
}

fn recorded_destination<R>(ctx: &DeployAll<'_, R>, record: &ArtifactRecord) -> Option<PathBuf> {
    match ctx.config.targets.get(&record.key.target) {
        Some(target) => Some(
            super::prune::removal_destination(target, record)
                .components()
                .collect(),
        ),
        None => super::prune::orphan_artifact_path(record),
    }
}

fn observe_entry(
    run: &TargetRun<'_>,
    entry: &ArtifactEntry<'_>,
    registry: &dyn StateStore,
    store: &dyn StateStore,
    backend: &dyn SourceStore,
) -> Result<ObservedArtifact<ArtifactRecord>> {
    let key = ArtifactKey {
        target: run.target_name.to_owned(),
        source: entry.identity.to_owned(),
        artifact: entry.item.materialization.published_key().to_owned(),
    };
    let vars_digest = target::expected_vars_digest(entry, registry, &key, run.vars)?;
    let observation = inspect(
        entry.artifact_dst,
        entry.identity,
        entry.commit,
        entry.ejected,
        store,
        &key,
        vars_digest.as_deref(),
    )?;
    let observation = match entry.link_above {
        Some(link) if !matches!(observation, ObservedArtifact::Ejected) => {
            observe_below_recorded_link(link, entry)
        }
        _ => observe_recorded_link(observation, entry, store, &key)?,
    };
    let observation = absorb_mode_transition(observation, entry.mode_transition);
    let observation = absorb_selection_change(observation, entry, &key);
    let observation = prove_before_overwrite(observation, entry, &key)?;
    let observation = match &observation {
        ObservedArtifact::Managed(managed) if managed.record.key == key => {
            flag_bare_checkout_directories(observation, entry.artifact_dst, backend)?
        }
        _ => observation,
    };
    observe_overlay(backend, entry, observation)
}

/// The directories a checkout of `record` holds a submodule at; `None` when `record` is no
/// history deployment or its mirror cannot say.
pub(super) fn checkout_gitlinks(
    record: &ArtifactRecord,
    backend: &dyn SourceStore,
) -> Result<Option<Vec<PathBuf>>> {
    let Some((address, _)) = history_address(record)? else {
        return Ok(None);
    };
    let source = crate::source::SourceName::trusted(record.source.clone());
    let Ok(guard) = backend.lock_worktree_mirror_at(&source, &address) else {
        return Ok(None);
    };
    let Ok(commit) = record.commit.parse() else {
        return Ok(None);
    };
    Ok(guard.gitlink_directories(&commit).ok())
}

/// A directory a user added to a history checkout at `root` holds no listed file, and neither
/// does the empty directory Git leaves for a submodule. The mirror tells the two apart: what is
/// not a submodule's is a local change, which the swap of an update would delete.
fn flag_bare_checkout_directories(
    observation: ObservedArtifact<ArtifactRecord>,
    root: &Path,
    backend: &dyn SourceStore,
) -> Result<ObservedArtifact<ArtifactRecord>> {
    let ObservedArtifact::Managed(mut managed) = observation else {
        return Ok(observation);
    };
    let unchanged = matches!(
        managed.condition,
        ManagedCondition::Clean
            | ManagedCondition::MetadataChangedButContentClean { .. }
            | ManagedCondition::Outdated
    );
    if unchanged && managed.record.history && !managed.record.linked {
        let listed = managed
            .record
            .files
            .iter()
            .map(|f| f.path.clone())
            .collect();
        let is_directory = |path: &PathBuf| {
            std::fs::symlink_metadata(root.join(path)).is_ok_and(|entry| entry.is_dir())
        };
        let mut bare: Vec<PathBuf> = super::directories::unlisted_entries(
            root,
            &listed,
            Some(&BTreeSet::new()),
            Some(Path::new(".git")),
        )?
        .into_iter()
        .filter(is_directory)
        .collect();
        if !bare.is_empty()
            && let Some(gitlinks) = checkout_gitlinks(&managed.record, backend)?
        {
            bare.retain(|dir| !gitlinks.iter().any(|gitlink| gitlink.starts_with(dir)));
            if !bare.is_empty() {
                managed.condition = ManagedCondition::Modified { changed: bare };
            }
        }
    }
    Ok(ObservedArtifact::Managed(managed))
}

/// An outdated copy under its own record is overwritten without a question, so its files are
/// read first: one edited at equal length within the staging second is a local change.
fn prove_before_overwrite(
    observation: ObservedArtifact<ArtifactRecord>,
    entry: &ArtifactEntry<'_>,
    key: &ArtifactKey,
) -> Result<ObservedArtifact<ArtifactRecord>> {
    match &observation {
        ObservedArtifact::Managed(managed)
            if managed.condition == ManagedCondition::Outdated && managed.record.key == *key =>
        {
            super::inspect::with_content_proof(observation, entry.artifact_dst)
        }
        _ => Ok(observation),
    }
}

/// A destination below a directory link phora deployed holds the link's source, so it is
/// redeployed in place of the link; below a link changed since, it is not phora's to replace.
fn observe_below_recorded_link(
    link: &target::RecordedLinkAbove,
    entry: &ArtifactEntry<'_>,
) -> ObservedArtifact<ArtifactRecord> {
    if !link.is_unchanged() {
        return ObservedArtifact::Foreign(entry.artifact_dst.to_path_buf());
    }
    ObservedArtifact::Managed(ManagedArtifact {
        record: link.record.clone(),
        condition: ManagedCondition::Outdated,
        overlay_stale: false,
        dropped: None,
    })
}

/// Compares a linked record with the entry at its path, never with what that entry reaches:
/// absent, replaced, re-pointed, recorded for another source path, or as deployed. A record
/// without a target holds the link a link deploy would write, in any spelling of that place,
/// also once its source deploys copies.
fn observe_recorded_link(
    observation: ObservedArtifact<ArtifactRecord>,
    entry: &ArtifactEntry<'_>,
    store: &dyn StateStore,
    key: &ArtifactKey,
) -> Result<ObservedArtifact<ArtifactRecord>> {
    let record = match observation {
        ObservedArtifact::Managed(ManagedArtifact {
            record,
            condition: ManagedCondition::Linked,
            ..
        }) => record,
        ObservedArtifact::Missing => match store.artifact(key)? {
            Some(record) if record.linked => record,
            _ => return Ok(ObservedArtifact::Missing),
        },
        other => return Ok(other),
    };
    let metadata = match std::fs::symlink_metadata(entry.artifact_dst) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ObservedArtifact::Missing);
        }
        Err(error) => {
            return Err(Error::Sync(format!(
                "stat {}: {error}",
                entry.artifact_dst.display()
            )));
        }
    };
    let desired =
        (entry.source.deploy_mode() == DeployMode::Link).then(|| target::link_target(entry));
    let recorded = record.link_target.as_deref().map(Path::new);
    let deployed = recorded.or(desired.as_deref());
    let condition = match super::inspect::link_change(entry.artifact_dst, &metadata, deployed) {
        Some(LocalChange::Repointed)
            if recorded.is_none() && reaches(entry.artifact_dst, desired.as_deref()) =>
        {
            ManagedCondition::Linked
        }
        Some(change) => ManagedCondition::from(change),
        None if deployed.is_none()
            && !reaches(entry.artifact_dst, Some(&target::link_target(entry))) =>
        {
            ManagedCondition::Repointed
        }
        None if desired
            .as_deref()
            .is_some_and(|desired| deployed != Some(desired)) =>
        {
            if record.provenance == crate::sync::state::Provenance::Rebuilt
                && !reaches(entry.artifact_dst, desired.as_deref())
            {
                ManagedCondition::Repointed
            } else {
                ManagedCondition::Outdated
            }
        }
        None => ManagedCondition::Linked,
    };
    Ok(ObservedArtifact::Managed(ManagedArtifact {
        record,
        condition,
        overlay_stale: false,
        dropped: None,
    }))
}

/// Whether the link at `path` resolves to the place `target` names, however either is spelled.
fn reaches(path: &Path, target: Option<&Path>) -> bool {
    let Some(target) = target else {
        return false;
    };
    match (path.canonicalize(), target.canonicalize()) {
        (Ok(reached), Ok(expected)) => reached == expected,
        _ => false,
    }
}

fn observe_overlay(
    backend: &dyn SourceStore,
    entry: &ArtifactEntry<'_>,
    observation: ObservedArtifact<ArtifactRecord>,
) -> Result<ObservedArtifact<ArtifactRecord>> {
    let ObservedArtifact::Managed(mut managed) = observation else {
        return Ok(observation);
    };
    let Some(request) = history_observation_request(
        &managed.record,
        entry.resolved.name.clone(),
        entry.artifact_dst,
        WorktreeObservationLock::Wait,
        WorktreeObservationLevel::Semantic,
    )?
    else {
        return Ok(ObservedArtifact::Managed(managed));
    };
    managed.overlay_stale = backend.observe_worktree(&request)? == WorktreeObservationResult::Stale;
    Ok(ObservedArtifact::Managed(managed))
}

pub(crate) fn history_observation_request(
    record: &ArtifactRecord,
    source: crate::source::SourceName,
    deploy_root: &Path,
    lock: WorktreeObservationLock,
    level: WorktreeObservationLevel,
) -> Result<Option<WorktreeObservationRequest>> {
    if record.linked {
        return Ok(None);
    }
    let Some((address, admin_id)) = history_address(record)? else {
        return Ok(None);
    };
    let deploy_root = normalize_history_deploy_root(deploy_root)?;
    match std::fs::symlink_metadata(&deploy_root) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(Error::Sync(format!(
                "stat history deployment root {}: {error}",
                deploy_root.display()
            )));
        }
    }
    let expected_commit = record.commit.parse().map_err(|error| {
        Error::Sync(format!(
            "parse history record commit {}: {error}",
            record.commit
        ))
    })?;
    Ok(Some(WorktreeObservationRequest {
        source,
        address,
        admin_id,
        deploy_root,
        expected_commit,
        lock,
        level,
    }))
}

pub(crate) fn normalize_history_deploy_root(deploy_root: &Path) -> Result<PathBuf> {
    Ok(normalize_history_deploy_root_at(
        &super::target::project_root()?,
        deploy_root,
    ))
}

pub(crate) fn normalize_history_deploy_root_at(project_root: &Path, deploy_root: &Path) -> PathBuf {
    if deploy_root.is_absolute() {
        deploy_root.to_path_buf()
    } else {
        project_root.join(deploy_root)
    }
}

pub(crate) fn history_address(
    record: &ArtifactRecord,
) -> Result<Option<(WorktreeMirrorAddress, WorktreeAdminId)>> {
    if !record.history {
        return Ok(None);
    }
    let (Some(cache_git_root), Some(mirror_key), Some(worktree_admin_id)) = (
        record.cache_git_root.as_deref(),
        record.mirror_key.as_deref(),
        record.worktree_admin_id.as_deref(),
    ) else {
        return Ok(None);
    };
    let cache_git_root = PathBuf::from(cache_git_root);
    if !cache_git_root.is_absolute() {
        return Err(Error::Sync(format!(
            "history cache git root must be absolute: {}",
            cache_git_root.display()
        )));
    }
    let key = mirror_key
        .parse()
        .map_err(|error| Error::Sync(format!("parse history mirror key {mirror_key}: {error}")))?;
    let admin_id = worktree_admin_id.parse().map_err(|error| {
        Error::Sync(format!(
            "parse history worktree administration ID {worktree_admin_id}: {error}"
        ))
    })?;
    Ok(Some((
        WorktreeMirrorAddress {
            cache_git_root,
            key,
        },
        admin_id,
    )))
}

pub(super) fn absorb_mode_transition<R>(
    observation: ObservedArtifact<R>,
    mode_transition: bool,
) -> ObservedArtifact<R> {
    match observation {
        ObservedArtifact::Managed(managed)
            if mode_transition
                && matches!(
                    managed.condition,
                    ManagedCondition::Clean
                        | ManagedCondition::Linked
                        | ManagedCondition::MetadataChangedButContentClean { .. }
                ) =>
        {
            ObservedArtifact::Managed(ManagedArtifact {
                record: managed.record,
                condition: ManagedCondition::Outdated,
                overlay_stale: managed.overlay_stale,
                dropped: managed.dropped,
            })
        }
        other => other,
    }
}

/// An unchanged copied directory whose record lists other files, or another history setting,
/// than the binding now selects is outdated, also at the same commit.
fn absorb_selection_change(
    observation: ObservedArtifact<ArtifactRecord>,
    entry: &ArtifactEntry<'_>,
    key: &ArtifactKey,
) -> ObservedArtifact<ArtifactRecord> {
    match observation {
        ObservedArtifact::Managed(managed)
            if managed.record.key == *key
                && matches!(
                    managed.condition,
                    ManagedCondition::Clean
                        | ManagedCondition::MetadataChangedButContentClean { .. }
                )
                && selection_changed(&managed.record, entry) =>
        {
            ObservedArtifact::Managed(ManagedArtifact {
                condition: ManagedCondition::Outdated,
                ..managed
            })
        }
        other => other,
    }
}

fn selection_changed(record: &ArtifactRecord, entry: &ArtifactEntry<'_>) -> bool {
    if record.linked || entry.source.deploy_mode() != DeployMode::Copy {
        return false;
    }
    let history = matches!(
        entry.item.materialization,
        Materialization::WholeRoot { .. }
    );
    if record.history != history {
        return true;
    }
    if history
        || record.kind != RecordKind::Dir
        || !matches!(
            entry.item.materialization,
            Materialization::CollapsedDir { .. }
        )
    {
        return false;
    }
    let selected: BTreeSet<&Path> = entry
        .item
        .leaves
        .iter()
        .map(|leaf| Path::new(leaf.destination.as_str()))
        .filter(|path| !path.components().any(|part| part.as_os_str() == ".git"))
        .collect();
    let recorded: BTreeSet<&Path> = record
        .files
        .iter()
        .map(|file| file.path.as_path())
        .collect();
    selected != recorded
}
