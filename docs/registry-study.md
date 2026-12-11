# Registry study

Status: decisions R1–R12 await the owner. Follows `docs/leaf-ownership-study.md`, row L14 and its measured cost of a per-leaf record.

## Summary

- No registry redesign is recommended now. A registry of one row per deployed entry, keyed by destination path, was designed and reviewed. It is sound in outline and it does not pay for itself yet.
- Of the 17 defects still open after 7ef86d0, executed again, none needs the row registry. Each has a fix of 1 to 50 lines without a format change.
- The cost that motivated the redesign was mostly not the registry's. A no-op sync over 3000 per-leaf records goes from 1058 ms to 429 ms with no format change (PR #163, merged), and in a prototype from 387 ms to 255 ms with one file per target: about 130 ms more at 3000 records, about 9 ms at the common project size.
- The first sync is slow because of the crash journal, not the record files: three of four flushes per artifact are rewrites of the whole `journal.toml`.
- Older binaries are a hazard, not a nuisance. The released v0.6.1 deletes a state directory it reads as empty, from any project on the machine, and replays a journal before it looks at any record. A format change needs a gate first, and no gate that older binaries honour exists today.
- What is recommended instead: a release that refuses newer state, the recovery fix for an interrupted directory swap, four small fixes from the previous study, and the redesign revisited when three named conditions hold.

## Question

What registry design lets deploy, compare and remove act on one unit, the deployed entry, and what does it cost in INV-4 (registry, lock and journal bytes), migration, the write path and an older binary reading the state?

| ID | Goal | Measure |
|----|------|---------|
| G1 | One ownership rule | rules per group, before → after; special-case path joins; notions of path equality |
| G2 | Safe deletion and safe keeping | deletions without proof phora wrote the path; files on disk no record names |
| G3 | Identity survives config edits | edits that need a special-case mechanism; edits that fail |
| G4 | Ejection is one fact with one matcher | matchers, end states, entries nothing ends |
| G5 | Compatible and incremental | bytes of registry, lock and journal that change (INV-4); CLI output changes (INV-9); migration steps; what an older binary does with new state |
| G6 | Decidable from stored facts, and small | no-op sync and first sync on 3000 deployed files; full-registry reads per sync |

## Prior art

Row kinds and states:

- Stores that record ownership per path converge on four row kinds: file (content proof), link (the link text is the proof; none follows it), directory (no proof, shared, removed when empty), special (recorded only to refuse a kind mismatch). Portage `CONTENTS`, rpm's file table, the SVR4 `contents` file and FreeBSD pkg's `files` table key by path across several owners.
- A unit that is one symlink to a directory is one link row at the directory's path with nothing below it (Portage `sym`, Git mode 120000, Homebrew: "a symlink pointing to a directory (which needs to be treated as a file)").
- "Missing" and "modified" are never stored; they are recomputed. Stored states are few: normal, replaced by another owner (rpm), not materialised by policy (rpm, Git `skip-worktree`).
- An owner renamed while the path stays needs no mechanism in a path-keyed store. A path that moves is remove and add, or a declared one-off move (dpkg `mv_conffile`).
- A directory owned exclusively is a declared property everywhere it exists (chezmoi `exact_`, SVR4 ftype `x`). No store sets and clears that mark itself.
- No tool that keeps rows and holds user-editable content present on disk converts between a directory link and a directory of entries on its own. dpkg: "will not automatically switch a symlink to a directory or vice-versa"; rpm refuses; Portage keeps the link and warns.

Store mechanics:

- One sorted file rewritten whole under a lock, by temp file, sync and rename, once per run (Git's index and `packed-refs`). A journal file per row keeps the sync count (dpkg `updates/`). Embedded databases are transactional and opaque to an older reader (rpm, Nix, chezmoi).
- Batch, not per-row commit: SQLite "50,000 or more INSERT statements per second ... only a few dozen transactions per second".
- An in-flux marker written before a burst and cleared by the final write (dpkg "half-installed"; SQLite's hot journal).
- Recovery by comparing content, with no completion mark, is published for files (Unison) and excludes the replacement of a directory by a file or the reverse.
- A stat-validated cache of a parsed file: Git's `stat_validity` on `packed-refs` (ctime, mtime, device, inode, size), with a rule for a file stamped too recently to trust.

Older readers:

- Refuse on a version with a message (Git "bad index version", Terraform, Nix, npm "Please upgrade npm."). pacman shipped a migration without a gate and added the check afterwards.
- Write both layouts for a period, the old one authoritative (Cargo's `.crates.toml` beside `.crates2.json`, still both written).
- A file older readers fail on, left where they look (Mercurial's dummy `00changelog.i`, Git's `refs/heads` stub for reftable).

## Where phora stands

Baseline: `main` at 7ef86d0.

### Read path, executed

No-op `sync` over 3000 deployed files, median of 7 runs, one quiet machine:

| Read path | 3000 per-leaf records | 100 directory records | 1 collapsed record |
|---|---|---|---|
| as merged | 997 ms | 103 | 69 |
| each record parsed once, directories resolved once (prototype) | 387 | 77 | 56 |
| one file per target, same memo (prototype, read path only) | 255 | 68 | 53 |

As merged, a sync makes two record lookups per artifact and three full listings, so each record file is read five times: 15 000 reads for 3000 records. The cross-target overlap check canonicalized every ancestor of every destination.

### Write path, executed

First sync of 3000 files: 15.6 s per-leaf, 1.8 s collapsed on a quiet machine (24.8 s and 2.4 s under load). Share of the per-leaf time, from three samples:

| Part | Share |
|---|---|
| journal: `journal.toml` read, parsed and rewritten in full three times per artifact, each with a flush and a rename | 62% |
| staging: content-store object, staging directory made and removed beside every destination, read-back of the clone | 19% |
| record file: write, flush, rename | 6.5% |
| per-artifact directory creation, two re-reads of every record after deploy, destination rename, git read | 9% |

Per deployed artifact: four flushes, of which three are the journal's (`F_BARRIERFSYNC`) and one the record's (`fsync`). Primitives on this volume, 3000 rows of 500 bytes: temp file, barrier and rename 1.93 s; the same with `fsync` 0.67 s; one 1.5 MB file written once 7 ms; one file rewritten 3000 times 5.7 s; an append log with a barrier per 100 appends 29 ms.

### State on one developer machine

200 state directories, 43 668 records, 88% of them per-leaf; 9 directories above 1000 records, the largest 4538, all per-leaf; 140 directories hold 51–200 records. The longest record name is 133 bytes against the 245-byte limit. No leftover of a shape flip was found. Six versions of phora are installed side by side.

### The released v0.6.1 against state it does not know, executed

A project's state was put into a stand-in for a new layout (record files moved away, one new file written) and the released binary was run.

| State holds | v0.6.1 `sync` in another project | v0.6.1 in the project itself |
|---|---|---|
| the new file only | deletes the project's state directory | reads an empty registry: `skipping foreign content` for phora's own files; `--force` overwrites them and writes old-layout records |
| the new file and `meta.toml` | leaves it | as above; old and new layout then both exist |
| the new file and an unparseable record file | leaves it | `sync`, `list` and `sync --prune --force` fail with a parse error that prints the file's first line |
| the new file, `project.toml` with a raised `version` | deletes the project's state directory | as the first row |

Further, with the unparseable record file in place:

- v0.6.1 replays `locks/journal.toml` before its first registry read. A pending entry it can parse is recovered in the old layout: it writes a record, restores a backup over the destination, and empties the journal.
- `rebuild-registry` writes a full old-layout registry and then fails. `uneject` writes `meta.toml`. `rm <source>` rewrites `phora.toml` and then fails. For a target with no such file, `list` reports nothing deployed.
- `cache prune` and the weekly prune fail for every project on the machine while one project is gated. No object is removed.
- Versions v0.1.2 to v0.6.0 share the layout and the replay-before-read order. They have no deletion of state directories.

No version is compared anywhere on the way: a record's `version` is never read, `meta.toml`'s is overwritten, the lock's is not compared. `project.toml` and the state-root index are compared, and a mismatch makes the state directory collectable.

### Open defects, executed again

Of N1–N28 in `docs/leaf-ownership-study.md`, eleven are closed at 7ef86d0: N4, N5, N6, N8, N9, N10, N11, N15, N16, N17, N23. Each of the other 17 was run again from its reproducer on a build of 7ef86d0. All 17 are open in whole or in part. Each has a fix without a format change.

| Defect | What remains | Kind | How it is reached | Fix | Size |
|---|---|---|---|---|---|
| N1 | a kill after the swap of a directory, before the journal mark: every `sync` and `update` exits 1 (`Directory not empty`), `--force` included | stuck | a crash or kill | recovery commits the record when the destination matches the entry, else restores the backup over a removed destination (L17) | 30 lines |
| N2 | staging and backup directories stay inside the target after a kill or an immutable file | stuck | a crash or kill | the sweep scans the parent of every recorded destination (L12) | 25 |
| N3 | history on → off: `.git` deleted, the checkout's files unrecorded, a standing foreign-content conflict | contradicts the README | a rare config change | a destination under a retiring history root is observed from that record, and the checkout is retired entry by entry after the deploy (L9) | 50 |
| N7 | below a symlinked target root or subdirectory, prune, `--force`, `rm` and upstream drops all refuse; a dropped file stays `✓ clean` | stuck, contradicts the README | an ordinary setup, such as a skills directory linked into a dotfiles repository | removal of a plain target checks the deploy root as deploy does (L16) | 6 |
| N12 | targets `t` and `T` share record files; a binding renamed by case loses its records | stuck | rare; never on Linux | refuse names that fold equal, and delete a record file only when it holds the key asked for (L21) | 25 |
| N13 | a rename or removal in a link source after the user changed the deployed link: exit 1 on every run; a clean link moving between bindings: skipped as modified on every run | contradicts the README; for a re-pointed or replaced link, documented | an ordinary upstream change | the sealed-offer check leaves linked records to the removal, which reports a conflict or forgets a missing link; a moved link is adopted | 20 |
| N14 | a link row from before v0.5.0, re-pointed, is removed by `--prune` once its source left the config | deletes user content without `--force` | rare | the row is unproven when its source cannot be located (L11) | 1 |
| N18 | an edited `include` or `exclude` on a collapsed copy is not applied until the next pin move | contradicts the README | an ordinary edit | a directory record whose listed paths differ from the desired leaf set is outdated | 25 |
| N19 | history off → on over a copy with the same key is not applied | contradicts the README | a rare config change | the same rule, comparing `history` | 5 |
| N20 | per-leaf records, upstream turns `x` into `x/`: `update` exits 1 on every run until `out/x` is deleted by hand | stuck | an ordinary upstream change | "not a directory" reads as absent; an unchanged file in an ancestor's place is moved aside before the write | 40 |
| N21 | a per-leaf deploy follows a user symlink below the target root, and the prune refuses the same path | messages and inconsistency | a crafted state | removal of a plain target follows the link with the content proof (L23, with L16) | 10 |
| N22 | `eject ./skills`, a case-variant name or source report success and cover nothing; `uneject` reports success for any name | contradicts the README | an ordinary typo | `eject` stores the key of the record it found; `uneject` fails when nothing matches (L24) | 8 |
| N24 | a removed binding's record shows `✓ clean`, is reported by nothing and removed by `--prune`; `rm <new name>` after a source rename removes nothing | contradicts the README | an ordinary config edit | orphans are judged, and `source rm` scoped, by the binding identity in the key (L8) | 25 |
| N25 | `--locked` and `--frozen` rewrite `phora.lock` for a link source; a branch named `link` fails every sync; `rebuild-registry` over copies writes link records | contradicts the README; stuck | ordinary with a link overlay; the rest rare | no lock hit for a link source; link entries kept under `--locked`; a link record only over a symlink (L7, L25) | 15 |
| N26 | an edited leaf under a retiring directory record of the same binding gives two conflicts for one file | message | rare | the directory record skips files a retiring leaf record of its binding holds | 12 |
| N27 | an eject at a removal prompt is counted as an update; a forced deploy deletes an edited retiring file with no line; `kept directory` names the wrong directory | messages | ordinary | count ejects apart; report a record whose files the run's swap overwrote; report the highest kept directory | 18 |
| N28 | a kill during a cross-device copy leaves a partial tree with no record, and `--force` then fails (`Cross-device link`) | stuck | a crafted state | the N1 rule also covers an entry with no backup, and N2's sweep removes the staging (L25) | 15 |

None of the 17 needs the row registry.

## Design

### The row registry, as far as it was designed

One file per project, one line per row, sorted by path, with a versioned header line; read once per process; rewritten whole once per run under the state lock.

| Field | Meaning |
|---|---|
| `path` | key: the destination as phora spelled it |
| `kind` | `file`, `link`, `dir` |
| proof | file: hash, size, mtime, mode. link: the link text. dir: the stamp |
| owner | target, binding identity, artifact name and source name as labels |
| `unit` | for an entry inside a directory phora owns exclusively: that directory's path |
| `state` | `deployed`, `released` |
| unit facts | commit, digest, vars digest, layout, the deploy root and the confinement anchor, history address, provenance, on the row that heads a unit |

- A copied leaf is a `file` row. A link leaf and a directory link are `link` rows.
- A collapsed copy directory is a `dir` row marked exclusive that heads the unit, with a row per entry and per staged subdirectory. Exclusive means: an entry with no row whose `unit` is this directory is a change.
- Per-leaf shape has no `dir` rows. A flip between the shapes adds or removes the heading row and rewrites the member rows' `unit` and unit facts; the keys stay.
- A release is a state on a row and is matched by the path or any ancestor.
- The artifact name stays the user-facing name; `list`, `where`, `eject`, the prompts and NDJSON group rows by it.

Rules the reviews added, each a correction of the first draft:

- The gate for older binaries is written at the first lock of any state directory, before a journal or registry write, and for every configured target at each locked run. A state directory the new binary creates is otherwise deleted by v0.6.1.
- The journal of the new layout must not parse for an older binary, since it is replayed before the gate is met.
- Migration order: gate, rows, removal of the old record files. With rows first, a crash leaves both layouts valid for their own binary.
- Once the new registry file exists, the old record files are never read.

### What is not designed

- Records and ejection entries with no reconstructable destination (no `deploy_root`, a `prefixed` layout without its separator, an unknown layout label, an entry whose target left the config) have no key.
- Recovery by comparison. A file that is neither the old nor the new content has no rule; `eject`, `uneject` and `rebuild-registry` take the lock and write without recovery; the window in which a user edit can be overwritten by a restored backup grows from one journal write to the whole run. Three guarantees of today's journal are lost: the one-artifact crash bound, "a completed swap is recorded regardless", and "a release survives a replay".
- What a unit's digest means once some of its rows are removed, and what hooks and an interrupted run see before the end-of-run rewrite.
- A binding rename together with a change of its `take` leaves a heading row of one owner with member rows of another: the nested-record state of N26, in rows.
- Per-entry writing of copied directories. The previous study lists nine open items for it; rows answer three (recovery, the older binary, the mode of a file).
- The reader for the old layout is permanent: the content-store prune and the state sweep read every project's state directory, and a run on a read-only state root cannot migrate.

### Alternatives

| Form | Verdict | Reason |
|---|---|---|
| one record per leaf always, today's layout | no | executed: v0.6.1 projecting the collapsed shape over leaf records deletes a user's file, directory and symlink inside it without `--force`. It needs a gate as well |
| one record per config-selected root, shape in the value | no | an older binary reads it as a directory it owns exclusively; a new `kind` value would be its own gate |
| rows derived beside today's records, both written | not designed | it keeps every flush and every record-path defect for the period, and removes the downgrade hazard |
| an optional destination field on today's records | viable | older binaries ignore it and drop it on a rewrite; new binaries tolerate its absence. It gives one lookup by path with no gate |
| a `released` field on today's records | no | an older binary drops it on a rewrite and then overwrites the released file |
| a declared shape | not designed | only an omitted `collapse` flips; with it declared, the key does not change behind the user's back |

### Journal batching

All intents of a batch in one journal write, no per-artifact mark, removal in one write. It is what moves the first sync: projected 5.9–8.6 s from 15.6 s with today's record files. It is not free of INV-4:

- It reverses the pinned `recovery_sweep_post_swap_pre_mark_rolls_back_to_backup` and retires the journal-mark golden.
- It needs everything staged before the journal write.
- An older binary recovering such a batch (executed): a swapped directory with its backup present fails every sync with `Directory not empty`, `--prune --force` included; a recorded file is rolled back under its new record; a swapped entry without a durable record becomes foreign content.
- It removes the journal flush that covers each record's plain `fsync` today.

## Gains

| | Read-side change (#163) | Recovery rule (L17) | Small fixes | Journal batching | Row registry |
|---|---|---|---|---|---|
| G1 | 0 | +1 rule | L8: one attribute joined on for liveness | 0 | the six named joins are 1063 lines and 103 branches; about a fifth of the lines and a tenth of the branches go; nine permanent pieces are added; net not established |
| G2 | = | N1 closed | N12 closed for names | = | the half of N26 no small fix reaches |
| G3 | = | = | N24, N18 closed | = | the three renames and the copy flip need no join; a link fold stays a check; a path move stays remove and add |
| G4 | = | = | L10: one lifetime rule | = | the list becomes a row state; the matcher stays one, by path nesting; a release with no proof still needs the lifetime rule |
| G5 | 0 bytes | 0 bytes; recovery tests for a directory destination added | 0 bytes | journal semantics; 1 pinned test reversed, 1 golden retired | registry and journal replaced; 12 goldens, 26 tests pinning the store trait, about 67 production and 281 test call sites; no downgrade |
| G6 no-op, 3000 per-leaf | 1058 → 429 ms, merged | = | = | = | about 387 → 255 ms, prototype |
| G6 first sync, 3000 per-leaf | = | = | = | 15.6 → 5.9–8.6 s, projected | no further gain; floor 4.4 s of staging |

## Costs

- The row registry is a one-way migration on a machine where several versions run. An older binary on the same machine then fails on that project, and its cache prune fails for every project.
- No candidate was run end to end. The read-path prototype has no grouping layer and no resolved lookup; the first-sync figures are projections from replayed writes.
- The gate was executed on v0.6.1 on macOS only.
- Rule counts per group, in the units of the previous study, were not made for the row registry.

## Positioning

Every part of the row registry is a published mechanism except three, which are applications: a directory row the tool itself sets and clears, a released row with no proof for a path the tool never wrote, and a batch of intents settled by comparison with no completion mark. The first widens what a swap may delete if the row is ever present by mistake; the third is needed by journal batching as well.

Considered and set aside:

- An embedded database. Transactional, and opaque to a reader and to an older binary.
- A journal file per row. The same number of flushes as today.
- An append-only row log folded at the end of the run. A second read path; its sources adopted it at about a hundred times this size.

## Decisions

Registry:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| R1 | The row registry | G1, G3, G4 | not now. Revisit when R2 has shipped in a release, per-entry writing is designed with its nine items answered, and the rule groups are counted for a written-out design | building it as its own release with a one-way migration: none of the 17 open defects, about 130 ms at 3000 records, and a downgrade hazard on machines with several versions |
| R2 | A release that refuses newer state | G5 | take: compare the `version` of records, `meta.toml`, the journal and the lock, and stop with a message on a newer one. Without it no later format change has a clean stop even for current binaries | a gate file now, which stops older binaries on today's state for no gain |
| R3 | A newer `project.toml` or state-root index | G2, G5 | take with R2: a version the binary does not know means leave the directory alone. Today it becomes collectable, and v0.6.1 deletes it (executed) | leaving the only version check that exists wired to deletion |
| R4 | An optional destination field on records | G1 | take with the lookup of L5, not before | reconstructing the path from layout labels for ever |
| R5 | A `released` field on records | G4 | no | an older binary drops the field and overwrites the released file |

Write path:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| R6 | The recovery rule of L17 for an interrupted directory swap (N1) | G2 | take as its own fix, with the journal mark kept | bundling it with batching, which changes what older binaries recover |
| R7 | Journal batching | G6 | after R2 and R6, in its own scope: measure on a quiet machine first, state which flush covers a record put, and keep the batch bounded | calling it free of INV-4; a batch of the whole run |
| R8 | Per-entry writing of copied directories | G2, G3 | its own design before R1 is revisited; it is where N5's `--force` half, the rewrite on every pin move and the release inside an owned directory are decided | deciding the registry before it |

Small fixes and frame:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| R9 | The fixes of the table under "Open defects, executed again" | G1–G4 | take, grouped by kind: the ordinary edits (N7, N18, N19, N22, N24, N13, N25), recovery (N1, N2, N28), the write path (N20, N3), the rare cases and messages (N14, N12, N26, N27, N21) | waiting for a registry to close them |
| R10 | The read-side change | G6 | taken: PR #163, merged | — |
| R11 | The test suite reaches the default state root and content cache | outside G1–G6 | an issue: in-process tests register their state roots in the user's index and write objects to the user's cache (executed with a scratch home) | — |
| R12 | Record the result | all | "no registry redesign now": the cost came from repeated reads and the journal; the defects are mostly not the registry's | keeping L14 open without its conditions |

## Open questions

- What v0.6.1 and earlier do with a gate file on Linux.
- Which rule ends a release that has no proof, with or without rows.
- Whether a batch journal can keep older binaries' recovery correct, entry by entry.
- A quiet-machine profile of the first sync and of the 200 ms a no-op sync still spends outside the registry.
- How many records without a reconstructable destination exist in real state.

## Sources

Entry model:

- Portage: https://github.com/gentoo/portage/blob/84908f4dbbb2c0d34f7ce1bc5b28bfbe3c1d7124/lib/portage/dbapi/vartree.py
- dpkg: https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/src/main/archives.c, https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/src/main/remove.c, https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/man/dpkg-maintscript-helper.pod, https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/man/dpkg-statoverride.pod
- rpm: https://github.com/rpm-software-management/rpm/blob/b87011b8945fa7a323a48a3717598b1b28595357/include/rpm/rpmfiles.h, https://github.com/rpm-software-management/rpm/blob/b87011b8945fa7a323a48a3717598b1b28595357/lib/transaction.cc
- pacman: https://gitlab.archlinux.org/pacman/pacman/-/blob/a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d/lib/libalpm/be_local.c, https://gitlab.archlinux.org/pacman/pacman/-/blob/a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d/lib/libalpm/add.c
- GNU Stow: https://github.com/aspiers/stow/blob/891c187b73d4654ec9800647af06f0cfd880e2fe/doc/stow.texi, https://github.com/aspiers/stow/blob/891c187b73d4654ec9800647af06f0cfd880e2fe/lib/Stow.pm.in
- Nix and Guix: https://github.com/NixOS/nix/blob/9938140bbb9d6f7814220eaee4cfa0a0a9526d46/src/libstore/builtins/buildenv.cc, https://codeberg.org/guix/guix/src/commit/96d2845b8c99e3eaea7b046b89e73587c86b35d3/guix/build/union.scm
- Homebrew: https://github.com/Homebrew/brew/blob/17fbd1a26be5a232c38ce78383adb3dd67c6eb13/Library/Homebrew/keg.rb
- chezmoi: https://github.com/twpayne/chezmoi/blob/0864980dd77b5f2fbe510c716be7df39a9977c96/assets/chezmoi.io/docs/reference/target-types.md
- Git index: https://github.com/git/git/blob/v2.54.0/Documentation/gitformat-index.adoc, https://github.com/git/git/blob/v2.54.0/Documentation/git-update-index.adoc
- SVR4 packaging in illumos at 6c499b41dfbe3c120acdcc8109bfe28677d2ba62: `usr/src/man/man5/contents.5`, `usr/src/man/man5/pkgmap.5`
- FreeBSD pkg at 4e4dd9eeb00694cbd2ac466f61eba500d0510f40: `libpkg/pkgdb.c`; mtree in freebsd-src at 4814ae6411a2468091037780cfb8eef7a0e5ffac: `contrib/mtree/mtree.8`
- Unison at db03512085ca3b36b744fea741be80988631e402: `doc/unison-manual.tex`

Store mechanics:

- Git at effcdde351a5f37d13f21ce6d2af9c61f156cfe6: `lockfile.h`, `read-cache.c`, `refs/packed-backend.c`, `statinfo.h`, `refs.c`, `Documentation/gitformat-index.adoc`, `Documentation/technical/reftable.adoc`
- Mercurial 7.2.6: `mercurial/localrepo.py`; yum at 4ed25525ee4781907bd204018c27f44948ed83fe: `yum/rpmtrans.py`
- dpkg at d840dfd857ba4f70c67933b54502e27200be970d: `lib/dpkg/dbmodify.c`, `lib/dpkg/db-fsys-files.c`
- rpm: https://fedoraproject.org/wiki/Changes/Sqlite_Rpmdb
- Nix at 8d53aae8b331c37b217fa7ca683c1afed530080d: `src/libstore/local-store.cc`
- SQLite: https://sqlite.org/atomiccommit.html, https://sqlite.org/wal.html, https://sqlite.org/faq.html, https://sqlite.org/fasterthanfs.html
- Mercurial 7.2.6: `mercurial/helptext/internals/dirstate-v2.txt`
- Cargo at 7e114c6d64aba690bd6e617567a6810ab3a072ff: `src/ops/common_for_install_and_uninstall.rs`
- npm at 6233734922ff4b9877212ced0b611edaf422efed: `workspaces/arborist/lib/shrinkwrap.js`
- Terraform at ff79b3b490ca06ec4acc0003212f46a0e89c9008: `internal/states/statefile/read.go`, `internal/states/statemgr/filesystem.go`
- pacman at a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d: `lib/libalpm/be_local.c`, commit messages
