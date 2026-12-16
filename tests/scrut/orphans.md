---
shell: tests/scrut/fixture
---

# Phora Orphan Visibility and Physical Prune

CLIFF-ORPHANS-002. When a target is removed from config while its artifacts are
still deployed (`target rm --force`), its registry records become *orphans*: no
config target resolves them. This suite pins the recovery path — orphans stay
visible via `phora list --orphans` (with the on-disk path reconstructed from the
persisted deploy root), plain `phora sync` warns that orphans exist, and
`phora sync --prune` physically removes the orphaned files before dropping the
records.

## Setup

The source `src-proj` is a git repository with an `editor` subtree, a `lint`
subtree and a loose root file.

```scrut
$ mkdir -p src-proj/editor/lua src-proj/lint target-home && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && echo 'loose root file' > src-proj/README.md && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

One source `dotfiles`, including `editor` and `lint`, is bound to one target `home`.

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> include = ["editor", "lint"]
> 
> [targets.home]
> path = "$PWD/target-home"
> sources = ["dotfiles"]
> layout = "flat"
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  2 added
    + editor
    + lint

✓ Synced 1 target · 2 added · * (glob)
```

Both artifacts deploy to the `home` target and read clean.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```

## Forced target rm strands the deployed records as orphans

`target rm --force` removes the `home` target block even though its artifacts
are still deployed.

```scrut
$ phora target rm --force home 2>&1
Removed target 'home'
```

Config-driven `phora list` can no longer see the deployment — the cliff this
task closes.

```scrut
$ phora list 2>&1
No targets configured.
```

## list --orphans surfaces the stranded records with on-disk paths

Registry-driven `phora list --orphans` reports each orphaned record with its
on-disk path, reconstructed from the deploy root that was persisted on the
record at deploy time.

```scrut
$ phora list --orphans 2>&1
orphaned records:
  dotfiles/editor  */target-home/editor  [was home]  no longer in config (glob)
  dotfiles/lint  */target-home/lint  [was home]  no longer in config (glob)
```

## Plain sync warns that orphan records exist

A plain `phora sync` prints a one-line notice whenever orphan records are
present. The merged stream also pins chronology: moving warning rendering after
the completion line reverses these exact lines and fails this assertion.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  cached * (glob)

Warnings
  ! source `dotfiles` is bound by no target or build
  ! 2 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove

✓ Up to date · no targets · * (glob)
```

The orphaned files are still on disk before pruning.

```scrut
$ ls target-home
editor
lint
```

## sync --prune removes orphaned files, then their records

```scrut
$ phora sync --prune 2>&1 | tail -n 1
✓ Synced · 2 removed · * (glob)
```

The orphaned files are physically gone.

```scrut
$ ls target-home
```

Their registry records are dropped too.

```scrut
$ phora where 2>&1
No deployed artifacts yet.
Run `phora sync` to deploy, or `phora preview` to see the plan.
```

## After prune, list --orphans is an empty, clean exit

With every orphan cleared, `phora list --orphans` exits 0 with no orphan rows.

```scrut
$ phora list --orphans 2>&1
No orphaned records.
```

## A restructured target adopts the orphans it lands on

Folding per-program targets into one target keeps the destinations but changes
every record key. Sync adopts a destination whose content still matches the
orphaned record: the new target owns it without `--force`, the orphan record is
released, and the deployed files stay in place. Linked sources keep their link.

A plain directory `dots` holds a doom config.

```scrut
$ mkdir -p dots/.config/doom && echo hi > dots/.config/doom/init.el
```

First, one target per program: `doom` links from `dots`, `lint` copies from
`src-proj`.

```scrut
$ cat > phora.toml <<'TOML'
> [sources.doom]
> path = "./dots"
> root = ".config/doom"
> deploy = "link"
> 
> [sources.lint]
> path = "./src-proj"
> branch = "main"
> root = "lint"
> 
> [targets.doom]
> path = "restructured/doom"
> sources = ["doom"]
> 
> [targets.lint]
> path = "restructured/lint"
> sources = ["lint"]
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ lint  local ./src-proj @ main  fetched * (glob)
  ✓ doom  local ./dots             cached * (glob)

Targets
  ✓ doom → doom  restructured/doom  1 added
    + init.el
  ✓ lint → lint  restructured/lint  1 added
    + rules.toml

✓ Synced 2 targets · 2 added · * (glob)
```

Then both fold into one `config` target over the same destinations.

```scrut
$ cat > phora.toml <<'TOML'
> [sources.dots]
> path = "./dots"
> root = ".config"
> deploy = "link"
> 
> [sources.proj]
> path = "./src-proj"
> branch = "main"
> 
> [targets.config]
> path = "restructured"
> 
> [targets.config.sources.dots]
> collapse = false
> take = ["doom/"]
> 
> [targets.config.sources.proj]
> collapse = false
> take = ["lint/"]
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ proj    local ./src-proj @ main  fetched * (glob)
  ✓ dots    local ./dots             cached * (glob)

Targets
  ✓ dots → config  restructured  1 updated
    ~ doom/init.el
  ✓ proj → config  restructured  1 updated
    ~ lint/rules.toml

✓ Synced 1 target · 2 updated · * (glob)
```

