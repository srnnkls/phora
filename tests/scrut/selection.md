---
shell: tests/scrut/fixture
---

# Phora Selection Model

End-to-end acceptance for the redesigned selection model: the source publishes an
*offer* (`include` − `exclude`), and the consumer binding subsets that offer into
deployed artifacts with a `take` table — literal leaves, rename pairs, and a
`take = []` that deploys nothing. It also exercises the model's guard rails: a
rename whose destination escapes the deploy root is rejected, binding-level scope
(`root`/`include`/`exclude`/`map`) is rejected with a redirect, and the two
offline diagnostics commands — `phora explain` and `phora preview` — attribute the
offer/take decision and surface no-match warnings.

The suite's shell pins git's author and committer dates, so the fixture source's
commit (`1baa37ad`) and content digests are byte-stable. Each scenario writes a
`phora.toml` binding source `dotfiles` into a `home` target.

## Setup

The fixture source repo holds an `editor/`, a `lint/`, and a few loose root files.

```scrut
$ mkdir -p src-proj/editor/lua src-proj/lint src-proj/.config && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && echo 'loose root file' > src-proj/README.md && echo '{"k":1}' > src-proj/.config/settings.json && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

## A `take` subset deploys only the named leaves

The source offers its whole tree (no `include`). The consumer binding's `take`
keeps one leaf verbatim and renames another; everything else the offer exposes
stays out. This is the offer-then-subset split: the source decides what is *on
offer*, the binding decides what is *taken*.

```scrut
$ rm -rf target-home "$XDG_STATE_HOME/phora/projects" phora.lock && mkdir target-home && cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = ["editor/init.lua", { "lint/rules.toml" = "lint/local.toml" }]
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  2 added
    + editor/init.lua
    + lint/local.toml

✓ Synced 1 target · 2 added · * (glob)
```

`phora list` shows exactly the two taken leaves as deployed artifacts — the
renamed leaf appears under its destination name.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor/init.lua  ✓ clean
  dotfiles/lint/local.toml  ✓ clean
```

Only the taken files land on disk: `editor/init.lua` kept at identity and
`lint/rules.toml` written to its renamed destination `lint/local.toml`. The
offered-but-not-taken leaf (`editor/lua/opts.lua`) never deploys.

```scrut
$ test -f target-home/editor/init.lua && test -f target-home/lint/local.toml && test ! -e target-home/editor/lua/opts.lua && test ! -e target-home/lint/rules.toml && echo subset
subset
```

## `take = []` deploys nothing

An explicit empty `take` is distinct from an omitted one: omitting `take` projects
everything the offer exposes, while `take = []` keeps the offer intact yet selects
no leaf, so the binding deploys no artifacts.

```scrut
$ rm -rf target-home "$XDG_STATE_HOME/phora/projects" phora.lock && mkdir target-home && cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> include = ["editor", "lint"]
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = []
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  up to date

✓ Up to date · 1 target · * (glob)
```

`phora list` reports the target as empty.

```scrut
$ phora list 2>&1
home:
  (nothing deployed — run `phora sync`)
```

`phora explain` proves the offer is *not* empty — every offered leaf is still
attributed — but each is dropped by the narrowing `take = []`. The offer and the
take are separate decisions: the source still offers `editor`/`lint`, the binding
just takes none of it.

```scrut
$ phora explain home dotfiles 2>&1
dotfiles under home
  editor/init.lua: dropped by a narrowing take (not taken)
  editor/lua/opts.lua: dropped by a narrowing take (not taken)
  lint/rules.toml: dropped by a narrowing take (not taken)
```

The target tree is left empty.

```scrut
$ test -z "$(ls -A target-home)" && echo empty
empty
```

## Leaf-granular prune touches only the now-unselected leaf

The offer exposes two distinct leaves and the binding takes both. After narrowing
the `take` to drop one, `phora sync --prune` removes exactly that orphaned artifact
and leaves its sibling in place — the prune is leaf-granular, never wholesale
(RQ-5 / SMR-033).

```scrut
$ rm -rf target-home "$XDG_STATE_HOME/phora/projects" phora.lock && mkdir target-home && cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> include = ["editor/init.lua", "lint/rules.toml"]
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = ["editor/init.lua", "lint/rules.toml"]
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

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```

Narrow the take to keep only `editor/init.lua`, then prune. The now-unselected
`lint` artifact is reported as pruned; the `editor` sibling is untouched.

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> include = ["editor/init.lua", "lint/rules.toml"]
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = ["editor/init.lua"]
> TOML
```

```scrut
$ phora sync --prune 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  cached * (glob)

Targets
  ✓ dotfiles → home  target-home  1 removed
    - lint

✓ Synced 1 target · 1 removed · 1 unchanged · * (glob)
```

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
```

The pruned leaf's file is gone; the kept sibling remains on disk.

```scrut
$ test -f target-home/editor/init.lua && test ! -e target-home/lint/rules.toml && echo pruned-one
pruned-one
```

## A rename whose destination escapes the deploy root is rejected

