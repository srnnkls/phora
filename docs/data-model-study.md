# Data model study

Status: awaiting decisions.

## Summary

- The premise is half right. Path dependence shaped the registry record and the removal code. It did not shape the reconcile matrix, which has had 16 rows since its first commit.
- 96 rules decide what happens to an artifact. 14 are in `reconcile`; 82 are in observation, conflict resolution, apply and removal. The matrix is under-specified, not overgrown.
- No redesign of the state types into one unified model holds up against the code. A model with one joined value per artifact was drafted and withdrawn: four families of records are deliberately not compared with disk, one key can need two observations, and three removal facts exist only after apply.
- What holds is six steps that each delete the vocabulary they replace and change no output or serialized byte. One of them, taking policy out of `reconcile`, removes both policy columns from the matrix.
- After all steps: 96 rules → 94, observation states 118 → 29 representable against 21 produced, type count roughly flat.
- The complexity sits in removal, in identity by config name, and in ejection. The steps do not reduce it. It needs its own study, posed below.

## Question

What domain model should phora use for an artifact's lifecycle (desired, recorded, on disk, planned change, applied outcome) so that each state is one value of one type and illegal combinations do not compile? Which parts of functional domain modelling apply, how do comparable reconcilers model the same states, and does any combination beat the current model?

Goals and their measures, restated from the request and `docs/architecture.md`:

| ID | Goal | Measure |
|----|------|---------|
| G1 | Illegal states are unrepresentable | representable against produced combinations; guards that exist only to reject the rest |
| G2 | One vocabulary per concept | parallel enums for one fact; lossy conversions between them |
| G3 | Reconciliation is a total function of one typed state | rules and matrix rows; decisions made outside `reconcile` |
| G4 | A feature extends the model additively | sites touched per new variant |
| G5 | Compatible and incremental | serialized bytes (INV-4), CLI output (INV-9), projection and reconcile purity (INV-1, INV-8); every step passes the suite |
| G6 | Small | lifecycle types and aliases |

## Prior art

Reconcilers that deploy files they do not exclusively own:

- None stores or enumerates a named per-file state. chezmoi, dpkg, rpm, pacman, git, Home Manager, GNU Stow, Terraform and dotter keep one stored fact (a digest, or the last-applied object) and derive the action from presence plus equality tests. "Clean" and "modified" appear only as derived predicates or output labels.
- Policy is not a dimension of the decision table. dpkg's conffile table is 2 × 2 with one prompt cell that `--force-conf*` resolves afterwards; chezmoi passes target, last-written and actual state to one injected function whose first arm is `--force`; git leaves unresolved triples to "porcelain policy".
- Removal is a value of the desired side in chezmoi and git, so orphans pass through the same comparison. Terraform plans orphan deletes separately, as phora does, and its action enum has grown to 13.
- The reason for an action is display-only in Terraform (`ActionReason`) and Cargo (`Freshness::Dirty(DirtyReason)`), and masked before dispatch in dpkg.
- Stored state is keyed by path in the single-owner tools (chezmoi, dotter). The package managers key it by owner and derive the path lookup; Terraform keys it by name.
- Every tool that protects local changes also compares desired with disk, at least as a guard.
- git publishes one decision table in two forms: 22 rows over named cases, and 8 rows plus 3 preconditions over presence and equality.

Functional domain modelling:

- A boolean flag, a status enum beside data fields, or a cluster of correlated options marks an undeclared state. The remedy is one type per state inside a union, with shared fields on the outer record (Wlaschin, "Making state explicit"; Minsky).
- The serialized shape is a DTO at the boundary: conversion into the domain is fallible, conversion out is total, and legacy shapes are interpreted in the conversion (Wlaschin, "Serializing your domain model").
- Parse at the boundary and strengthen the consumer's argument type; a comparison of two keyed collections has three results, left, right and both (King; `itertools::EitherOrBoth`).
- Decisions are pure functions that return the decision as data, with policy as a separate parameter chosen once at the edge (Wlaschin, "Six approaches to dependency injection").
- Stated limits. "This approach does add complexity", and Wlaschin's worked model is "much, much longer than the original code". Constructive models compose badly across overlapping categories and cannot carry cross-entity invariants (Wayne). A wrapper without an enforcing constructor is only a name (King). The decision table remains: types remove unrepresentable rows, and the legal rows still need a specification and a test.

