# Phora Orphan Visibility and Physical Prune

CLIFF-ORPHANS-002. When a target is removed from config while its artifacts are
still deployed (`target rm --force`), its registry records become *orphans*: no
config target resolves them. This suite pins the recovery path — orphans stay
visible via `phora list --orphans` (with the on-disk path reconstructed from the
persisted deploy root), plain `phora sync` warns that orphans exist, and
`phora sync --prune` physically removes the orphaned files before dropping the
records.

The suite is hermetic: `isolate_state` redirects `HOME` and the XDG cache/state
roots into scrut's per-document tempdir. It bootstraps from `seed_config` — one
source `dotfiles` (including `editor` and `lint`) bound to one target `home` —
then syncs. Output is piped through `normalize`, which collapses the tempdir
prefix to `<ROOT>`.

## Setup

Source the helpers, isolate state, seed the config, and project it.

```scrut
$ source "$TESTDIR"/_setup.sh && isolate_state && seed_config "$(make_git_source proj)" >/dev/null && phora sync 2>&1 | normalize
phora sync  ~

Sources
  ✓ dotfiles  local <ROOT>/src-proj @ main  fetched <T>

Targets
  ✓ dotfiles → home  target-home  2 added
    + editor
    + lint

✓ Synced 1 target · 2 added · <T>
```

Both artifacts deploy to the `home` target and read clean.

```scrut
$ phora list 2>&1 | normalize
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```

## Forced target rm strands the deployed records as orphans

`target rm --force` removes the `home` target block even though its artifacts
are still deployed.

```scrut
$ phora target rm --force home 2>&1 | normalize
Removed target 'home'
```

Config-driven `phora list` can no longer see the deployment — the cliff this
task closes.

```scrut
$ phora list 2>&1 | normalize
No targets configured.
```

## list --orphans surfaces the stranded records with on-disk paths

Registry-driven `phora list --orphans` reports each orphaned record.

```scrut
$ phora list --orphans 2>&1 | normalize | grep -q 'dotfiles/editor' && echo found-editor-orphan
found-editor-orphan
```

```scrut
$ phora list --orphans 2>&1 | normalize | grep -q 'dotfiles/lint' && echo found-lint-orphan
found-lint-orphan
```

Each orphan carries its on-disk path, reconstructed from the deploy root that
was persisted on the record at deploy time.

```scrut
$ phora list --orphans 2>&1 | normalize | grep -q 'target-home/editor' && echo editor-path-shown
editor-path-shown
```

```scrut
$ phora list --orphans 2>&1 | normalize | grep -q 'target-home/lint' && echo lint-path-shown
lint-path-shown
```

## Plain sync warns that orphan records exist

A plain `phora sync` prints a one-line notice whenever orphan records are
present.

```scrut
$ phora sync 2>&1 | normalize | grep -qi 'orphan' && echo orphan-notice
orphan-notice
```

The unfiltered merged stream also pins chronology: moving warning rendering
after the completion line reverses these exact lines and fails this assertion.

```scrut
$ phora sync 2>&1 | normalize
phora sync  ~

Sources
  ✓ dotfiles  local <ROOT>/src-proj @ main  cached <T>

Warnings
  ! source `dotfiles` is bound by no target or build
  ! 2 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove

✓ Up to date · no targets · <T>
```

The orphaned files are still on disk before pruning.

```scrut
$ test -e "$PWD/target-home/editor" && echo editor-present
editor-present
```

```scrut
$ test -e "$PWD/target-home/lint" && echo lint-present
lint-present
```

## sync --prune removes orphaned files, then their records

```scrut
$ phora sync --prune 2>&1 | normalize | tail -n 1
✓ Synced · 2 removed · <T>
```

The orphaned files are physically gone.

```scrut
$ test -e "$PWD/target-home/editor" && echo present || echo editor-removed
editor-removed
```

```scrut
$ test -e "$PWD/target-home/lint" && echo present || echo lint-removed
lint-removed
```

Their registry records are dropped too.

```scrut
$ phora where 2>&1 | normalize | head -n 1
No deployed artifacts yet.
```