A `take` rename may not write outside the deploy root. A `../` destination is
rejected with the structured selection diagnostic — `selection:` < `matched
against:` < `remedy:` < `to debug:` — and the kernel take rejection renders the
literal `phora explain <target> <source> <path>` debug placeholder (SMR-063).

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = [{ "editor/init.lua" = "../escape.lua" }]
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  cached * (glob)
error: sync error: selection: ../escape.lua — rename destination is not a portable relative path
matched against: the deploy root
remedy: use a forward-slashed relative path inside the deploy root
to debug: phora explain <target> <source> <path>
[1]
```

The same rejection guards every cross-platform escape. An absolute destination is
rejected with a non-zero exit code.

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = [{ "editor/init.lua" = "/abs/escape.lua" }]
> TOML
```

```scrut
$ phora sync >/dev/null 2>&1
[1]
```

A reserved DOS device name (inert on Unix, a device on Windows) is rejected
identically.

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = [{ "editor/init.lua" = "NUL" }]
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  cached * (glob)
error: sync error: selection: NUL — rename destination is not a portable relative path
matched against: the deploy root
remedy: use a forward-slashed relative path inside the deploy root
to debug: phora explain <target> <source> <path>
[1]
```

## Binding-level scope is rejected with a redirect

Scope is owned by the source, not the binding. A binding carrying `root`,
`include`, `exclude`, or `map` is rejected at parse time. The `include`/`exclude`/
`root` redirect points at the source offer; `map` points at the target `take`
table. Each rejection renders the structured diagnostic phrases.

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> include = ["editor"]
> TOML
```

```scrut
$ phora sync 2>&1
error: config error: selection: include — binding-level scope is removed
matched against: binding `dotfiles` of target `home`
remedy: move `include` to the source offer on `[sources.dotfiles]`; scope is owned by the source, not the binding
to debug: phora explain home dotfiles
[1]
```

A binding-level `map` redirects to the binding's `take` instead.

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> map = { "a/X.md" = "a/x.md" }
> TOML
```

```scrut
$ phora sync 2>&1
error: config error: selection: map — binding-level scope is removed
matched against: binding `dotfiles` of target `home`
remedy: rename via the binding's `take`; binding-level `map` is gone, e.g. `take = [{ "old" = "new" }]`
to debug: phora explain home dotfiles
[1]
```

## A non-offered `take` literal is rejected with a suggestion

A `take` may subset the offer but never widen it. A literal naming a leaf the offer
does not expose is rejected — with a `did you mean:` suggesting the nearest offered
leaf, and the kernel debug placeholder.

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
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = ["editor/init.lus"]
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  cached * (glob)
error: sync error: selection: editor/init.lus — not present in the offer; `take` may not widen the offer
matched against: the offer set
did you mean: editor/init.lua
remedy: name a leaf the source offers, or add it to the source's include
to debug: phora explain <target> <source> <path>
[1]
```

## `phora explain` attributes the offer and the take

With a clean lock in place, `phora explain` is an offline attribution: it names the
include that offered a path and how `take` resolves it. Here the source offers
leaf-pattern includes and the binding renames one leaf, collapses another.

```scrut
$ rm -rf target-home "$XDG_STATE_HOME/phora/projects" phora.lock && mkdir target-home && cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> include = ["editor/*.lua", "lint/*.toml"]
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = ["editor/init.lua", { "lint/rules.toml" = "lint/local.toml" }]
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
    + lint/local.toml

✓ Synced 1 target · 2 added · * (glob)
```

A renamed leaf is attributed to its include and shows its `src -> dest` mapping.

```scrut
$ phora explain home dotfiles lint/rules.toml 2>&1
dotfiles under home
  offer: `lint/rules.toml` allowed by include `lint/*.toml`
  take: renamed `lint/rules.toml` -> `lint/local.toml`
```

A path outside the offer is reported as such, with a `did you mean:` suggesting the
nearest offered leaf.

```scrut
$ phora explain home dotfiles editor/init.lus 2>&1
dotfiles under home
  offer: `editor/init.lus` is outside the offer
  did you mean: editor/init.lua
```

## `phora preview` shows renames, collapsed dirs, and warnings

`phora preview` renders the offline projection from the lock. Here the binding
collapses the wholly-taken `editor/` dir into one artifact, renames a lint leaf,
and carries a no-match glob whose warning suggests the nearest leaf.

```scrut
$ rm -rf target-home "$XDG_STATE_HOME/phora/projects" phora.lock && mkdir target-home && cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-proj"
> branch = "main"
> include = ["editor", "lint"]
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.dotfiles]
> take = ["editor/**", { "lint/rules.toml" = "lint/local.toml" }, "editor/nonexist*.lua"]
> TOML
```

```scrut
$ phora sync >/dev/null 2>&1
```

```scrut
$ phora preview 2>&1
home -> */target-home (glob)
  dotfiles@1baa37ad editor/ -> */target-home/editor (glob)
  dotfiles@1baa37ad lint/rules.toml -> lint/local.toml -> */target-home/lint/local.toml (glob)
  warning: dotfiles take `editor/nonexist*.lua` matched no offered leaf
    did you mean: editor/init.lua
```

With `--files` the collapsed dir lists the children it folds in, alongside the
renamed leaf's deployed file; the rename and the warning stay.

```scrut
$ phora preview --files 2>&1
home -> */target-home (glob)
  dotfiles@1baa37ad editor/ -> */target-home/editor (glob)
    init.lua
    lua/opts.lua
  dotfiles@1baa37ad lint/rules.toml -> lint/local.toml -> */target-home/lint/local.toml (glob)
    local.toml
  warning: dotfiles take `editor/nonexist*.lua` matched no offered leaf
    did you mean: editor/init.lua
```