Rust practice:

- uv (`WheelWire` → `WheelWireSource`), Cargo (`TomlLockfile*` → `Resolve`) and jj keep the flat, all-optional shape in a wire type behind one fallible conversion. uv's maintainers on the cost: "The duplication of types here is unfortunate, but compiler should catch any deviations. And the wire types are unexported, so they have a limited blast radius on complexity."
- `#[serde(try_from = "Wire", into = "Wire")]` serializes the wire type, so the bytes are the wire struct's by construction. phora already uses the deserialize half for `LayoutConfig` (`src/config/target.rs:518`).
- `flatten` with `untagged` does not fit a frozen field order and silently loads a damaged row as another variant.
- gix nests the observation (`EntryStatus` over `Change`) and keeps the key outside the variant; uv's planner consumes the observation set per desired item, so orphans are the remainder.

## Where phora stands

The pipeline is source → projection → sync; sync runs observe → reconcile → apply.

| Stage | Types | Finding |
|---|---|---|
| Identity | `(target, binding identity, published key)` as three `String`s | 24 definitions carry the three fields, 6 aliases name the tuple, 30 sites build it by hand; `ArtifactKey` exists and is used only in `sync` |
| Recorded | `ArtifactRecord` | 12 correlated shape fields admit 4096 combinations; the three writers produce 24. Linked-ness is encoded three ways (`linked`, `commit = "link"`, `digest = "link:"`); `history` travels with three options |
| Observed | `ArtifactState`, `ObservedArtifact`, `ManagedArtifact { condition, overlay_stale, dropped }`, `ManagedCondition`, `LocalChange`, `ConflictKind` | 118 combinations representable, 21 produced (454 and 30 with the record's `linked` and `history` bits). `overlay_stale` is set only on desired history copies, `dropped` only on orphans, `Replaced` and `Repointed` only on orphans. `Outdated` stands for four causes |
| Decision | `reconcile(&Projection, &ObservedProjectState, &ReconciliationPolicy { force, prune })` | 14 rules, 20 rows once policy is split out. History-retirement conflicts are appended by a second function |
| Outcome | `SyncChange`, `Resolution`, `Removal`, `AppliedChange`, `SkippedChange`, nine variants of `SyncWarning` | five enums restate the change from plan to report; `RemovalReason` rides in nine carriers |

Rules by stage:

| Stage | Rules |
|---|---|
| drop classification before observe | 7 |
| disk classification (`inspect`) | 10 |
| desired, orphan and retirement observation | 16 |
| `reconcile` | 14 |
| lockless refusal, conflict resolution | 7 |
| apply, history retirement | 18 |
| removal | 21 |
| orphan report | 3 |
| total | 96 |

History:

- `ArtifactRecord` grew from 9 to 21 fields and gained no sum case. The commit messages for `linked`, `vars_digest`, `kind` and `history` each name serde defaults or byte stability as the reason.
- `reconcile.rs` grew 149 → 227 lines; `prune.rs` 116 → 1086; `observe.rs` 141 → 439.
- 18 of 79 `fix` commits trace to the model's shape: 6 states the types admitted or could not tell apart, 6 identity or join mistakes, 3 duplicated predicates, 3 decisions made beside the classifier. By judgment, about 4 would have been compile errors under another shape, 7 partly, 7 not at all. The 7 are identity, adoption and orphan-predicate questions, and include the three most recent (`be01b13`, `6437004`, `3fa38e7`).
- Ejection caused four fixes. It lives in a per-target list beside the records and is re-joined by name at each consumer, with a prefix match in `inspect.rs:96-101` and an exact match in `prune.rs:660-667`.
- The refactor that introduced `reconcile` planned a richer change type (`Keep`, `Relink`, `PreserveEjected`, `Remove { record }`, typed keys) and shipped four string-triplet variants. The changed-link case returned as `Replaced` and `Repointed` in a fix four months later.

Coverage:

- `tests/reconcile_matrix_contract.rs` covers 11 of the 14 rules. It has no row for `Replaced`, `Repointed`, `RemoveConflict` or any `dropped` value, and two rows test inputs observe never produces.
- No test constructs `ManagedCondition::Replaced`, `Repointed` or `dropped: Some(..)`.
- Four gate tests pin identifiers by scanning source text: `conflict_kind_gate.rs` ("identity stays the string triplet (B17 ruling)"), `reconcile_matrix_gate.rs`, `inspect_relocation_gate.rs` (`ReconciliationPolicy` must carry `force`), `deploy_relocation_gate.rs`.

## Design

Six steps. Order constraints: S0 before S3–S5, S1 before S5, S4 before S5. Each step passes the suite on its own once the gates it names are rewritten, and none changes CLI output or serialized bytes.

### S0: pin the cells no test constructs

Characterisation tests against today's binary:

- In `reconcile`: `Replaced` and `Repointed` on an orphan, `RemoveConflict`, `Remove` with each drop reason, force on a changed orphan, history-retirement conflicts.
- End to end: eject on a deploy conflict (writes an ejection entry) against eject on a removal conflict (writes none); a history retirement observed `Missing` and one observed `Ejected`; a history retirement under `--force` whose key equals a still-desired artifact's key; the link cases below.

| Desired | Record | Disk | Today, read from code |
|---|---|---|---|
| link | link | symlink to another target | no change |
| copy | link | symlink to another target | `Update` |
| copy | link | real directory | no change |
| link | link | real directory | `Update`, no conflict |
| link or copy | link | dangling symlink | `Deploy` |

None of these was executed for this study. S0 records what the binary does; whether a cell is a defect is decided separately.

### S1: one key type inside `sync`

`ArtifactKey { target, source, artifact }` carries identity in every change, outcome, warning and index inside `sync` and `cli`. It gains `Ord`; the six aliases become maps keyed by it.

- The projection keeps three strings, since INV-1 forbids it to import `sync` or `serde`. One site assembles a key from a projected artifact.
- Component newtypes are not part of the step.
- No triplet inside `sync` carries the underlying source in place of the binding identity, so one key type conflates nothing.

### S2: one reader for the record's deployment form

S2a, a view over the unchanged row:

```rust
pub enum Form<'a> {
    Copy { overlay: Overlay<'a> },
    Link { points_at: Option<&'a str> },   // None: legacy rows and rebuild-registry
}

pub enum Overlay<'a> {
    None,
    Addressed(OverlayAddress),             // admin id, mirror key, cache git root, parsed once
    Incomplete,                            // history = true with a partial address
}

impl ArtifactRecord {
    pub fn form(&self) -> Result<Form<'_>>;
}
```

- Reads of `record.linked` (13) and `record.history` (10), the address parse at `observe.rs:385-406` and comparisons with the `"link"` sentinel become matches on `record.form()`.
- An unparseable overlay address errors, as it does today.
- A row with `linked` and `history` both set has no writer. Six readers test `history` without `linked`, so its form has to be chosen.

S2b, the wire and domain split: the row becomes a private wire struct behind a domain type with `#[serde(try_from, into)]`, and the state store returns the domain type.

- The guarantee is `Wire::from(Domain::try_from(w)?) == w` for every row that loads today. The domain keeps each distinction old code wrote: an empty `source`, a commit that is not 40 or 64 lowercase hex characters, a link without `link_target`, absent `directories`, `deploy_root` and `layout_separator`. A lenient case holding the whole row covers shapes outside the 24 written.
- It needs a corpus of real state directories to test the equation.

S2a's function is the body of S2b's conversion.

### S3: delete the duplicate state vocabulary

- `inspect` classifies straight into `ObservedArtifact`. `ArtifactState`, `ArtifactClassification { state, record: Option }`, the 8-arm translation at `inspect.rs:421-436` and the guard "managed record … vanished mid-observation" go. `phora list` derives the same labels from `ObservedArtifact`.
- `ManagedCondition::{Modified, Replaced, Repointed}` become `Changed(LocalChange)`; `to_local_change` and `From<LocalChange> for ManagedCondition` go.
- Test-only `SyncInput`, `SyncOutput`, `prune_projected` and `ReconcileTestPolicy` go.

`ProjectedArtifact.kept_leaves` stays. Its comment says it retires with a finished task, but `query.rs:658` and `preview.rs:454-462` read the root-relative source and pre-template destination that `leaves` does not hold.

### S4: policy leaves `reconcile`

- `force`. `reconcile` emits `Conflict` and `RemoveConflict` whatever the policy. `resolve_conflicts` gains the policy as a parameter and one arm: under `ConflictPolicy::Overwrite` every conflict resolves to `Resolution::Overwrite`. Apply already runs a conflict resolved to overwrite as a deploy reported `Overwritten` (`target.rs:837-852`), and the removal executor already continues on it (`prune.rs:625`).
- `prune`. A record that is not dropped reaches the observation only when the prune policy removes it (`observe.rs:186-197`). Observe writes `dropped: Some(Pruned)` for it, and `reconcile` stops reading the policy.

`SyncChange::Overwrite`, the apply arm for it, `collision()`'s branch and `ReconciliationPolicy` go. The signature becomes `reconcile(&Projection, &ObservedProjectState)`, and INV-8 loses the word "policy".

Read from code, not executed:

- `SyncChange::Overwrite` is matched only in apply and the readiness predicate. No renderer reads it.
- The lockless refusal counts every change except `RewriteOverlay` as a mutation, so a `Conflict` in place of an `Overwrite` changes nothing there.
- Targets skipped by a pre-deploy hook are skipped in apply (`mod.rs:829-831`), and removals do not run when any target was skipped, so no undecided conflict reaches apply.
- Effects, reports and warnings are the same for deploy, readiness, retirement protection and removal.

One refuter. `add_history_retirement_conflicts` returns early under force. Without that, a retirement conflict can replace a desired change at the same key in the last-wins change index (`target.rs:140-144`) and relabel `Deployed` or `Updated` as `Overwritten`. If S0 shows the key coincidence is reachable, the early return stays and one policy read remains beside `reconcile`.

### S5: orphans get their own type

```rust
pub struct ObservedProjectState<R = ()> {
    pub artifacts: Vec<ObservedEntry<R>>,   // desired side, unchanged
    pub orphans: Vec<OrphanEntry<R>>,
}

pub struct OrphanEntry<R> {
    pub key: ArtifactKey,
    pub record: R,
    pub reason: RemovalReason,
    pub change: Option<LocalChange>,
}
```

- Observe already builds one entry per projected artifact and one per removal candidate, never both for one key (`observe.rs:95-97`). The split keeps that structure where today one list flattens it.
- `OrphanEntry` is the shape `RemovalRow` (`prune.rs:327-331`) rebuilds from `Remove` and `RemoveConflict`.
- `ManagedArtifact` loses `dropped`. A removal reason on a desired artifact has no constructor; neither has `Outdated`, `Linked`, `overlay_stale`, `Missing`, `Foreign` or `Ejected` on an orphan. The arm for a non-managed orphan and the two matrix rows that test it go.
- The desired side keeps its keyed join and `SyncError::UnmatchedArtifact`. Observe iterates config targets and can omit a projected artifact, so the check is not redundant.

### The model after the steps

| Stage | After |
|---|---|
| Identity | `ArtifactKey` in `sync` and `cli`; three strings in the projection |
| Desired | unchanged |
| Recorded | the same row, read through `form()`; a domain sum only with S2b |
| Observed, desired | `ObservedArtifact`; `ManagedCondition` has five cases (`Clean`, `MetadataChangedButContentClean`, `Outdated`, `Linked`, `Changed(LocalChange)`) beside `overlay_stale` |
| Observed, orphan | `OrphanEntry { key, record, reason, change }` |
| Decision | `reconcile(&Projection, &ObservedProjectState)`; `SyncChange` with 6 variants keyed by `ArtifactKey` |
| Policy | `ConflictPolicy` in conflict resolution, `PrunePolicy` in observe |
| Outcome | unchanged, keyed by `ArtifactKey` |

## Gains

Cumulative after each step. "est." marks an estimate by the method that produced the baseline numbers.

| After | Observation, representable / produced | Record shapes | `reconcile` rules (rows with policy split) / rules outside | Join guards / dead arms | State enums | Lossy conversions |
|---|---|---|---|---|---|---|
| today | 118 / 21 | 4096 / 24 | 14 (20) / 82 | 7 / 5 | 6 and a bool | 10 |
| S1 | = | = | = | = | = | = |
| S2a | = | = | = | = | = | = |
| S3 | = | = | = | 6 / 4 | 5 and a bool | 8 |
| S4 | = | = | 14 (15) / 82 | 6 / 5 | = | 6 |
| S5 | 29 est. / 21 | = | 12 (13) / 82 | 6 / 3 | = | 6 |
| S2b | = | 256 est. / 24 | = | = | = | = |

- Identity (S1): 6 aliases → 0, hand-built tuples 30 → 1.
- Record (S2a): 8 silent shape fallbacks and three encodings of linked-ness → one reader.
- Matrix (S0, S4, S5): coverage 11 of 14 → every rule; the `force` and `prune` columns and the two rows on unproducible inputs go.
- Policy (S3, S4): three encodings → one.
- Extension (S3): a new local-change kind loses 3 of its 14 site groups.
- Net rules: 96 → 94. S4 removes one rule outside `reconcile` and adds one.

## Costs

- Types and aliases, estimated: 60 today, 54 after S1, 57 after S2a, 53 after S3, 52 after S4, 53 after S5, about 60 with S2b. Line counts were not measured.
- References touched, counted over `src` and `tests`: `ObservedArtifact` 133, `SyncChange` 118, `ArtifactState` 112, `ManagedCondition` 86, `AppliedChange` 66, `SkippedChange` 45, `ReconciliationPolicy` 40, `ObservedProjectState` 39, `ManagedArtifact` 38. About half are in tests.
- Four gate files and four contract files are rewritten across S1, S3, S4 and S5.
- Two recorded rulings are reversed: "identity stays the string triplet" (S1) and "`ReconciliationPolicy` carries `force`" (S4).
- `pub mod model`, `reconcile` and `inspect` change shape.
- S2b alone: 63 test literals, at least 73 field reads, 7 new types, the state store's return type.

What the steps leave as it is:

- The 82 rules outside `reconcile`, including all 21 removal rules and their reads after apply.
- `overlay_stale: bool` beside the condition. Removing it needs the deployment form inside the observation type, which is S2b.
- `Linked` as a condition, and `LocalChange` holding copy-only and link-only changes in one enum.
- `Outdated` with four causes. Only the adoption release reads a cause, and it reads the record's key.
- The five change and outcome enums, 10 wildcard arms and 2 `unreachable!`.
- An orphan's `change: None` still means "unchanged, or not compared". Four families are not compared: ejected, unlocatable, under a live path, history overlay.
- History retirement as a second observation stream. A history record whose binding turned non-history can share its key with a still-desired artifact (`target.rs:1207-1209`).

## Positioning

Nothing here is new as a mechanism. S4 is dpkg's prompt cell and chezmoi's pre-apply function. S2 is uv's wire types. S5 is the partition dotter and uv's planner use. The closest relatives of the whole are chezmoi and dotter.

phora differs from all of them in three ways that limit what can be borrowed:

- The unit is a multi-file artifact with a manifest. The tools read for this study decide per file or per link.
- The desired side is identified by provenance. Desired is never compared with disk, so a disk that already matches desired content under a stale record is undetectable.
- The removal cause is a decision input: drops are removed always, deselected records only under `--prune`.

Alternatives considered and set aside:

- One joined value per artifact with two comparisons and a policy-free table. Refuted by the code, as the summary states; by count its types admitted more unproduced values than today's.
- dpkg semantics, where a local edit under unchanged upstream is silent. phora is declarative like chezmoi, which prompts whenever disk differs from both target and last write.
- A per-file content hash for the desired side. It would stage every artifact on every sync.
- Typestate generics. The states are known per artifact at run time.
- One outcome type. `Removal` has four results with different reports, `ReadonlyOverlayRewrite` is neither done nor failed, and two warnings carry no key.
- One enum for `RemovalReason` and `OrphanReason`. The removal predicate and the report predicate select different record sets (`prune.rs:71-73`, `:166`).
- New names for unchanged concepts. The CLI labels are frozen, so a rename only adds a mapping.

## Decisions

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| D1 | Confirm G1–G6 and their priority | all | rules and sites touched (G3, G4) ahead of type count (G6) | type count as the leading measure |
| D2 | Accept that no unified state model is adopted | G1, G3 | accept: six steps | a second joined-value attempt |
| D3 | Commission a study of removal, ownership and ejection (question below) | G3 | yes | treating S0–S5 as the answer to "too complex" |
| D4 | S0 before any type change | G5 | required | S3–S5 with those cells unpinned |
| D5 | Which pinned cells are defects: the link cases, eject on a removal conflict, prefix against exact ejection match | G5 | pin as observed, decide each on its own | fixing them inside a step |
| D6 | S1 reverses the triplet ruling | G2, G6 | reverse inside `sync` and `cli`; the projection keeps strings | keeping the triplet; component newtypes |
| D7 | Record: S2a only, or S2a then S2b | G1, G5 | S2a now; S2b once a corpus of state directories exists. S2a alone leaves 4096 shapes and public fields | S2b without a corpus; stopping at S2a and calling the record modelled |
| D8 | With S2b: lenient or strict parse, and whether legacy rows are normalised on rewrite | G5 | lenient whole-row case, bytes as written today | hard errors; normalisation |
| D9 | S3 | G2, G6 | take it | keeping `ArtifactState` for `phora list` |
| D10 | S4, with INV-8 reworded and the `force` ruling reversed | G3 | take it after S0 pins the force paths | passing the policy enums into `reconcile` |
| D11 | S5 | G1 | take it after S1 and S4 | the flat list with `dropped` on every managed artifact |
| D12 | Parked: `PreviewEntry` (384 shapes, 15 produced), the change and outcome enums, `kept_leaves` | G1, G2 | leave parked | one outcome type |
| D13 | Form of the work | G5 | one scope per step, each deleting what it replaces; no release with two vocabularies | one combined migration |

Question for D3: how should phora decide what a recorded artifact owns on disk and when it may delete it, so that adoption, sibling-shape lookup, live-path overlap and ejection matching follow from one rule? Evidence that they are one problem:

- `touches()` (`prune.rs:42-44`) tests path nesting between an orphan's path and live destinations.
- Adoption (`observe.rs:199-231`) joins a desired artifact to another binding's record by destination.
- Sibling-shape lookup (`inspect.rs:283-301`) hands one record to several keys.
- All three are path joins done as special cases beside a registry keyed by name, and every tool in the prior art joins ownership on the path.

Bound: INV-4 fixes the registry layout `targets/<target>/artifacts/<binding>/<artifact>.toml`, so a path-keyed view has to be derived from the records, not stored.

`docs/ownership-study.md` answers this question.

## Open questions

- Is the history-retirement key coincidence reachable under `--force`? It decides whether S4 removes the last policy read.
- What does a `linked` and `history` row mean to `form()`?
- Which shapes exist in real registries? Legacy shapes cannot be determined from code.
- Should a desired artifact be compared with disk when the record is stale?
- Should eject on a removal conflict write an ejection entry, as eject on a deploy conflict does?
- Do `pub mod model`, `reconcile` and `inspect` have users outside this repository?

## Sources

Functional domain modelling:

- Wlaschin, "Designing with types": https://fsharpforfunandprofit.com/posts/designing-with-types-intro/, https://fsharpforfunandprofit.com/posts/designing-with-types-making-illegal-states-unrepresentable/, https://fsharpforfunandprofit.com/posts/designing-with-types-representing-states/, https://fsharpforfunandprofit.com/posts/designing-with-types-conclusion/
- Wlaschin, "Serializing your domain model": https://fsharpforfunandprofit.com/posts/serializing-your-domain-model/
- Wlaschin, "Against Railway-Oriented Programming": https://fsharpforfunandprofit.com/posts/against-railway-oriented-programming/
- Wlaschin, "Six approaches to dependency injection": https://fsharpforfunandprofit.com/posts/dependencies/
- Wlaschin, *Domain Modeling Made Functional*, publisher excerpts and sample code: https://media.pragprog.com/titles/swdddf/modeling.pdf, https://github.com/swlaschin/DomainModelingMadeFunctional. The chapter text was not read.
- Minsky, "Effective ML Revisited": https://blog.janestreet.com/effective-ml-revisited/
- King, "Parse, don't validate" and "Names are not type safety": https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/, https://lexi-lambda.github.io/blog/2020/11/01/names-are-not-type-safety/
- Wayne, "Constructive vs Predicative Data": https://www.hillelwayne.com/post/constructive/
- Biffle, "The Typestate Pattern in Rust": https://cliffle.com/blog/rust-typestate/
- Rust API Guidelines, type safety: https://rust-lang.github.io/api-guidelines/type-safety.html
- `itertools::EitherOrBoth`: https://docs.rs/itertools/latest/itertools/enum.EitherOrBoth.html

Reconcilers:

- chezmoi concepts, architecture, status, and issue 1355: https://github.com/twpayne/chezmoi/blob/master/assets/chezmoi.io/docs/reference/concepts.md, https://github.com/twpayne/chezmoi/blob/master/assets/chezmoi.io/docs/developer-guide/architecture.md, https://github.com/twpayne/chezmoi/blob/master/assets/chezmoi.io/docs/reference/commands/status.md, https://github.com/twpayne/chezmoi/issues/1355
- dpkg conffiles: https://www.debian.org/doc/debian-policy/ch-files.html, https://raphaelhertzog.com/2010/09/21/debian-conffile-configuration-file-managed-by-dpkg/
- rpm config handling, from experiments on rpm 4.2: https://www.cl.cam.ac.uk/~jw35/docs/rpm_config.html. No official rpm.org table was found.
- pacman: https://gitlab.archlinux.org/pacman/pacman/-/blob/master/doc/pacman.8.asciidoc
- git read-tree and trivial merge: https://github.com/git/git/blob/master/Documentation/git-read-tree.adoc, https://github.com/git/git/blob/master/Documentation/technical/trivial-merge.adoc
- GNU Stow manual: https://github.com/aspiers/stow/blob/master/doc/stow.texi
- Terraform changes and reasons: https://github.com/hashicorp/terraform/blob/main/internal/plans/changes.go
- Kubernetes API conventions: https://github.com/kubernetes/community/blob/master/contributors/devel/sig-architecture/api-conventions.md
- dotter: https://github.com/SuperCuber/dotter/blob/master/src/deploy.rs, https://github.com/SuperCuber/dotter/blob/master/src/filesystem.rs
- Unison manual: https://github.com/bcpierce00/unison/blob/master/doc/unison-manual.tex

Rust encodings:

- serde container attributes and `into` expansion: https://github.com/serde-rs/serde-rs.github.io/blob/c4a897bc01fb358075ddd1f6235ed54081e88b84/_src/container-attrs.md, https://github.com/serde-rs/serde/blob/v1.0.228/serde_derive/src/ser.rs, https://github.com/serde-rs/serde/issues/2035
- uv lock wire types and planner: https://github.com/astral-sh/uv/blob/0.13.13/crates/uv-lock/src/lock/mod.rs, https://github.com/astral-sh/uv/commit/4cb1595136f26c6bc26acbc10403cefabe93f374, https://github.com/astral-sh/uv/blob/0.13.13/crates/uv-installer/src/plan.rs
- Cargo lockfile schema and fingerprint reasons: https://github.com/rust-lang/cargo/blob/3aa504d00c1072004342af39811b852710553a5d/crates/cargo-util-schemas/src/lockfile.rs, https://github.com/rust-lang/cargo/blob/3aa504d00c1072004342af39811b852710553a5d/src/compiler/fingerprint/dirty_reason.rs
- gitoxide status types: https://github.com/GitoxideLabs/gitoxide/blob/v0.62.0/gix-status/src/index_as_worktree/types.rs
- jj merge and working copy: https://github.com/jj-vcs/jj/blob/v0.48.0/core/src/merge.rs, https://github.com/jj-vcs/jj/blob/v0.48.0/working-copy/src/working_copy.rs