## After prune, list --orphans is an empty, clean exit

With every orphan cleared, `phora list --orphans` exits 0 with no orphan rows.

```scrut
$ phora list --orphans >/dev/null 2>&1; echo "exit $?"
exit 0
```

## A restructured target adopts the orphans it lands on

Folding per-program targets into one target keeps the destinations but changes
every record key. Sync adopts a destination whose content still matches the
orphaned record: the new target owns it without `--force`, the orphan record is
released, and the deployed files stay in place. Linked sources keep their link.

```scrut
$ mkdir -p dots/.config/doom && echo hi > dots/.config/doom/init.el && printf '[sources.doom]\npath = "./dots"\nroot = ".config/doom"\ndeploy = "link"\n\n[sources.lint]\npath = "./src-proj"\nbranch = "main"\nroot = "lint"\n\n[targets.doom]\npath = "restructured/doom"\nsources = ["doom"]\n\n[targets.lint]\npath = "restructured/lint"\nsources = ["lint"]\n' > phora.toml && phora sync 2>&1 | normalize
phora sync  ~

Sources
  ✓ lint  local ./src-proj @ main  fetched <T>
  ✓ doom  local ./dots             cached <T>

Targets
  ✓ doom → doom  restructured/doom  1 added
    + init.el
  ✓ lint → lint  restructured/lint  1 added
    + rules.toml

✓ Synced 2 targets · 2 added · <T>
```

```scrut
$ printf '[sources.dots]\npath = "./dots"\nroot = ".config"\ndeploy = "link"\n\n[sources.proj]\npath = "./src-proj"\nbranch = "main"\n\n[targets.config]\npath = "restructured"\n\n[targets.config.sources.dots]\ncollapse = false\ntake = ["doom/"]\n\n[targets.config.sources.proj]\ncollapse = false\ntake = ["lint/"]\n' > phora.toml && phora sync 2>&1 | normalize
phora sync  ~

Sources
  ✓ proj    local ./src-proj @ main  fetched <T>
  ✓ dots    local ./dots             cached <T>

Targets
  ✓ dots → config  restructured  1 updated
    ~ doom/init.el
  ✓ proj → config  restructured  1 updated
    ~ lint/rules.toml

✓ Synced 1 target · 2 updated · <T>
```

```scrut
$ phora list 2>&1 | normalize
config:
  dots/doom/init.el  linked
  proj/lint/rules.toml  ✓ clean
```

```scrut
$ phora list --orphans 2>&1 | normalize
No orphaned records.
```

```scrut
$ readlink restructured/doom/init.el | normalize && cat restructured/lint/rules.toml
<ROOT>/dots/.config/doom/init.el
[rules]
```

## A binding moved to another live target is adopted in one prune sync

Moving the lint binding out of the still-configured `config` target into a new
`lint` target rooted at the same directory lands on the same destination. The
new owner adopts the clean copy instead of skipping it as foreign, and
`--prune` releases the old record without deleting the file.

```scrut
$ printf '[sources.dots]\npath = "./dots"\nroot = ".config"\ndeploy = "link"\n\n[sources.lint-rules]\npath = "./src-proj"\nbranch = "main"\nroot = "lint"\n\n[targets.config]\npath = "restructured"\n\n[targets.config.sources.dots]\ncollapse = false\ntake = ["doom/"]\n\n[targets.lint]\npath = "restructured/lint"\nsources = ["lint-rules"]\n' > phora.toml && phora sync --prune 2>&1 | normalize
phora sync  ~

Sources
  ✓ lint-rules  local ./src-proj @ main  fetched <T>
  ✓ dots        local ./dots             cached <T>

Targets
  ✓ dots → config      restructured       up to date
  ✓ lint-rules → lint  restructured/lint  1 updated
    ~ rules.toml

✓ Synced 2 targets · 1 updated · 1 unchanged · <T>
```

```scrut
$ phora list 2>&1 | normalize
config:
  dots/doom/init.el  linked
lint:
  lint-rules/rules.toml  ✓ clean
```

```scrut
$ cat restructured/lint/rules.toml
[rules]
```

