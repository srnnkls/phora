---
shell: tests/scrut/fixture
---

# Phora Transitive-Hook Inspection

`phora trust` lets a consumer inspect a transitive dep's hooks before approving
them. A candidate with no prior trusted commit lists the dependency-repo-relative
composed files at the candidate commit, resolved offline from the mirror;
`phora trust <source> --show <path>` reads one of those files (or lists a
directory) at the pinned candidate commit, also offline.

## Setup

The leaf repository carries an `nvim/` subtree and a root `phora.toml` outside it.

```scrut
$ mkdir -p src-leaf/nvim/lua && echo '-- init' > src-leaf/nvim/init.lua && echo '-- opts' > src-leaf/nvim/lua/opts.lua && echo 'version = 1' > src-leaf/phora.toml && git init -q src-leaf && git -C src-leaf add -A && git -C src-leaf commit -q -m leaf
```

The dep repository composes the leaf's `nvim` subtree, pinned by a mock URL, into a
target that carries an `on_change` hook.

```scrut
$ mkdir src-dep && cat > src-dep/phora.toml <<'TOML'
> version = 1
> 
> [sources.editor]
> git = "https://github.com/mock/leaf.git"
> include = ["nvim"]
> 
> [targets.nvim]
> path = "nvim"
> sources = ["editor"]
> 
> [targets.nvim.hooks]
> on_change = "touch \"$HOME/dep-hook.sentinel\""
> TOML
```

```scrut
$ git init -q src-dep && git -C src-dep add -A && git -C src-dep commit -q -m dep
```

A transitive source must resolve to a real remote, so git rewrites both mock URLs
to the local repositories and fetches stay offline.

```scrut
$ git config --global url."$PWD/src-leaf".insteadOf https://github.com/mock/leaf.git && git config --global url."$PWD/src-dep".insteadOf https://github.com/mock/dep.git
```

The consumer binds the dep, by its mock URL, from a target.

```scrut
$ mkdir target-cfg && cat > phora.toml <<TOML
> version = 1
> 
> [sources.nvim-kit]
> git = "https://github.com/mock/dep.git"
> transitive = true
> 
> [targets.xdg-config]
> path = "$PWD/target-cfg"
> sources = ["nvim-kit"]
> TOML
```

The first sync records the candidate hook (and its resolved commit) without
trusting it; `--no-transitive-hooks` keeps the run green.

```scrut
$ phora sync --no-transitive-hooks >/dev/null 2>&1 && echo synced
synced
```

## `list` groups composed artifacts under the importing target

The composed artifacts are recorded under a namespaced composed target; `list`
shows them under the importing `xdg-config`, labelled by import and dep target.

```scrut
$ phora list 2>&1
xdg-config:
  via nvim-kit/nvim:
    editor/nvim/init.lua  ✓ clean
    editor/nvim/lua/opts.lua  ✓ clean
```

While `xdg-config` still binds `nvim-kit`, its composed records are not orphans.

```scrut
$ phora list --orphans 2>&1
No orphaned records.
```

## First trust lists the composed file surface, offline

With the source repos and the deployed surface deleted, the candidate's composed
files still resolve from the cache mirror.

```scrut
$ rm -rf src-leaf src-dep target-cfg
```

A first-trust candidate (no prior trusted commit) lists the dep-repo-relative files
it composes — honoring the binding's `include = ["nvim"]`, so the leaf's root
`phora.toml` never appears.

```scrut
$ phora trust nvim-kit --list 2>&1 | grep -A2 'composed files'
  composed files at bc154f513f4a:
    nvim/init.lua
    nvim/lua/opts.lua
```

## `--show` prints a tracked file at the candidate commit

A UTF-8 file is printed verbatim, resolved offline from the mirror.

```scrut
$ phora trust nvim-kit --show nvim/init.lua 2>&1
-- init
```

## `--show` lists a directory's direct entries ls-style

A directory lists its direct children without recursing; a subdirectory carries a
trailing slash.

```scrut
$ phora trust nvim-kit --show nvim 2>&1
init.lua
lua/
```

## `--show` errors clearly for an absent path

```scrut
$ phora trust nvim-kit --show no/such/path 2>&1
error: source error: no/such/path is absent at * in `nvim-kit` (glob)
[1]
```

## `--show` without a source refuses rather than guessing

```scrut
$ phora trust --show nvim/init.lua 2>&1
error: config error: `phora trust --show` needs a source name
[1]
```
