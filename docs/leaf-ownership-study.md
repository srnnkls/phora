# Leaf ownership study

Status: decided in part on 2026-12-09. L1, L2, L3 and L11 are taken and implemented, with the parts of L5 and L24 that close a deletion without `--force`; the order is these, the merge, a measurement for L14, then the redesign that measurement allows. The other rows await the owner. Follows `docs/ownership-study.md`, rows O13, O16 and O18–O21 and its open questions.

## Summary

- No design here unifies deploy, compare and remove on one unit. A per-leaf write for copied directories was drafted and does not hold; a record key that does not depend on the collapse shape was not found in a form that survives measurement, and one form was never designed.
- The rule count rises. The recommended set adds about six rules.
- The open rows share one cause in part: phora writes and deletes the artifact root, and can prove the leaf. K3, both halves of the `--force` loss, the ejected leaf under a collapsed directory and the files left unrecorded after a shape flip come from that. The removal half is repairable by extending a rule that exists in one arm of the executor. The write half is not, short of a new write path.
- The other rows are separate and small: key equality on a case-folding volume, a lock hit taken before the deploy mode, a label read where the key is stored, two kinds of fact in one list, a fact old rows do not hold.
- Five of the items found here are cases where the record is sufficient and a reader ignores it, the class the ownership study called the largest.
- Twenty-eight defects were found on the way that neither earlier study has, nineteen of them by executing statements first read from the code. Eight delete or overwrite user content without `--force`.
- Every proposed part is a published mechanism.

## Question

What closes the rows `docs/ownership-study.md` left open, and do they share a cause?

1. Leaf removal (O16): its three undefined outcomes, so that K3 and the `--force` deletion of unmanaged files close.
2. Overlap by physical identity (O13, F6): the case-only rename, the case fold on a case-sensitive volume, the cost of the lookup.
3. The two constraints that study held fixed (O18): the root swap on deploy, and a record key that changes with the collapse shape. With either lifted, is there a design in which deploy, compare and remove act on one unit?
4. Three defects without a fix: copy → link on a plain `sync`, K5, the ejection entry without a record.
5. Its remaining open questions: an ejected leaf inside a desired collapsed directory, history on → off under a shared key, links without `link_target` under a copy source.
6. The frame (O19–O21): which of D1–D13 in `docs/data-model-study.md` the fixes have overtaken.

| ID | Goal | Measure |
|----|------|---------|
| G1 | One ownership rule | rules per group, before → after, per outcome arm; special-case path joins; notions of path equality |
| G2 | Safe deletion and safe keeping | deletions without proof phora wrote the path, without and with `--force`; records kept for a path no longer owned; files on disk no record names; disk states treated differently on the desired and the orphan side |
| G3 | Identity survives config edits | edits that need a special-case mechanism; edits that carry a local change across; edits that fail |
| G4 | Ejection is one fact with one matcher | matchers, end states, entries nothing ends |
| G5 | Compatible and incremental | bytes of registry, lock and journal that change (INV-4); CLI output changes, listed (INV-9); each step passes the suite |
| G6 | Decidable from stored facts, and small | rules that read disk or registry after apply; full-registry reads per sync; file-system calls per sync |

## Prior art

Removing a record's files:

- One loop per listed path is the common form. Portage's unmerge has, in order: a skip for a path another owner claims, the absent case, the force branch, the proofs by mtime and checksum, and directories removed when empty. Git unlinks nothing below a component that is not a directory.
- Force is graded by what it destroys. Over a listed path it replaces the content proof (Portage `unmerge-orphans`, pacman `--nosave`, chezmoi `--force`). No run-time flag on a record's removal deletes a path the record does not list. Unlisted content is destroyed only where a desired path collides with it on deploy (`git checkout -f`: "any untracked files or directories that are in the way"; rsync `--force`), or where a directory is declared exclusive (`exact_`, `--delete`, Puppet `purge` and `force`, Salt `clean`).
- A directory outlives the record that created it and is removed when empty.
- Mixed results continue: one line per path kept, with a reason; kept by rule does not fail the run (dpkg, rpm, pacman, Portage, rsync, Helm); a delete that could not be made fails it where an exit status is defined (rsync 23, Helm, Flux).
- After a partial removal two rules exist. Package managers drop the record and leave the leftovers unlisted. Reconcilers keep exactly what should have gone and did not (Flux, cli-utils, Terraform; dpkg rewrites the list to the leftover), and drop what was skipped on purpose, "otherwise we'd cause an endless retry" (Flux).
- Portage keeps a listed symlink to a directory even under force, because other packages may have installed through it.

Writing a unit file by file:

- Each file is written beside its destination and renamed (dpkg `.dpkg-new`, rpm, rsync, Portage). A state that says "being written" is set before the first file and the file list is written last (dpkg half-installed, Helm, Portage `-MERGING-`).
- A root swap is atomic only when the root is a symlink (Nix profiles, OSTree). For a directory dpkg states it "can't do atomic install", and Stow's unfold has an open interruption report (issue 139).
- No tool writes per directory while proving per leaf.
- Tools that write per leaf order deletes before writes (Git, Mercurial, Home Manager). dpkg's recovery discards what it staged and reinstalls, since a staged file is not known to be complete.
- The fold between one directory link and per-file links is recomputed from disk (Stow, Homebrew) or declared per entry (Home Manager `recursive`, dotbot `glob`, Stow `--no-folding`). It is never recorded.

Case and identity:

- A case-only rename is survived by tools that use the fold to find a candidate and something else to confirm it: Git the old entry's stat data ("also matches the stat information, and assume it's that other file!"), Mercurial `lstat` equality, Syncthing the spelling the directory holds, Portage membership in the new owner's list. None decides from the folded string.
- Two orders are in use once confirmed: delete then write (Git, Mercurial, Home Manager), or write and skip the delete as "replaced" (Portage).
- Whether a volume folds is taken from the file system: Git probes once and stores it, Mercurial compares `lstat` of a re-cased name per run, Syncthing checks per name. Folding is per directory on NTFS and ext4. Tools that fold everywhere refuse or rename a legitimate pair on a case-sensitive volume (Unison, Dropbox).
- Device and inode confirm a file, not a directory entry (hard links); a bind mount gives two lexical paths to one directory with no symlink (`openat2(2)` treats mount points as their own hazard).
- A store with one file per key on a folding volume either compares the key stored inside the file (Cargo's index, npm's cacache) or encodes capitals in the file name (Mercurial, Go).

Keys, modes, renames and releases:

- No store read has a key independent of materialisation where one shape is a single directory link. Two keep one key per unit root with kind and children in the value (the Remote Execution API's `output_paths`, Helm's match without the API version). Leaf-keyed stores pay per leaf; Terraform pays with declared moves that cannot be retired.
- Tools that hold a record treat copy ↔ link as an ordinary update under the usual unmodified proof (chezmoi, dotter). Tools without one demand a flag (dotbot, Stow).
- Liveness is judged by the key; a second name is a locator or a guard (Terraform `replace-provider`, Cargo `package =`, Go `replace`). npm and Nix key by the label and pay with remove and add.
- A release of a recorded object requires and ends with the record (`skip-worktree`, `chezmoi forget`, `terraform state rm`). A standing statement about a path the tool does not own needs no object and ends by an edit (`.gitignore`, pacman `NoExtract`, dpkg diversions). No tool read warns about entries that match nothing.

## Where phora stands

Baseline: phora 0.6.0 with fixes F1–F9 and O14 of the ownership study.

### Corrections to `docs/ownership-study.md`

