# Ownership and removal study

Status: O1–O12 and O14 decided 2026-12-09 as recommended and implemented, pinned by `tests/ownership_proof.rs`. O13 is implemented for adoption only. O15 and O17 are declined as recommended. O16 and O18–O21 await decisions. Follows `docs/data-model-study.md`, decision D3.

## Summary

- No design unifies adoption, shape change, overlap and ejection under the two constraints held fixed here: the registry format (INV-4) and the root swap on deploy. A leaf-claim design was drafted and withdrawn; as written it deleted source files through a desired directory link.
- The largest defect class is neither the state model nor the stored metadata. A record's proof is stored, and the deploy side does not read it where the removal side does. That accounts for five of the eleven executed losses of user content.
- The metadata model is off in two further ways: it is joined by name at root granularity while proof is per leaf, and five facts are missing.
- A path key is not the cure. The multi-owner package managers keep owner-keyed records and derive the path lookup on every run.
- The yield is nine defect fixes backed by executed scenarios, one lookup for the path joins with no rule change, and three design decisions left open with the conditions each must meet.
- Reach: the fixes close the executed losses and leave the rule count where it was (51 ownership rules → 49 by rule, 51 to 52 by outcome arm; 96 → 94 overall, the same as the first study's six steps). 37 of the 51 ownership rules are untouched.

## Question

How should phora record and decide what a deployed artifact owns on disk, and when it may delete it, so that adoption, sibling-shape lookup, live-path overlap and ejection matching follow from one rule? Is the cause that records are keyed by config name while ownership is a fact about paths, and does a path-keyed view derived from today's records suffice, or does the registry format have to change?

| ID | Goal | Measure |
|----|------|---------|
| G1 | One ownership rule | rules per group, before → after, counted per outcome arm; special-case path joins |
| G2 | Safe deletion and safe keeping | deletions without proof phora wrote the path, without and with `--force`; records kept for a path no longer owned; disk states treated differently on the desired and the orphan side |
| G3 | Identity survives config edits | edits that need a special-case mechanism; edits that carry a local change across |
| G4 | Ejection is one fact with one matcher | matchers, lookups, end states, entry lifetime |
| G5 | Compatible and incremental | bytes of registry, lock and journal that change (INV-4); CLI output changes, listed (INV-9); each step passes the suite |
| G6 | Decidable from stored facts, and small | rules that read disk or registry after apply; full-registry reads per sync |

## Prior art

Tools that record file ownership:

- dpkg, rpm, pacman, Portage and pip's `RECORD` key the record by owner and list leaf paths. The path-to-owner lookup is derived in memory on every run (dpkg, Portage), scanned (pacman), or persisted and verified per hit (rpm). Single-owner tools key by path (chezmoi, Home Manager's putter).
- One rule covers adoption and overlap: a path named by a new owner is looked up; an existing owner is a transfer or a conflict; on removal a listed path is deleted only if no other live owner lists it, and a directory only if it is then empty.
- Transfer by path is conditional. dpkg needs a declared `Replaces` between two live owners; pacman and conda transfer automatically only when the old owner leaves in the same transaction.
- The lookups are not lexical. Portage lowercases on case-insensitive filesystems and aliases directories by device and inode; rpm fingerprints paths; dpkg checks device and inode on upgrade. dpkg's case-sensitive matching defeats its own overwrite and modification checks on case-insensitive targets (Basu et al.).
- The recorded unit is the leaf. Directories are shared and removed when empty, or one link, or a namespace declared exclusive on the desired side. Whole-directory operations are derived at action time (pip `compress_for_rename`, Stow folding). No tool writes per directory while joining and deleting per leaf.
- Proof at delete time differs: package managers delete on list membership alone (dpkg: "but we don't check"); link tools prove by reading the link (Stow: "Stow will never delete anything that it doesn't own"); dotter and putter compare with the recorded source or content and skip on mismatch.
- A persistent release is keyed by path or pattern with one matcher: dpkg diversions, pacman `NoUpgrade`, `.chezmoiignore`, rsync `protect`.
- Stow splits a directory link into per-file links when a second owner arrives. An interruption after the link is removed leaves content unreachable (Stow issue 139).

Name-keyed desired-state systems:

