# phora

*φορά • a carrying, motion*

> From the zero-grade φρ- of φέρω (phérō, "to carry, bear")
>
> Pronunciation: /ˈfo.ra/

## About

Phora is a git-based artifact package manager and multiplexer. It mirrors git repositories — or
imports plain-https resources (tarballs, zips, single files) as content-addressed
synthetic commits — picks out the paths you want (its *offer*) and projects them
into local *target* directories, pinned to exact commits, verifiable by content
hash, and recoverable after interruption.

Use it to distribute shared config, editor setups, prompt/skill bundles, or release
assets from one or more repos (or URLs) into the places on disk that consume them.

## Installation

### Shell (Linux, macOS)

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/srnnkls/phora/releases/latest/download/phora-installer.sh | sh
```

### Homebrew

```sh
brew install srnnkls/phora/phora
```

### Cargo

```sh
cargo install phora
```

### Prebuilt binaries

Download an archive for your platform from the [releases page](https://github.com/srnnkls/phora/releases). Prebuilt targets:

- `x86_64-unknown-linux-gnu`
- `aarch64-unknown-linux-gnu`
- `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-musl`
- `x86_64-apple-darwin`
- `aarch64-apple-darwin`

Every release artifact ships with a SHA-256 checksum and an SLSA build-provenance attestation, verifiable with `gh attestation verify <file> --repo srnnkls/phora`.

### From source

```sh
cargo install --path .
# or, during development:
mise run build      # cargo build
```

Requires a Rust toolchain (edition 2024).

## Concepts

- *Source* — provenance: where bytes come from, pinned by `branch`, `tag`, or
  `rev`. A source owns its *offer*: `root` re-anchors the slice and
  `include`/`exclude` (gitignore syntax) compose `include − exclude` into the leaf
  set the source publishes. Declare its remote as a forge (`host` + `repo`), a local
  path (`path = "/dir"`), a literal git URL (`git = "…"`), or a downloadable resource
  (`url = "https://…"`).
- *Offer* — the leaf set a source publishes, named relative to its `root`. With no
  `include` the offer is everything in the source minus VCS metadata (`.git/`); an
  `include` narrows it and `exclude` prunes it (exclude wins; no `!` re-inclusion).
  Dotfiles match like any other path. A transitive source's offer is declared by its
  repo under `[offers]` and picked by the binding's `offer`.
- *Artifact* — one offered leaf, identified by its full offered path. The unit a
  target takes, renames, and deploys.
- *Target* — a local directory artifacts are projected into, with a chosen
  layout. A target draws from its explicit `sources` allow-list.
- *Binding* — a target's link to a source. The source owns the offer; the binding
  owns the *take*: its `take` subsets and renames the offer for that target alone,
  and `collapse` controls how the taken set materializes. A binding can also opt
  into a *history overlay*, which adds Git metadata to its copy deployment. See
  [Bindings](#bindings) and [History overlay](#history-overlay).
- *Transitive dependency* — a source that is itself a phora project. Mark it
  `transitive = true` and bind it like any source; its own `phora.toml` declares
  what it offers, and that offer composes into your workspace under the target's
  path. See [Transitive dependencies](#transitive-dependencies).
- *Lock* — `phora.lock` pins each source to a resolved commit so syncs are
  reproducible (`phora.local.toml` gets a companion `phora.local.lock`).
  `sync` keeps every pin; only `phora update` advances one. See
  [Sync and update](#sync-and-update).
- *Registry* — per-project state under the state root (`XDG_STATE_HOME` or, by
  default, `~/.local/state/phora` on Linux and `~/Library/Application Support/phora`
  on macOS) recording what was deployed where (commit + content digest), so phora can
  detect drift, conflicts, and orphans. Bare mirrors live under the cache root
  (`XDG_CACHE_HOME` or, by default, `~/.cache/phora` on Linux and
  `~/Library/Caches/phora` on macOS), in its `git/` subdirectory. A mirror holds
  only the commits your bindings pin, fetched at depth 1, and only the contents of
  the files your bindings select; it takes full history only when a binding sets
  `history = true`. See [State & locations](#state--locations).

The model splits cleanly into who-owns-what:

| Term     | Owner  | What it does                                                        |
| -------- | ------ | ------------------------------------------------------------------- |
| offer    | source | the published leaf set: `include − exclude` (gitignore), under `root`; no `include` ⇒ everything minus `.git/` |
| take     | target | subsets and renames the offer per binding (literal / glob / `{ src = dest }`) |
| artifact | —      | one leaf, identified by its full offered path                       |
| collapse | target | how a taken set materializes: per-leaf, or one dir symlink/subtree  |
| history overlay | binding | read-only Git metadata over one copy deployment; copied content remains authoritative |

### State & locations

Phora keeps its shared state in two XDG-rooted trees:

| Root  | Holds                                    | Override         | Linux default          | macOS default                         |
| ----- | ---------------------------------------- | ---------------- | ---------------------- | ------------------------------------- |
| Cache | git mirrors, content store (regenerable) | `XDG_CACHE_HOME` | `~/.cache/phora`       | `~/Library/Caches/phora`              |
| State | registry (deploy journal, locks)         | `XDG_STATE_HOME` | `~/.local/state/phora` | `~/Library/Application Support/phora` |

A project may pin either root in `phora.toml` with a `[paths]` table — `cache` and
`state` are optional and independent — which makes project-local installs and
hermetic tests possible without exporting the XDG vars:

```toml
[paths]
cache = ".phora/cache"   # git mirrors live under <root>/git/
state = ".phora/state"   # registry, locks, and journal live under <root>/projects/
```

A configured path is itself the root: relative values resolve under the project
root, absolute values are used as-is, and no `phora` leaf is appended. Resolution
precedence is config, then the `XDG_*` env, then the platform default.

An `XDG_*` override is honored only when absolute (per the XDG spec); a relative
value is ignored and the platform default applies. macOS has no native state
directory, so the state root falls back to `~/Library/Application Support`.
`XDG_DATA_HOME` and `XDG_CONFIG_HOME` are intentionally unused: phora has no portable
data payload (the registry is machine-local, mirrors are regenerable) and no global
config root (config is project-local `phora.toml`). Neither tree is migrated — a
legacy `~/.phora` is abandoned; mirrors re-clone and the registry rebuilds on the
next sync.

### Locking

Each sync takes an exclusive OS lock on `state.lock` under the project's registry
directory, so two syncs of the same project on one machine serialize and never
corrupt the registry or journal.

A command that finds the lock held prints `phora: waiting for another phora process
(state.lock held)` once and waits, by default for up to 120 seconds. Set the bound
with the global `--lock-timeout <SECONDS>` option or `PHORA_LOCK_TIMEOUT`; `0` fails
at once. When the wait runs out, phora exits with `EX_TEMPFAIL` (75).

That lock is only reliable on a local filesystem. On a network filesystem — NFS,
SMB, or CIFS — file locks are advisory and best-effort: the kernel may not honor
them across hosts, so two machines syncing the same state root at once are not
mutually excluded. Phora cannot build a cross-host lock over these mounts (there is
no lock server); when it detects the state root on a network filesystem it prints a
one-line advisory and proceeds. Cross-machine safety there is your responsibility.

This matters most for a shared `$HOME` (the state root defaults under your home
directory). If the same home directory is mounted on several machines — a common
lab/cluster setup — do not run concurrent syncs of the same project from two
machines; serialize them, or give each machine its own state root by pointing
`[paths].state` at machine-local storage.

### Dead state

Each project's state dir records the project's root in `project.toml`, and a
project whose `[paths].state` is not the default registers that state root in
`state-roots.toml` under the default one. From these records alone, every
`sync`, `update` and `source rm` that holds the project lock and does not fail
reviews every state dir in the default and every registered state root. A dir
that holds no state is dropped. When a root is provably deleted, its link-mode
symlinks that point into it and now dangle are removed, and its dir is dropped
once nothing else it deployed remains. Anything else that is not live is kept,
and the run ends with one warning such as
``state dirs: 1 stranded; run `phora gc` to review``. `sync --frozen` and
`cache prune` never sweep state dirs.

`phora gc` reviews the same dirs on demand, from any directory:

```bash
phora gc --dry-run          # print the plan; change nothing
phora gc                    # drop the dead dirs, release their dangling links
phora gc --eject            # also drop every other dir that is not live, after a prompt
phora gc --eject --yes      # the same, confirmed without a prompt
phora gc --json             # one NDJSON record per dir on stdout
```

Each record names the dir's project id, class and reason, root, the evidence
behind the reason, the planned action, the deployed files that action leaves
behind, and, once applied, its outcome. The reasons are:

| Reason        | Meaning                                                            | `phora gc`         | `phora gc --eject`          |
| ------------- | ------------------------------------------------------------------ | ------------------ | --------------------------- |
| `empty`       | no records, no target metadata, no pending journal                 | drop               | drop                        |
| `gone`        | root deleted, nothing left outside it but dangling links           | drop               | drop                        |
| `stranded`    | root deleted, but files outside it, an unresolvable record or a pending journal remain | release links, keep | eject worktrees, drop |
| `retired`     | root present without `phora.toml`                                  | keep               | eject worktrees, drop       |
| `unrooted`    | no valid root recorded                                             | keep               | drop                        |
| `abandoned`   | the project moved to another state root                            | keep               | drop                        |
| `unreachable` | the root cannot be proven present or deleted                       | keep               | drop                        |

A root counts as deleted only when phora can prove it: the root is missing, it
was recorded on the state dir's volume, and its nearest existing parent is on
that volume now, unencrypted and reached through no symlink. A root on an
unmounted volume, or one moved away and replaced by a symlink, is
`unreachable`, not deleted. Some reasons may still belong to a live project, and
gc says so: an `unrooted` dir may be a project not run since this upgrade (run
`phora sync` in it first), an `unreachable` dir may sit on an unmounted volume,
and a `retired` dir may be a project checked out on a branch without
`phora.toml`.

Without `--yes` and without a TTY, `--eject` applies only the `empty` and `gone`
drops and the link releases, and reports every other dir as pending. gc exits 0
unless an operation fails. After dropping state it prunes the content store,
keeping every object a project in any registered state root still uses.

What stays: gc deletes no deployed file except a link-mode symlink that points
into a deleted root and now dangles. Copies outside a deleted root and files
inside a retired root are kept and listed as `leaves`. `--eject` turns the
history worktrees of `stranded` and `retired` dirs into standalone clones before
the drop; a worktree whose mirror is gone keeps its `.git` link
and is listed. Live dirs and entries under `projects/` or `trash/` that phora
did not create are left alone. A registered state root that is absent but not
provably deleted is listed, and `--eject` unregisters it after the confirmation.

## Usage

```bash
# Add a source. Shorthands persist as a forge source (host + repo), not an expanded URL.
phora add owner/repo --name myconfigs --branch main --root configs  # -> host = "github"
phora add github:srnnkls/tropos             # colon alias -> host = "github"
phora add gitlab:group/repo                 # any built-in forge (alias caps at owner/repo)
phora add github.com/me/dotfiles            # domain shorthand -> host = "github"
phora add https://github.com/me/dotfiles.git  # scheme/scp URLs stay literal (git = "…")
phora add https://arxiv.org/pdf/2402.01030v4   # an https URL that serves no git repo -> url = "…"
phora add git@github.com:me/dotfiles.git --tag v1.2
# Deep GitLab subgroups go in the config `repo` field (repo = "group/sub/proj"),
# not the colon alias (segments past owner/repo become `root`).