| Statement there | Finding |
|---|---|
| a case-only rename would fail in the overlap test under physical identity | Two causes act today, separable by volume. On a folding target the lexical overlap test misses the twin, so the old record's root delete removes whatever is at the old spelling: the file just written when the state volume also folds, the old file when it does not (the new spelling is then skipped as foreign content). On a folding state volume `a.md.toml` and `A.md.toml` are one file, so the delete of the old key removes the record just written; with a case-sensitive target that leaves the new file unrecorded and skipped on every run. With a local edit on a folding target the state never converges and `--force` deletes the file. With both volumes case-sensitive neither acts |
| the `lstat` cost of the lookup is unmeasured | one `lstat` costs 2.1–3.3 µs on the test volume; one record costs about 310 µs per no-op sync. Calls per sync are still not counted |
| copy → link on a plain `sync` fails | it fails whenever the lock entry still matches the source after the switch: the same remote and the same ref string, including no ref before and after. The kind of ref is not compared: `tag = "v1"` → `branch = "v1"` fails, `branch = "main"` → `rev` of the same commit succeeds. `--force`, `--prune`, `--locked` and `--frozen` fail the same way; `update`, a deleted lock or any change of the ref string succeed. A switch through `phora.local.toml` or `phora add --symlink` succeeds only when the base source carries a ref, which an overlay naming `path` drops, or when the path differs. The failed run changes nothing and deploys nothing, a newly bound unrelated source included |
| K5: live records are reported as orphans forever | until the record is rewritten, by a deploy of that artifact or by `rebuild-registry`, each record on its own. A copy redeploys on an `update` after an upstream change, on a missing file, or on a local edit under `--force`; a link when it is missing, when it is re-pointed and `--force` is given, or when the source's path moves, and not on `update`. Renaming the source back, or declaring the old name again and binding it to the same target, also ends the report |
| an ejection entry without a record: nothing ends it | `uneject` does, and so does `rebuild-registry` followed by an unbind and `sync --prune`. Once the target has left the config `uneject` fails with "unknown target", the entry outlives the prune of the target's records, and a target added back under the same name is held by it. No command shows such an entry; it is visible only in the target's `meta.toml` |
| Gains: path equalities 3 after the fixes | all five notions still have call sites |
| Gains: losses without `--force` 0 after the fixes | N5, N8–N11, N14, N15, N23 below |
| F9: `removed` is reported for a deletion only | N4 below |
| writing and deleting act on the artifact root | three writers act in place: the cross-device fallback, the overlay rewrite, the overlay detach. The fallback is reached on a first deploy only, and only where the `.phora-stage` beside the destination lies on another device than the destination; with a destination present the backup rename fails first, exit 1 on every run |
| K3: no message | the prune prints an orphan count; nothing names the record |

### Defects not in either earlier study

Executed unless marked.

| # | Defect | Goal |
|---|---|---|
| N1 | A kill between the swap and the journal mark, on a directory artifact, makes every `sync` and `update` exit 1 (`Directory not empty`) until the user moves the directory away by hand. The recovery tests cover a file destination only | outside G1–G6 |
| N2 | Staging and backup directories stay inside the target tree after a kill or an immutable inner file. The sweep scans the parent of the target root; staging has sat beside the artifact since `0a3eec9` | the ruling "targets stay free of `.phora-*`" |
| N3 | History on → off where the retiring record and a desired artifact share a key. Flat: the key is reported `unchanged` and `removed` in one run, under plain `sync`, `--force`, `--prune` and `--prune --force` alike; `.git` is deleted and the content files stay with no record. Where the binding is collapsed a foreign-content conflict stands from then on; where it is per-leaf the leaves deploy into the old checkout and its other files stay with no record and no report. `by-source`: a locally-modified conflict stands on untouched content | G2, G3 |
| N4 | `removed` printed without a deletion: a history retirement that skipped the delete, and any record whose path is already absent: a leaf, a directory or a link the user deleted, or one that the same run's deploy or an enclosing record's removal deleted (a directory record retiring beside its leaf records prints `3 removed` for two files) | G5 |
| N5 | Inside a collapsed copy directory an update without `--force` deletes entries the comparison does not report: any directory tree that holds no regular file or link, a fifo and a socket always, a symlink, dangling or not, where `allow_symlinks = true`. Reported `1 updated`; `list` shows `✓ clean` before. The same on a copy → link switch. A zero-byte file, a dotfile, `.DS_Store` and a hard link are reported and kept | G2 |
| N6 | A prune that releases a retiring record under a live artifact of the same binding which has no record (skipped as a conflict, or ejected) leaves the files with no record. After a conflict the next run calls files phora deployed "foreign content"; under an ejection entry it counts the artifact `unchanged` and says so only after `uneject`. Under a live artifact of another binding or target that has no record, the retiring record is kept and counted | G2 |
| N7 | A target whose root, or a directory below it, is a symlink: deploys succeed through the link; `sync --prune` refuses with and without `--force`, and the records are listed as orphans on every run (16 of 16 combinations of root or intermediate directory, copy or link, collapsed or per-leaf, absolute or relative link). The refusal also holds for `phora rm` and for a leaf dropped upstream on a plain `update`: the stale file stays and `list` shows it `✓ clean`. A symlink above the target root does not refuse | G2 |
| N8 | A rebuilt record's file is deleted without `--force` when the record lies under a live path of its own binding, and kept with the "rebuilt from disk" message when it overlaps nothing. Under a live path of another binding in the target it is kept and counted, also with `--force`; under another target's it is forgotten and the files stay. Observation skips the comparison under any overlap, before the provenance test | G2 |
| N9 | "Unmodified" is decided by size and mtime second, with a content hash only on a stat mismatch. A file rewritten with other bytes of the same length is taken as unmodified whenever its mtime second equals the recorded one: with the mtime restored, or with no restore when the write falls into the second it was staged in (20 of 20 and 19 of 20 scripted rounds; an `on_change` hook that rewrites a deployed file does it too). Such a file is overwritten by an update and deleted by a prune without `--force`; `list` and `sync` call it clean, `verify` reports the mismatch | G2 |

Also executed: a rename or removal in a link source whose deployed link the user re-pointed, replaced or removed makes `sync` exit 1 on every run ("a recorded artifact is no longer in the source's offer"), `--prune` and `--force` included, on every volume. A case-only rename is one instance.

Found by executing the statements this study had read from the code:

| # | Defect | Goal |
|---|---|---|
| N10 | A user symlink inside the target that makes two destinations one file (`out/alias -> real`). Two bindings deploy `real/x.md` and `alias/x.md` with equal bytes; unbinding one and running a plain `sync --prune` deletes the other's live file. Under `--prune --force` a retiring directory takes a live leaf with it that the same run had just updated. The emptied user directory is then swept, the link dangles, and every later sync exits 1 (`overlap check: existing path … has no resolvable physical identity`); a link dangling from the start does the same | G2 |
| N11 | A dangling user symlink at the path of a retiring copy record, root or leaf, is removed by a plain `sync --prune`; `list` calls the record `missing` | G2 |
| N12 | Names that fold to one record path on a folding state volume. Targets `t` and `T` are accepted and share every record file; removing one is a silent no-op that leaves its files. A binding identity renamed by case loses its records in the adoption run and never converges, `--force` included. A case-only rename under a case-sensitive target leaves the new file unrecorded and skipped on every run | G2, G3 |
| N13 | `sync` exits 1 on every run, `--prune` and `--force` included, after a rename or removal in a link source whose deployed link the user re-pointed, replaced or removed, and after a clean link leaf moved between two link bindings with no user change. `phora eject` of the old record ends it | G3 |
| N14 | On a link row without `link_target` whose binding is gone, `sync --prune` removes a re-pointed or dangling link without `--force`. The link only, never what it points at | G2 |
| N15 | With `allow_symlinks = true` a subdirectory replaced by a symlink to a directory holding the recorded bytes is `✓ clean`; a plain `sync --prune` deletes the root with the link | G2 |
| N16 | A directory with user files in the place of a recorded copy leaf, link leaf or directory link: a conflict without `--force`, deleted recursively by `--prune --force` | G2 |
| N17 | A delete that fails part-way (a read-only subdirectory) exits 1 with only the error line, the removals before it unreported. The next prune reports `modified locally`, naming the files phora itself deleted, and keeps doing so after the permissions are restored; only `--force` ends it | G2, G5 |
| N18 | A collapsed copy directory whose leaf set changes at an unchanged commit (an edited `include` or `exclude`) is not redeployed: `Up to date`, `✓ clean`, `all verified`, also under `--force` and `--prune`, while `preview --files` shows the new set. It is applied at the next pin move. Per-leaf records apply it at once | G3 |
| N19 | History off → on where the copy directory and the history root share a key is not applied: `Up to date`, no `.git`, also under `--prune --force` | G3 |
| N20 | Per-leaf records, upstream turns file `x` into directory `x/`: `update` exits 1 on every run (`stat out/x/leaf.md: Not a directory`) and the pin does not move, until the user deletes `out/x` by hand. A collapsed directory takes it in one run | G3 |
| N21 | A per-leaf deploy of a plain source writes through a user symlink at a directory below the target root; with `--force` it overwrites the file behind the link, outside the target. A composed binding refuses, also with `--force` | G2 |
| N22 | `uneject` prints success for any name. `eject ./skills`, and on a folding state volume `eject A.md` or `--source S`, write an entry that covers nothing: `list` stays `✓ clean` and the next `update` overwrites the file | G4 |
| N23 | An ejection does not survive a change of the binding identity. The new identity adopts the ejected file: untouched, it is rewritten and updated from then on; edited, it is a conflict that `--force` overwrites. The old entry stays with no record | G2, G4 |
| N24 | K5 reversed: a record whose binding was removed while another binding of the same source stays in the target is `✓ clean` in `list`, absent from every orphan report, and removed by `sync --prune`. In the K5 state `phora rm <new name>` exits 0 and removes nothing | G1, G3 |
| N25 | The lock and link sources. `--locked` and `--frozen` rewrite `phora.lock` for a link source, on a switch and on every new commit in its working tree. A ref named `link` takes a lock hit across modes: a link source with `branch = "link"` fails every sync after the first, and a copy source with it deploys the working tree's HEAD instead of the branch tip. `rebuild-registry` run in the failing copy → link state writes link records over the regular files, after which `update` needs `--force` | G3, G5 |
| N26 | Nested retiring records. Two bindings, all clean: the first prune keeps the directory as `modified locally`, naming the other orphan's file, and a second prune is needed. One binding with an old directory record beside its leaf records and an edited leaf: two standing conflicts for one file | G1 |
| N27 | Messages. A retiring history record with another binding's live leaf inside advises `--force`, which does nothing. An eject answered at a removal conflict is counted `1 updated`. `unrecorded … but kept` is printed for a file the same run's forced deploy deleted. `kept directory … still holds files` is printed for a directory holding only an empty directory, and not for a kept parent that holds a user file | G5 |
| N28 | With `.phora-stage` on another device than the destination, a kill during the copy leaves a partial tree with no record, reported as foreign content from then on, and the staging a later kill leaves is not swept | G5 |

