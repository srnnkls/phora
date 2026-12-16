---
shell: tests/scrut/fixture
---

# Phora Templates

End-to-end behaviour of per-machine minijinja templating: a `*.tmpl` source file
is rendered with the effective `[vars]` and deployed with its `.tmpl` suffix
stripped, plain siblings copy untouched, `verify` passes on the rendered bytes
(INV-5), two machines with different vars render differently yet produce
byte-identical lock files (INV-6), editing a var re-renders on the next sync with
no new commit (INV-7), and `rebuild-registry` reconciles against the merged
base+local vars so a templated artifact stays clean.

Each scenario runs in its own project directory, so each has its own registry.
No commit SHAs or digests are pinned: assertions are on deployed file contents,
`verify`/`list` labels, and a self-comparison of two lock files.

## Setup

The source repository holds a template, `editor/motd.tmpl`, and a plain sibling,
`editor/static.txt`. Every scenario deploys it.

```scrut
$ mkdir -p src/editor && echo 'hello {{ greeting }}!' > src/editor/motd.tmpl && echo 'plain content' > src/editor/static.txt && git init -q src && git -C src add -A && git -C src commit -q -m fixture && ROOT="$PWD"
```

## Render and strip the .tmpl suffix

The project's `phora.toml` sets the base `greeting` and deploys the source's
`editor` subtree into `target-home`; the later scenarios copy it.

```scrut
$ mkdir s1 && cat > s1/phora.toml <<'TOML'
> version = 1
> 
> [vars]
> greeting = "base"
> 
> [sources.dotfiles]
> path = "../src"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> TOML
```

The first sync renders `editor/motd.tmpl` with the base `greeting` and deploys it
as `editor/motd` — suffix stripped.

```scrut
$ cd s1 && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

The deployed file holds the rendered text.

```scrut
$ cat target-home/editor/motd
hello base!
```

The `.tmpl` source name is gone from the target tree.

```scrut
$ test -e target-home/editor/motd.tmpl && echo present || echo stripped
stripped
```

The plain sibling deployed verbatim.

```scrut
$ cat target-home/editor/static.txt
plain content
```

## verify passes on rendered output (INV-5)

The manifest hashes the rendered bytes, so `verify` is clean against the rendered
tree — it does not flag the rendered `motd` as a mismatch against the source.

```scrut
$ phora verify 2>&1
all verified
```

`phora list` shows the templated artifact clean.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
```

## Two machines render differently, locks identical (INV-6)

Two machines share the project's `phora.toml`; each has its own
`phora.local.toml` overlaying `greeting`.

```scrut
$ cd "$ROOT" && mkdir m1 m2 && cp s1/phora.toml m1/ && cp s1/phora.toml m2/ && printf 'version = 1\n\n[vars]\ngreeting = "alice"\n' > m1/phora.local.toml && printf 'version = 1\n\n[vars]\ngreeting = "bob"\n' > m2/phora.local.toml
```

```scrut
$ cd "$ROOT/m1" && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

```scrut
$ cd "$ROOT/m2" && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

Each machine rendered its own greeting.

```scrut
$ cat "$ROOT/m1/target-home/editor/motd"
hello alice!
```

```scrut
$ cat "$ROOT/m2/target-home/editor/motd"
hello bob!
```

The lock hashes source bytes only, so the two lock files are byte-identical
despite the differing vars.

```scrut
$ diff "$ROOT/m1/phora.lock" "$ROOT/m2/phora.lock" && echo identical
identical
```

Each machine's manifest hashes its OWN rendered bytes, so `verify` is clean on
both — not only on the first (INV-5 holds per machine).

```scrut
$ cd "$ROOT/m1" && phora verify 2>&1
all verified
```

```scrut
$ cd "$ROOT/m2" && phora verify 2>&1
all verified
```

## Var edit re-renders on next sync (INV-7)

Changing the local `greeting` overlay — with no source commit advance — re-renders
the artifact on the next sync.

```scrut
$ cd "$ROOT" && mkdir s7 && cp s1/phora.toml s7/ && printf 'version = 1\n\n[vars]\ngreeting = "first"\n' > s7/phora.local.toml
```

```scrut
$ cd "$ROOT/s7" && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

```scrut
$ cat target-home/editor/motd
hello first!
```

The deployed commit is recorded in the lock; capture it to prove the re-render is
driven by the var change alone, not a commit advance.

```scrut
$ COMMIT_BEFORE="$(grep '^commit ' phora.lock)" && echo "${COMMIT_BEFORE:+captured}"
captured
```

```scrut
$ printf 'version = 1\n\n[vars]\ngreeting = "second"\n' > phora.local.toml
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  cached * (glob)

Targets
  ✓ dotfiles → home  target-home  1 updated
    ~ editor

✓ Synced 1 target · 1 updated · * (glob)
```

```scrut
$ cat target-home/editor/motd
hello second!
```

No new commit: the lock's commit is unchanged across the var-driven redeploy, and
`verify` is clean on the re-rendered output.

```scrut
$ test "$(grep '^commit ' phora.lock)" = "$COMMIT_BEFORE" && echo same-commit
same-commit
```

```scrut
$ phora verify 2>&1
all verified
```

## rebuild-registry reconciles against merged vars

With a `phora.local.toml` `[vars]` overlay present, `rebuild-registry` reconciles
against the merged base+local vars — the same vars sync rendered with — so the
templated artifact is reconstructed clean, not `modified`.

```scrut
$ cd "$ROOT" && mkdir s5 && cp s1/phora.toml s5/ && printf 'version = 1\n\n[vars]\ngreeting = "overlaid"\n' > s5/phora.local.toml
```

```scrut
$ cd "$ROOT/s5" && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

```scrut
$ cat target-home/editor/motd
hello overlaid!
```

```scrut
$ phora rebuild-registry 2>&1
reconstructed 1
```

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
```

## preview --files shows the deployed name and annotates templated files (M004)

`phora preview --files` lists the RENDERED deployed name of a templated file
(`motd`, suffix stripped) annotated `(templated)`, while a plain sibling keeps its
name with no annotation. The source name `motd.tmpl` never appears.

```scrut
$ cd "$ROOT" && mkdir s6 && cp s1/phora.toml s6/
```

```scrut
$ cd "$ROOT/s6" && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local */src @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

```scrut
$ phora preview --files 2>&1 | grep -E 'motd|static'
    motd (templated)
    static.txt
```

The `--json` form carries the deployed path and a per-file `templated` flag.

```scrut
$ phora preview --files --json 2>&1 | grep -E '"path"|"templated"' | sed -e 's/^ *//' | grep -E 'motd|true|false|static'
"path": "motd",
"templated": true
"path": "static.txt",
"templated": false
```