# Bind sources to a target; --take subsets/renames the offer for that target
phora bind dotfiles --to neovim                          # bare binding, takes the whole offer
phora bind dotfiles --to neovim --as nvim --take nvim/**  # take just nvim/** under identity `nvim`
phora add --history <source> --to <target>                # add a source with a history-enabled binding
phora bind gitoxide --history --to resources --to docs    # one history binding per repeated target
phora unbind nvim --from neovim                          # remove a binding by identity
# --root/--include/--exclude on `add` shape the SOURCE offer (source-owned), not a binding.
phora add me/dotfiles --to neovim --as nvim --root nvim

# Project the locked commits into targets; resolve only sources the lock does not pin yet
phora sync
phora sync --prune          # also remove artifacts you no longer select
phora sync --force          # overwrite locally-modified files without prompting
phora sync --locked         # refuse a source the lock does not pin; fetch locked pins as needed
phora sync --frozen         # like --locked, and fetch nothing — every pin must already be cached
phora sync --no-transitive-hooks  # deploy composed deps, but run none of their hooks

# Transitive (composed-dependency) hooks — inspect and approve before they run
phora trust                       # list every discovered composed-dep hook across all sources
phora trust tropos                # inspect tropos's hooks, approve interactively
phora trust tropos --list         # show tropos's hooks without approving anything
phora trust tropos --show <path>  # print a tropos dep file (or list a dir) at the pinned commit
phora trust tropos --revoke       # drop every approval recorded for tropos

# Advance pins to the current tip of each ref, then sync
phora update                # all sources
phora update myconfigs      # one source

# Inspect state
phora list                  # per-target deployment status
phora verify                # re-hash deployed files, exit non-zero on mismatch
phora where --source loqui  # reverse-lookup registry (by source/artifact/commit/digest)
phora preview               # dry-run: the full tree a sync would project (offline, from the lock)
phora preview --target home # one target;  --source <s> limits to one source
phora preview --files       # expand each artifact to its files
phora preview --json        # machine-readable plan

# Stop managing an artifact but keep its files on disk
# (<target> is a configured target or a composed id that preview prints, e.g. `d88b8686303f1b5e%`)
phora eject <artifact> --source <source> --target <target>
phora uneject <artifact> --source <source> --target <target>
# An ejection also covers artifacts nested above or below the named one, within its source.
# It is stored under the name of the record found, however the name was spelled.
# It ends with `uneject`, or when a prune forgets the record and nothing bound still matches it.
# `eject` of an artifact the target does not manage, and `uneject` of one that is not
# ejected, fail and change nothing.

# Maintenance / debugging
phora rebuild-registry      # reconstruct registry from lock + on-disk targets
phora cache prune [-n]      # remove content-store objects no recorded deployment uses
phora gc --dry-run          # list the state dirs that are not live and what gc would do
phora gc                    # drop the provably dead ones, then prune the content store
phora gc --eject --yes      # also eject and drop every other dir that is not live
phora check-match --source <source> <path>   # debug include/exclude matching
phora explain <target> <source> [path]       # offline: which include/exclude offered a path, and how `take` resolves it
```

### Sources, targets, and bindings

`source` and `target` group the registry commands; `bind`/`unbind` edit which
sources a target deploys. `add`/`rm` are top-level sugar over the source namespace.

```bash
# Sources (`add` is identical to `source add`)
phora source add owner/repo --name myconfigs --branch main
phora source list                  # name, resolved remote, refspec
phora source show myconfigs        # effective config + targets that deploy it
phora source rm myconfigs          # unbinds it everywhere and removes what it deployed
phora rm myconfigs                 # alias for `source rm`

# Targets (--path required; --layout takes flat | by-source | prefixed)
phora target add neovim --path ~/.config/nvim --layout by-source
phora target list                  # name, path, source-resolution mode
phora target show neovim           # effective config + resolved sources + state
phora target rm neovim             # warns if the registry still has deployed artifacts

# Bindings — edit a target's `sources` list
phora bind dotfiles loqui --to neovim     # add sources to neovim's list
phora unbind loqui --from neovim          # remove; emptying it deploys nothing
```

`--to`/`--from` name the target an edge attaches to. `phora add <url> --to T1 --to T2`
adds the source then binds it to each target atomically — the whole desugar is
applied to one config-text string and written once, so a failure leaves nothing
behind. A `--to` target that does not exist prompts to create it (flat layout,
path `./T`) on an interactive terminal, and errors with a `phora target add` hint
off a TTY. `--local` on a mutating command writes `phora.local.toml` instead of
`phora.toml`; `source rm`/`rm` take no `--local`, since their scrub spans both
files.

`source rm` also removes what the source deployed: after editing config it runs a
sync whose `--prune` covers only that source's records, so its files, registry
records, and history worktrees go and nothing else is pruned. Its records are those of
the bindings that named the source before the edit, also ones a binding deployed
while the source had another name. A deployed file you changed locally is kept and
reported like any other removal conflict. A source removed by editing `phora.toml` by
hand leaves its deployments as orphans: `sync` reports them, `phora list --orphans`
lists them, `phora sync --prune` removes them, and `phora rebuild-registry` forgets
those whose files are already gone.

A record is an orphan when its target no longer holds the binding that deployed it,
judged by the binding's identity (the `[targets.<t>.sources]` key). Removing one of two
bindings of a source orphans that binding's records alone; renaming the source a
binding points at orphans nothing.

A bare `phora add <url>` (no `--to`) deploys into the project: it ensures
`[targets.default]` (path `.`, flat layout) and binds the source into it. Set
`[defaults] auto_target = false` to opt out — then a bare `add` only declares the
source, and it deploys nowhere until bound. `--to` always routes to exactly the
named target(s) and never touches `[targets.default]`.

`bind` onto a target with no `sources` key creates the list with the bound
source(s); the target deploys exactly its listed sources (nothing until bound).

### Preview

`phora preview` is the dry-run projection view: per target, it shows each binding's
identity (the `[targets.<t>.sources]` table key, defaulting to the source name), the artifacts it selects,
and the destinations they'd land at under the target's layout — without writing
anything. Commits come from the lock and the tree from the mirror, with no network.
An unsynced source is annotated (`not locked`, `needs sync`, or `link working tree
gone`) rather than fetched, and the command still exits 0. Predicted flat-layout
collisions render as warnings. Where `check-match` is a single-path probe, preview
is the whole-tree view.

```
home
  dotfiles@a1b2c3d4 editor -> /home/me/deploy/editor
  dotfiles@a1b2c3d4 lint -> /home/me/deploy/lint
```

`--files` expands each artifact to the files it would deploy; `--json` emits the
same plan as a machine-readable document.

### Sync and update

The lock follows Cargo's contract: `sync` never moves an existing pin, and
`update` is the only command that does.

| Command | Pins |
| ------- | ---- |
| `phora sync` | keeps every locked commit; resolves only what the lock does not pin |
| `phora update [source]` | re-resolves each ref (or one source's) to its current tip |
| `phora sync --locked` | like `sync`, but a source the lock does not pin is an error |
| `phora sync --frozen` | like `--locked`, and fetches nothing; every pin must already be cached |

A link source has no pin: every sync reads its working tree. A plain `sync` records
the tree's current commit as `resolved = "link"`, and `--locked` and `--frozen` leave
that entry, or its absence, as it is, in `phora.local.lock` for a link source that
`phora.local.toml` overrides; `phora rebuild-registry` reconstructs a link
source's records without one. An entry written for a link source never pins the same
source once it deploys copies; its ref then resolves fresh.

A pin belongs to a source's remote and ref. Editing the remote, URL, `branch`, `tag`,
or `rev` resolves that source fresh on the next sync, as does a binding that names a
new ref. Editing the selection — `include`, `exclude`, `root`, `allow_symlinks`,
`preserve_executable` — keeps the locked commit; phora only re-selects and re-digests
it. A build source is keyed by its config instead, since it has no remote.

`update` reports each pin it moved as `phora: updated <source>: <old> → <new>`; a ref
edit picked up by `sync` reports `phora: <source> → <target>: <old> → <new>` per binding.
Artifacts the new commit no longer offers are removed and reported as `phora:
removed <source>:<artifact> (removed upstream)`. `--prune` covers the other
direction: artifacts you stopped selecting in config, or whose target you removed.

Both removals delete only what phora can prove it deployed unchanged: the files a
copy's record lists, each while its bytes still hash to the record, or a link that still
points where phora pointed it. A removal never touches an entry the record does not
list. A file you added inside a copied directory stays, and the directories it keeps
alive are reported as `kept directory <path>` (`prune_kept_directory`); a file you
already deleted is no change. A listed file you edited, a symlink in its place or in
the place of a directory above it, a file or directory that replaced a link, a link you
re-pointed — each is a conflict for its artifact. On a TTY, phora asks `[s]kip /
[d]elete / [e]ject / [a]bort`: eject forgets the record and keeps the files. Otherwise
it stays on disk with its record and is reported on every sync as `phora: keeping
<source>:<artifact> (<why>) at <path>: <what changed>` (`kept_local_change` in
`--json`); `--force` deletes the listed entries, and leaves a directory standing in a
listed file's place and whatever lies behind a symlink. In a `history` deployment a
file or directory you added is a conflict as well, since it may be work in progress;
`--force` removes the tracked files and the Git metadata and leaves what you added. A directory the
removal emptied and cannot delete is reported (`prune_left_directory`) and the run
succeeds.
A copy whose record `phora rebuild-registry` wrote where none stood proves nothing
about who put the files there, so removing it is a conflict as well, until a deploy
rewrites it.

Only a deletion is reported as removed; a record whose files were already gone is
forgotten without a line. A record forgotten while its files stay is reported by a
warning: `orphan_record_path_unknown` when phora cannot reconstruct the record's path,
`released_under_live` when a live artifact holds the path. Files of a retiring record
that lie inside another artifact's deployment are that artifact's: the rest of the
record's files are removed around them, and the record itself stays while the artifact
above was skipped or ejected and so has no record of its own. A `--prune` that leaves
orphans in place counts them (`orphans_kept_by_prune`) and points at
`phora list --orphans`.

A target or source renamed in config takes over what its old name deployed at the same
place, also when the path is respelled by case or through a symlink. Unchanged files are
redeployed under the new name; a file you edited is a conflict that lists what changed.
A file you ejected stays ejected under the new name, and the next `--prune` moves its
record and its entry there.

A symlinked directory you keep inside a target makes two paths one place. A removal
follows such links before it deletes: a retiring file that a live artifact reaches by
another path is that artifact's and stays.

A target whose path is a symlink is deployed through the link, and removals follow it
to the same place: `--prune`, `source rm` and an artifact removed upstream delete there
as at a plain path, within the target's recorded root. Only the target's path itself is
followed: a removal through a symlinked directory below it is refused, also with
`--force`, and so is one through a target path that links into a source's local
checkout. A composed target follows no link (see [Confinement](#confinement)).

### Conflicts

When `sync` finds a target file that was modified outside phora, or a foreign file
where an artifact wants to land, it prompts (on a TTY):

```
[s]kip / [o]verwrite / [e]ject / [a]bort
```

Non-interactive runs skip such files unless `--force` is given. A locally modified
artifact that upstream removed is kept the same way; see
[Sync and update](#sync-and-update).

Inside a copied directory, modified means anything phora did not put there: an edited
or missing file, a file, symlink, directory, fifo or socket you added, or a symlink
standing where a subdirectory was deployed. Before an update overwrites an artifact, and
before a removal deletes one, phora reads the files and compares their hashes; an
unchanged size and timestamp do not pass for an unchanged file. `phora list` and a sync
with nothing to deploy compare size and timestamp first, and `phora verify` always hashes.

### Hooks

`phora -C <directory> <command>` (or `--directory`) selects a project before
loading configuration or state. Both `phora.toml` and `phora.local.toml`, relative
source/target paths, locks, and hooks use that directory. A generator that needs pinned inputs
is a `build` source (see below), not a hook.

The global `[hooks] pre_sync` runs before sources are resolved or files selected,
so it can generate local source directories for the same sync. A failure stops
before source resolution, recovery, deployment, or pruning and preserves existing
lock entries. `PHORA_TARGETS` lists the consumer-configured targets; composed
transitive targets are resolved afterward.

A target's `on_change` fires once after a sync that added or modified that target's
artifacts (pure removals don't trigger it — that's what the global `post_sync`
escape hatch is for); the global
`[hooks] post_sync` runs after every sync. Hooks are declared only in
`phora.toml` / `phora.local.toml`.

```toml
[targets.neovim.hooks]
# a bare string runs under `sh -c`
on_change = "nvim --headless +'Lazy! sync' +qa"

[targets.editors.hooks]
# a table picks the shell; an array runs several in declared order (deduped)
on_change = [
  { run = "stylua .", shell = "bash -c" },
  "git -C ~/.config add -A",
]

[hooks]
post_sync = "notify-send 'phora synced'"   # runs every sync (when = "always")
```

A hook value is a command string, a `{ run = "...", shell = "..." }` table
(`shell` optional, default `sh -c`), or an array mixing both. Each hook sees
phora's full environment plus, for `on_change`:

| Variable              | Value                                             |
| --------------------- | ------------------------------------------------- |
| `PHORA_TARGET`        | the target name                                   |
| `PHORA_CHANGED`       | newline-separated absolute deployed paths of changed artifacts |
| `PHORA_CHANGED_NAMES` | newline-separated artifact names                  |

Artifacts land on disk before `on_change` and `post_sync` run. Hook success is
recorded, so a no-op sync runs no `on_change`; a hook that exits non-zero is not
recorded, makes `phora sync` exit non-zero, leaves the deployed files in place,
and re-fires on the next sync. `phora sync --no-hooks` deploys without running any hook.

Hook output is captured. Each hook that ran gets a row under `Hooks` with its
scope and duration; a failed hook also shows its captured output below the row:

```
Hooks
  ✓ on_change   nvim --headless +'Lazy! sync' +qa    2.4s

✓ Synced 1 target · 1 updated · 3.1s
```

Trust boundary. Hooks come only from the consumer's config. A synced source
tree that happens to carry a hook-shaped `phora.toml` is inert content — it is
never read as config and never executes.

### Templating

Files can be rendered per-machine with [minijinja](https://docs.rs/minijinja)
before they deploy. A source file named `*.tmpl` is rendered and lands with the
suffix stripped (`motd.tmpl` → `motd`); every other file copies byte-for-byte.
Variables come from a flat `[vars]` table:

```toml
[vars]
greeting = "hello"
editor = "nvim"
```

```jinja
{# editor/motd.tmpl → deploys as editor/motd #}
{{ greeting }} from {{ editor }}
```

The `.tmpl` suffix is the opt-in by default; a refined binding can widen it to
arbitrary globs or turn it off:

```toml
[targets.editor.sources]
# render these paths too, in addition to *.tmpl:
wide = { source = "dotfiles", template = ["*.conf", "config/*"] }
# render nothing, even .tmpl files:
plain = { source = "dotfiles", template = false }
```

Rendering is strict: referencing an undefined variable aborts that artifact's
export — its sibling artifacts still deploy. `phora.local.toml` overrides vars
per key — keys it omits keep their base value — so each machine fills in its own:

```toml
# phora.local.toml — overlays phora.toml, never committed
[vars]
greeting = "hi from this laptop"
```

Integrity. Phora hashes the *rendered* bytes, so `phora verify` checks the
deployed output, not the template. The lock records *source* bytes only: two
machines with different vars produce byte-identical locks, keeping the integrity
check machine-independent. Editing a variable marks the affected artifacts
outdated, and the next `phora sync` re-renders and redeploys them — no new commit
needed. `phora preview --files` shows the deployed name and flags what renders:

```
home
  dotfiles@a1b2c3d4 editor -> /home/me/.config/editor
    motd (templated)
    static.txt
```

## Configuration

Phora reads `phora.toml` from the working directory, optionally overlaid by
`phora.local.toml` (same schema; local values win per-key). See
[`phora.example.toml`](phora.example.toml) for a complete example.

```toml
# version = 1             # optional; 1 is the only schema version and the default
# protocol = "ssh"         # global default for forge sources (default https)

# [defaults]
# auto_target = true       # bare `add` populates [targets.default] (default true)

[hosts.github]
auth = { type = "token", env = "GITHUB_TOKEN" }   # remote is built in; just add auth

[sources.dotfiles]
host = "github"          # forge remote: host + repo (or use git = "…" for a literal URL)
repo = "me/dotfiles"
branch = "main"          # or tag = "...", or rev = "<sha>"; omit all to follow the repo's default branch
root = "modules"         # re-anchor the offer at this subdirectory
include = ["editor"]     # source-owned offer: include − exclude (gitignore)
exclude = ["**/*.bak"]