- Terraform and Pulumi keep the name key. A rename is destroy and create unless declared (`moved`, `aliases`); the declaration rekeys state before planning. Terraform kept one frozen name-shape inference and wrote: "We should think very hard before adding any _new_ implication rules". It declined automatic move inference, in part over how a user overrides a wrong guess.
- Adoption is explicit (`import` with an id), or automatic only for ownerless objects (Kubernetes controllers; the API rejects a second controller reference).
- Release is a declared fact (`removed { destroy = false }`, `retainOnDelete`, Helm `resource-policy: keep`), and a separate one-off "forget this record" exists beside it (`terraform state rm`). No system matches a release two ways.
- Helm and Flux re-read each object before deleting and delete only what still carries their owner mark; "cannot verify" resolves to keep. Flux forgets a record only after the delete is confirmed.
- `kubectl apply --prune` failed for lack of a stored applied set (KEP-3659: "the previously applied set is not specifically encoded anywhere by the previous apply operation"). phora stores that set.
- Most of these systems mark the managed object. Files and symlinks cannot carry a mark.

Theory:

- With user-controlled keys "an equi-join on common key values may not yield the same result as a join on common entities" (Codd). "Matching objects by attributes" outside the definition of identity is the warning sign (Evans).
- A user-editable value is not a permanent key. Keep one as the key, carry the other as a recorded attribute, and join on it explicitly.
- Nested claims resolve to the most specific one; equal claims are refused or transferred when made (Bazel packages, mount resolution).
- Content equality shows that something is unmodified, not who wrote it (PEP 376 pairs the hash with manifest membership).
- A lexical prefix is not containment across symlinked components (`path_resolution(7)`).
- A derived index is rebuilt at load; a persisted one is a second source of truth (Kleppmann, Helland).

## Where phora stands

Records live at `<state root>/targets/<target>/artifacts/<binding>/<artifact>.toml`; ejections are a list of `(source, artifact)` names in `targets/<target>/meta.toml`.

What a record holds:

- its location: `deploy_root`, layout and key. phora reads `./phora.toml` from the working directory only (executed: it fails from a subdirectory), so a relative `deploy_root` is unambiguous;
- its proof: per-file size, mtime and digest for copies; `link_target` for links written since v0.5.0;
- its form: copy, link, history.

How ownership is decided, per run:

| Mechanism | Rules | Joined on |
|---|---|---|
| Adoption | 3 | exact path, lexical |
| Sibling-shape lookup | 1 | artifact name nesting within one target and source |
| Live-path overlap | 7 | path nesting, lexical |
| Ejection | 9 and one filter | names; prefix at 1 site, exact at 5 |

- 51 of the 96 rules are ownership rules: drop classification 7, sibling-shape, adoption and its release 3, orphan observation 11, history retirement 6, removal 21, orphan report 3.
- Five notions of path equality are in use: lexical, lexical prefix, physical case-folded identity, case-folded strings, and the record's own file path on the state volume.
- Two families of path reconstruction can name different paths for one record: `verify`, `list` and hooks use the target's current config; removal uses the record's `deploy_root`.
- Writing and deleting act on the artifact root; checking acts on manifest files. One of ten removal rules deletes per file.
- Desired destinations are pairwise disjoint and non-nested, rejected before any write. Every overlap the rules handle is between a desired path and a stored record.
- 11 ownership rules read disk or registry after apply. A sync reads the whole registry 3 times unconditionally and up to 4 more.
- An ejection entry is removed only by `uneject`.

History: adoption and the sibling-shape lookup were each added by a fix after a rename or shape incident. The overlap rule changed direction three times. `prune.rs` grew from 116 to 1086 lines, 452 of them net from fixes. An in-tree marker (`.phora-id`) shipped and was removed two days later. By judgment from commit messages and diffs, a path lookup would have prevented 8 of 28 ownership incidents and a stored path key 6; 11 are content proofs, record lifetime and drop classification that no path lookup reaches.

### Executed scenarios

Run against phora 0.6.0 at `3fa38e7` plus the uncommitted change in `src/sync/prune.rs`, in isolated projects with local sources. The scripts are not part of the repository.

User content deleted or overwritten without `--force`:

| # | Scenario | Result |
|---|---|---|
| L1 | link source, collapsed directory → per-leaf, plain `sync` | leaf links are written through the old directory link; the source working tree's files become symlinks to themselves |
| L2 | copy source, collapsed ↔ per-leaf, file edited locally | the edit is overwritten |
| L3 | per-leaf → collapsed, user files added under the directory, copy and link form | the user files are deleted |
| L4 | link record, path replaced by a real directory and file; desired link | directory and file deleted and re-linked, reported as `2 updated` |
| L5 | link record, link re-pointed by the user; source switched to copy | the user's links are replaced |
| L6 | link record, link re-pointed at nothing | replaced |
| L7 | history deployment modified locally, history switched off, `--prune` | deleted in the run that prints "skipped, modified locally" |
| L8 | same under `layout = "by-source"` | `.git` entry, mirror registration and record removed; later syncs report foreign content |
| L9 | legacy row without `deploy_root`, deselected, `--prune` | files deleted at a path from current config while `list --orphans` says `path unknown` |
| L10 | target renamed and its path respelled by case or through a symlink, `--prune` | the file under the desired artifact is deleted |
| L11 | `rebuild-registry` over a hand-made byte-identical file, then `--prune` | the file is deleted |

Under `--force` only: unmanaged files inside a directory artifact are deleted with it, on update and on removal.

Records or facts that no longer match the disk:

| # | Scenario | Result |
|---|---|---|
| K1 | link record, link re-pointed; desired link | `up to date`; not detected, not repaired with `--force` |
| K2 | link record, path is a real directory; source switched to copy | `up to date`; the copy is never deployed |
| K3 | orphan directory record containing another source's live leaf | removed by no flag, no message |
| K4 | target, binding or source renamed, file edited locally | skipped as foreign; the old record stays an orphan `--prune` does not remove |
| K5 | source renamed in config, binding identity kept | live records reported as orphans forever |
| K6 | link source path changed in config, old path still present | `up to date` on `sync`, `sync --force` and `update`; never repaired |

Ejection:

| # | Scenario | Result |
|---|---|---|
| J1 | eject by command, at a deploy prompt, at a removal prompt | entry and record kept; entry and record kept; record forgotten, no entry |
| J2 | one leaf ejected, binding later collapsed | the whole directory counts as ejected; the sibling leaf loses its record |
| J3 | eject, then remove source, target, or run `phora rm` | entry stays; a source re-added under the same name deploys nothing |
| J4 | ejected directory, shape flip, `--prune` | record forgotten, entry kept; the entry alone then protects the user's edit from `--force` |

The linked-record states, by side:

| Disk state | Desired link | Desired copy | Orphan, `--prune` |
|---|---|---|---|
| symlink re-pointed | ignored, also with `--force` | replaced | kept until `--force` |
| real directory or file | deleted and re-linked | ignored, also with `--force` | kept until `--force` |
| symlink re-pointed, dangling | replaced | replaced | kept until `--force` |

Config edits: of six (rename a target, move a binding, rename a source, collapsed ↔ per-leaf, copy ↔ link, history on ↔ off), four depend on a path join and one on history retirement. Each "survives" by rewriting the files under a new record. None carries a local edit across.

Also executed: copy → link on plain `sync` fails with "worktree source s cannot select a git revision", against the README. A case-only rename upstream repairs itself in two runs. A target root below a dangling symlink fails the run in the overlap check.

## Design

### Is the metadata model off?

Stored, and not read on one side. This is the largest class. The link target, the manifest and the history manifest are in the record. Removal consults them. Deploy over an existing record does not: L2, L4, L5, L6, L7.

Joined wrongly:

- proof per leaf, decisions per root;
- three path joins on three predicates under five equalities, beside a name-keyed registry whose key also changes with the collapse shape;
- liveness decided by three predicates (K5, the orphan report, legacy rows);
- a release as names beside the records, matched two ways.

Missing, five facts no code can derive:

1. whether a deploy or `rebuild-registry` wrote a record;
2. what a release refers to once its record is gone;
3. the location of a legacy row;
4. the target of a link written before v0.5.0;
5. what remained on disk after a partial removal.

The first is a format question. The second to fourth are data old rows do not hold. The fifth arises only if removal goes per leaf.

### Fixes

Each is one change unless noted, and each changes an executed outcome.

F1, linked records on the desired side (L4, L5, L6, K1, K2, K6). For a linked record at the artifact's own key, without following the link:

1. absent → `Missing`;
2. not a symlink → `Replaced`;
3. link text differs from the recorded target → `Repointed`;
4. link mode, and the recorded target differs from the desired one → `Outdated`;
5. otherwise `Linked`.

