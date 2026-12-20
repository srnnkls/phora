---
shell: tests/scrut/fixture
---

# Phora Transitive Dependencies

A source can be more than a flat bag of artifacts — it can be a phora project in
its own right, shipping a `phora.toml` that pulls in further sources and lays
them out. That is a *transitive dependency*: mark it `transitive = true`, bind
it from a target, and phora composes what the dependency offers, its own files
and its targets, under that target. A toolkit repo whose skill expects language
guidelines vendored underneath it can declare the guidelines repo as one of its
sources, and a consumer that binds the toolkit gets the guidelines composed into
place without ever naming them.

A dependency's hooks are a different matter. They are discovered but never run
until you approve them, and `phora trust` is where you inspect one before
deciding: `--list` shows the hook's command, the environment it would inherit,
and the dependency surface around it, while `--show <path>` reads a single file
or lists a directory at the pinned candidate commit. Both resolve offline from
the cache mirror.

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

The consumer binds the dep, by its mock URL, from a target. The consumer config
names only the dep — the edge to the leaf lives inside the dep's own manifest.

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

## Composing a dependency strips its untrusted hooks

The first sync composes the dependency and records its hook as a candidate
without trusting it. The hook is stripped rather than run, and a warning says so —
the artifacts are deployed, but whatever post-processing the hook would have
done has not happened. A non-interactive run still completes.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ * fetched * (glob)
  ✓ * fetched * (glob)
  ✓ * fetched * (glob)

Targets
  ✓ editor → *%nvim              2 added (glob)
    + nvim/init.lua
    + nvim/lua/opts.lua
  ✓ xdg-config                      target-cfg  up to date

Warnings
  ! 1 untrusted transitive hook(s) were stripped and not run — affected artifacts are deployed but NOT post-processed and may be incomplete
    run `phora trust <name>` to inspect and approve 1 hook(s)

✓ Synced 2 targets · 2 added · * (glob)
```

The leaf's `nvim` subtree landed under the dep's own target path, itself anchored
at the consumer's binding target — the consumer never had to know that layout.

```scrut
$ find target-cfg -type f | sort
target-cfg/nvim/nvim/init.lua
target-cfg/nvim/nvim/lua/opts.lua
```

The dep's hook would have touched a sentinel file. It never ran, so there is
none.

```scrut
$ test -e "$HOME/dep-hook.sentinel" && echo ran || echo stripped
stripped
```

## Verification reports the stripped hook

`phora verify` re-hashes the composed copy against the registry. The bytes match,
but a stripped hook means the artifact may be incomplete, so verify reports it
and exits non-zero until the hook is trusted.

```scrut
$ phora verify 2>&1
nvim-kit: untrusted stripped hook `*%nvim#on_change#*` — deployed but not post-processed, artifact may be incomplete; run `phora trust nvim-kit` to approve (glob)
[1]
```

## Trust lists the hook without approving it

`phora trust <source> --list` reports each discovered hook: the command it would
run, and the environment it would inherit. Approval itself is interactive and
records the hook pinned to its command and commit; off a terminal the command
only lists.

```scrut
$ phora trust nvim-kit --list 2>&1 | grep -E 'command:|env:|note:'
  command: touch "$HOME/dep-hook.sentinel"
  env: PHORA_TARGET=<composed target path>
  note: the hook inherits the FULL process environment, not only the PHORA_* variables
```

## Skipping dependency hooks keeps a run quiet

`--no-transitive-hooks` composes the dependency but suppresses its hooks
outright — no strip, no notice.

```scrut
$ phora sync --no-transitive-hooks 2>&1
phora sync  * (glob)

Sources
  ✓ * cached * (glob)
  ✓ * cached * (glob)
  ✓ * cached * (glob)

Targets
  ✓ *%nvim              up to date (glob)
  ✓ xdg-config             target-cfg  up to date

✓ Up to date · 2 targets · 2 unchanged · * (glob)
```

## Cache and registry can be pinned to the project

A `[paths]` table moves phora's git mirrors and its registry under the project
instead of the XDG roots, which keeps a checkout self-contained. A second
consumer declares them and syncs with XDG roots of its own, so it is visible
that nothing lands there.

```scrut
$ mkdir pinned && printf 'version = 1\n\n[paths]\ncache = ".phora/cache"\nstate = ".phora/state"\n\n[sources.nvim-kit]\ngit = "https://github.com/mock/dep.git"\ntransitive = true\n\n[targets.xdg-config]\npath = "out"\nsources = ["nvim-kit"]\n' > pinned/phora.toml && echo seeded
seeded
```

```scrut
$ XDG_CACHE_HOME="$PWD/pinned-xdg/cache" XDG_STATE_HOME="$PWD/pinned-xdg/state" phora -C pinned sync --no-transitive-hooks >/dev/null 2>&1 && echo synced
synced
```

The mirrors and the registry live under the project, and the XDG cache root
stayed empty.

```scrut
$ test -d pinned/.phora/cache/git && test -d pinned/.phora/state/projects && test ! -e pinned-xdg/cache/phora && echo pinned
pinned
```

The default state root holds one thing: the index that registers the project's
state root, so `phora gc` and the sweep after every sync can find it.

```scrut
$ ls pinned-xdg/state/phora
state-roots.lock
state-roots.toml
```

## `list` groups composed artifacts under the binding target

The composed artifacts are recorded under a namespaced composed target; `list`
shows them under the binding target `xdg-config`, labelled by binding and dep
target.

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

The surface a `--list` renders depends on history. With no prior approval — a
first trust — it lists the dependency-repo-relative files the hook will run
against at the candidate commit; once the hook has been trusted at an earlier
commit it renders the file-level diff between that commit and the candidate
instead.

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

The error names the path and the commit it looked at.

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