[targets.neovim]
path = "~/.config/nvim"
sources = ["dotfiles"]   # all-bare: a flat list of the sources this target deploys
layout = "flat"          # "flat" | "by-source" | { type = "prefixed", separator = "-" }

# a second target using the keyed-table form (key = identity, defaults to source name):
[targets.editor]
path = "~/.config/editor"

[targets.editor.sources]
nvim = { source = "dotfiles", take = ["nvim/**"] }
```

Changing a target's `layout` or `path` moves its artifacts: the next `phora sync`
deploys each one at its new destination and removes the files it deployed at the
previous one, without `--prune`. A previous copy modified since deploy stays where it
was, with a warning.

Target sources are an explicit allow-list: `["a", "b"]` deploys those two,
`[]` (or an omitted `sources` key) deploys nothing. Edit the list with `phora
bind`/`phora unbind` rather than by hand; `bind` onto a target with no `sources`
key creates it.

`[defaults] auto_target` (bool, default `true`) controls bare-`add` DX: when
on, `phora add <url>` without `--to` ensures `[targets.default]` (path `.`, flat)
and binds the source into it; set it `false` to make bare `add` declare-only.
`--to` is unaffected — it always routes to the named target(s).

Hosts supply remote templates and auth. `github`, `gitlab`, `codeberg`,
`sr.ht`, and `bitbucket` ship built in (both https and ssh); a `[hosts.X]` block
adds a new forge or overrides a built-in's `remote`/`auth`. Auth is either
`{ type = "token", env = "VAR" }` or `{ type = "ssh", key = "~/.ssh/key" }`.

Source flags: `allow_symlinks` (default off), `preserve_executable` (default on),
`deploy` (`"copy"` | `"link"`, default `"copy"`; `"link"` is local-overlay-only — see
[Link mode](#link-mode-local-development)).

Layouts decide how an artifact `a` from a binding `i` (its identity — the
`[targets.<t>.sources]` table key, defaulting to the source name) is placed in a target:

| Layout                          | Path        |
| ------------------------------- | ----------- |
| `flat` (default)                | `a`         |
| `by-source`                     | `i/a`       |
| `{ type = "prefixed", sep="-" }`| `i-a`       |

### Bindings

A target's `sources` says which sources it consumes — and, per source, how. Each
entry is a binding: the edge from a target to a source. The source owns the offer
(`root`/`include`/`exclude`); the binding owns the take — `take` subsets and renames
that offer for one target, without touching the source or any other target.

A target's `sources` takes one of two forms — never both at once:

- Flat list of bare names — `sources = ["dotfiles", "loqui"]`. Every source is
  consumed at its whole offer. This is the all-bare, zero-settings form (each
  element is equivalent to `name = {}`, which omits `take`).
- Keyed table — `[targets.<t>.sources]`, a map whose key is the binding
  identity and whose value is always a table refining that one binding. The
  key defaults to the source name; `source` is written only on divergence,
  when the identity differs from the source name. A bare entry inside a refined
  (keyed) target is `name = {}`. A binding may set `take`, `collapse`, `template`,
  `history` (see [History overlay](#history-overlay)), and a per-target ref
  (`branch`/`tag`/`rev`). A history binding takes the whole repository and rejects
  `take`, `collapse`, and `template`; the offer scope itself (`root`/`include`/`exclude`)
  is not a binding key.

Take subsets and renames the offer. A binding's `take` is a list whose entries are:

- a literal leaf (a plain offered path, e.g. `"nvim/init.lua"`) — kept verbatim;
- a gitignore glob (any entry with `*`, `?`, `[`, `]`, or a trailing `/`, e.g.
  `"nvim/**"`) — expands over the offer set only, never widening it;
- a rename table `{ "src" = "dest" }` — the offered leaf `src` is consumed and
  emitted at `dest` instead (destructive: it does not also land at `src`);
- a subtree rename `{ "dir/" = "dest" }` — a `src` ending in `/` re-roots every
  offered leaf under `dir/` at `dest` (`"."` is the target root).

A literal or rename `src` that is not in the offer, or a subtree `src` covering no
offered leaf, is a hard error (a `take` may not widen the offer; the diagnostic
suggests the closest offered leaf or directory). A glob that
matches nothing warns but does not fail. An omitted `take` takes the whole offer;
`take = []` takes nothing.

```toml
[targets.neovim.sources]
# take just the editor's tree, then rename one leaf as it lands:
nvim = { source = "dotfiles", take = ["nvim/**", { "nvim/init.lua" = "init.lua" }] }
```

Restriction. `branch`/`tag`/`rev` on a binding backed by a `url` source or a
`deploy = "link"` source are config errors — a url has no ref to resolve, and a link
source live-links a working tree rather than a pinned commit. `template` on a url
binding is a config error too. `take` works on a url binding as on any other: it
subsets an archive's files or renames a single downloaded file
(`paper = { take = [{ "2402.01030v4.pdf" = "code-act.pdf" }] }`).

Binding scope is rejected. `root`, `include`, `exclude`, and `map` are no longer
binding keys: setting any of them on a `[targets.<t>.sources]` entry is a hard parse
error with a did-you-mean diagnostic — it redirects `root`/`include`/`exclude` to the
source offer (`[sources.<name>]`) and `map` to the target `take` rename form. This is
pre-alpha; there is no migration shim.

Identity (the table key). A binding's identity is the
`[targets.<t>.sources]` table key; it defaults to the source name and you write
`source` only when the identity diverges. The identity keys the registry artifact
and the `by-source` and `prefixed` layout labels, and is structurally unique because
TOML keys are unique. To feed one source into one target as two slices, give each a
distinct key, each `take`-ing a different subtree of the same `source`. A genuine
destination clash between bindings is caught at sync as a collision. Bindings resolve
in identity (key) order, sorted alphabetically — independent of how a flat `sources`
list is written. The slices below take distinct keys for legible `by-source` labels
(`nvim/…`, `helix/…`):

```toml
[targets.editors]
path = "~/.config"
layout = "by-source"     # labels each slice by its identity: nvim/… and helix/…
[targets.editors.sources]
nvim  = { source = "dotfiles", take = ["nvim/**"] }
helix = { source = "dotfiles", take = ["helix/**"] }
```

Per-target version (`branch`/`tag`/`rev`). A binding may also set its own ref —
exactly as it sets its own `take`. The source's ref is the default;
a binding's ref overrides it for that target alone; a bare binding inherits the
source's ref. As on a source, set at most one ref per binding (precedence within a
binding is `rev` > `tag` > `branch`).

Each distinct ref gets its own lock entry, at its own resolved commit. Bindings
that don't override the ref collapse to the source's ref and share one lock entry, so
a config that names no binding refs locks byte-for-byte as before; a ref-overriding
binding records its own entry. Resolution still does one fetch per source —
that single fetch covers every ref the source's bindings name.

To bind one source at two versions, give each binding a distinct key, each naming the
same `source` and pinning its own ref:

```toml
[targets.tools]
path = "~/.local/tools"
layout = "by-source"     # stable/… and canary/… resolve to different commits
[targets.tools.sources]
stable = { source = "fzf", tag = "v0.55.0" }
canary = { source = "fzf", tag = "v0.56.0" }
```

CLI. `phora bind <source>… --to <target>` adds bindings; `--as`, `--take <entry>…`,
and `--branch`/`--tag`/`--rev` refine the binding. A `--take` entry is a leaf, a glob,
or a `src=dest` rename (the `=` form writes the `{ src = dest }` rename table). Any
binding refinement writes a keyed table entry; with no refinement it appends a bare
source name to the target's flat list (or, if the target is already a keyed table,
writes `name = {}`). `--branch`/`--tag`/`--rev` write a table binding pinning that ref
for the target. Because `--as` sets a single binding identity, it cannot apply to
multiple sources. `--root` is source-owned, not a binding key: `bind --root` writes
`root` onto each named `[sources.<name>]` table (and errors if a named source is not
declared in the file being edited). `phora unbind <identity>… --from <target>`
removes bindings by their identity.

`phora add <url>` and `phora source add <url>` carry the source-owned offer flags
`--root`, `--include <glob>…`, and `--exclude <glob>…`, which shape the NEW source's
offer (they land on `[sources.<name>]`, never on a binding). With `--to <target>`,
`phora add` also accepts `--as` to set the binding identity (it requires exactly one
`--to` target, erroring with multiple `--to` or none). The ref flags stay
source-level on `add`: `phora add`'s `--branch`/`--tag` add a source at a version, so
per-target ref overrides are a `bind` concern only (`bind --branch/--tag/--rev`).
Local/symlink overlays (`--local`/`--symlink`) accept neither `--to` nor binding
refinement flags.

### Renaming leaves (`take` rename)

There is no separate `map` construct — renaming is the `{ "src" = "dest" }` form of
a binding's `take`. Where the rest of phora keeps an offered leaf at its own path, a
rename entry consumes one offered leaf and emits it at a chosen destination instead.
The canonical case is a single shared file fanned out under the names different tools
expect:

```toml
[targets.agents]
path = "~/myproject"
[targets.agents.sources]
dotfiles = { take = [{ "AGENTS.md" = "AGENTS.md" }] }
claude   = { source = "dotfiles", take = [{ "AGENTS.md" = "CLAUDE.md" }] }
codex    = { source = "dotfiles", take = [{ "AGENTS.md" = "codex.md" }] }
```

One `AGENTS.md` in the source now lands three times, under three names, with no
copies in the source tree. A rename entry is `{ "<offered-leaf>" = "<dest>" }`: the
key is a path the source offers, the value the path it deploys as under the target's
layout.

- Destructive. The renamed leaf is emitted only at `dest`, not also at its
  original path. A `src` already covered by a glob in the same `take` is consumed out
  of that glob, so it is not double-emitted.
- The `src` must be offered. A rename whose `src` is not in the offer is a hard
  error (a `take` may not widen the offer); the diagnostic suggests the closest
  offered leaf. A leaf named both as a literal `take` and as a rename `src` is also
  rejected.
- Portable `dest`. A `dest` must be a forward-slashed relative path inside the
  target root: an absolute path, a `..` escape, or a backslash is rejected. Nested
  dests are allowed.
- No within-binding clash. Two entries resolving to the same destination (case-
  insensitively, NFC-folded) are a config error; one `src` renamed to two different
  dests is rejected too.
- Fan-out without duplication. The same source leaf renamed to different dests
  across bindings and targets is each its own binding under its own table key, naming
  the same `source`; their dests differ, so they never clash. The source is fetched
  once.
- Copy and link both work. Default `deploy = "copy"` materializes the leaf;
  `deploy = "link"` (local-path only — see [Link mode](#link-mode-local-development))
  makes the dest a symlink to the source leaf in the working tree.

Subtree renames. A `src` ending in `/` renames a whole directory: every offered
leaf under it is emitted with that prefix replaced by `dest`. `dest = "."` re-roots
at the target root; any other `dest` must be a portable relative path. One generated
tree can then feed several targets:

```toml
[sources.henia]
path = "./.henia"
deploy = "link"

