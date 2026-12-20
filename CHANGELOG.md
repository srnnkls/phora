# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.1](https://github.com/srnnkls/phora/compare/v0.7.0...v0.7.1) - 2026-12-20

### Bug Fixes

- *(sync)* Apply selection and history edits, judge dropped links, keep link sources out of the lock ([#168](https://github.com/srnnkls/phora/pull/168))

### Performance

- *(source)* Reuse blob ids of unchanged worktree files on capture ([#135](https://github.com/srnnkls/phora/pull/135))

### Miscellaneous Tasks

- Hold main to CI through a settings.yml ruleset, with loqui.git ([#178](https://github.com/srnnkls/phora/pull/178))
- Take loqui d4b36a6 and need gens 0.3.1, which pins no core ([#176](https://github.com/srnnkls/phora/pull/176))

[0.7.1]: https://github.com/srnnkls/phora/compare/0.7.0..0.7.1


## [0.7.0](https://github.com/srnnkls/phora/compare/v0.6.1...v0.7.0) - 2026-12-17

### Bug Fixes

- *(hooks)* Pass absolute target paths to hooks ([#174](https://github.com/srnnkls/phora/pull/174))
- *(sync)* Removal through a linked target root, eject names, orphans by binding ([#167](https://github.com/srnnkls/phora/pull/167))
- *(release)* Move release-plz to a version that pushes without git credentials ([#164](https://github.com/srnnkls/phora/pull/164))
- *(sync)* Delete only what a record lists, and read it first ([#162](https://github.com/srnnkls/phora/pull/162))

### Performance

- *(sync)* Parse each record once and resolve each directory once ([#163](https://github.com/srnnkls/phora/pull/163))

### Documentation

- *(changelog)* Drop the trailing Unreleased heading release-plz inserts after ([#175](https://github.com/srnnkls/phora/pull/175))
- Add the registry study ([#165](https://github.com/srnnkls/phora/pull/165))

### Miscellaneous Tasks

- Take loqui 4b1c720 and gens 0.2.2, keep tests out of the caller's git ([#173](https://github.com/srnnkls/phora/pull/173))
- *(release)* Open release PRs with the release App's token ([#172](https://github.com/srnnkls/phora/pull/172))
- Drop loqui's forge package and its loqui-gate check ([#169](https://github.com/srnnkls/phora/pull/169))
- Take the CI workflow and gate from loqui's common and forge packages ([#161](https://github.com/srnnkls/phora/pull/161))
- Gate the default branch on one loqui-gate job ([#159](https://github.com/srnnkls/phora/pull/159))

[0.7.0]: https://github.com/srnnkls/phora/compare/0.6.1..0.7.0


## [0.6.1](https://github.com/srnnkls/phora/compare/v0.6.0...v0.6.1) - 2026-12-05

### Features

- *(cli)* Add phora gc
- *(sync)* Sweep dead state dirs before the sync summary
- *(state)* Remove a state dir through lock, re-probe and trash
- *(state)* Probe state dirs and classify them
- *(state)* Record the project root and register custom state roots
- *(state)* Add the state-lifecycle domain model

### Bug Fixes

- *(deps)* Bump zip to 9.9 and patch advisory-flagged lock entries ([#158](https://github.com/srnnkls/phora/pull/158))
- *(sync)* Capture build and hook child output ([#152](https://github.com/srnnkls/phora/pull/152))

### Documentation

- Document the state lifecycle and phora gc

### Testing

- *(lifecycle)* Model a sibling project's root lifecycle and gc
- *(gc)* Seed content objects where the filesystem cannot reflink

### Miscellaneous Tasks

- *(release)* Build aarch64-apple-darwin on macos-15

[0.6.1]: https://github.com/srnnkls/phora/compare/0.6.0..0.6.1

## [0.6.0](https://github.com/srnnkls/phora/compare/v0.5.0...v0.6.0) - 2026-11-13

### Features

- *(sync)* [**breaking**] Add `sync --locked`

### Bug Fixes

- *(sync)* Never delete an ejected artifact on removal
- *(cli)* `phora rm` also removes a transitive source's composition
- *(cli)* `phora rm` removes what the source deployed

### Testing

- *(lifecycle)* Cover transitive and url sources, a second target, eject, and --force
- Random lifecycle model; fix three rebuild-registry bugs it found

[0.6.0]: https://github.com/srnnkls/phora/compare/0.5.0..0.6.0

## [0.5.0](https://github.com/srnnkls/phora/compare/v0.4.4...v0.5.0) - 2026-11-04

### Features

- *(sync)* [**breaking**] Adopt Cargo's lock contract

### Bug Fixes

- *(sync)* Ask before removing a locally changed artifact
- *(sync)* Keep artifacts that changed locally instead of removing them

### Refactor

- *(sync)* Route upstream drops through observe, reconcile, and one executor
- *(sync)* Name the lock-contract helpers with verbs

[0.5.0]: https://github.com/srnnkls/phora/compare/0.4.4..0.5.0

## [0.4.4](https://github.com/srnnkls/phora/compare/v0.4.3...v0.4.4) - 2026-10-16

### Bug Fixes

- *(sync)* Mirror files a linked source drops; address composed targets in eject and explain ([#138](https://github.com/srnnkls/phora/pull/138))

[0.4.4]: https://github.com/srnnkls/phora/compare/0.4.3..0.4.4

## [0.4.3](https://github.com/srnnkls/phora/compare/v0.4.2...v0.4.3) - 2026-10-15

### Bug Fixes

- *(state)* Wait for a held state.lock up to a deadline ([#136](https://github.com/srnnkls/phora/pull/136))

[0.4.3]: https://github.com/srnnkls/phora/compare/0.4.2..0.4.3

## [0.4.2](https://github.com/srnnkls/phora/compare/v0.4.1...v0.4.2) - 2026-10-05

### Bug Fixes

- *(sync)* Remove directories emptied by pruned artifacts ([#133](https://github.com/srnnkls/phora/pull/133))

[0.4.2]: https://github.com/srnnkls/phora/compare/0.4.1..0.4.2

## [0.4.1](https://github.com/srnnkls/phora/compare/v0.4.0...v0.4.1) - 2026-10-01

### Bug Fixes

- *(cli)* Eject and uneject a target declared in phora.local.toml ([#131](https://github.com/srnnkls/phora/pull/131))

[0.4.1]: https://github.com/srnnkls/phora/compare/0.4.0..0.4.1

## [0.4.0](https://github.com/srnnkls/phora/compare/v0.3.3...v0.4.0) - 2026-10-01

### Breaking Changes

- *(transitive)* A target binds a transitive source through `sources` and picks one of its offers with `offer`; the `imports` key and the target-level `[take]`/`[collapse]` tables are gone (a binding's `take`/`collapse` apply instead).
- *(transitive)* A dependency publishes through `[offers]`: its top-level `[targets]` are offered by the implicit `default` offer when their paths are relative and their sources can be fetched; a `path = "."` source no longer publishes the repo's own files.
- *(build)* A dependency build names a tool (`tool = "<identity>@<version>"`) that the consumer grants under `[tools]`; `phora.local.toml` cannot declare `[offers]`.

### Features

- *(build)* Offer builds that run a consumer-granted tool ([#130](https://github.com/srnnkls/phora/pull/130))
- *(transitive)* Bind transitive sources and select offered targets by key ([#129](https://github.com/srnnkls/phora/pull/129))

### Bug Fixes

- *(sync)* Adopt the clean orphan when a stale one shares its destination ([#128](https://github.com/srnnkls/phora/pull/128))

### Miscellaneous Tasks

- Bump hk to 2.4.0 ([#118](https://github.com/srnnkls/phora/pull/118))
- Format phora.example.toml with tombi ([#126](https://github.com/srnnkls/phora/pull/126))

[0.4.0]: https://github.com/srnnkls/phora/compare/0.3.3..0.4.0

## [0.3.3](https://github.com/srnnkls/phora/compare/v0.3.2...v0.3.3) - 2026-09-30

### Bug Fixes

- *(sync)* Adopt bindings moved between live targets at their destinations ([#123](https://github.com/srnnkls/phora/pull/123))
- *(cli)* List composed import records under their importing target ([#122](https://github.com/srnnkls/phora/pull/122))

### Testing

- *(sync)* Check moved-binding ownership against grouped list output ([#125](https://github.com/srnnkls/phora/pull/125))

[0.3.3]: https://github.com/srnnkls/phora/compare/0.3.2..0.3.3

## [0.3.2](https://github.com/srnnkls/phora/compare/v0.3.1...v0.3.2) - 2026-09-30

### Features

- *(config)* Warn when a source is bound by no target, import, or build ([#117](https://github.com/srnnkls/phora/pull/117))

### Bug Fixes

- *(transitive)* Apply the importing source's offer to its composed package ([#121](https://github.com/srnnkls/phora/pull/121))
- *(sync)* Adopt orphaned records at restructured targets' destinations ([#120](https://github.com/srnnkls/phora/pull/120))
- *(offer)* Match a slash pattern without trailing slash as a directory too ([#116](https://github.com/srnnkls/phora/pull/116))

[0.3.2]: https://github.com/srnnkls/phora/compare/0.3.1..0.3.2

## [0.3.1](https://github.com/srnnkls/phora/compare/v0.3.0...v0.3.1) - 2026-09-30

### Features

- *(cache)* Prune content-store objects no deployment records ([#114](https://github.com/srnnkls/phora/pull/114))
- *(sync)* Verify every content-store clone against its bytes ([#113](https://github.com/srnnkls/phora/pull/113))
- *(sync)* Reflink copy deployments from a content store ([#112](https://github.com/srnnkls/phora/pull/112))
- *(source)* Build sources replace prepare targets ([#104](https://github.com/srnnkls/phora/pull/104))
- *(history)* Eject a history overlay into a standalone clone ([#101](https://github.com/srnnkls/phora/pull/101))

### Bug Fixes

- *(sync)* Keep a shadowed pin at its prior lock position ([#111](https://github.com/srnnkls/phora/pull/111))
- *(sync)* Keep shared pins for locally overridden sources ([#110](https://github.com/srnnkls/phora/pull/110))
- *(sync)* Deploy history checkouts verbatim ([#109](https://github.com/srnnkls/phora/pull/109))
- *(source)* Keep credential helpers from prompting without a terminal ([#107](https://github.com/srnnkls/phora/pull/107))
- *(source)* Pass configured credential username to helpers ([#106](https://github.com/srnnkls/phora/pull/106))
- *(sync)* --force overwrites without re-resolving sources ([#102](https://github.com/srnnkls/phora/pull/102))
- *(sync)* Deploy files with their write time ([#103](https://github.com/srnnkls/phora/pull/103))
- *(history)* Make overlays read-only and close git race windows ([#100](https://github.com/srnnkls/phora/pull/100))

### Performance

- *(source)* Fetch sliced mirrors without blobs and backfill selected files ([#99](https://github.com/srnnkls/phora/pull/99))
- *(source)* Clone mirrors as depth-1 slices unless a binding needs history ([#98](https://github.com/srnnkls/phora/pull/98))

### Miscellaneous Tasks

- Keep release commits out of the changelog ([#96](https://github.com/srnnkls/phora/pull/96))

[0.3.1]: https://github.com/srnnkls/phora/compare/0.3.0..0.3.1

## [0.3.0](https://github.com/srnnkls/phora/compare/v0.2.0...v0.3.0) - 2026-09-23

### Features

- *(transitive)* Resolve linked packages from the working tree ([#91](https://github.com/srnnkls/phora/pull/91))
- *(take)* Re-root subtrees with directory renames ([#90](https://github.com/srnnkls/phora/pull/90))
- *(sync)* Prepare inputs before resolving generated sources ([#89](https://github.com/srnnkls/phora/pull/89))
- *(imports)* Compose local packages with transitive sources ([#88](https://github.com/srnnkls/phora/pull/88))
- *(cli)* Emit NDJSON from `phora sync --json` ([#83](https://github.com/srnnkls/phora/pull/83))
- *(cli)* Draw live progress and a rich summary on a terminal ([#85](https://github.com/srnnkls/phora/pull/85))

### Bug Fixes

- *(sync)* Check prepare overlap against deployed artifacts ([#92](https://github.com/srnnkls/phora/pull/92))
- *(config)* Expand home paths for local sources ([#87](https://github.com/srnnkls/phora/pull/87))
- *(add)* Confirm a missing `--to` target instead of asking for its path ([#86](https://github.com/srnnkls/phora/pull/86))

### Refactor

- *(sync)* Collect projection warnings once, from the owned projection ([#82](https://github.com/srnnkls/phora/pull/82))
- *(sync)* Observe the run through a ProgressSink port ([#80](https://github.com/srnnkls/phora/pull/80))

### Miscellaneous Tasks

- *(release)* Bump the minor version for features ([#93](https://github.com/srnnkls/phora/pull/93))

[0.3.0]: https://github.com/srnnkls/phora/compare/0.2.0..0.3.0

## [0.2.0](https://github.com/srnnkls/phora/compare/v0.1.2...v0.2.0) - 2026-09-14

### Features

- *(config)* Default the schema version when omitted ([#69](https://github.com/srnnkls/phora/pull/69))
- *(history)* Git-history overlay on copy-mode bindings ([#68](https://github.com/srnnkls/phora/pull/68))
- *(sync)* Return structured workspace outcomes
- *(sync)* Add request and report contract
- *(sync)* Observation pipeline drives reconcile-based apply; retire StageBridge
- *(sync)* Complete facade retirement; bindings-only R1 keying
- *(sync)* R1 reconcile keying by (target, binding identity, published_key)
- *(sync)* Retire projection compat facade; cross-target overlap guard
- *(projection)* Pure build_workspace split; sync builds value inputs
- *(sync)* Keyed reconcile correlation; full desired×observed matrix
- *(sync)* Whole-run preflight conflict resolution; kind-carrying Conflict
- *(sync)* Pure reconcile floor; reconcile_use_ok FQ-path lint goes live
- *(sync)* Observed-state contract — inspect onto StateStore, reconcile value types
- *(sync)* Introduce StateStore with an in-place FileRegistry impl
- *(source)* [**breaking**] Delete the export path; source no longer stages
- *(sync)* Add stage_artifact executing the T032 staging contract
- *(sync)* Define the StageRequest/StagedArtifact staging contract
- *(sync)* Add the StageBridge orchestrator bridge for PR6 staging
- *(source)* Add digest_snapshot and the SourceBackend caller-migration table
- *(source)* Add SourceStore snapshot API with eager worktree capture
- *(ci)* Close INV-1 fully-qualified crate-path bypass; verify PR2 purity
- *(cliff)* Advise on network-filesystem state roots
- *(cliff)* Sync --frozen falls back lockless on a read-only state root
- *(cliff)* Orphan visibility with physical prune, per-clone project identity
- *(cliff)* Refuse target rm with live artifacts, persist deploy roots, pin unicode folds
- *(sync)* Add --fast-forward to follow moved pins on drop
- *(preview)* Show each target's deploy path ([#60](https://github.com/srnnkls/phora/pull/60))

### Bug Fixes

- *(sync)* Handle shared and dangling deployment links ([#76](https://github.com/srnnkls/phora/pull/76))
- *(sync)* Compare link destination entries for overlap ([#73](https://github.com/srnnkls/phora/pull/73))
- *(source)* Fix aarch64 git pack decoding ([#75](https://github.com/srnnkls/phora/pull/75))
- *(sync)* Run pre_sync before source discovery ([#72](https://github.com/srnnkls/phora/pull/72))
- *(bench)* Make the fetch_sweep awk reporter BSD-awk compatible
- *(sync)* Close final review mutation races
- *(sync)* Batch-20 review round — R4 pre-mutation + path normalization; API/comment cleanups
- *(arch)* Close three source_use_ok bypass routes
- *(sync)* Refuse ambiguous root-relative source keys in stage_artifact
- *(http)* Reject non-success final status before writing download ([#64](https://github.com/srnnkls/phora/pull/64))
- *(cliff)* Gate legacy-registry adoption on the frozen read-only fallback
- *(source)* Saturate symlink escape depth increment ([#63](https://github.com/srnnkls/phora/pull/63))
- *(source)* Treat drive-letter prefixes as filesystem paths
- *(source)* Validate symlink target bytes at stage time
- *(sync,cli,http)* Batch 1 correctness fixes from three-axis audit
- *(sync)* Guard fast-forward drops against live artifacts and out-of-anchor paths ([#62](https://github.com/srnnkls/phora/pull/62))
- *(sync)* Only report a binding's pin when it actually moves
- *(sync)* Honor the ejected list in the sealed-offer guard ([#59](https://github.com/srnnkls/phora/pull/59))
- *(sync)* Treat a collapse-key flip as redeploy, not a Foreign conflict ([#58](https://github.com/srnnkls/phora/pull/58))

### Performance

- *(sync)* Skip unchanged directory walks and redundant flushes ([#74](https://github.com/srnnkls/phora/pull/74))
- *(sync)* Reuse opened mirrors, barrier fsync, single-open staging ([#71](https://github.com/srnnkls/phora/pull/71))
- *(sync)* Reuse locked source digest on no-op ([#70](https://github.com/srnnkls/phora/pull/70))
- *(sync)* Raise the default fetch ceiling floor to 50 threads

### Refactor

- *(source-projection-sync)* Remove compatibility facades
- *(architecture)* Move kernel identities to owners
- *(cli)* Centralize process exit mapping
- *(sync)* Carry resolver through SyncRequest
- *(state)* Relocate file registry
- *(sync)* Adopt apply vocabulary
- *(sync)* Absorb deployment implementation
- *(sync)* Share projection across sync lifecycle
- *(sync)* Carve inspect and scan out of deploy — move-only
- *(sync)* Rewire rebuild_one onto stage_artifact
- *(sync)* Rewire deploy_one onto stage_artifact via a scratch-read bridge
- *(sync)* Move physical symlink validation into sync/stage.rs
- *(sync)* Carve the staging walk and renderer into sync/stage.rs
- *(source)* Isolate the gix read behind an export-walk resolve seam
- *(source)* Split source.rs into the source/ module tree
- *(projection)* Move config-free projection core into projection/{model,build,diagnostic}
- *(projection)* Decouple plan.rs in place — pure types, specs, config-free projection
- *(projection)* Git mv kernel selection/take/collapse into projection
- *(cliff)* Drop .phora-id for path-hash identity, no tree or git writes

### Documentation

- *(sync)* Clarify that 50 floors the pool cap, not the thread count ([#65](https://github.com/srnnkls/phora/pull/65))
- *(source-projection-sync)* Finalize architecture boundaries

### Testing

- *(hooks)* Pin whole-run abort atomicity in the scrut contract
- *(cli)* Bound PTY phases by absolute deadlines
- *(cli)* Make PTY status portable on macOS
- *(cli)* Cover PTY conflicts and warning order
- *(state)* Close relocation parity
- *(sync)* Close deploy recovery parity
- *(sync)* R7 ejected-transition + frozen write-free pins; R4 aliasing regression
- *(sync)* Behavioral R6 + S6 pins on the landed observation seams
- *(compat)* Drive the staging and source-digest goldens through stage_artifact
- *(compat)* Pin moved projection output to the T002 goldens
- *(compat)* Pin recovery/CLI baselines; feat(ci): arch-check lint
- *(compat)* Pin golden staging matrix at the PR1 baseline
- *(compat)* Pin PR1 baselines — architecture record + serialized goldens

### Styling

- *(projection)* Drop the inert Sized bound; signature pin tolerates rustfmt trailing comma
- *(tests)* Drop spent coupling-point narration from the T018 suites

[0.2.0]: https://github.com/srnnkls/phora/compare/0.1.2..0.2.0

## [0.1.2](https://github.com/srnnkls/phora/compare/v0.1.1...v0.1.2) - 2026-07-01

### Bug Fixes

- *(source)* Keep a staging dir when its mtime is unreadable ([#55](https://github.com/srnnkls/phora/pull/55))
- *(source)* Re-fetch a locked source when its mirror cache is gone
- *(source)* Self-heal a corrupt mirror and sweep orphaned staging dirs

[0.1.2]: https://github.com/srnnkls/phora/compare/0.1.1..0.1.2

## [0.1.1](https://github.com/srnnkls/phora/compare/v0.1.0...v0.1.1) - 2026-06-30

### Bug Fixes

- *(release)* Define [profile.dist] for cargo-dist builds

[0.1.1]: https://github.com/srnnkls/phora/compare/0.1.0..0.1.1
