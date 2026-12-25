use std::collections::{BTreeMap, BTreeSet};

use crate::config::{Config, ParsedSource, Refspec};
use crate::lock::{Lock, LockedSource, encode_ref, ref_discriminator};

use super::pin_label;
use super::resolve::ImportResolution;
use super::state::ArtifactRecord;

type CommitsByRef = BTreeMap<(String, String), String>;

#[derive(Debug)]
pub(super) struct RefTransition {
    pub(super) source: String,
    pub(super) target: String,
    pub(super) from: String,
    pub(super) to: String,
}

#[derive(Clone, Copy)]
pub(super) struct BeforeRun<'a> {
    pub(super) lock: Option<&'a Lock>,
    pub(super) records: &'a [ArtifactRecord],
}

struct BoundRef<'a> {
    source: &'a str,
    target: &'a str,
    refspec: Refspec,
    deployed_commits: BTreeSet<&'a str>,
    never_deployed_here: bool,
}

pub(super) fn ref_transitions(
    config: &Config,
    parsed: &BTreeMap<String, ParsedSource>,
    imports: &[ImportResolution],
    before: BeforeRun<'_>,
    resolved_commits: &CommitsByRef,
) -> Vec<RefTransition> {
    let Some(lock) = before.lock else {
        return Vec::new();
    };
    bound_refs(config, parsed, imports, lock, before.records)
        .into_iter()
        .filter_map(|bound| {
            let default = parsed.get(bound.source)?.refspec();
            let commit =
                resolved_commits.get(&(bound.source.to_owned(), encode_ref(&bound.refspec)))?;
            if bound.deployed_commits.contains(commit.as_str()) {
                return None;
            }
            let old = previous_pin(&bound, &default, lock, resolved_commits)?;
            (&old.commit != commit).then(|| RefTransition {
                source: bound.source.to_owned(),
                target: bound.target.to_owned(),
                from: pin_label(&old.resolved, &old.commit),
                to: pin_label(&bound.refspec.to_string(), commit),
            })
        })
        .collect()
}

fn bound_refs<'a>(
    config: &'a Config,
    parsed: &'a BTreeMap<String, ParsedSource>,
    imports: &'a [ImportResolution],
    lock: &'a Lock,
    records: &'a [ArtifactRecord],
) -> Vec<BoundRef<'a>> {
    let own_files: BTreeSet<&str> = imports.iter().map(|i| i.own_files.as_str()).collect();
    let mut bound = Vec::new();
    for (target, declared) in &config.targets {
        for binding in declared.resolve_sources(parsed) {
            if own_files.contains(binding.source) {
                continue;
            }
            bound.push(BoundRef {
                source: binding.source,
                target,
                refspec: binding.effective_ref,
                deployed_commits: records
                    .iter()
                    .filter(|record| {
                        &record.key.target == target
                            && record.key.source == binding.identity
                            && record.source == binding.source
                    })
                    .map(|record| record.commit.as_str())
                    .collect(),
                never_deployed_here: records.iter().all(|record| record.source != binding.source),
            });
        }
    }
    for import in imports {
        let own_files = lock.find_entry(&import.own_files, None);
        bound.push(BoundRef {
            source: &import.source,
            target: &import.declared_in,
            refspec: import.refspec.clone(),
            deployed_commits: own_files.map(|e| e.commit.as_str()).into_iter().collect(),
            never_deployed_here: own_files.is_none(),
        });
    }
    bound
}

// The lock names refs, not bindings: a binding with a new ref is traced by its deployed commit.
fn previous_pin<'l>(
    bound: &BoundRef<'_>,
    default: &Refspec,
    lock: &'l Lock,
    resolved_commits: &CommitsByRef,
) -> Option<&'l LockedSource> {
    let discriminator = ref_discriminator(&bound.refspec, default);
    let current = lock.find_entry(bound.source, discriminator.as_deref());
    let (still_declared, dropped): (Vec<_>, Vec<_>) = lock
        .sources
        .iter()
        .filter(|entry| entry.name == bound.source && entry.r#ref != discriminator)
        .partition(|entry| {
            let declared = entry.r#ref.clone().unwrap_or_else(|| encode_ref(default));
            resolved_commits.contains_key(&(bound.source.to_owned(), declared))
        });
    let only_dropped = match dropped[..] {
        [entry] if bound.never_deployed_here => Some(entry),
        _ => None,
    };
    current
        .into_iter()
        .chain(dropped)
        .chain(still_declared)
        .find(|entry| bound.deployed_commits.contains(entry.commit.as_str()))
        .or(current)
        .or(only_dropped)
}
