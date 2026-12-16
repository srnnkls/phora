---
shell: tests/scrut/fixture
---

# Phora Manage

Lifecycle management of an already-deployed projection: `phora eject` /
`phora uneject` (stop and resume managing an artifact), `phora update` (bump the
lock to the latest commit), and `phora rebuild-registry` (reconstruct the global
registry from the lock and on-disk targets).

## Setup

The source repository `src-proj` holds an `editor` subtree and a `lint` file.

```scrut
$ mkdir -p src-proj/editor/lua src-proj/lint target-home && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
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

## Eject — stop managing an artifact

`phora eject` stops managing an artifact while leaving its deployed files in
place. It is addressed by `--source`, `--target`, and the bare artifact name.

```scrut
$ phora eject --source dotfiles --target home editor 2>&1
ejected dotfiles/editor from home (files kept)
```

The record is kept and marked ejected, so `phora list` still reports the
artifact — now labelled `ejected` rather than dropped.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ejected
  dotfiles/lint  ✓ clean
```

Its files survive untouched in the target tree.

```scrut
$ test -f "$PWD/target-home/editor/init.lua" && echo kept
kept
```

## Uneject — resume managing an artifact

`phora uneject` clears the ejected mark. Because the record was kept, management
resumes immediately — no re-sync needed.

```scrut
$ phora uneject --source dotfiles --target home editor 2>&1
unejected dotfiles/editor in home
```

`phora list` shows the artifact managed and clean again.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```

## Update — bump the lock to the latest commit

The source is pinned at commit `cde0c7a9`. A second commit rewrites `editor/init.lua`.

```scrut
$ echo '-- init v2' > src-proj/editor/init.lua && git -C src-proj commit -q -am second
```

`phora update` re-resolves the branch, advances the lock to the new commit, and
redeploys the affected artifacts in one step — the previously deployed files are
phora's own (clean against the old lock), so they are refreshed, not skipped as
foreign content. It reports the pin it moved.

```scrut
$ phora update 2>&1
phora update  * (glob)

Sources
  ✓ dotfiles  local */src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  2 updated
    ~ editor
    ~ lint

✓ Synced 1 target · 2 updated · * (glob)
phora: updated dotfiles: main (cde0c7a9) → main (bb8f597d)
```

`phora where` now reports the second commit `bb8f597d` and the updated `editor`
digest; `lint` is unchanged, so its digest is identical to the first commit.

```scrut
$ phora where 2>&1
Artifact: dotfiles/editor (commit bb8f597d, digest blake3:be90c12a92d299cfbc67b4c387b8266675bb89417983b30668e3bc3e04ac40f6)
  - home
Artifact: dotfiles/lint (commit bb8f597d, digest blake3:d26cc52a7261d7a76fa1f6dadda5cba932687bd6cf626e7ea746e46dc8937cfb)
  - home
```

The redeployed `editor/init.lua` carries the second commit's contents.

```scrut
$ cat "$PWD/target-home/editor/init.lua"
-- init v2
```

## Rebuild registry — reconstruct from lock and on-disk targets

Deleting the global registry under `XDG_STATE_HOME` leaves `phora where` with nothing to report.

```scrut
$ rm -rf "$XDG_STATE_HOME"/phora/projects
```

```scrut
$ phora where 2>&1
No deployed artifacts yet.
Run `phora sync` to deploy, or `phora preview` to see the plan.
```

`phora rebuild-registry` walks the lock and the on-disk targets to reconstruct
every artifact record, reporting how many it recovered.

```scrut
$ phora rebuild-registry 2>&1
reconstructed 2
```

The registry is whole again: `phora where` reports both artifacts at the locked
second commit.

```scrut
$ phora where 2>&1
Artifact: dotfiles/editor (commit bb8f597d, digest blake3:be90c12a92d299cfbc67b4c387b8266675bb89417983b30668e3bc3e04ac40f6)
  - home
Artifact: dotfiles/lint (commit bb8f597d, digest blake3:d26cc52a7261d7a76fa1f6dadda5cba932687bd6cf626e7ea746e46dc8937cfb)
  - home
```

`phora list` confirms both artifacts are managed and clean.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```