- A row without `link_target` compares the link with the desired target instead.
- Step 4 is new: K6 is never repaired today.
- On a row without `link_target`, a moved source then needs `--force` once.
- A rebuilt link row records its target from disk, so step 4 would replace a user's re-pointed link unless F8 covers replacement.

F2, history orphans (L7, L8). A history orphan is compared before removal, ahead of the live-overlap short-circuit, and a record observed as a history retirement in the run is not also a removal candidate.

F3, no write through an older directory link (L1). The link is removed as part of the deploy below it, on plain `sync`, outside the removal gate and not suppressed by earlier failures. `Overwrite` on a leaf below a kept link removes the link. No journal entry is added: after an interruption the leaves are `Missing` and deploy. That window is the cost.

F4, shape change compares first (L2, L3). In both directions the comparison runs against every record the name test matches, each leaf located by its key. A file on disk listed in none of those manifests is a local change. A linked sibling is compared by F1. The test applies only where the sibling's recorded path nests with the desired path.

F5, unlocated records (L9). A record without a reconstructible path is forgotten with the existing warning and never grounds a deletion. It also stops `update` deleting a legacy row's file dropped upstream. Such rows were written by v0.1.x only.

F6, physical identity for adoption and overlap (L10). It needs the lookup below for record paths, and a lexical fallback where a path has no resolvable identity. Open inside it: a case-only rename upstream within one binding would end as a file without a record; and the case fold is applied on every volume.

F7, ejection, three changes:

- lifetime (J3): an entry goes with its record only when no desired artifact of the same target and source still matches it. Without that condition J4 becomes a loss.
- matcher (J2): name nesting within one source on both sides. It moves the inputs of drop classification, the orphan report, `verify` and `where`.
- eject at a removal prompt (J1): unchanged.

F8, provenance (L11). An optional field on rebuilt records. A rebuilt row authorises neither a removal nor the replacement of a link without confirmation; non-interactive, it is kept until `--force`.

F9, messages. `removed` printed for a forgotten record, `kept directory … does not manage` about managed files, and prune advice printed by `--prune` each follow the rule that fired. Three removal rules return the same result today, so `removed` cannot be told apart at one site.

F1–F9 as implemented differ from the text above in these places:

- F1, rows without `link_target` under a link source: a link that reaches the desired place in another spelling counts as deployed. Under a copy source any symlink does.
- F1, a linked record whose path lies below a directory link phora recorded: the link above decides. Unchanged, the artifact is redeployed in its place; changed, it is a conflict.
- F2: an ejected history record stays a removal candidate, so `--prune` still forgets it.
- F3: the removed link's record is forgotten with it. A link that no longer reads as recorded is removed only by an overwrite.
- F4: a listed entry that is gone is not a change. History siblings and siblings without a reconstructible path prove nothing, and the destination is redeployed as before.
- F6: adoption compares the physical identity; the overlap tests stay lexical. With overlap by identity a case-only rename upstream ends as a file without a record on a case-insensitive volume, which is the first open question below.
- F7: entries are dropped after every removal of the run is judged, so one entry releases every record it nests with. An entry without a record is untouched.
- F8: the field is `provenance = "rebuilt"`. A rebuild that finds a deployed record describing the same deployment keeps it as deployed, so only a record written where none stood, or over a different one, is marked. Removal needs confirmation for a rebuilt copy only: removing a rebuilt link deletes a symlink that reads its recorded target and no content, and a link source keeps mirroring its offer after a rebuild. A rebuilt link record whose link still reaches the desired place is re-linked without confirmation. A rebuilt record whose path is gone, or held by a live artifact, is forgotten without confirmation.
- F9: `removed` is reported for a deletion only. A record forgotten under a live artifact is reported as `released_under_live`, also under `--prune`; an unlocated record as `orphan_record_path_unknown`, with or without a deploy root. `kept directory` is not printed for a directory inside a recorded artifact. A prune reports the orphans it covered and left as `orphans_kept_by_prune`, without advising `--prune`.
- O14: of several records at one destination, an unchanged one is taken before an edited one.

### One lookup

One module answers "which records are at, above or below this path", keyed by physical identity and built from one registry read. Adoption's scan, the overlap tests and the post-apply record check call it. Rules and outcomes stay, with F6 as its one outcome change; the sibling-shape lookup keeps its name test for rows without a path. No byte changes and no `StateStore` method is added.