Eight of N1–N28 delete or overwrite user content without `--force`: N5, N8, N9, N10, N11, N14, N15, N23.

### The open rows, executed

| Row | Result |
|---|---|
| K3 | copy form: no flag removes the record or its two unchanged files. `eject` then `sync --prune` forgets the record and leaves the files. Link form: the state does not arise |
| `--force` and unmanaged files | collapsed copy: a conflict without `--force`; `sync --force` and `sync --prune --force` delete the user's files with the directory, unnamed; no file name is exempt (`.DS_Store`, `.gitignore`, `.git/`). Per-leaf records: no flag touches them, unless the user replaced a recorded leaf by a directory, which `--prune --force` deletes with what it holds |
| a retiring collapsed copy record with one deviation (edited, missing or added file, a leaf or a subdirectory replaced by a symlink) | all kept without `--force`; the whole root deleted with it. Nothing behind a symlink is touched (checksums and mtimes equal before and after). Per-leaf records give one outcome per leaf. Exception: with `allow_symlinks = true` a subdirectory replaced by a symlink to a directory holding the recorded bytes is `✓ clean`, and a plain `sync --prune` deletes the root with the link |
| an ejected leaf, binding then collapsed | the directory counts as ejected and never deploys, also with `--force`; `--prune` forgets every leaf record under it; upstream changes stop arriving |
| links without `link_target` | under a copy source a plain `sync` replaces any symlink at the destination, re-pointed or dangling; once the binding is gone `sync --prune` removes any such symlink without `--force`. With `link_target` both are conflicts. While the source stays a link source a re-pointed link is a conflict. Only the link is replaced or removed, never what it points at |
| shape flip with no config edit | an upstream leaf outside the `take` flips collapsed ↔ per-leaf, or moves the collapse root (`skills` → `skills/keep`). Unchanged files are rewritten under the new keys, as every pin move rewrites every artifact of the source, changed or not. The old records wait for `--prune`, except from one directory link to per-leaf links, where the old record goes in the same run. With a local edit, or a re-pointed link, the prune leaves the entry with no record. `on_change` fires on a copy directory's first flip to per-leaf, not on a flip back to a shape recorded at the hook's last success, and never for links, whose digest is the constant `link:` |
| case-only rename upstream | on a folding target: two runs for an unchanged file, copy or link, with the entry absent and unrecorded in between. A collapsed directory whose own name changes case behaves the same; with an edit or a user-added file in it there are two standing conflicts and `sync --force` deletes the directory with the user's file. Inside a collapsed copy directory, one run. A change of Unicode normalisation (NFC → NFD) behaves as a case change, on a case-sensitive volume too. `a.md` beside `A.md` as two artifacts in one commit: refused before any write, exit 1, on every volume; as two files inside one collapsed copy directory that artifact fails during apply and the others deploy |
| a root replaced by a symlink to its moved content | a conflict; `--force` removes the link only |

### Measured

| Shape | Files | Records | First sync | No-op sync, median |
|---|---|---|---|---|
| one record per leaf | 3000 | 3000 | 15.6 s | 954 ms |
| 100 directory records | 3000 | 100 | 2.6 s | 108 ms |
| one collapsed record | 3000 | 1 | 1.8 s | 71 ms |

A leaf as its own record costs about 0.31 ms per no-op sync and 518 registry bytes; inside a directory record 0.02 ms and 137 bytes. The per-record cost carries the difference.

### Read from the code

- The removal executor has ten arms, and eight more inside the one arm that deletes per leaf (`prune_stale_manifest_children`). K3 is one arm that returns "kept" with no event. The root delete is `remove_dir_all`.
- A retiring record that is not a history record and whose path nests with any live path is not compared in observation (executed, six combinations of direction and owner). Where the live path belongs to the same binding of the same target the executor compares each listed leaf and keeps a changed one without a report, also under `--force`. A retiring history record is compared under a live path too.
- A record stores no path below its deploy root. The artifact name is at once the record path, the deploy path and the name the sealed-offer check attributes: 51 reads in 10 files, and INV-7 equates the previewed name with the key. The record path is the name with `.toml` appended, below a directory per component (executed): an artifact `x` beside a per-leaf artifact `x.toml/y.md` needs one path as a file and as a directory and fails every sync; a final component above 245 bytes cannot be recorded.
- Three of nine inputs to the collapse decision flip the shape with no config edit (executed): the source inventory, the physical tree of a link source, and its live working tree, where an uncommitted file flips the shape on a plain `sync`. The offer of a transitive source and the composed `take` do not: a composed binding is per-leaf unless the consumer sets `collapse = true`, and then the change that would flip it is exit 1 with the pin unmoved.
- The write path assumes one root written whole in about 12 functions across 7 files. One journal entry holds one destination and one record.
- `is_orphan` judges by the stored source name; observation, the removal candidates and the sealed-offer check judge by the key.
- The lock hit is taken before the deploy mode is looked at (`resolve.rs:325-329`).

## Design

### Is the metadata model off?

Against the three lists of the ownership study, after the changes recommended below:

| List | Item | After |
|---|---|---|
| stored, not read | the key holds the binding identity; the orphan report reads the label (K5) | read (F-K5) |
| | `provenance`, not read under an overlap (N8) | read (F-A) |
| | `history`, not compared with the binding's mode on the desired side (N3) | read (F-H) |
| | the deploy mode, known when the lock hit is taken (copy → link) | read (F-L) |
| | the content digest, while size and mtime decide (N9) | read before a deletion or an overwrite (F-P) |
| joined wrongly | proof per leaf, decisions per root | on removal the effect goes per leaf and the decision stays per record (F-A). On deploy unchanged |
| | three path joins under five equalities, beside a key that changes with the collapse shape | five equalities remain; one lookup becomes possible (F-O). The shape-dependent key stays |
| | liveness by three predicates | one attribute joined on; three selections remain |
| | a release as names beside the records | one matcher (done); one lifetime rule (F-E) |
| missing | 1 who wrote a record | stored (done) |
| | 2 what a release refers to once its record is gone | not stored; the entry ends instead (F-E) |
| | 3 the location of a legacy row | untouched |
| | 4 the target of a link written before v0.5.0 | not stored; the row is unproven (F-T) |
| | 5 what remained after a partial removal | not stored; the record stays whole and an absent leaf stops being a change (F-A) |