[targets.claude]
path = "~/.claude"
sources.henia = { take = [{ "claude/" = "." }] }   # claude/skills/a/SKILL.md -> skills/a/SKILL.md

[targets.codex]
path = "~/.codex"
sources.henia = { take = [{ "codex/" = "." }] }
```

A literal or leaf rename inside the subtree wins for that leaf, a glob in the same
`take` does not re-emit a re-rooted leaf, and the longest matching subtree `src`
wins. Duplicate-destination and portable-`dest` rules apply per re-rooted leaf.
Re-rooted leaves are renames, so they deploy per-leaf: an omitted `collapse` and
`collapse = false` behave the same, and `collapse = true` is rejected as blocked.

Overlay. A binding's `take` lives on the binding, and a `phora.local.toml` `sources`
list replaces the base target's list wholesale — it does not merge per binding. A
local override of a target's `sources` must therefore restate every binding it
wants, including their `take`; base takes it omits are dropped for that target.

### Collapse (`collapse`)

A binding's `collapse` controls how a taken set materializes: per-leaf artifacts, or
one directory artifact (a directory symlink under `deploy = "link"`, a subtree copy
under `deploy = "copy"`). It is a binding-level opt (and has a mount-parity table —
see [Transitive dependencies](#transitive-dependencies)), exempt from the
binding-scope rejection alongside `template` and `take`.

- Omitted — algorithmic default. A directory collapses to one artifact exactly
  when every offered leaf under it is taken at its identity and no per-leaf rename
  targets it; collapse is maximal, taking the topmost clean directory. Under `link`,
  a within-dir exclude blocks collapse and the directory falls back per-leaf with a
  warning; under `copy`, an excluded child is simply pruned from the subtree and the
  directory still collapses.
- `collapse = false` — force per-leaf. Every kept leaf stays its own artifact even
  on a wholly-taken directory (snapshot semantics).
- `collapse = true` — demand the directory artifact. It is a hard error, naming the
  directory, if a within-dir exclude (under `link`) or a per-leaf rename makes
  whole-directory collapse impossible. This is the analogue of dotter's `recurse`:
  request the directory symlink/subtree, and fail loudly when it cannot be honored.

```toml
[targets.editors.sources]
# force a per-leaf snapshot even though the whole tree is taken:
nvim = { source = "dotfiles", take = ["nvim/**"], collapse = false }
```

When a set changes shape between syncs (one directory ⇄ per-leaf), phora redeploys
it under the new shape where the destination still holds what it deployed. A file
edited since, or one phora did not deploy there, is a conflict (see
[Conflicts](#conflicts)). Leaves that replace a directory symlink are written to a
real directory in its place, never through the link.

### Source kinds

A source declares its remote in exactly one kind — never more than one:

- *Forge:* `host = "<alias>"` + `repo = "<owner/repo>"`, resolved at sync time
  from the host's `remote` template. `host` may be omitted when `repo` is set, in
  which case it defaults to `github` (`repo = "owner/repo"` is github shorthand).
- *Local:* `path = "<dir-or-file>"`, a filesystem path used as the remote,
  with `~` and leading `~/` expanded to the current home directory.
- *Literal:* `git = "<url>"`, any https, `ssh://`, or scp-style (`git@host:path`)
  remote.
