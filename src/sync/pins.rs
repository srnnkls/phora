//! Matches the lock's pins to the version ranges the config declares now.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::{BuildSpec, ParsedSource, Refspec, Target};
use crate::lock::Lock;

use super::resolve::ImportResolution;

pub(super) fn follow_ranges<'t>(
    lock: &mut Lock,
    sources: &BTreeMap<String, ParsedSource>,
    targets: impl IntoIterator<Item = &'t Target>,
    imports: &[ImportResolution],
) {
    let mut declared = declared_refs(sources, targets);
    for import in imports {
        declared
            .entry(import.source.clone())
            .or_default()
            .push(import.refspec.clone());
    }
    let build_inputs: BTreeSet<&str> = sources
        .values()
        .filter_map(ParsedSource::build)
        .flat_map(BuildSpec::named_inputs)
        .map(String::as_str)
        .collect();
    for (name, source) in sources {
        let default = source.refspec();
        let mut wanted = declared.remove(name).unwrap_or_default();
        if wanted.is_empty() || build_inputs.contains(name.as_str()) {
            wanted.push(default.clone());
        }
        lock.follow_ranges(name, &default, &wanted);
    }
}

fn declared_refs<'t>(
    sources: &BTreeMap<String, ParsedSource>,
    targets: impl IntoIterator<Item = &'t Target>,
) -> BTreeMap<String, Vec<Refspec>> {
    let mut declared: BTreeMap<String, Vec<Refspec>> = BTreeMap::new();
    for target in targets {
        for binding in target.resolve_sources(sources) {
            declared
                .entry(binding.source.to_owned())
                .or_default()
                .push(binding.effective_ref);
        }
        for import in target.offer_bindings.iter().flatten() {
            if let Some(source) = sources.get(import.source()) {
                declared
                    .entry(import.source().to_owned())
                    .or_default()
                    .push(import.refspec().unwrap_or_else(|| source.refspec()));
            }
        }
    }
    declared
}