Decided at run time and not from the record, after these changes: whether two spellings are one directory entry, which cannot be a stored fact; whether a link written before v0.5.0 is the one phora wrote, a fact those rows lack; whether the live artifact above a retiring record has a record yet, a registry read made late.

Question 3 has no answer. Neither constraint was lifted in a design that holds.

### Fixes

Each outcome below is the rule applied to an executed or read state. None has been run.

F-A, per-leaf removal for copy records (K3, the removal half of the `--force` loss, N4, N6, N8, N11, N16, N17, N26, and the removal side of N15). A link record is one entry and keeps today's arms, with row 5 applied to it: a directory at its path is kept, reported.

Observation: the comparison runs for every retiring copy record, also under a live path, over the listed leaves that do not nest with a live destination. An absent leaf is not a change. The record is a removal conflict as a whole, one decision per key, when a compared leaf does not match, when the artifact root or a component between it and a compared leaf is a symlink or not a directory, or when the record is rebuilt and a compared leaf exists.

Executor: the arms for an ejected, an unlocated and a confinement-refused record stay and fire first. Then, per listed leaf:

| # | Condition | Effect |
|---|---|---|
| 1 | the artifact root, or a component between it and the leaf, is a symlink or not a directory | kept, reported |
| 2 | the leaf nests with a live destination of any target, in either direction | skipped |
| 3 | absent | nothing |
| 4 | matches its manifest entry | deleted |
| 5 | does not match; the removal was confirmed | anything but a directory at the listed path is deleted; a directory is kept, reported |
| 6 | does not match; not confirmed, so it changed after observation | kept, reported as a conflict |

Directories the record's tree named are removed bottom-up when empty. A root that is itself a symlink is removed as one entry when the removal was confirmed, as today. An entry no leaf names is never deleted. Absent is decided without following a link: a dangling symlink at a listed path is an entry that does not match.

The three outcomes O16 asked for:

1. An unproven leaf under `--force`: force replaces the content proof on a listed path. It reaches neither an unlisted path nor through a replaced component.
2. Mixed results within one record: each leaf kept by rows 1, 5 or 6 is reported once with its class. Kept by rule does not fail the run. A failed delete ends the removal pass with an error, as today.
3. The record afterwards. No per-leaf state is stored.

| Outcome | Record | Reported as |
|---|---|---|
| at least one entry deleted, no case below | removed | `removed` |
| nothing deleted; the remaining leaves lie under a live artifact that has a record | removed | `released_under_live`, as today |
| nothing deleted; every leaf absent, or kept by rows 1 or 5 | removed | no `removed` line |
| a delete failed | stays whole | error |
| a leaf kept by row 6 | stays whole | conflict |
| a leaf nests with a live destination whose artifact has no record | stays whole | counted in `orphans_kept_by_prune` |

A record that stays whole is judged again on the next run; its deleted leaves are absent, which is not a change.

Output changes:

| State | Today | After |
|---|---|---|
| collapsed copy record with a user file, `--prune` | conflict, all kept | listed leaves removed; the file and its directory stay, `kept directory` |
| same, `--prune --force` | root deleted with the user's files | unlisted entries stay |
| K3, same target | record and files kept, counted | the retiring record's unchanged files removed |
| K3, live leaf in another target that holds a record there | record forgotten with `released_under_live`, its files left | its unchanged files outside the live path removed |
| K3 with an edited leaf | kept, no report | conflict naming the leaf |
| directory record, one leaf deleted by the user | conflict, all kept | remaining leaves removed |
| a leaf already gone, per-leaf record | `removed` | no `removed` line |
| rebuilt record under a live path of its own binding | leaf deleted without `--force` | conflict |
| retiring record under a live artifact of its own binding with no record | `released_under_live`, record forgotten | record kept, counted on every run, as today under another binding's |
| a subdirectory replaced by a symlink, `--prune --force` | root deleted with the link | the link and the root stay; leaves outside it removed |
| clean retiring directory holding a user's empty directory or fifo | deleted with the root | kept, `kept directory` |
| a leaf kept by rows 1, 5, 6 | no line | one line with its class |
| a dangling user symlink at a listed path, `--prune` | removed | conflict |
| a user directory in the place of a recorded leaf or link, `--prune --force` | deleted with what it holds | kept, `kept directory` |
| the prune after a delete that failed part-way | `modified locally`, naming the files already deleted, until `--force` | the remaining leaves removed |
| two nested retiring records of two bindings, all clean | the outer kept as `modified locally`; a second prune needed | both removed in one run |
| `allow_symlinks = true`, a subdirectory replaced by a symlink to equal content, `--prune` | root deleted with the link | the link and the root stay |

It reverses `a42281a` ("prune keeps records for cross-binding overlaps"), pinned by `prune_keeps_a_foreign_orphan_dir_that_ancestors_a_live_leaf_of_another_binding`; five more tests of that family have to be read against the rule (`prune_keeps_record_when_orphan_path_overlaps_a_live_dest`, `prune_keeps_a_foreign_orphan_leaf_nested_under_a_live_collapsed_dir_of_another_binding`, `prune_keeps_orphan_record_when_its_path_overlaps_a_live_destination`, `prune_drops_orphan_records_overlapping_an_owned_live_destination_and_keeps_files`, `a_prune_after_a_shape_change_reports_no_removal_for_files_that_stay`). The guard of `6a1bf4e` moves from the root to the leaf. "One executable action per key" holds for the decision and no longer for the effect. Of the three record families that are not compared, one goes.

What it does not carry. A missed overlap still matters. A live deploy writes through a symlinked directory below the target root, so a live and a retiring path can be physically equal and lexically disjoint: a retiring leaf that matches is then deleted without `--force` although it is another binding's live file (N10), and with `--force` it goes whatever it holds. F-O closes that. A deleted leaf that a collapsed live directory lists does not come back; it becomes a standing `Modified` conflict. One edited leaf still keeps every proven leaf of a collapsed record.

F-B, the comparison reports every entry the swap would delete (N5). The rule that makes a user's regular file a local change is extended to a symlink where `allow_symlinks = true`, to a directory the record did not stage (no stamp; without stamps, no listed file below it), and to special files. A symlink in the place of a directory the record staged is a change whatever it points at (N15). A record written before v0.2.0 holds deployed symlinks its manifest does not list; the symlink case applies only to records whose manifest lists links. Output changes: `update` on such a directory `updated` → `skipped, modified locally`; a no-op `sync` `up to date` → `1 skipped`; `list` `✓ clean` → `modified`; on removal the same state is a conflict until F-A, after which it is kept with `kept directory`. It reverses the assertion at `src/sync/directories.rs:289-294` that an allowed symlink is no change.

F-P, content proof before a deletion or an overwrite (N9). Observation hashes the listed files of an artifact it is about to report as outdated or retiring. A clean, current artifact keeps the stat check, so a no-op sync costs what it costs today. Cost: one hash per file of each artifact that changes or goes. Residue: `list` and a no-op `sync` still call a same-size edit made within the staging second clean; `verify` reports it.

F-C, the case-only rename, three rules:

- one entry, two spellings: two paths whose folded forms are equal and whose spellings differ are one entry when both exist with the same device and inode. Used by adoption. In the orphan observation the twin is exempt only if a desired artifact adopted it in the same run;
- a record belongs to the key it holds: `artifact(key)` returns a record only if the record's own key equals the key asked for, and `remove_artifact(key)` removes a file only if it holds that key;
- adoption within a binding: a retiring record of the same binding at the same entry as a desired destination is that artifact's prior state. For a linked record the test is that the link reads the record's own `link_target`, or, for a row without one, that it reaches the place the source's path gives. History records stay excluded.