## A still-bound source's deselected artifacts are orphans too

A binding that stops emitting an artifact leaves its record behind just like a
removed target does. A fresh project binds `proj` with a `take` rename, a
literal leaf and a directory subtree.

```scrut
$ mkdir -p deselect && cd deselect && printf 'version = 1\n\n[sources.proj]\npath = "../src-proj"\nbranch = "main"\ninclude = ["editor", "lint", "README.md"]\n\n[targets.t]\npath = "out"\nlayout = "flat"\n\n[targets.t.sources.proj]\ncollapse = false\ntake = [{ "README.md" = "README.tmpl.md" }, "lint/rules.toml", "editor/"]\n' > phora.toml && phora sync 2>&1 | normalize | tail -n 1
✓ Synced 1 target · 4 added · <T>
```

Changing the rename destination deploys the new name. Plain sync keeps the old
file and warns about it.

```scrut
$ sed -i.bak 's/README.tmpl.md/NOTES.md/' phora.toml && phora sync 2>&1 | normalize
phora sync  ~/deselect

Sources
  ✓ proj  local ../src-proj @ main  cached <T>

Targets
  ✓ proj → t  out  1 added
    + NOTES.md

Warnings
  ! 1 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove

✓ Synced 1 target · 1 added · 3 unchanged · <T>
```

```scrut
$ test -e out/README.tmpl.md && echo old-file-kept
old-file-kept
```

```scrut
$ phora list --orphans 2>&1 | normalize
orphaned records:
  proj/README.tmpl.md  out/README.tmpl.md  [was t]  no longer selected
```

A narrowed `take` and a narrowed `include` deselect leaves the same way.

```scrut
$ sed -i.bak -e 's/, "lint\/rules.toml"//' -e 's/"editor", "lint", /"lint", /' phora.toml && phora sync 2>&1 | normalize | grep orphaned
  ! 4 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove
```

```scrut
$ phora list --orphans 2>&1 | normalize
orphaned records:
  proj/README.tmpl.md  out/README.tmpl.md  [was t]  no longer selected
  proj/editor/init.lua  out/editor/init.lua  [was t]  no longer selected
  proj/editor/lua/opts.lua  out/editor/lua/opts.lua  [was t]  no longer selected
  proj/lint/rules.toml  out/lint/rules.toml  [was t]  no longer selected
```

A record of a removed target lists beside them with its own reason.

```scrut
$ printf '\n[targets.gone]\npath = "gone"\nsources = ["proj"]\n' >> phora.toml && phora sync >/dev/null 2>&1 && phora target rm --force gone >/dev/null 2>&1 && phora list --orphans 2>&1 | normalize
orphaned records:
  proj/README.md  gone/README.md  [was gone]  no longer in config
  proj/lint  gone/lint  [was gone]  no longer in config
  proj/README.tmpl.md  out/README.tmpl.md  [was t]  no longer selected
  proj/editor/init.lua  out/editor/init.lua  [was t]  no longer selected
  proj/editor/lua/opts.lua  out/editor/lua/opts.lua  [was t]  no longer selected
  proj/lint/rules.toml  out/lint/rules.toml  [was t]  no longer selected
```

A locally modified orphan survives `--prune` as a skipped removal, so the warning
keeps counting it.

```scrut
$ echo edited >> out/lint/rules.toml && phora sync --prune 2>&1 | normalize | grep -E 'orphaned|keeping'
  ! keeping proj:lint/rules.toml (no longer selected) at out/lint/rules.toml: it was modified locally
  ! 1 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove
```

```scrut
$ phora list --orphans 2>&1 | normalize
orphaned records:
  proj/lint/rules.toml  out/lint/rules.toml  [was t]  no longer selected
```

A forced prune removes it, its own output carries no orphan warning, and the
next listing is empty.

```scrut
$ phora sync --prune --force 2>&1 | normalize | grep -c orphaned
0
[1]
```

```scrut
$ test -e out/lint/rules.toml || test -e out/README.tmpl.md || echo old-files-removed
old-files-removed
```

```scrut
$ phora list --orphans 2>&1 | normalize
No orphaned records.
```
