---
shell: tests/scrut/fixture
---

# Phora Query & State

Read-only inspection of the registry and deployment state: `phora where`
(registry queries and filters), `phora check-match` (include/exclude debugging),
and the `phora list` state labels (clean, modified, ejected).

## Setup

The source repository `src-proj` holds an `editor` subtree, a `lint` file and a
loose root `README.md`.

```scrut
$ mkdir -p src-proj/editor/lua src-proj/lint target-home && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && echo 'loose root file' > src-proj/README.md && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

`phora.toml` binds its `editor` and `lint` subtrees from source `dotfiles` to target `home`.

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

The first sync deploys both artifacts.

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

## Registry query — all artifacts

`phora where` lists every deployed artifact with its resolved commit (shortened
to 8 hex) and content digest, followed by the targets it lands in.

```scrut
$ phora where 2>&1
Artifact: dotfiles/editor (commit cafd1c2d, digest blake3:2316b2c05d3f72e93270833746381341b70a008daf5af59a2ddb2a8c83206bc0)
  - home
Artifact: dotfiles/lint (commit cafd1c2d, digest blake3:d26cc52a7261d7a76fa1f6dadda5cba932687bd6cf626e7ea746e46dc8937cfb)
  - home
```

## Filter by artifact

`--artifact` narrows the result to a single artifact name.

```scrut
$ phora where --artifact editor 2>&1
Artifact: dotfiles/editor (commit cafd1c2d, digest blake3:2316b2c05d3f72e93270833746381341b70a008daf5af59a2ddb2a8c83206bc0)
  - home
```

## Filter by digest

`--digest` matches the full `blake3:` content digest, isolating one artifact.

```scrut
$ phora where --digest blake3:d26cc52a7261d7a76fa1f6dadda5cba932687bd6cf626e7ea746e46dc8937cfb 2>&1
Artifact: dotfiles/lint (commit cafd1c2d, digest blake3:d26cc52a7261d7a76fa1f6dadda5cba932687bd6cf626e7ea746e46dc8937cfb)
  - home
```

## Filter with no match

A filter that matches nothing explains the empty result instead of rendering blank.

```scrut
$ phora where --artifact nonexistent 2>&1
No deployed artifacts match artifact `nonexistent`.
Run `phora sync` to deploy, or `phora preview` to see the plan.
```

## Include/exclude matching — an included path

`phora check-match` debugs whether a path is selected by a source's
include/exclude rules. `editor/init.lua` lives under the included `editor`
subtree, so both its artifact and its full path are allowed.

```scrut
$ phora check-match --source dotfiles editor/init.lua 2>&1
artifact `editor`: allowed
path `editor/init.lua`: allowed
include: ["editor", "lint"]
exclude: []
```

## Include/exclude matching — an excluded path

`README.md` is a loose root file outside the included subtrees. The offer selects
nothing under it, so both its artifact and its full path are excluded.

```scrut
$ phora check-match --source dotfiles README.md 2>&1
artifact `README.md`: excluded
path `README.md`: excluded
include: ["editor", "lint"]
exclude: []
```

## State label — clean

Immediately after sync every artifact is in sync. `phora list` marks a clean,
matching deployment with the `✓` glyph.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```

## State label — modified

Mutating a deployed file on disk diverges it from the lock. `phora list` then
reports that artifact as `modified`.

```scrut
$ printf 'tampered\n' >> "$PWD/target-home/editor/init.lua"
```

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  modified
  dotfiles/lint  ✓ clean
```

## State label — ejected

`phora eject` stops managing an artifact while keeping its files on disk. The
record is retained and marked ejected, so `phora list` reports it as `ejected`
(this overrides the earlier `modified` tamper — an ejected artifact is no longer
checked against the lock).

```scrut
$ phora eject --source dotfiles --target home editor 2>&1
ejected dotfiles/editor from home (files kept)
```

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ejected
  dotfiles/lint  ✓ clean
```

`phora where` keeps reporting the artifact too, annotating the target it was
ejected from.

```scrut
$ phora where --artifact editor 2>&1
Artifact: dotfiles/editor (commit cafd1c2d, digest blake3:2316b2c05d3f72e93270833746381341b70a008daf5af59a2ddb2a8c83206bc0)
  - home (ejected)
```

The ejected artifact's files remain in the target tree.

```scrut
$ test -f "$PWD/target-home/editor/init.lua" && echo kept
kept
```