Two sites recognise an adoption by target and source and need the full key: `index_observed_records` and `release_adopted_record`.

Result for a copy leaf and a link leaf: one run, the file never absent, the new spelling on disk where the swap backs the old entry up (a dangling old link keeps its spelling). With a local edit: one conflict under the new key, and `--force` overwrites where it deleted. Output: `~ A.md`, `- a.md`, then `+ A.md` in a second run becomes `~ A.md`; two standing conflicts for one file become one.

On a folding state volume the record file keeps the name `a.md.toml` while it holds the key `A.md` (a rename onto a case twin that is another inode keeps the old spelling on APFS for a file, a symlink and an empty directory, executed; onto a non-empty directory it fails). Record file names stop mirroring keys there.

It gives adoption a third domain; O15 was declined on the condition that the join stays in two.

Not covered: a collapsed copy directory whose own name changes case, where the swap's rename onto a non-empty twin fails; a re-pointed link under a rename, which fails in the sealed-offer check before observation (N13); a change of Unicode normalisation; and the state below.

F-O, the lookup for the overlap tests (the remainder of O13). F-C removes what held it back. It gives one lookup in place of three joins and 2–3 full registry reads in place of 3–7, and it covers a live path reached through a symlinked directory. Outcome change: a retiring record lexically disjoint from a live path and physically below it is deleted today and skipped afterwards. It reverses the ownership study's deviation "the overlap tests stay lexical". Its unit of cost is one physical identity per ancestor per record path unless cached, which is more than the adoption lookup pays; the calls per sync have to be counted in its scope.

F-L, copy → link. A link source takes no lock hit, as `rebuild-registry` already builds its request. The lock entry becomes `resolved = "link"`, a value the format writes today (`resolve.rs:259`). Exit 1 → 0 for a switch that keeps the ref. Under `--locked` and `--frozen` the switch behaves as a link source the lock does not pin behaves today: it resolves and the lock is rewritten (N25). The README's "`sync` never moves an existing pin" gains the exception. It ends the failure of a link source whose ref is named `link`; a copy source with that ref still takes the hit of a link entry, which the entry's `digest = "link:"` tells apart.

F-K5, liveness by the key. `is_orphan` and `forget_vanished_orphans` join on the key's binding identity. The stored source name stays a label, refreshed when the record is written. `source rm <name>` scopes its prune to the identities bound to that source, read before the config edit. Output: `list --orphans` and the orphan count stop listing the records of a renamed source (2 of 2 in the executed case); `source rm` prunes them. The reverse case (N24) is reported as an orphan where it is `✓ clean` today.

F-H, history on → off (N3). A destination at or below a retiring history root of the same binding is observed from that record: unchanged against the history manifest (`.git` exempt) it is outdated and the deploy overwrites; changed, it is the conflict that already holds the binding back. The retirement runs in apply after the deploys, acts from the record as observed whether or not its key was replaced, detaches the overlay, and removes by F-A what the history manifest lists and no live artifact claims.

- Flat: the swap replaces the checkout under the shared key; `unchanged` plus `removed` and a standing conflict become `updated`.
- `by-source`: the destinations below the checkout are updated and the rest of the checkout is removed by its manifest entries. A leaf the retirement could not remove is reported and ends with no record, since the key now belongs to the live artifact.

It extends F3 of the ownership study (a recorded directory link above a deploy) to a history root, against that study's condition "never history records", and puts a deploy and a detach under one key in one run. Tests to read against it: `an_edited_history_deployment_survives_a_prune_after_history_is_switched_off`, its `by-source` twin, `history_off_reshape_applies_after_skip_and_retires_the_persisted_overlay`. It decides whether the early return under force in `add_history_retirement_conflicts` stays, which is the open point of step S4 in `docs/data-model-study.md`.

F-E, the lifetime of an ejection entry. An eject at a foreign-content conflict writes an entry for a path phora does not own; O9's lifetime rule runs only when a prune forgets a record, so such an entry is never judged. Three treatments:

| | Treatment | Ends the entry | Cost |
|---|---|---|---|
| a | no eject at a foreign-content prompt | never written | the prompt loses the standing skip; the conflict is reported on every run |
| b | standing until `uneject`, with a way to list entries | `uneject` | a source removed and re-added, another repository under the same identity, or a target added back under the same name deploys everything but the artifacts an entry covers, which are reported `unchanged` |
| c | the entry lives while a record or a desired artifact of its target and source is covered by it | the first successful sync after the binding stops emitting it | a check of every entry on every sync, reading each target's records after apply and the target directories of the state root |

Under c an entry is judged only when its binding was checked in the run or is absent from the config. Output: after an unbind, `rm` or source removal the entry is gone, and a re-added source reports `skipping foreign content` where it reported `unchanged`; `meta.toml` is rewritten by a plain sync. It reverses F7 as implemented ("an entry without a record is untouched").

F-T, links without `link_target`, under a copy source and on removal (N14). The row is proven when the link reaches the place the source's local path gives; otherwise, and where the source has left the config, it is unproven, which is already a conflict. On such a row a non-interactive run keeps the link until `--force`, an untouched link of a removed source included. It reverses F1 as implemented ("under a copy source any symlink does") and the README's link → copy promise for those rows. How many such rows exist is unknown.

F-S, the sweep scans the directory each staging base is in (N2). Cost: one look for `.phora-stage` per distinct destination parent per sync.

### Per-leaf write for copied directories

The case for it: the swap of a copied directory is two renames with the destination absent in between, with crash windows the sweep does not cover (N1, N2), and it is what deletes unlisted entries on update. It would also let a collapsed copy directory deploy around an ejected leaf and stop a shape flip rewriting unchanged files.

A design has to answer what the drafted form could not:

- a new upstream leaf meeting a user's unlisted file of the same name (Git refuses; phora does not know the desired manifest at observation);
- a directory in the way of a leaf and the reverse, which needs deletes before writes;
- a rename into `dst/sub/leaf` that follows a symlink at `dst/sub`: the write guard covers ancestors of the root, and only for a composed binding (N21);
- an executable-bit change on a leaf: the per-file manifest holds no mode, so a local change of mode is never a modification and `--force` does not restore it; only the artifact digest changes with the bit;
- recovery: rolling forward overwrites a file edited after the crash, cannot finish the stale delete once the old manifest is replaced, and needs the prior record's key, which the journal entry does not hold;
- an older binary reading such an entry discards the staging and leaves a half-written root under the old record;
- a leaf that cannot be written without a crash, which leaves old and new leaves and has no outcome value;
- a rename onto a case twin, which keeps the old spelling;
- copy directory → link, and a history root, which still swap the root.

It reverses "atomic swap so partial installs are never visible" and "It replaces directories rather than patching files in-place" for copied directories, and changes the journal.

Without it, `sync --force` on a collapsed copy directory deletes the user's files in it, and every pin move rewrites unchanged files. `collapse = false` is the existing remedy for the first, at about fifteen times the per-leaf cost, and within bounds (executed): no flag deletes an unlisted file beside the leaves, while `sync --force` still destroys unlisted content where a desired path collides with it (a user's file at the path of a new upstream leaf, a user's file inside a directory that upstream turned into a file, a directory the user put in a leaf's place), and the shape has two defects of its own (N20, N21).

### A record key that does not depend on the shape

| Form | Verdict | Reason |
|---|---|---|
| one record per leaf, always | no | fifteen times the per-leaf cost on a no-op sync, nine times on a first sync; a collapsed link has no leaves, so the key still changes in link mode |
| one record per collapse root, shape in the value | no | the collapse root moves with no config edit |
| declared moves | no | a flip has no user edit to declare |
| one record per root the config selects, leaves and shape in the value | not designed | it would address the orphan records after a flip, the sibling-shape lookup and the `eject … is not managed` mismatch between shapes. It changes which record files exist, and the three roles of the artifact name have to be separated first |

### The case fold, by site

