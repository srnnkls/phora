---
shell: tests/scrut/fixture
---

# Phora Lifecycle

End-to-end walkthrough of the core `phora` workflow: declare a target, add a git
source, project it, and verify the result. Each block runs the shipped binary
and asserts its exact output.

## Setup

The source repository `src-proj` holds an `editor` subtree and a `lint` file.

```scrut
$ mkdir -p src-proj/editor/lua src-proj/lint && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

## Declare a target

A target names a deploy destination. Create one pointing at a directory inside
the tempdir.

```scrut
$ phora target add home --path "$PWD/target-home" 2>&1
Added target 'home': */target-home (glob)
```

## Add a git source

`phora add` resolves the local repository path, records it as a `path =` source,
and binds it to the `home` target, including only the `editor` subtree.

```scrut
$ phora add "$PWD/src-proj" --to home --include editor 2>&1
Added source 'src-proj': */src-proj (glob)
  bound to home
```

## Sync

`phora sync` clones the source into the mirror, locks the resolved commit, and
projects the included files into the target.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ src-proj  local */src-proj  fetched * (glob)

Targets
  ✓ src-proj → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

## List deployment state

`phora list` reports each target's artifacts and their state. The `✓` glyph
marks a clean, in-sync artifact.

```scrut
$ phora list 2>&1
home:
  src-proj/editor  ✓ clean
```

## Re-sync after the mirror cache is cleared

The mirror cache under `XDG_CACHE_HOME` is regenerable; clearing it while the
lock survives must self-heal by re-fetching, not error opening a vanished mirror.

```scrut
$ rm -rf "$XDG_CACHE_HOME/phora/git"
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ src-proj  local */src-proj  fetched * (glob)

Targets
  ✓ src-proj → home  target-home  up to date

✓ Up to date · 1 target · 1 unchanged · * (glob)
```

## Verify deployed contents

`phora verify` re-hashes every deployed file against the lock.

```scrut
$ phora verify 2>&1
all verified
```

## On-disk effect

The included files landed in the target tree.

```scrut
$ test -f "$PWD/target-home/editor/init.lua" && test -f "$PWD/target-home/editor/lua/opts.lua" && echo deployed
deployed
```

## Registry effect

The global registry under `XDG_STATE_HOME` recorded the deployed artifact.

```scrut
$ test -f "$XDG_STATE_HOME"/phora/projects/*/targets/home/artifacts/src-proj/editor.toml && echo recorded
recorded
```

## Registry query

`phora where` reports the deployed artifact with its resolved commit and content
digest — both deterministic, so they are asserted verbatim.

```scrut
$ phora where 2>&1
Artifact: src-proj/editor (commit cde0c7a9, digest blake3:2316b2c05d3f72e93270833746381341b70a008daf5af59a2ddb2a8c83206bc0)
  - home
```