- *Url:* `url = "https://…"`, a downloadable resource (see below).

```toml
[sources.tropos]
host = "github"          # built in; omit to default to github
repo = "srnnkls/tropos"
branch = "main"

[sources.internal]
host = "company"         # defined in [hosts.company]
repo = "team/sub/proj"   # nested paths are fine
protocol = "ssh"         # per-source override (default is https)

[sources.scratch]
path = "~/dev/scratch"   # local checkout relative to the home directory
branch = "main"
```

Back-compat aliases. `git = "/abs/local"` still declares a local source.
`host` + `path` (forge owner/repo) is a deprecated alias for `host` + `repo`.

Home expansion also applies to the local `git` alias and target paths.
`~user` and tildes inside Git URLs remain literal.

> Breaking change: a bare `path = "owner/repo"` (no host) now means a LOCAL
> path, not a github forge source. The github shorthand moved to bare
> `repo = "owner/repo"`.

A host's `remote` is either a single template string (https) or a
`{ https = "…", ssh = "…" }` table. Templates fill three placeholders:

| Placeholder | Value                                              |
| ----------- | -------------------------------------------------- |
| `{path}`    | the source's `repo` (owner/repo), verbatim         |
| `{owner}`   | the first `/`-segment of `repo`                     |
| `{repo}`    | the remainder (so `{owner}/{repo}` ≡ `{path}` at any depth — GitLab subgroups) |

```toml
[hosts.company]
remote = { https = "https://git.company.com/{path}.git", ssh = "git@git.company.com:{path}.git" }
```

Built-in forges. `github`, `gitlab`, `codeberg`, `sr.ht`, and `bitbucket`
ship as `remote` tables with both https and ssh shapes, so no template is needed
for them. A `[hosts.X]` block of the same name overrides the built-in's `remote`
or adds `auth`; changing a host's `remote` re-points every source on that host
with no per-source edits.

Protocol. `protocol = "https" | "ssh"` selects which template key a forge
source resolves through. It defaults to `https`, can be set globally at the top
level, and is overridable per source. Selecting `ssh` against a host whose
`remote` has no `ssh` key is a config error. (`protocol` is ignored for literal
`git` and local `path` sources.)