- Adoption, and the orphan observation's twin test: confirmed by device and inode (F-C). On a case-sensitive volume two such files are two entries.
- Between two desired destinations (`reject_cross_binding_dups`, `Placement::overlaps`) and in confinement: the fold stays on every volume. These sites refuse or confine; none joins a record to a file. The refusal of `a.md` beside `A.md` is also what keeps two live keys of one target from sharing one record file on a folding state volume; target names and binding identities that differ by case are not refused and do share record files there (N12). Making it depend on the volume hands the projection a file-system fact (INV-1).

### As implemented

L1, L2, L3 and L11 are in, pinned in `tests/ownership_proof.rs`. Where the code differs from the rules above:

- F-A. The executor rows also run for a history deployment, which loses its Git metadata with its record; its observation is unchanged, so a file added to a checkout is still a conflict, and of its empty directories the sweep takes the ones Git left for a submodule, which the mirror names (all of them once the mirror is gone). A leaf kept by row 1 or row 5 is reported through the existing `kept directory` warning for the directory that stays, not by a line per leaf. A directory behind a symlink that replaced a deployed one is never swept. Row 2 is judged before row 1. A record whose path is already absent is forgotten without a `removed` line for link and history records too (N4). `sync --force` and a `d` answer count as the confirmation; a mismatch without either is row 6.
- F-B. A record with directory stamps (written since v0.2.0) names all it staged: any other entry is a change. A record without stamps gains one rule only, a symlink where a listed directory was. The comparison against sibling-shape records applies the same rule. So does the comparison of a history deployment, with `.git` exempt. A checkout holds an empty directory per submodule that its stamps do not name, so for a directory holding nothing the mirror is asked which are Git's; the others are a change. Whether something is at a destination is read without following a link on the desired side as well, so a dangling symlink where a copy is to be deployed is foreign content (N11); a dangling link phora deployed still reads as missing.
- F-P. The hash also decides the sibling-shape comparison and the adoption of a retiring record, both of which end in an overwrite.
- F-T. On removal the row is proven when the link resolves inside the source's local path. Once the source has left the config any symlink of such a row is still removed.

Reversed: `prune_keeps_record_when_orphan_path_overlaps_a_live_dest`, now `prune_releases_a_record_whose_path_a_recorded_live_artifact_holds`. Of the five other tests named under F-A, two run a sync and pass unchanged. Three (`prune_keeps_a_foreign_orphan_dir_that_ancestors_a_live_leaf_of_another_binding`, its leaf twin, `prune_keeps_orphan_record_when_its_path_overlaps_a_live_destination`) call `prune_projected`, which is compiled for tests only; they do not run the executor a sync uses.

- N10, from L5. The removal's test for a live destination follows symlinked directories below the deploy roots, on both the retiring and the live path, with every other name compared as spelled. A retiring file a live artifact reaches by another path is released. Case twins stay two places, so the case-only rename is as before and L4 is not presupposed. The other overlap tests are still lexical.
- N23, from L24. A desired artifact whose destination holds an ejected record of another binding or target is observed as ejected, and a prune moves the record and the entry to its key.

Still open among the deletions without `--force`: N14 for a source that has left the config. A directory the sweep cannot remove (a read-only parent) is reported as `prune_left_directory` and the run succeeds; no later run removes it.

## Gains

After-values are derived, not run.

| | G1 | G2 | G3 | G5 |
|---|---|---|---|---|
| F-A | executor arms 18 → 19: 5 shared, 5 kept for link records, 6 leaf rows, 3 record cases; observation +2 rules, −1 shortcut | removal-side `--force` deletes of unlisted entries 1 → 0; K3, N8, N11, N16, N17 closed; unrecorded files after a prune closed for two of three executed cases, the third with F-H | = | 0 bytes; 17 output changes; 1 test reversed, 5 to read |
| F-B | one rule widened | N5 closed | = | 0 bytes; 4 output changes; 1 assertion reversed |
| F-P | 0 | N9 closed | = | 0 bytes; a conflict where a same-size edit passed |
| F-C | +2; adoption domains 2 → 3; path equalities 5 → 5 | runs with the file absent 1 → 0; forced delete of an edited file 1 → 0 | upstream case renames needing two runs 1 → 0 | 0 bytes; 2 output changes |
| F-O | path joins 3 → 1 lookup | misses through a symlinked directory, not counted | = | 0 bytes; 1 outcome change |
| F-L | 0 | = | failing edits 1 → 0 | one lock value; exit 1 → 0; a README line |
| F-K5 | attribute joined on for liveness 2 → 1 | false orphan reports 2 of 2 → 0 | a source rename stops misreporting | 0 bytes; 3 outputs |
| F-H | +1 observation rule; one root delete becomes F-A | N3 closed in flat; `by-source` with a residue | history on → off needing `--force` 1 → 0 | 0 bytes; 2 output changes |
| F-E c | lifetime rules 1 → 1, precondition removed | = | = | 0 bytes of format; `meta.toml` rewritten by plain sync; 3 output changes |
| F-T | +1 arm | replaced user links on old rows 1 → 0 | link → copy needs confirmation on those rows | 0 bytes; 1 output change |
| F-S | 0 | staging left in the target by a kill: swept | = | 0 bytes |

- G1, net: F-A +1, F-C +2, F-H +1, F-T +1, the refusal of L21 +1. The count rises by about six. The removal group's 21 rules and the ownership group's 49 were not recounted.
- G2, deletions and overwrites without proof and without `--force`, eight: N5 (F-B), N8 and N11 (F-A), N9 (F-P), N10 (F-O), N14 (F-T), N15 (F-A, F-B) close. N23 stays open.
- G2, worse after F-A: a record stays, listed as an orphan on every run, while the live artifact above it is ejected or in conflict. Two disk states are treated differently by side until the write path changes: a user file inside a collapsed copy directory, and an absent leaf, are a conflict on update and nothing on removal.
- G4: entries nothing ends 1 → 0 under F-E c; matchers and end states unchanged.
- G6: F-A compares retiring records under a live path, with an `lstat` per component per listed leaf; F-C costs two `lstat` per case twin and one record read per `remove_artifact`; F-E c reads each target's records after apply; F-O lowers full registry reads. Calls per sync are not counted for any of them.
- INV-1 and INV-8: the projection is untouched by every fix. All added reads are in observation, in apply or in the store.

## Costs