```scrut
$ phora list 2>&1
config:
  dots/doom/init.el  linked
  proj/lint/rules.toml  ✓ clean
```

```scrut
$ phora list --orphans 2>&1
No orphaned records.
```

The link still points into `dots`, and the copy keeps its content.

```scrut
$ readlink restructured/doom/init.el
*/dots/.config/doom/init.el (glob)
```

```scrut
$ cat restructured/lint/rules.toml
[rules]
```

## A binding moved to another live target is adopted in one prune sync

Moving the lint binding out of the still-configured `config` target into a new
`lint` target rooted at the same directory lands on the same destination.

```scrut
$ cat > phora.toml <<'TOML'
> [sources.dots]
> path = "./dots"
> root = ".config"
> deploy = "link"
> 
> [sources.lint-rules]
> path = "./src-proj"
> branch = "main"
> root = "lint"
> 
> [targets.config]
> path = "restructured"
> 
> [targets.config.sources.dots]
> collapse = false
> take = ["doom/"]
> 
> [targets.lint]
> path = "restructured/lint"
> sources = ["lint-rules"]
> TOML
```

The new owner adopts the clean copy instead of skipping it as foreign, and
`--prune` releases the old record without deleting the file.

```scrut
$ phora sync --prune 2>&1
phora sync  * (glob)

Sources
  ✓ lint-rules  local ./src-proj @ main  fetched * (glob)
  ✓ dots        local ./dots             cached * (glob)

Targets
  ✓ dots → config      restructured       up to date
  ✓ lint-rules → lint  restructured/lint  1 updated
    ~ rules.toml

✓ Synced 2 targets · 1 updated · 1 unchanged · * (glob)
```

```scrut
$ phora list 2>&1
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
$ mkdir deselect && cd deselect
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.proj]
> path = "../src-proj"
> branch = "main"
> include = ["editor", "lint", "README.md"]
> 
> [targets.t]
> path = "out"
> layout = "flat"
> 
> [targets.t.sources.proj]
> collapse = false
> take = [{ "README.md" = "README.tmpl.md" }, "lint/rules.toml", "editor/"]
> TOML
```

```scrut
$ phora sync 2>&1 | tail -n 1
✓ Synced 1 target · 4 added · * (glob)
```

Changing the rename destination deploys the new name. Plain sync keeps the old
file and warns about it.

```scrut
$ sed -i.bak 's/README.tmpl.md/NOTES.md/' phora.toml
```

```scrut
$ phora sync 2>&1
phora sync  */deselect (glob)

Sources
  ✓ proj  local ../src-proj @ main  cached * (glob)

Targets
  ✓ proj → t  out  1 added
    + NOTES.md

Warnings
  ! 1 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove

✓ Synced 1 target · 1 added · 3 unchanged · * (glob)
```

```scrut
$ cat out/README.tmpl.md
loose root file
```

```scrut
$ phora list --orphans 2>&1
orphaned records:
  proj/README.tmpl.md  out/README.tmpl.md  [was t]  no longer selected
```

A narrowed `take` and a narrowed `include` deselect leaves the same way.

```scrut
$ sed -i.bak -e 's/, "lint\/rules.toml"//' -e 's/"editor", "lint", /"lint", /' phora.toml
```

```scrut
$ phora sync 2>&1 | grep orphaned
  ! 4 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove
```

```scrut
$ phora list --orphans 2>&1
orphaned records:
  proj/README.tmpl.md  out/README.tmpl.md  [was t]  no longer selected
  proj/editor/init.lua  out/editor/init.lua  [was t]  no longer selected
  proj/editor/lua/opts.lua  out/editor/lua/opts.lua  [was t]  no longer selected
  proj/lint/rules.toml  out/lint/rules.toml  [was t]  no longer selected
```

A record of a removed target lists beside them with its own reason. The project
gains a `gone` target, syncs it, then drops it by force.

```scrut
$ printf '\n[targets.gone]\npath = "gone"\nsources = ["proj"]\n' >> phora.toml && phora sync >/dev/null 2>&1 && phora target rm --force gone
Removed target 'gone'
```

```scrut
$ phora list --orphans 2>&1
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
$ echo edited >> out/lint/rules.toml
```

```scrut
$ phora sync --prune 2>&1 | grep -E 'orphaned|keeping'
  ! keeping proj:lint/rules.toml (no longer selected) at out/lint/rules.toml: it was modified locally
  ! 1 orphaned record(s) left in place by this prune — run `phora list --orphans` to inspect
```

```scrut
$ phora list --orphans 2>&1
orphaned records:
  proj/lint/rules.toml  out/lint/rules.toml  [was t]  no longer selected
```

A forced prune removes it, and its own output carries no orphan warning.

```scrut
$ phora sync --prune --force 2>&1 | grep -c orphaned
0
[1]
```

```scrut
$ test -e out/lint/rules.toml || test -e out/README.tmpl.md || echo old-files-removed
old-files-removed
```

The next listing is empty.

```scrut
$ phora list --orphans 2>&1
No orphaned records.
```