The forge and literal forms of one repo — and its https and ssh remotes —
share a single mirror under the cache root's `git/` subdirectory (see
[State & locations](#state--locations)), so switching kind or protocol never
re-clones or refetches.

### Url sources

A `url = "https://…"` source is one of the four kinds (forge XOR local XOR git
XOR url). It downloads a resource and imports its contents as a source, then
discovers/exports/deploys exactly like a git source. `branch`, `tag`, `rev`, and
`root` have no meaning for a static resource and are config errors on a url source;
`include`/`exclude` still select files.

```toml
[sources.fzf-bin]
url = "https://github.com/junegunn/fzf/releases/download/0.55.0/fzf-0.55.0-linux_amd64.tar.gz"
digest = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
include = ["fzf"]
```

Adding. `phora add <https-url>` declares a url source unless the URL is a git
remote. A `.git` repo segment, a built-in or configured forge's `owner/repo`, or a
`…/tree/<ref>` URL marks a git remote by shape. Any other URL is checked with one
git smart-HTTP discovery request (`<url>/info/refs?service=git-upload-pack`): an
upload-pack advertisement or a `401` keeps it a git remote, anything else makes it
a url source. When no server answers, `add` notes it and keeps the git remote.

Formats. tar, tar.gz/tgz, and zip, detected by content (magic bytes); a
non-archive URL becomes a single file named from the URL basename.

Auto-strip. When an archive has exactly one top-level directory it is stripped
automatically, so version-stamped release tarballs (`fzf-0.55.0/…`) need no
per-version `root` — and `root` re-selection is unavailable on url sources anyway.
Only `include`/`exclude` apply; `root`/`branch`/`tag`/`rev` are config errors.

Integrity. An optional `digest = "<algo>:<hex>"` (`sha256:` or `blake3:`, 64
hex chars) is verified before extraction; a mismatch errors, naming the source
with expected vs actual.

Determinism. Content is imported as a content-addressed synthetic git commit
(fixed identity, fixed time, constant message), so identical bytes yield an
identical commit and no lock churn. Deployed files carry the time phora wrote
them, as with git sources.
`phora sync` reuses the locked import; `phora update` re-downloads, and the lock
advances only if the content changed. `phora verify`
re-hashes deployed files with the same guarantees as git sources.

Out of scope (for now). Auth for private assets and forge release-tag
resolution (latest tag → asset URL) are future work; v1 targets public URLs.

### History overlay

A history overlay is a binding-level opt-in for a Git-backed copy deployment. Phora
copies and verifies the content exactly as in ordinary copy mode: the deployed content
and its manifest remain authoritative. The overlay is orthogonal Git metadata that lets
`git log`, `git blame`, `git show`, and `git diff` work inside that deployment.

History belongs to `Binding.history`, not the source. The same source can therefore be
an ordinary copy binding for one target and history-enabled for another. A history
binding materializes the source's whole repository at the binding identity.

A common use is a project's committed manifest, which pins third-party references under
`resources/` for agents or other tools to inspect at the pinned version. The manifest
preserves the source and commit while `resources/gitoxide/` remains readable with its
upstream history:

```toml
[sources.gitoxide]
host = "github"
repo = "Byron/gitoxide"

[targets.resources]
path = "resources"

[targets.resources.sources.gitoxide]
history = true
```

`phora add --history <source> --to <target>` creates a history-enabled binding. To
apply the same existing source to several targets in one edit, repeat `--to`:

```bash
phora bind gitoxide --history --to resources --to docs
```

A history binding is the only thing that makes phora clone a source's full history:
every other mirror holds depth-1 slices of the pinned commits, with file contents
fetched only for the files phora deploys. Once a mirror has full history it keeps it.

A history deployment is read-only: it shows the pinned commit and nothing else. When
its `HEAD` or index moves off the pin, `phora verify` fails and the next `phora sync`
puts them back, dropping any commit made there. A branch created inside lands in the
shared cache mirror, where every other overlay of that repository sees it.

To work on the code, eject it. `phora eject <artifact> --source <s> --target <t>` turns
a history deployment into a standalone clone: a real `.git` directory with its own
objects (hard-linked from the cache where possible), detached at the pin, with `origin`
set to the upstream and its branches as `origin/*`. Local edits show up in `git status`.
phora stops managing the directory, and `phora uneject` refuses while the clone's `.git`
is there.

When a history deployment is inside your own Git work tree, the enclosing repository
sees it as an embedded repository. Add that deployment path to the enclosing
repository's `.gitignore` unless you intend to manage it there.

### Link mode (local development)

By default `deploy = "copy"` materializes each artifact from the committed git
ODB — point-in-time, content-hashed, verifiable. Each file's bytes are written
once to a content store under the cache root (`content/`) and reflinked into
place, so every deployment of the same content shares its blocks on a
copy-on-write filesystem (APFS, Btrfs, XFS). Where the cache and target cannot
clone, files are written directly. Every clone is read back against the
committed bytes; a store object that no longer holds them is rewritten, and the
sync warns with the object's path.

`phora cache prune` removes store objects that no registry under the state root
records, skipping objects written in the last hour; `--dry-run` lists them
instead. A successful sync runs the same prune once a week. Deployed files are
independent clones, so a prune never changes a deployment. A project whose
`[paths] state` points elsewhere is invisible to other projects' prunes; its
objects may be removed and rewritten on its next sync. For a
tight dev loop, `deploy = "link"` instead symlinks the artifact destination
at the source's live working tree (`<source path>/<root>/<artifact>`, absolute).
Uncommitted edits in the checkout are visible through the target immediately, with
no re-sync.

Two guardrails apply:

- Local path only. A link source must be a local source: `path = "/dir"` (or
  the `git = "/dir"` alias), a local filesystem path. `deploy = "link"` on a remote
  URL is a config error that names the source. A relative path counts as local only
  if it exists relative to the working directory; a relative path that does not yet
  exist is rejected as "not local".
- Portable paths in shared config. `deploy = "link"` is allowed in either
  `phora.toml` or `phora.local.toml`. A committed (`phora.toml`) link source over an
  absolute path syncs but prints a non-fatal stderr warning that names the source:
  an absolute checkout path is machine-specific and rarely portable across machines.
  A committed link over a relative (portable) path warns nothing. Machine-specific
  checkouts still belong in `phora.local.toml`, which never warns.

Linked artifacts sit outside the integrity model: their registry record carries
a `linked` marker and no per-file hashes. `phora verify` skips them, drift detection
never reports the content behind them modified, `phora list` shows them as `linked`, and
`phora rebuild-registry` reconstructs the marker without hashing, and only where a
symlink or nothing stands, keeping the record of anything else; a link such a record
describes is re-pointed only while it still reaches the source. Sync compares the
link itself with its record: a regular file, a directory, or a re-pointed symlink in
its place is a conflict (see [Conflicts](#conflicts)), and a link recorded for a
source path that has since moved is re-pointed at the new path. A link source is a
live mirror: when a file or directory leaves its offer (deleted, renamed, or no
longer included), every sync removes the managed symlink, dangling or not, forgets
its record, prunes the directories it emptied, and reports the removal.
`--prune` removes an orphaned linked artifact by deleting
the symlink only, and only while it still points where phora pointed it; a record
written before v0.5.0 holds no target, and one `phora rebuild-registry` wrote holds
only what the disk showed, so either vouches for a link that points inside its
source's path. A regular
file, directory, or re-pointed symlink in place of a dropped artifact is preserved as
a conflict of that artifact while the rest of the sync proceeds; `--prune` keeps it,
and `--force` or `phora eject` resolves it (see [Sync and update](#sync-and-update)).
A dropped artifact whose link is already gone loses its record. A link that is gone
while its artifact is still offered reads as missing and is redeployed on the next
sync. A link that still reads what phora recorded, or for such a record points inside
its source's path, moves with its file to another link source bound to the same target.
Switching a source between `link` and `copy` replaces an unchanged destination on the
next sync (symlink ⇄ materialized copy, with full integrity restored on `copy`). If a
symlink cannot be created (e.g. on Windows without the privilege), phora warns,
skips that artifact, and continues the rest of the sync.

```toml
# phora.local.toml — overlays phora.toml, never committed.
# Override the `loqui` source onto a local checkout and live-link it.
[sources.loqui]
path = "/home/me/dev/loqui"  # local source; the live working tree
deploy = "link"
```

`phora add --local <path>` writes that overlay for you: it records
`path = "<abspath>"` for a local source in `phora.local.toml` (never `phora.toml`).
`phora add --symlink <path>` does the same and adds `deploy = "link"` to live-link it.

## Transitive dependencies

So far a source has been a flat bag of artifacts. A *transitive dependency* is a
source that is itself a phora project — it ships its own `phora.toml` with its own
`[sources]`, `[targets]` and `[offers]`. Instead of re-typing that project's layout
into your config, you bind it like any other source and phora composes what it
offers straight into your target.

Take [`srnnkls/tropos`](https://github.com/srnnkls/tropos), a toolkit of
agent-harness artifacts — skills, commands, agents, workflows. Its `loqui` skill
hands the agent language-specific coding guidelines, but those live in a separate
repo, [`srnnkls/loqui`](https://github.com/srnnkls/loqui), and the skill expects them
vendored underneath it at `skills/loqui/reference/loqui/`. So tropos declares loqui
as one of its own sources and a target that places it there. Mark tropos
`transitive = true`, bind it, and phora follows that edge.

```toml
# your phora.toml
[sources.tropos]
host = "github"
repo = "srnnkls/tropos"
branch = "main"
transitive = true

[targets.claude]
path = "~/.claude"
sources = ["tropos"]      # compose tropos's default offer under ~/.claude
```

```toml
# inside srnnkls/tropos, its own phora.toml — the slice that matters here:
[sources.loqui]
host = "github"
repo = "srnnkls/loqui"    # the language guidelines the loqui skill leans on

[targets.loqui]
path = "skills/loqui/reference/loqui"   # relative — composes under the binding target
sources = ["loqui"]
```

A `phora sync` now fetches tropos, reads its `phora.toml`, resolves its `loqui`
source, and deploys tropos's own files plus loqui's artifacts (its `languages/` and
`resources/` trees) at `~/.claude/skills/loqui/reference/loqui/…`, exactly where the
skill looks for them. One binding, and tropos's dependency rode along. A target can
bind several transitive sources, each composing under the same path.

That `phora.toml` is also tropos's own config: a sync inside tropos deploys loqui
into `skills/loqui/reference/loqui` there.

### Offers

An *offer* is what a repo publishes to the configs that bind it: its own files plus
the targets it selects. Every repo has a `default` offer without declaring one; it
offers the repo's own files and every offerable target. `[offers.<name>]` declares
more offers, or overrides `default`:

```toml
# tropos/phora.toml
[sources.loqui]
host = "github"
repo = "srnnkls/loqui"

[sources.moira]
host = "github"
repo = "srnnkls/moira"
root = "rules/fas"

[targets.loqui]
path = "skills/loqui/reference/loqui"
sources = ["loqui"]

[targets.moira]
path = "rules/fas/moira"
sources = ["moira"]

[offers.default]
include = ["skills/**", "agents/**", "rules/fas/**"]

[offers.fas]
root = "rules/fas"
targets = ["moira"]
```

- `targets` selects targets by key. Omitted, it selects every offerable target under
  the offer's `root`; `targets = []` offers own files only.
- `root`, `include` and `exclude` shape the own files exactly as they shape a plain
  source's offer. `root` also re-roots the selected targets: `fas` offers moira at
  `moira`, `default` at `rules/fas/moira`.
- Own files never carry `phora.toml` or `phora.lock` (unless `include` names them),
  nor any target's path, so a committed copy of what a target deploys never rides
  along — even when the offer does not select that target.
- A target is offerable when its path is relative to the repo and every source it
  binds can be fetched or built by a consumer: no local `path`, no
  `deploy = "link"`, and no build that carries its own command (see
  [Offered builds](#offered-builds)). Local-only targets such as `~/.claude` stay
  out of `default`; naming one in `targets` is a config error, and so is naming a
  target outside `root`.
- Offers belong to the committed `phora.toml`; `phora.local.toml` cannot declare them.

A binding picks an offer with `offer`; without one it gets `default`:

```toml
[targets.fas-rules]
path = "~/.config/fas/rules"
sources.tropos = { offer = "fas" }
```

`phora bind tropos --to fas-rules --offer fas` writes the same binding. A transitive
source cannot set its own `root`, `include` or `exclude`: the offer is the repo's to
declare, and the binding's `take` subsets it (see [Subsetting an offer](#subsetting-an-offer)).

### Binding a local package

One source can supply several targets, each binding its own offer or ref:

```toml
[sources.tropos]
path = "~/projects/tropos"
branch = "prototype/henia-phora"
transitive = true

[targets.canonical]
path = ".phora/canonical"
sources = ["tropos"]

[targets.preview]
path = ".phora/preview"
sources.tropos = { branch = "preview" }
```

The offer's own files are the package's committed snapshot at the pinned commit,
never the consumer's working directory or uncommitted files. A binding of a
transitive source accepts `offer`, one of `branch`/`tag`/`rev`, `take` and
`collapse`; `template` and `history` are rejected.

The offered files and the `phora.toml` that declares them use the same pin.
Ordinary sync preserves that pin; `phora update tropos` advances it and removes what
the new commit no longer offers. `phora sync --frozen` replays
from the cache. Ownership survives updates and switches between offers that share
a `root`, while hook trust remains tied to the actual commit.

To develop a package in place, declare it with `deploy = "link"`. Its `phora.toml`
and own files are then read from the live working tree, uncommitted files
included, and the own files deploy as symlinks into that tree; phora writes
nothing into it. The package locks like any link source (`resolved = "link"`, no
mirror, so `--frozen` does not need one) and `update` leaves it untouched, while
its remote dependencies still lock and update at pinned commits. A target inside
the package that binds a linked source is never offered. Switching a package
between a pin and `deploy = "link"` keeps its artifacts owned: one
`phora sync --prune` replaces copies with links (or links with copies) and prunes
what the other snapshot offered. A `phora.local.toml` override to `path` +
`deploy = "link"` drops the base source's `branch`/`tag`/`rev`:

```toml
# phora.local.toml
[sources.tropos]
path = "~/projects/tropos"
deploy = "link"
```

### Build sources

A `build` source runs a command over pinned inputs and deploys the committed
output. One root config pair can compile Tropos and its transitive Loqui
dependency with Henia. In `phora.toml`:

```toml
[sources.tropos]
path = "~/projects/tropos"
branch = "main"
transitive = true

[sources.henia]
build = { inputs = ["tropos"], run = "henia build $PHORA_INPUT/tropos --output $PHORA_OUTPUT", key = "henia --version" }

[targets.claude]
path = ".probe/home/.claude"
sources.henia = { take = [{ "claude/" = "." }], collapse = false }
```

Each input deploys into `$PHORA_INPUT/<name>`, with its offer applied and a
transitive input's dependencies composed. The command writes into an empty
`$PHORA_OUTPUT`; on exit 0 phora commits the output into its cache, and the
source locks, deploys, verifies and prunes like any copy source. `run`, `shell`
and `cmd` take the hook command forms; `key` is a command whose stdout joins the
build key.

The build key hashes the command, the `key` output, and every materialized input
file. A sync reruns the command only when the key differs from the lock; `phora
update <source>` forces a rerun. A failed rerun keeps the previous output
deployed and exits 1; a first build that fails stops the sync. `--frozen` never
runs a build.

A build can also run a *tool* instead of its own shell command. `tool` names it as
`<identity>@<version>`, and the command never goes through a shell: `cmd` is argv
as written, and a string `run` is split into argv with shell-style quoting but
rejects shell syntax (`;`, `&`, `|`, `$`, backticks, `<`, `>`). `{input}` and
`{output}` expand to `$PHORA_INPUT` and `$PHORA_OUTPUT`. The tool must be granted
under `[tools]`:

```toml
[tools."github:srnnkls/henia"]
mise = true                    # or: path = "~/bin/henia"

[sources.henia]
build = { tool = "github:srnnkls/henia@0.1.0-alpha.4", run = "henia build {input} --output {output}", inputs = ["tropos"], offer = "source" }
```

A grant sets exactly one route:

- `mise = true` resolves the build's pinned version through
  [mise](https://mise.jdx.dev): an offline `mise bin-paths` lookup, and
  `mise install` when the pin is missing (never under `--frozen`). The command's
  first word must be one of the executables that version provides.
- `path = "…"` runs that file as the tool, whatever version the build pins;
  compatibility is yours.

Either way phora runs the resolved file by absolute path, never through `PATH`, and
refuses a grant that is a shell or interpreter (`sh`, `bash`, `python`, `node`,
`env`, …), since its arguments could say anything. The build key hashes the tool
identity, its version, the argv and the executable's contents, so swapping the
binary or bumping the pin rebuilds. `phora.local.toml` may add or override grants.

`offer` binds the transitive inputs with that offer. Without `inputs`, a build
reads one of its own repo's offers (`default` when `offer` is omitted),
materialized at `$PHORA_INPUT` itself: the working tree plus the targets that offer
composes.

### Offered builds

A repo can offer what a build makes from it without ever handing its consumers a
shell command. The repo's build runs a tool over one of its own offers; a target
places the output, and an offer selects that target:

```toml
# tropos/phora.toml
[tools."github:srnnkls/henia"]   # used when tropos syncs itself; never read by consumers
mise = true

[sources.loqui]
host = "github"
repo = "srnnkls/loqui"

[sources.harnesses]
build = { tool = "github:srnnkls/henia@0.1.0-alpha.4", run = "henia build {input} --output {output}" }

[targets.loqui]
path = "skills/loqui/reference/loqui"
sources = ["loqui"]

[targets.claude]
path = "dist/claude"
sources.harnesses = { take = [{ "claude/" = "." }] }

[offers.claude]
root = "dist/claude"
targets = ["claude"]
```

```toml
# your phora.toml
[tools."github:srnnkls/henia"]
mise = true

[sources.tropos]
host = "github"
repo = "srnnkls/tropos"
transitive = true

[targets.claude]
path = "~/.claude"
sources.tropos = { offer = "claude" }
```

- The dependency describes the whole build, the tool, its version and its
  arguments, as data; you decide whether that tool may run and how it resolves. A
  dependency's `[tools]` is never read, and a build that carries its own shell
  command is never offered. Binding an offer whose tool you have not granted fails
  with the grant to add and a link to the build in the dependency's `phora.toml` at
  the pinned commit (see [Hook trust](#hook-trust) for the link format).
- The build reads the dependency's pinned commit (or its linked working tree) with
  the named offer composed, at `$PHORA_INPUT`. It runs in a scratch directory, not
  your project, and a symlink that resolves outside its input or output fails the
  build.
- An offer never contains a build that reads it: tropos's `default` leaves out the
  `claude` target, so the build's input is tropos's own files plus loqui, and an
  offer that selects its own build's target is a config error.
- The output locks and replays under `--frozen` like any build; one build serves
  every offer and binding that places it.

A grant vouches that the tool treats its arguments and input as data. A tool that
executes code named in its arguments (a plugin flag, an `--eval`) hands the
dependency code execution.

### How composition works

- The binding target's `path` is the anchor. Own files land at the anchor; each
  offered target lands at its path relative to the offer's `root`, joined under the
  anchor — tropos's `loqui` target at `skills/loqui/reference/loqui`, bound from
  `~/.claude`, deploys to `~/.claude/skills/loqui/reference/loqui`.
- The dep's own layout governs its artifacts, not yours. If that target declares
  `layout = "by-source"`, loqui's trees nest one level deeper under the source
  identity rather than landing flat — and that's tropos's call, not yours, even when
  your `claude` target is `prefixed`. The anchor's layout is never re-applied to a
  composed subtree.
- Nothing silently merges. A dep's sources are namespaced per binding. If both you
  and tropos define a source named `loqui` pointing at different repos, your `loqui`
  serves your targets and tropos's is a distinct instance serving its own. Bind a
  second repo that pulls its own `loqui` and the two stay separate too. And an
  offered target that binds a transitive source of its own composes recursively,
  with a cycle guard so a diamond collapses to a single fetch instead of looping
  forever.
- Real collisions are hard errors. If two offered targets resolve to the same
  destination, the sync stops and names the path (`composed targets resolve to the
  same destination`) rather than letting one quietly clobber the other.

### Subsetting an offer

A binding's `take` and `collapse` subset what an offer composes, the way they
subset a plain source's offer. `take` paths are written against the offer's output,
own files and offered targets alike; the dep cannot override them.

```toml
[targets.claude]
path = "~/.claude"
# keep only the gestalt skill, rename one leaf, and land everything per-leaf:
sources.tropos = { take = ["skills/gestalt/**", { "skills/gestalt/SKILL.md" = "skills/gestalt/skill.md" }], collapse = false }
```

### Confinement

A dep's `phora.toml` is untrusted input, so a composed dep can only ever write
inside its anchor. phora rejects, at compose or write time:

- a dep target path that escapes the anchor with `..`, is absolute, or carries an
  unsafe path component;
- a write whose anchor ancestor is a symlink (no following a planted link out of
  the tree);
- writes into protected paths — your `phora.toml`/`phora.lock`, `.git`, and phora's
  own state and cache roots;
- `deploy = "link"` on a transitive source (a link would point at an unconfinable
  mirror path); your own link sources are unaffected.

A dep's inner sources resolve their remotes against your host registry, so the
dep records intent (`host` + `repo`) and your config decides the protocol and the
forge URL. An inner source with an absolute-path or `file://` remote is rejected:
a dep cannot reach back onto the consumer's local filesystem.

### Hook trust

Here is the sharp edge. A tropos target might carry a hook — say `on_change = "mise
trust && mise install"` to provision the toolchain it just laid down — a shell
command its author wants run after the files land. That command would run on your
machine, from a repo you don't control. So phora never trusts a dep's hooks
implicitly. On the first sync, discovered dep hooks are stripped — recorded, but
not run — and the sync tells you so. You approve them deliberately:

```bash
phora trust tropos --list   # show each hook: its command, its commit-pinned preimage,
                            # and the dep surface around it (see below)
phora trust tropos          # same, then prompt [y/N] per hook; a yes is recorded
```

What `--list` shows around each hook depends on whether you have trusted it before.
A hook you have approved at an earlier commit renders the file-level diff between
that trusted commit and the current candidate commit, so you can see what moved in
the dep before re-trusting. A hook with no prior trusted commit instead lists the
dependency-repo-relative files the consumer composes from the dep at the candidate
commit — the actual surface the hook will run against, honoring the binding's
include/exclude. Both are read from the cache mirror. The diff fetches the trusted
commit by id when the mirror does not hold it; if the candidate commit is unresolved
or absent from the mirror, the listing degrades to a `run phora sync first` notice
rather than guessing.

To read the surrounding tree directly, `phora trust tropos --show <path>` prints a
dep file at the pinned candidate commit, also offline. A UTF-8 file prints its
contents; a directory lists its direct entries ls-style, with subdirectories
slash-suffixed; an absent path errors naming the path; binary (non-UTF-8) content is
refused rather than dumped; and a commit not yet in the mirror points you at
`phora sync`. `--show` requires a source and refuses to guess when one source has
several distinct pinned dep commits — it names them so you can disambiguate.

Each listed hook also links to where it is written, at the commit under review:
`defined: https://github.com/<owner>/<repo>/blob/<commit>/phora.toml#L<line>`. The
link follows the host the dependency's remote belongs to, through each host's
`web` template (`{path}`, `{owner}`, `{repo}`, `{commit}`, `{file}`, `{line}`).
The built-in forges ship one, and `[hosts.<name>] web = "…"` sets your own. A
remote that matches no host shows its path and line instead.

Approval is consumer-owned and lives in your `phora.lock` (a `[[trusted_hooks]]`
entry pinned to the hook's command and the exact dep commit it came from);
discovered-but-unapproved hooks sit under `[[candidate_hooks]]`, which carries no
trust at all. A trusted hook runs on the next sync without a prompt — but the moment
the dep changes that hook or the files around it, the preimage stops matching and it
drops back to needing approval. There is deliberately no "trust on first sight."

When hooks are stripped, an interactive sync exits non-zero so a human acts on it; a
non-interactive run (CI) surfaces the same notice but stays green, because the files
are deployed and only the post-processing was skipped. `phora sync
--no-transitive-hooks` skips composed-dep hooks entirely (your own hooks still run),
and `phora trust tropos --revoke` drops every approval for a dep.

### Reproducibility

`phora sync --locked` requires every source — root, bound dep, and nested dep
alike — to be pinned in the lock. A miss hard-errors, naming the source (and, for a
nested dep, its depth) so a drifted or dropped pin can't pass silently; locked pins
missing from the cache are still fetched, so it works on a fresh checkout. It is the
"the lock is the law" mode for CI. `phora sync --frozen` adds offline: it fetches
nothing, so every pin must already be in the cache. A `phora.local.toml` overlay can flip a source to
`transitive = true` for a single machine, exactly like any other per-machine
override.

### Residual risk

Trust here is behavioral, not a sandbox. An approved hook runs as you, with your
full privileges and phora's full process environment — phora pins *what* runs and
re-prompts when it changes, but it does not confine *how* it runs. v1 ships no OS
sandbox, no environment sanitization, and no signature or provenance check. The
trust pin is whole-commit, so any change to a dep's commit re-prompts every one of
its hooks; the file-level diff narrows what you have to read, not what re-prompts.
For a dependency you would not already trust to run code on your machine, vet it in
an outer VM or container before you approve its hooks.

## Worktrees

Here, a worktree is a source's live working tree in link mode or the project directory
from which you run `phora sync`; it is not a target history overlay. A history overlay
is a copy deployment with Git metadata (see [History overlay](#history-overlay)).
Running `phora sync` is cheap to repeat: an unchanged lock means no refetch.

Carrying ignored or local files (`.env`, editor settings, submodules) across
worktrees is out of scope — use [`git-worktreeinclude`](https://github.com/srnnkls/git-worktreeinclude)
for that. Migration: move any `[worktree].includes` entries into a
`.worktreeinclude` and drive them with `git-worktreeinclude`.

## Development

```bash
mise run check     # clippy (pedantic, -D warnings) + rustfmt --check + tests
mise run test      # cargo test
mise run fmt       # cargo fmt
```

### Testing

```bash
mise run test-integration   # scrut suites under tests/scrut/ against a release build
```

The scrut suites drive the shipped binary end to end and double as runnable usage
docs. [`tests/scrut/showcase.md`](tests/scrut/showcase.md) is a narrated
walkthrough — adding a git source, projecting it, then layering a machine-local
symlink overlay — whose assertions CI keeps honest.