- The rule count rises.
- No fix has been run. Each rests on rules applied to executed or read states.
- Of 84 statements about today's behaviour that were checked by execution after being read from the code or generalised from one run, 41 held as written, 39 were narrower or wider, 2 were false and 2 could not be judged. The text above carries the executed form. The after-values of the fixes are still derived.
- Order: commit the pending work; pin the executed rows of this study as tests before a fix reverses one; correct the ownership study; then F-L, F-K5, F-E, F-T, F-S, F-P and the refusal of L21 as single changes; F-C as one; F-A with F-B; F-H after F-A; F-O after F-C is executed.
- Left as they are: the deploy half of the `--force` loss, the rewrite on a pin move, the shape-dependent key and the sibling-shape lookup, N1 and N7, and the defects L22–L25 hand to issues.
- Named residues:
  - F-A: a retiring directory with one ejected leaf is forgotten whole, and its other files stay with no record (O10's accepted case);
  - F-A: under `--force` a missed overlap deletes a live artifact's leaf with a local edit in it; today's root delete loses the same and more. F-O narrows it;
  - F-A: symlinks deployed by records older than v0.2.0 are not listed and stay after the removal;
  - F-E c: an entry written at a foreign-content conflict keeps the artifact undeployed after the user removes the foreign file, until `uneject` or until the binding stops emitting it; no command shows an entry without a record. An entry of a composed target (`<instance>%<target>`, the target a transitive dependency offers) is judged as on a plain target and takes the same rule; its `uneject` needs the transitive source bound;
  - F-H, `by-source`: checkout files the retirement could not remove end with no record.

## Positioning

Every part is a published mechanism: Portage's unmerge loop with Git's refusal below a non-directory component (F-A), the key compared from inside the file (Cargo's index, cacache), fold plus stat confirmation and write-then-skip-delete (Git, Portage), liveness by key (Terraform, Cargo, Go), an entry that lives while its owners do (Kubernetes owner references). Three conditions were not found in one tool and are applications, not inventions: a retiring record kept whole while the live claimant of its leaves has no record, a release entry that lives while a record or a desired artifact matches it, and the adoption of a case twin inside one owner.

Considered and set aside:

- A record shrunk to the leaves that were not deleted (dpkg, Flux). The shrunk manifest no longer matches the record's digest and stamps, and a whole record converges the same once an absent leaf is no change.
- A decision per leaf at the prompt. Several prompts per artifact.
- Delete before write for the case-only rename. It reverses phora's order of deploy before removal and the gate that skips removals after a failed deploy.
- Retiring a history checkout before the deploy below it. A failed deploy then leaves the path empty.
- An encoding of capitals in record file names. It renames every record file with a capital letter.
- Declaring a copied directory exclusive (`exact_`, `purge`). No request for it; it would turn the `--force` loss into a declared behaviour.

## Decisions

Removal:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L1 | F-A, per-leaf removal for copy records (O16) | G2 | take, with the six rows and the record table as written | three one-site changes (K3 falling through to the existing leaf rule, N6 as a condition in that arm, N4 as a message), which leave the root delete under `--force` and N8; a shrunk record; a decision per leaf |
| L2 | F-B, report every entry the swap would delete | G2 | take, in the step of L1 or after it | leaving N5; taking it before L1, which changes one prune outcome twice |
| L3 | F-P, content proof before a deletion or an overwrite | G2 | take | stat only; hashing on every run |

Identity:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L4 | F-C, the case-only rename | G2, G3 | take the three rules together | delete before write; leaving it at two runs, with the forced delete of an edited file |
| L5 | F-O, the lookup for the overlap tests (O13) | G1, G2, G6 | take after L4 has been executed, with the calls per sync counted in its scope. It closes N10, a deletion without `--force` | before L4, which leaves a file without a record; dropping it |
| L6 | The fold between two desired destinations | G5 | keep it on every volume | a volume-dependent check: a file-system fact in the projection, and two live keys in one record file |

Defects:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L7 | F-L, copy → link | G3 | take; under `--locked` and `--frozen` the switch does what a link source does today | rejecting a ref beside `deploy = "link"`, which leaves the no-ref case failing |
| L8 | F-K5, liveness by the key | G1, G3 | take, with `source rm` scoped by identities | refreshing the stored name on a no-op run and keeping two attributes |
| L9 | F-H, history on → off | G2, G3 | take after L1; accept the `by-source` residue | retiring before the deploy; holding the desired artifact back until the checkout is retired |
| L10 | F-E, lifetime of an ejection entry | G4 | treatment c | a; b |
| L11 | F-T, links without `link_target` | G2 | take, for the deploy and for the removal | replacing or removing any symlink on those rows |
| L12 | F-S, the sweep location (N2) | G5 | take | leaving staging in the target after a kill |

Structure (O18):

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L13 | Per-leaf write for copied directories | G2, G1 | not now. `collapse = false` protects user files beside the leaves and nothing at a colliding path; document it as that once N20 is fixed. Revisit when L1 and L2 are in and the remaining loss is `sync --force` alone | commissioning it now, with nine unanswered items, a journal change and two reversed rulings |
| L14 | A record key per config-selected root | G1, G3 | not now. Revisit after L1 and L5, when what a flip still costs is known | commissioning a design whose first step is separating three roles of the artifact name |
| L15 | An ejected leaf inside a desired collapsed directory | G4 | keep the unit released, as O10 accepted; L1 keeps the leaf records | keeping the binding per-leaf while an entry lies inside it, which gives the projection a registry input; waiting for L13 |

Outside the goals, found on the way:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L16 | N7, a symlinked target root on prune | G2 | its own scope: the prune acts where the deploy wrote. It touches the confinement ruling of `0a3eec9` | refusing deploys through a symlinked root, which breaks targets that work today |
| L17 | N1, recovery of an interrupted directory swap | — | an issue: for a directory destination, recovery compares the destination with the entry's manifest and commits the record when they match | rolling forward on "staging gone, destination and backup present", which also arises without a finished swap; removing the entry on the failed-backup path alone |

Found by execution:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L21 | N12, names that fold to one record path | G2, G3 | refuse target names, and binding identities within a target, that differ only by case, as two such destinations are refused today; the rename cases go with L4 | an encoding of capitals in record file names; leaving two targets on one set of records |
| L22 | Edits that fail or are not applied: N13, N18, N19, N20 | G3 | one issue each; N20 before `collapse = false` is documented as a remedy (L13) | folding them into the fixes above, none of which reaches them |
| L23 | N21, a per-leaf deploy through a user symlink below the target root | G2 | with L16: one scope for what a symlinked directory inside a target means for deploy and for prune | refusing in one of the two and not the other, which is today's state |
| L24 | Ejection: N22 and N23 | G4, G2 | an issue: `eject` stores the key of the record it found, `uneject` reports a name that matches nothing, and adoption does not take a record an entry covers. L4's second rule ends the fold half of N22 | leaving an entry that covers nothing beside a success message |
| L25 | N25, N27, N28 | G5 | N25 an issue of its own (what `--locked` promises for a link source; the ref named `link`; `rebuild-registry` over copies); N27 with the message changes of L1; N28 with L12 and L17 | — |

Frame:

| # | Decision | Goals | Recommendation | Rejected |
|---|---|---|---|---|
| L18 | Confirm G1–G6 (O19), with two measures added: files on disk no record names (G2), and time per call where calls per sync cannot be counted (G6) | all | confirm; record the result as "no design in which deploy, compare and remove act on one unit" | counting rules per principle |
| L19 | Order and form (O20) | G5 | the order under Costs, one scope per fix; the reproducers of the executed rows become the pinning tests. Of the first study's steps, S1 before L4 and L8, which both make the key the compared value; S2–S4 after this round; S5 after L1 | one combined scope; refactoring ahead of the loss fixes |
| L20 | The two earlier studies (O21) | G5 | correct `docs/ownership-study.md` by the table above. Amend `docs/data-model-study.md` as listed below | leaving them as written |

Amendments to `docs/data-model-study.md` under L20:

- D3 and D5 are overtaken: the first by the ownership study, the second by F1, O10 and O11.
- S0 is done end to end in `tests/ownership_proof.rs` and not in the reconcile contract. Its table of link cases is replaced. Still unpinned: a retirement observed as missing or ejected, a retirement under force with a shared key, the two eject paths.
- S1 and S2b stand as written.
- Premises to restate: S2a (`provenance` is a thirteenth shape field), S3 (`Unproven` exists; `Replaced` and `Repointed` are produced on the desired side), S4 (the key coincidence is reachable without `--force`, so by that study's own condition the early return stays and one policy read remains, unless L9 removes it), S5 (adoption hands a desired entry an edited record of another key; restated after L1).
- D1, D2, D4, D6–D13 stay open; D2's result is repeated here.
- Statements to replace: "`Replaced` and `Repointed` only on orphans"; the prefix and exact ejection matchers; "`prune.rs` 116 → 1086"; "No test constructs `ManagedCondition::Replaced`, `Repointed`"; "Four families are not compared"; twelve shape fields.
- Its counts (118 observation states, 4096 record shapes, 21 removal rules, 96 → 94) are recounted before S1–S5 are scored again.
- Its open questions: the key coincidence and eject on a removal conflict are answered; the comparison of a desired artifact under a stale record is answered in part; the meaning of a `linked` and `history` row, the shapes in real registries and outside users of `pub mod model` stay open.

## Open questions

- Two live keys that fold to one record file name on a folding state volume (N12). A put of one replaces the other; a file-name encoding repairs it, and so does refusing the names.
- A change of Unicode normalisation in a name, which every APFS volume treats as one entry: whether the fold of F-C covers it.
- A rename or removal in a link source whose deployed link the user changed: exit 1 on every run (N13).
- The exit status and the remaining removal rows after a failed delete under F-A.
- The first deploy interrupted between swap and journal mark: the new tree stays with no record, and the next sync drops the journal entry and reports foreign content until `--force` (the state was built by hand; no kill reached it). Content equal to what would be deployed is never adopted.
- A same-size edit within the staging second, for `list` and a no-op `sync`: Git's rule for a racy timestamp hashes a file whose mtime is not older than its record.
- A dangling symlink at an ancestor of a destination makes every sync exit 1.
- Calls per sync for F-A, F-C, F-E and F-O.
- A ref on a link source. `branch`, `tag` or `rev` is accepted without validation and has no effect on what is linked; on a binding of a link source it is a config error. The ref string still takes part in the lock match.

## Sources

Removal and write:

- dpkg: https://github.com/guillemj/dpkg/tree/d840dfd857ba4f70c67933b54502e27200be970d
- rpm: https://github.com/rpm-software-management/rpm/tree/b87011b8945fa7a323a48a3717598b1b28595357
- pacman: https://gitlab.archlinux.org/pacman/pacman/-/tree/a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d
- pip and uv: https://github.com/pypa/pip/tree/0d0a297457c29ebde0dad0341ed66ca36ad7db67, https://github.com/astral-sh/uv/tree/bb710c9be5cf80211b8d19065534bbc437471993
- Portage: https://github.com/gentoo/portage/blob/84908f4dbbb2c0d34f7ce1bc5b28bfbe3c1d7124/lib/portage/dbapi/vartree.py
- Git: https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/unpack-trees.c, https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/entry.c, https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/symlinks.c
- rsync: https://github.com/RsyncProject/rsync/tree/f8e37d96d71fa3414a5993a8548d05c7ba61a8dc
- GNU Stow: https://github.com/aspiers/stow/tree/891c187b73d4654ec9800647af06f0cfd880e2fe, https://github.com/aspiers/stow/issues/139
- Homebrew: https://github.com/Homebrew/brew/tree/c9cb86472b7afa10635f1e2373ad5b1a83cfaa2c
- Nix profiles, OSTree, Home Manager: https://github.com/NixOS/nix/blob/9938140bbb9d6f7814220eaee4cfa0a0a9526d46/doc/manual/source/package-management/profiles.md, https://github.com/ostreedev/ostree/blob/91a4ea846860b8c9719b4e1d634ff068614496c9/docs/atomic-upgrades.md, https://github.com/nix-community/home-manager/blob/24e60be4c1e46ad242ef55631be1eabcb5f4065e/modules/files.nix
- chezmoi, dotbot, dotter: https://github.com/twpayne/chezmoi/tree/0864980dd77b5f2fbe510c716be7df39a9977c96, https://github.com/anishathalye/dotbot/blob/ad9511e9996defd7e011f643d734568b0cfccd58/README.md, https://github.com/SuperCuber/dotter/blob/4088807538050755235014f85f7a9ed0278c6617/src/deploy.rs
- Helm, Flux, cli-utils: https://github.com/helm/helm/blob/726597fae99d1400d383b3be8be0e09134d425a1/pkg/action/uninstall.go, https://github.com/fluxcd/kustomize-controller/blob/9ed68b7924143d7c3cdcfc1d37950b47eb8649c2/internal/controller/kustomization_controller.go, https://github.com/kubernetes-sigs/cli-utils/blob/b361c626e21a552d96e8e9e99ff2f5c672c3ceb5/pkg/apply/task/inv_set_task.go
- Puppet, Salt: https://github.com/puppetlabs/puppet/blob/e227c27540975c25aa22d533a52424a9d2fc886a/lib/puppet/type/file.rb, https://github.com/saltstack/salt/blob/e47a6ed4b519e251a6405e7689c8376fb47e906d/salt/states/file.py
- SQLite write-ahead log: https://www.sqlite.org/wal.html

Case and identity:

- Git: https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/name-hash.c, https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/setup.c, https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/Documentation/config/core.adoc, https://public-inbox.org/git/CAE+yK_m_bPt2pS6MQOrpvVDuLAJf8NFxYOgM8i98tU6-gLcTDw@mail.gmail.com/
- Mercurial: https://foss.heptapod.net/mercurial/mercurial-devel/-/blob/6.9/mercurial/merge.py, https://foss.heptapod.net/mercurial/mercurial-devel/-/blob/6.9/mercurial/util.py, https://foss.heptapod.net/mercurial/mercurial-devel/-/blob/6.9/mercurial/store.py
- Portage case handling: https://github.com/gentoo/portage/blob/84908f4dbbb2c0d34f7ce1bc5b28bfbe3c1d7124/lib/portage/dbapi/_ContentsCaseSensitivityManager.py
- Syncthing: https://github.com/syncthing/syncthing/blob/470040881583f2a398daff7c6954204c739ae05f/lib/fs/casefs.go
- Unison: https://github.com/bcpierce00/unison/blob/db03512085ca3b36b744fea741be80988631e402/src/case.ml
- Per-directory case sensitivity: https://github.com/torvalds/linux/blob/v6.12/Documentation/admin-guide/ext4.rst, https://github.com/MicrosoftDocs/WSL/blob/526e57752f7241dc7e98f14b1033905e8e675587/WSL/case-sensitivity.md, https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/APFS_Guide/FAQ/FAQ.html
- Basu et al., name collisions from mixing case sensitivities: https://arxiv.org/pdf/2211.16735
- `openat2(2)`, cap-std: https://man7.org/linux/man-pages/man2/openat2.2.html, https://github.com/bytecodealliance/cap-std/blob/21eea9c475958918928160f51a979eab935ec53d/README.md
- Cargo index, cacache: https://github.com/rust-lang/cargo/blob/3aa504d00c1072004342af39811b852710553a5d/src/sources/registry/index/mod.rs, https://github.com/npm/cacache/blob/12f2d6e48e9e344ca90fbcd2d3ce8c4b8b1b40eb/lib/entry-index.js

Keys, modes, renames, releases:

- Git sparse index: https://github.com/git/git/blob/dbf0ae4b031f87a2770f0f1c1d9c7db24354236f/Documentation/technical/sparse-index.adoc
- Remote Execution API: https://github.com/bazelbuild/remote-apis/blob/78a9395b6530ba67127ad349a904b0a992c258f3/build/bazel/remote/execution/v2/remote_execution.proto
- Helm resource matching: https://github.com/helm/helm/blob/726597fae99d1400d383b3be8be0e09134d425a1/pkg/kube/resource.go
- Terraform: https://github.com/hashicorp/web-unified-docs/blob/1797e62fd989045c03ec53954723e54e1fb15450/content/terraform/v1.14.x/docs/cli/commands/state/replace-provider.mdx, https://github.com/hashicorp/web-unified-docs/blob/1797e62fd989045c03ec53954723e54e1fb15450/content/terraform/v1.14.x/docs/language/block/removed.mdx, https://github.com/hashicorp/web-unified-docs/blob/1797e62fd989045c03ec53954723e54e1fb15450/content/terraform/v1.14.x/docs/language/modules/develop/refactoring.mdx
- Cargo, Go, npm, Nix: https://github.com/rust-lang/cargo/blob/3aa504d00c1072004342af39811b852710553a5d/doc/book/src/reference/specifying-dependencies.md, https://github.com/golang/website/blob/d3526db388ccbd52828fc8d460c6eb7d70c995c1/_content/ref/mod.md, https://github.com/npm/cli/blob/6233734922ff4b9877212ced0b611edaf422efed/docs/lib/content/commands/npm-install.md, https://github.com/NixOS/nix/blob/9938140bbb9d6f7814220eaee4cfa0a0a9526d46/src/nix/flake.md
- chezmoi modes and ignore: https://github.com/twpayne/chezmoi/blob/0864980dd77b5f2fbe510c716be7df39a9977c96/internal/chezmoi/sourcestate.go, https://github.com/twpayne/chezmoi/blob/0864980dd77b5f2fbe510c716be7df39a9977c96/assets/chezmoi.io/docs/reference/special-files/chezmoiignore.md
- dpkg diversions and selections: https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/man/dpkg-divert.pod, https://github.com/guillemj/dpkg/blob/d840dfd857ba4f70c67933b54502e27200be970d/src/main/select.c
- pacman `NoUpgrade`, `NoExtract`: https://gitlab.archlinux.org/pacman/pacman/-/blob/a6f7467d8c7c4d7e9cc846884e74c0ab7215c48d/doc/pacman.conf.5.asciidoc
- Kubernetes garbage collection: https://kubernetes.io/docs/concepts/architecture/garbage-collection/