Implemented for adoption: `RecordedPlaces` in `observe.rs` reads the registry once and answers "which records are at this path" by physical identity. The overlap tests and the post-apply record check still read and compare on their own; moving them waits on the F6 open question and on the `lstat` measurement.

### Three decisions left open

Join: a desired artifact takes as prior state a record stored under another key.

- The own key is looked up first; a path-only join turns a legacy live row into foreign content (executed).
- Candidates are retiring records only, never history records, in today's two domains.
- Several candidates are verified one by one.
- A takeover rewrites the files. A rekey without a rewrite has no place in the run for its registry write and reads another source's content as clean.
- Under these conditions the two domains keep their own predicate and verification. What remains beyond F4 is K4, which is one condition in adoption's verification (`observe.rs:254-261`).

Leaf removal: a retiring record's leaves are deleted one by one.

- "Claimed" means at or below the root of any desired artifact. With a narrower definition a per-leaf copy record under a desired directory link is unclaimed and proven, and the rule deletes the source's files (state executed; today's code deletes nothing there).
- No proof is taken through a symlinked component above the record's root.
- Three outcomes have to be stated first: an unproven leaf under `--force`, mixed results within one record, and the record after a partial removal.
- It closes K3 and the removal half of the `--force` loss. Writing stays per root.

Release through the lookup: it crosses sources, moves four readers' inputs and needs missing fact 2. F7's matcher gives one matcher without it.

## Gains

Read from the rules. F1–F9 and O14 are implemented; the lookup serves adoption only.

| | Ownership rules | Path equalities | Losses without `--force` | Stale records | Asymmetric linked states | Matchers / end states | Full reads |
|---|---|---|---|---|---|---|---|
| today | 51 | 5 | 11 executed | K1–K6 | 3 | 2 / 2 | 3 to 7 |
| fixes | 49 by rule, 51 to 52 by arm | 3 | 0, L11 and rebuilt link rows depending on F8 | K3, K4, K5 | 0 with `link_target`; 2 on older rows | 1 / 2 | = |
| fixes and lookup | = | 3, or 2 if the directory sweep uses it | = | = | = | = | 2, or 3 if the post-apply copy is re-read |

- G3: the mechanisms behind the six config edits are unchanged. F4 and F6 stop two of them losing data.
- G5: no registry, lock or journal byte changes except F8's optional field. Every fix changes an outcome or a message.
- G6: F1 adds one `readlink` per desired link, F2 a scan per history orphan, the lookup ancestor `lstat`s per record path. Not measured.

## Costs

- The rule count does not fall.
- Tests to inspect, by name pattern in `src/sync/tests.rs`: link 72, prune and orphan 50, eject 31, rename and move 26, collapse and flip 15, history 13, rebuild 12, adopt 10. F1 rewrites tests that assert the record-only short-circuit (`inspect.rs:989-1033`, `:1436-1454`).
- Order: commit the pending `prune.rs` change; pin the executed rows as tests; F1, F2, F5 in any order; F3 and F4 share the shape-change path; F6 with the lookup; F7 in three steps; F8 after the format decision; each message after the fix it reports. One outcome change per step.
- Left as they are: drop classification, history retirement's own root delete, the orphan report (K5), confinement, the root swap.
- The fixes leave two executed defects open: K3 and the `--force` deletion of unmanaged files. K4 is closed by O14.

## Positioning

Every part is a published mechanism: the derived index (dpkg, Portage), one comparison for both sides (pacman, rpm, putter), removing a link before writing below it (Stow, Git), a release with one matcher (dpkg diversions). Nothing here is new.

Considered and set aside:

- A registry keyed by path. It reverses INV-4 and the keying rulings for bare bindings, aliased leaves and transitive instances, meets the recorded objection to path-encoded names, and exchanges one editable key for another.
- An in-tree record or marker. Recorded decisions keep targets free of phora files.
- Declared moves in config. A collapse shape can flip between runs with no user edit to declare. They remain the available override if a wrong adoption is ever reported.
- One leaf-claim design for all four mechanisms. Its gain beyond the fixes is about three rule arms; it adds an ordering rule, a tie-break and a coverage definition.

Two constraints bound this result and were not scored: per-leaf deploy in place of the root swap, and a record key that does not depend on the collapse shape.

## Decisions

Independent of any design choice. O1–O8 are decided: take.

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| O1 | F2, compare a history orphan before `--prune` deletes it | G2 | take | waiting for leaf removal |
| O2 | F1, compare a linked record with disk on the desired side | G2 | take, with the five-step order; rows without `link_target` stated as weaker | the record-only short-circuit |
| O3 | F3, no write through an older directory link | G2 | take; the interruption window named | leaving it to `--prune`; a new journal entry kind |
| O4 | F4, compare before a shape change overwrites | G2, G3 | take, over every nested record, both directions | comparing one record |
| O5 | F5, an unlocated record never grounds a deletion | G2, G6 | forget with the warning | a path from current config; a record no flag removes |
| O6 | F6, physical identity for adoption and overlap | G2, G3 | take with O13 | lexical equality |
| O7 | Does INV-4 admit optional fields omitted when empty? | G5 | yes; `deploy_root`, `layout_separator` and `link_target` are the precedent, and no golden changes | a reading that leaves L11 inexpressible |
| O8 | F8, provenance on rebuilt records | G2 | with O7 | content equality as proof of authorship |

Fixes that are a choice. O9–O12 are decided as recommended:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| O9 | Lifetime of an ejection entry | G4, G2 | forgotten with its record, unless a desired artifact still matches it | until `uneject`; expiry when the source leaves config |
| O10 | One ejection matcher | G4 | name nesting within one source on both sides; J2 accepted | exact on both sides; nesting across sources |
| O11 | Eject at a removal prompt | G4 | as today | an entry for an artifact no longer desired |
| O12 | Messages | G5 | one listed change per message, after the fix it reports | one sweeping change |

Structure. O14 is decided: take. O13 is taken for adoption. O15 and O17 are declined:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| O13 | One lookup for the path joins | G1, G6 | take after O1–O5; measure the `lstat` cost | a persisted index; a lexical key |
| O14 | K4: an edited record at the same destination under another key becomes a `Modified` conflict | G3 | take as its own step | bundling it with a join |
| O15 | Join as one rule for adoption and shape change | G1, G3 | no; its effects are O4 and O14 | the wide join; rekey without rewrite |
| O16 | Leaf removal | G2, G1 | not before its three outcomes are stated | adopting it with those open |
| O17 | Release through the lookup | G4 | no | a matcher that crosses sources |
| O18 | Study per-leaf deploy and a shape-independent record key | G1, G2 | decide whether to commission; they bound this result | a third attempt with both held fixed |

Frame:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| O19 | Confirm G1–G6, with G1 per arm and G2 without and with `--force` | all | confirm; record the result as "no unifying design under INV-4 and the root swap" | principle-level counts |
| O20 | Order and form | G5 | commit the pending change; pin the executed rows; O1–O5 one scope each, ahead of the first study's steps; then O9, O10, O12; then O13 with O6 | one combined scope; refactoring ahead of the loss fixes |
| O21 | The first study | G5 | amend it: S0 gains the executed rows; its open link cases are answered by F1; S5 proceeds unless O15 or O16 is taken | leaving it as written |

## Open questions

- A case-only rename upstream under F6.
- Whether the case fold should apply on a case-sensitive volume.
- Which promise fails for links without `link_target` under a copy source: replacing any symlink, or switching link → copy without `--force`.
- An eject on a foreign-content conflict writes an entry with no record. What should end it?
- An ejected leaf inside a desired collapsed directory makes the directory ejected. Deploying its other leaves needs per-leaf deploy.
- History on → off where the retiring record and a desired artifact share a key.
- Copy → link on plain `sync`, against the README.
- K5, the orphan report for a renamed source with the identity kept.

## Sources

File ownership:

- dpkg: https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/src/main/remove.c, https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/src/main/unpack.c, https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/man/dpkg-divert.pod
- rpm: https://github.com/rpm-software-management/rpm/blob/b87011b8945fa7a323a48a3717598b1b28595357/lib/transaction.cc
- pacman: https://gitlab.archlinux.org/pacman/pacman/-/blob/a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d/lib/libalpm/remove.c, https://gitlab.archlinux.org/pacman/pacman/-/blob/a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d/lib/libalpm/conflict.c
- Portage: https://github.com/gentoo/portage/blob/84908f4dbbb2c0d34f7ce1bc5b28bfbe3c1d7124/lib/portage/dbapi/vartree.py
- Recording installed projects, pip and uv uninstall: https://github.com/pypa/packaging.python.org/blob/8ebc37531cf6d2b1ed7ad899ecbce30048bb6c5a/source/specifications/recording-installed-packages.rst, https://github.com/pypa/pip/blob/0d0a297457c29ebde0dad0341ed66ca36ad7db67/src/pip/_internal/req/req_uninstall.py, https://github.com/astral-sh/uv/blob/bb710c9be5cf80211b8d19065534bbc437471993/crates/uv-install-wheel/src/uninstall.rs, https://peps.python.org/pep-0376/
- GNU Stow: https://github.com/aspiers/stow/blob/891c187b73d4654ec9800647af06f0cfd880e2fe/doc/stow.texi, https://github.com/aspiers/stow/issues/139
- Homebrew: https://github.com/Homebrew/brew/blob/c9cb86472b7afa10635f1e2373ad5b1a83cfaa2c/Library/Homebrew/keg.rb
- Home Manager and putter: https://github.com/nix-community/home-manager/blob/24e60be4c1e46ad242ef55631be1eabcb5f4065e/modules/files.nix, https://git.sr.ht/~rycee/putter
- chezmoi: https://github.com/twpayne/chezmoi/tree/0864980dd77b5f2fbe510c716be7df39a9977c96/internal/cmd
- dotter: https://github.com/SuperCuber/dotter/tree/4088807538050755235014f85f7a9ed0278c6617/src
- Git checkout: https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/unpack-trees.c
- conda: https://github.com/conda/conda/blob/576a6d4c72e45d4eb5246b56bd7495d57afde86d/conda/core/link.py
- Basu et al., case-insensitive name collisions in package managers: https://arxiv.org/abs/2211.16735

Name-keyed systems:

- Terraform: https://developer.hashicorp.com/terraform/language/block/moved, https://developer.hashicorp.com/terraform/language/block/removed, https://developer.hashicorp.com/terraform/language/import, https://github.com/hashicorp/terraform/blob/ff79b3b490ca06ec4acc0003212f46a0e89c9008/internal/refactoring/move_statement.go, https://github.com/hashicorp/terraform/issues/37753
- Pulumi: https://www.pulumi.com/docs/iac/concepts/resources/options/aliases/, https://www.pulumi.com/docs/iac/concepts/resources/options/retainondelete/
- Kubernetes: https://github.com/kubernetes/design-proposals-archive/blob/acc25e14ca83dfda4f66d8cb1f1b491f26e78ffe/api-machinery/controller-ref.md, https://github.com/kubernetes/enhancements/blob/880183cf97e9b175f6c22e454085a88c54959165/keps/sig-cli/3659-kubectl-apply-prune/README.md, https://kubernetes.io/docs/reference/using-api/server-side-apply/
- Helm: https://github.com/helm/helm/blob/726597fae99d1400d383b3be8be0e09134d425a1/pkg/action/uninstall.go, https://github.com/helm/helm/blob/726597fae99d1400d383b3be8be0e09134d425a1/pkg/action/resource_policy.go
- Flux: https://github.com/fluxcd/kustomize-controller/blob/9ed68b7924143d7c3cdcfc1d37950b47eb8649c2/internal/controller/kustomization_controller.go

Theory:

- Codd, "Extending the database relational model to capture more meaning": http://www.esp.org/foundations/database-theory/holdings/codd-1979.pdf
- Evans, DDD Reference: https://www.domainlanguage.com/wp-content/uploads/2016/05/DDD_Reference_2015-03.pdf
- Helland, "Identity by any other name" and "Immutability changes everything": https://queue.acm.org/detail.cfm?id=3314115, https://www.cidrdb.org/cidr2015/Papers/CIDR15_Paper16.pdf
- Kleppmann, "Turning the database inside-out": https://martin.kleppmann.com/2015/03/04/turning-the-database-inside-out.html
- Bazel packages: https://bazel.build/concepts/build-ref
- `path_resolution(7)`: https://man7.org/linux/man-pages/man7/path_resolution.7.html
- Shapiro et al., conflict-free replicated data types: https://inria.hal.science/inria-00555588/document
- Bacon et al., "A Unified Theory of Garbage Collection": https://web.eecs.umich.edu/~weimerw/2012-4610/reading/bacon-garbage.pdf
