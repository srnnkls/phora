# The phora guide

Every flag and config key is listed in [REFERENCE.md](REFERENCE.md); the mechanisms behind a sync are in
[Under the hood](#under-the-hood).

## Contents

- [How phora works](#how-phora-works)
- [Your first sync](#your-first-sync)
- [Sources](#sources)
- [Choosing what ships](#choosing-what-ships)
- [Targets](#targets)
- [Bindings](#bindings)
- [Layouts](#layouts)
- [Renaming](#renaming)
- [Collapse](#collapse)
- [Staying in sync](#staying-in-sync)
- [Hooks](#hooks)
- [Templating](#templating)
- [Link mode](#link-mode)
- [History overlay](#history-overlay)
- [Building sources](#building-sources)
- [Transitive dependencies](#transitive-dependencies)
- [Under the hood](#under-the-hood)
- [When something looks wrong](#when-something-looks-wrong)
- [Where to look next](#where-to-look-next)

## How phora works

phora copies files from where they are published into the directories that use
them, and remembers what it put where. A handful of terms carry the whole model:

- A *source* is where content comes from: a git repository, a local directory, or
  a file to download.
- The *offer* is the set of files a source publishes. The source shapes it with
  `root`, `include` and `exclude`.
- A *target* is a directory on your machine that phora deploys into.
- A *binding* connects one target to one source. Its *take* picks the part of the
  offer that this target wants, and can rename files on the way.
- An *artifact* is one file or directory that phora deploys as a unit, named by
  its path in the offer.
- The *lock* (`phora.lock`) pins every source to one commit. The *registry*
  records what landed where, with a hash for every file.

A `phora sync` runs these steps in order:

1. Run the global `pre_sync` hook.
2. Run any [build sources](#building-sources) whose inputs changed.
3. Read the manifests of any [transitive dependencies](#transitive-dependencies).
4. Resolve every source to one commit, fetching what the cache lacks.
5. Work out which artifacts each target should hold.
6. Compare that plan with the disk and the registry, and ask about conflicts.
7. Run each target's `pre_deploy` gate, then look at the disk again.
8. Write the artifacts.
9. Remove what you asked to prune.
10. Run your `on_change` hooks, then `post_sync`, then the approved `on_change`
    hooks of transitive dependencies, and write `phora.lock`.
11. Drop the state of projects that are provably gone, and name the rest for
    [`phora gc`](#dead-state).

Everything phora reads becomes a git commit in one content-addressed store per
machine, including a downloaded tarball. That is why a URL source locks, deploys
and verifies the same way a repository does. Every project on the machine shares
the store: a repository is fetched once, only at the commits you pin and only for
the files you select unless a binding asks for [history](#history-overlay), and
each project gets a copy of its own slice. Those copies are reflinked from a
store of file contents, so on a copy-on-write filesystem every deployment of the
same bytes shares its blocks.
[Under the hood](#under-the-hood) shows how the store is laid out.

## Your first sync

Start with an empty directory and a `phora.toml` that deploys phora's own README:

```toml
[sources.phora]
repo = "srnnkls/phora"
branch = "main"
include = ["README.md"]

[targets.demo]
path = "./out"
sources = ["phora"]
```

Run a sync, then ask phora what it did:

```console
$ phora sync
phora sync  /home/me/demo

Sources
  ✓ phora  github srnnkls/phora @ main  fetched   1.2s

Targets
  ✓ phora → demo  out  1 added
    + README.md

✓ Synced 1 target · 1 added · 1.3s

$ phora list
demo:
  phora/README.md  ✓ clean

$ phora verify
all verified
```

Here is what the sync did:

1. It read `phora.toml`, plus `phora.local.toml` if one exists.
2. It resolved `main` to one commit, fetched that commit into its cache, and
   wrote it to `phora.lock`. The cache gets the commit alone, without history,
   and only the file contents the source selects: here, one README.
3. It worked out the offer: just `README.md`.
4. It copied `README.md` into `./out` and recorded the file's hash.

The report lists each source with how it was resolved, each binding with what
changed in its target, then any warnings and a one-line summary. On a terminal,
live progress runs above it while the sync works.

`phora list` shows each artifact as `<binding>/<artifact>` with its state.
`phora verify` hashes the deployed files again and compares them with the record.
It exits non-zero on any mismatch, so it works as a CI check.

Run `phora sync` again tomorrow and you get the same commit. To move to the
latest one, run:

```bash
phora update
```

`sync` honors the lock and `update` advances it. A plain sync is reproducible
and works offline once the cache holds the commit.

You don't have to write `phora.toml` by hand. `phora add` declares a source and
binds it, and `phora bind` edits bindings. See [phora add](REFERENCE.md#phora-add)
and [phora bind](REFERENCE.md#phora-bind).

## Sources

A source is one of four kinds: a forge repository (`repo`), a git remote (`git`),
a local path (`path`), or a download (`url`).

### Repositories

The shortest form names a repository on a forge:

```toml
[sources.phora]
repo = "srnnkls/phora"      # host defaults to github
branch = "main"
```

`host` picks the forge. `github`, `gitlab`, `codeberg`, `sr.ht` and `bitbucket`
are built in, and a `[hosts.X]` table adds your own. Your config records the
forge and the repository; the host decides the URL, so you can move from https
to ssh with one `protocol = "ssh"` line.

For any other remote, write it out:

```toml
[sources.bat]
git = "https://github.com/sharkdp/bat.git"
tag = "v0.24.0"
```

Pin at most one of `branch`, `tag`, `rev` or `version`. With none, phora follows
the remote's default branch. A `rev` is a full commit id: 40 hex characters, or 64
for a SHA-256 repository. phora rejects an abbreviated one, because a short id is
unique only until the repository grows another commit that starts the same way.

`version` follows releases instead of one fixed tag:

```toml
[sources.loqui]
repo = "srnnkls/loqui"
version = "0.1"
```

phora lists the remote's tags, picks the newest one the range allows and locks
its commit. The range reads as in Cargo: `"0.1"` means `^0.1`, any `0.1.x`, and
`">=0.1, <0.3"` combines comparators. npm, Composer and Terraform read a bare
version more narrowly. Where `version` on a Cargo git dependency only checks the
manifest, here it picks the tag. [Version ranges](REFERENCE.md#version-ranges)
lists which tags count and how prereleases match.

All spellings of one repository share a single cached mirror, so switching
between https, ssh and the `host` form never fetches it again.

A private repository authenticates the way git does. Over https, phora asks the
credential helpers in your git config (`credential.helper`) and passes
`credential.<url>.username` along, which tells Git Credential Manager which of
several accounts to use. Over ssh, your ssh client and agent authenticate.
Without a terminal, as in a hook, a scheduled job or CI, prompts are off, and a
helper that cannot answer fails the fetch (see
[troubleshooting](REFERENCE.md#a-private-fetch-fails-without-a-terminal)).

### Local directories

`path` names a git repository on your machine:

```toml
[sources.notes]
path = "~/projects/notes"
branch = "main"
```

A leading `~` or `~/` expands to your home directory. A relative path resolves
against the project root. `path = "owner/repo"` is a local path; the forge
shorthand is `repo = "owner/repo"`.

A local source still deploys from committed history. To deploy the files you are
editing, use [link mode](#link-mode).

### URLs

A URL source downloads one file or archive:

```toml
[sources.fzf-bin]
url = "https://github.com/junegunn/fzf/releases/download/v0.55.0/fzf-0.55.0-linux_amd64.tar.gz"
digest = "sha256:4df2393776942780ddab2cea713ddaac06cd5c3886cd23bc9119a6d3aa1e02bd"
include = ["fzf"]
```

phora downloads the file, checks the `digest` if you set one, unpacks it, and
imports the contents as a single commit. From then on it behaves like any other
source.

- tar, tar.gz and zip are recognized by their contents. Anything else becomes a
  single file named after the URL.
- An archive with one top-level directory, such as `fzf-0.55.0/`, loses that
  directory, so a version bump keeps your paths stable.
- The digest (`sha256:` or `blake3:`) is checked before anything is unpacked.
- `branch`, `tag`, `rev`, `version` and `root` are errors on a URL source.
  `include` and `exclude` still work.

The same bytes always import to the same commit, on any machine. A plain `sync`
reuses the locked import. `phora update` downloads again, and the lock moves only
if the content changed. Edit the `url` and the next plain `phora sync` downloads
the new file.

Reach for a URL source when the upstream publishes built files, such as release
binaries or a vendored bundle, and its git history is of no use to you.

## Choosing what ships

The offer belongs to the source. Grow the first example so the source publishes
the changelog and the `docs` directory too:

```toml
[sources.phora]
repo = "srnnkls/phora"
branch = "main"
include = ["README.md", "CHANGELOG.md", "docs"]
exclude = ["docs/RELEASING.md"]
```

`include` and `exclude` use gitignore syntax. The offer is everything `include`
matches minus everything `exclude` matches. Exclude always wins, and there is no
`!` to add a file back. Without `include`, the offer is the whole repository
except `.git/`. Dotfiles match like any other name.

`root` moves the starting point. With `root = "docs"`, the offer is named
relative to `docs/`, and `include` patterns are too. URL sources have no `root`.

Every target that binds this source sees the same offer. A binding can take less
of it and never more, so one edit to the source changes what every consumer can
reach.

When a file ships and you expected it not to, or the other way round, ask:

```bash
phora check-match --source phora docs/RELEASING.md
```

The answer has two verdicts: one for the top-level entry that holds the path
(`docs`), and one for the path itself. It also prints the `include` and
`exclude` lists it judged against.

## Targets

A target is a directory phora deploys into:

```toml
[targets.demo]
path = "./out"
layout = "flat"
sources = ["phora"]
```

- `path` is the directory. `~` and `~/` expand to your home directory, and a
  relative path resolves against the project root, so a repository can deploy
  into itself. phora creates the directory on the first sync that writes there.
- `layout` arranges artifacts when a target draws from several bindings. See
  [Layouts](#layouts).
- `sources` lists the bindings. A target deploys its bindings and nothing else,
  so a target without `sources` deploys nothing.

Declare as many targets as you need. One source can feed several targets, and one
target can draw from several sources. Here the changelog goes somewhere else:

```toml
[targets.notes]
path = "~/notes/phora"
sources = ["phora"]
```

`phora add` without `--to` binds the new source to `[targets.default]`, which
deploys into the current directory. Set `[defaults] auto_target = false` to make
a bare `add` only declare the source.

Removing a target block leaves its files on disk. `phora target rm <name>`
refuses while the target still has deployed artifacts, and tells you to unbind
them and run `phora sync --prune`. See [Orphans](#orphans) for what happens when
you delete the block by hand.

## Bindings

Right now both targets take the whole offer. A binding with a `take` narrows it
for one target:

```toml
[targets.demo]
path = "./out"

[targets.demo.sources]
phora = { take = ["README.md"] }

[targets.notes]
path = "~/notes/phora"

[targets.notes.sources]
phora = { take = ["CHANGELOG.md", "docs/**"] }
```

`demo` gets the README, and `notes` gets the changelog and the docs. The source
and its offer did not change.

`sources` comes in two forms. A flat list, `sources = ["phora"]`, takes every
source whole. A keyed table maps each binding to its settings; `phora = {}` also
takes everything. Use the table whenever one binding needs a `take` or any other
setting.

A `take` entry is one of three things:

- a literal path, such as `"README.md"`, which must be in the offer;
- a gitignore glob, such as `"docs/**"`, which matches offered paths only;
- a rename, `{ "README.md" = "PHORA.md" }`, covered in [Renaming](#renaming).

Leave `take` out to take everything. `take = []` takes nothing. A literal path
that the offer does not contain is an error, and phora suggests the nearest
offered path. A glob that matches nothing only warns.

The lock ignores `take`. Changing a take moves no commit and leaves `phora.lock`
alone. The next sync deploys what the take newly selects. Files it no longer
selects stay on disk as [orphans](#orphans) until you sync with `--prune`. Two machines that take different slices of the same source
still share one lock entry.

### One source, several slices

The table key is the binding's *identity*. It defaults to the source name, and
you add `source = "…"` when they differ. Identity names the binding in the
registry, in `by-source` and `prefixed` layouts, and in `phora where --source`.

Because the key is the identity, one source can appear in a target more than once:

```toml
[targets.docs]
path = "~/docs"
layout = "by-source"

[targets.docs.sources]
readme    = { source = "phora", take = ["README.md"] }
changelog = { source = "phora", take = ["CHANGELOG.md"] }
```

This deploys `~/docs/readme/README.md` and `~/docs/changelog/CHANGELOG.md`. The
repository is still fetched once.

### One source, several versions

A binding can set its own `branch`, `tag`, `rev` or `version`. It wins for that
binding; bindings without one follow the source.

```toml
[targets.tools]
path = "~/.local/tools"
layout = "by-source"

[targets.tools.sources]
stable = { source = "bat", tag = "v0.24.0" }
canary = { source = "bat", tag = "v0.25.0" }
```

Both bindings read from one mirror and resolve to two commits. Each distinct ref
gets its own lock entry. A config where no binding sets a ref keeps one entry per
source.

### Rules

- `root`, `include` and `exclude` belong to the source. A binding that sets them
  is an error that points you at `[sources.<name>]`.
- A binding to a URL source cannot set `template` or a ref. Its `take` picks an
  archive's files or renames a single download.
- A binding to a link source cannot set a ref.
- A binding sets at most one ref.
- A source no target or build references never deploys. `sync` and `preview`
  name each such source on stderr, which catches a `phora.local.toml` override
  aimed at a source nothing uses.
- `phora bind <source> --to <target>` adds a binding, and `--as` and `--take`
  refine it. `phora unbind <identity> --from <target>` removes one by identity.
  Flags that change the offer, such as `--root`, edit the source.

[phora bind](REFERENCE.md#phora-bind) lists every combination.

## Layouts

A layout decides where artifact `a` of the binding with identity `i` lands inside
the target:

| Layout | Path |
| --- | --- |
| `flat` (default) | `a` |
| `by-source` | `i/a` |
| `prefixed` | `i-a` (set `separator` to change `-`) |

`flat` suits a target with one binding. Add a second source to `demo` and two
READMEs would want the same path:

```toml
[sources.loqui]
repo = "srnnkls/loqui"
include = ["README.md"]

[targets.demo]
path = "./out"
layout = "by-source"
sources = ["phora", "loqui"]
```

Now `./out/phora/README.md` and `./out/loqui/README.md` sit side by side.
Layouts label by identity, so two slices of one source separate cleanly too.

When two bindings still resolve to the same path, `phora sync` stops and names the
contested destination.

## Renaming

A rename in `take` deploys one offered file under another name:

```toml
[targets.demo.sources]
phora = { take = [{ "README.md" = "PHORA.md" }] }
```

The file lands at `./out/PHORA.md` and not at `./out/README.md`. A rename
consumes its source path, so a glob in the same `take` does not deploy it a
second time.

Renames let one file serve several tools that each expect their own name:

```toml
[targets.agents]
path = "~/myproject"

[targets.agents.sources]
dotfiles = { take = [{ ".shared/AGENTS.md" = "AGENTS.md" }] }
claude   = { source = "dotfiles", take = [{ ".shared/AGENTS.md" = "CLAUDE.md" }] }
codex    = { source = "dotfiles", take = [{ ".shared/AGENTS.md" = "codex.md" }] }
```

One file in the source lands three times. Each copy is its own artifact, with its
own record and hash.

The destination must be a relative path inside the target, and nested paths such
as `"a/b.md"` are fine. [take](REFERENCE.md#take) lists the remaining rules.

### Subtree renames

A source path that ends in `/` renames a whole directory. Every offered file
under it moves to the new prefix, and `"."` means the target root:

```toml
[sources.generated]
path = "./.generated"
deploy = "link"

[targets.claude]
path = "~/.claude"
sources.generated = { take = [{ "claude/" = "." }] }   # claude/skills/a/SKILL.md -> skills/a/SKILL.md

[targets.codex]
path = "~/.codex"
sources.generated = { take = [{ "codex/" = "." }] }
```

One generated tree feeds two targets. Within a subtree:

- a literal path or a single-file rename wins for that file;
- the longest matching subtree wins when two overlap;
- each file deploys as its own artifact, so `collapse = true` is rejected.

## Collapse

An artifact starts as a single file. When a binding takes every file in a
directory, phora *collapses* them into one directory artifact: one record, one
destination, and in link mode one symlink.

The `docs/**` take in the `notes` target collapses to a single `docs` artifact.
`phora preview` shows a collapsed directory with a trailing slash, like `docs/`.

A binding's `collapse` setting changes this:

- Leave it out and phora collapses the topmost directory whose files are all
  taken under their own names. In link mode, an excluded file inside a directory
  stops it from collapsing, with a warning. In copy mode the excluded file is left
  out and the directory still collapses.
- `collapse = false` keeps every file its own artifact.
- `collapse = true` requires the directory artifact, and fails naming the
  directory when an exclude or a rename makes that impossible.

```toml
[targets.notes.sources]
phora = { take = ["CHANGELOG.md", "docs/**"], collapse = false }
```

When a set changes shape between syncs, one directory to separate files or back,
phora redeploys it in the new shape wherever the destination still holds what it
deployed. A file edited since, or one phora did not put there, is a
[conflict](#conflicts). Files that replace a directory symlink are written into
a real directory in its place, never through the link.

## Staying in sync

`phora sync` makes the disk match your config. It will not overwrite your
changes or delete anything unless you ask.

| You want to | Run |
| --- | --- |
| deploy the locked state | `phora sync` |
| move to the newest commits | `phora update` (or `phora update <source>`) |
| overwrite local changes | `phora sync --force` |
| remove what the config no longer asks for | `phora sync --prune` |
| fail when anything is missing from the lock | `phora sync --locked` |
| the same, without touching the network | `phora sync --frozen` |

`update` is the only command that advances a pin. `--force` keeps the locked
commits and only changes how conflicts are settled.

### Pins

The lock follows Cargo's contract: `sync` never moves an existing pin. It
resolves only what the lock does not pin yet.

A pin belongs to a source's remote and ref. Edit the remote, the `url`, or the
`branch`, `tag` or `rev`, or give a binding a new ref, and the next sync
resolves that source fresh and warns about each binding whose commit moved:

```
Warnings
  ! dotfiles moved for target nvim: main (ca94c83b) → v2 (7541e58d)
```

A `version` range pins the tag it picked. Edit the range and the pin stays while
the new range allows that tag: `"0.1"` to `">=0.1, <0.3"` moves nothing, `"0.1"`
to `"0.2"` resolves afresh. `phora update` moves to the newest tag in the range
and never leaves it.

Editing what a source selects, its `include`, `exclude`, `root`,
`allow_symlinks` or `preserve_executable`, keeps the locked commit; phora only
selects and hashes it again. A build source has no remote, so its config is its
key.

`phora update` moves pins to the current tip of each ref, or of one source's,
and prints each pin it moved after the report:

```
phora: updated dotfiles: main (ca94c83b) → main (7541e58d)
```

### Conflicts

A conflict is a deployed file you edited, or a file phora did not write sitting
where an artifact should go. Inside a copied directory, anything phora did not
put there counts: an edited or missing file, an added file, symlink, directory,
fifo or socket, or a symlink standing where a subdirectory was deployed. On a
terminal, sync asks what to do:

```
[s]kip/[o]verwrite/[e]ject/[a]bort?
```

Eject stops managing the artifact and leaves its files where they are. `phora
eject` and `phora uneject` do the same on purpose. An ejection covers the
artifacts nested above or below the one you name, within its source, and is
stored under the name of the record it found, however you spelled it. Ejecting
an artifact the target does not manage, or unejecting one that is not ejected,
fails and changes nothing.

Without a terminal, sync skips each conflict, says so, and carries on:

```
Warnings
  ! skipping locally modified dotfiles:nvim
    init.lua
    use --force to overwrite
```

`--force` overwrites without asking. Removing an artifact you changed is a
conflict as well; see [Pruning](#pruning).

Before an update overwrites an artifact, phora reads its files and compares
their hashes, so an unchanged size and timestamp never pass for unchanged
content. A file whose timestamp changed while its bytes did not is not a
conflict: phora sees the content is unchanged and updates its record.

### Pruning

`--prune` removes what the config stopped asking for: a dropped binding, a
narrowed `take`, a deleted target.

A removal, by `--prune` or because upstream dropped a file, deletes only what
phora can prove it deployed unchanged: the files the artifact's record lists,
each while its bytes still hash to the record, or a link that still points where
phora pointed it. An entry the record does not list is never touched. A file
you added inside a copied directory stays, and the directory it keeps alive is
reported:

```
Warnings
  ! kept directory out/zsh: it still holds files phora does not manage
```

A listed file you edited, a symlink in its place, or a link you re-pointed is a
conflict for its artifact. On a terminal, phora asks
`[s]kip/[d]elete/[e]ject/[a]bort?`; eject forgets the record and keeps the
files. Otherwise the artifact stays on disk with its record and is reported on
every sync (`kept_local_change` in `--json`) until `--force` deletes the listed
entries. In a [history](#history-overlay) deployment a file you added is a
conflict too, since it may be work in progress; `--force` removes the tracked
files and the git metadata and leaves what you added. An ejected artifact is
never deleted: a removal only forgets its record.

A target whose path is a symlink deploys through the link, and removals follow
it to the same place. Only the target's path itself is followed: a removal
through a symlinked directory below it is refused, also with `--force`, and so
is one through a target path that links into a source's local checkout.

A link-mode source needs no `--prune` for what leaves its working tree; see
[Link mode](#link-mode).

After removing files, phora removes the directories that emptied, up to the
target's path, deepest first. A directory still holding a tracked path or
something phora didn't deploy stays, and the sync names it. A directory it
emptied but cannot delete is reported, and the run succeeds.

If any artifact failed to deploy, sync skips pruning and says so.

### When upstream drops a file

When a pin moves to a commit where a file you deployed no longer exists, phora
deletes that artifact under the rules in [Pruning](#pruning) and lists it in the
target's row:

```
Targets
  ✓ dotfiles → home  ~/.config  1 updated · 1 removed
    ~ nvim
    - zsh   removed upstream
```

An artifact you edited stays, reported as a conflict:

```
Warnings
  ! keeping dotfiles:git (removed upstream) at ~/.config/git: it was modified locally
    config
    use --force to delete it, or `phora eject` to keep it unmanaged
```

`--prune` covers the other direction, what your config stopped asking for.
`phora update <source> --prune` advances one source, drops what upstream
removed, and prunes what your config removed, in one run.

### Orphans

Delete a `[targets.<t>]` block, unbind a source, or narrow a `take`, and the
files stay on disk, along with their registry records. Such a record is an
*orphan*: its target no longer holds the binding that deployed it, judged by the
binding's identity, or the binding no longer selects it. Removing one of two
bindings of a source orphans that binding's records alone; renaming the source a
binding points at orphans nothing. Every sync reminds you:

```
Warnings
  ! 2 orphaned record(s) — run `phora list --orphans` to inspect, `phora sync --prune` to remove
```

`phora list --orphans` shows where each orphan lives. The registry stores the
target's path from deploy time, so phora can find the files after the config
that named them is gone. `phora sync --prune` deletes them. That includes the
files of a transitive dependency once the target that bound it is removed:
each is deleted only inside the path it was deployed to. If a path cannot be
reconstructed, phora drops the record, leaves the files in place and warns. A
`--prune` that leaves orphans in place, as conflicts, counts them and points at
`phora list --orphans`.

`phora rm <source>` removes what the source deployed along with its config: it
edits both config files, then runs a sync whose prune covers only the records of
the bindings that named the source, including what a transitive source composed.
A file you changed is kept as a removal conflict. A source you delete from
`phora.toml` by hand leaves its deployments as orphans, and
`phora rebuild-registry` forgets those whose files are already gone.

A target or source renamed in config takes over what its old name deployed at
the same place, also when the path is respelled by case or through a symlink.
Unchanged files are redeployed under the new name; a file you edited is a
conflict that lists what changed, and an ejected file stays ejected. Moving a
binding between targets works the same way where a destination still matches
its record. While a target binds a transitive source, the records of what it
composes aren't orphans; `phora list` shows them under that target.

### Checking the result

`phora verify` hashes every deployed file and compares it with the record. It
reports every mismatch and exits non-zero if there was one. It skips linked and
ejected artifacts, which carry no hashes. It also fails while a dependency hook
waits for [your approval](#trusting-a-dependencys-hooks).

`phora list` shows each artifact's state, such as `clean`, `modified`,
`outdated`, or `linked`.

## Hooks

A hook is a command phora runs at a fixed point in a sync. There are four:

| Hook | Scope | Runs |
| --- | --- | --- |
| `pre_sync` | `[hooks]` | first, before phora fetches or plans anything |
| `pre_deploy` | `[targets.<t>.hooks]` | before any target is written |
| `on_change` | `[targets.<t>.hooks]` | after that target gained or changed artifacts |
| `post_sync` | `[hooks]` | at the end of every sync that reaches deploy |

Hooks come only from your own `phora.toml` and `phora.local.toml`. A synced
repository that carries a `phora.toml` is content to phora, so it cannot run
anything on your machine. The exception is a
[transitive dependency](#trusting-a-dependencys-hooks), and its hooks wait for
your approval.

`phora sync --no-hooks` turns every hook off, gates included.

### Gates

`pre_sync` and `pre_deploy` are gates: a non-zero exit stops the sync.

```toml
[hooks]
pre_sync = "test -w ~/.config"
```

`pre_sync` runs before phora fetches or plans anything. When it is an array,
every entry runs even after one fails, and then the sync stops. If any entry
fails, nothing is deployed or pruned and no other hook runs. It receives
`$PHORA_TARGETS`, the space-separated names of every configured target.

```toml
[targets.editor.hooks]
pre_deploy = { cmd = ["mise", "trust"] }
pre_deploy_on_fail = "skip"
```

`pre_deploy` runs once phora knows what it will write, and before it writes
anything. Every target's gate runs before the first target is touched, because
a half-applied sync is the hardest state to reason about. The hook receives
`$PHORA_TARGET` and `$PHORA_TARGET_PATH`, the target's directory as an absolute
path even when the config names it relative to the project.

By default a failing `pre_deploy` aborts the whole sync. With
`pre_deploy_on_fail = "skip"`, only that target is skipped and the rest deploy.
Either way `phora sync` exits non-zero.

A gate may change the disk, for example to move a file out of the way. phora
looks at the disk again after the gates and plans from what it finds.

Whatever a failed gate did before it failed stays done. Keep gates to checks.

### After the files land

`on_change` runs after a sync that added or changed artifacts in its target. A
sync that changed nothing, or only removed files, does not run it.

```toml
[targets.config.hooks]
on_change = "mise install"

[hooks]
post_sync = "git -C ~/.config add -A"
```

The hook receives `$PHORA_TARGET`, `$PHORA_CHANGED` (absolute deployed paths,
one per line) and `$PHORA_CHANGED_NAMES` (artifact names, one per line). The
files are on disk by then, so it can read them.

phora remembers each successful `on_change` run. A hook that fails is not
remembered: `phora sync` exits non-zero, the files stay, and the hook runs again
on the next sync, even if nothing else changed.

`post_sync` runs at the end of every sync that gets as far as deploying. A gate
that aborts the sync skips it.

phora captures what a hook prints. The report gives each hook that ran a row
with its scope and duration, and shows the captured output only under a hook
that failed:

```
Hooks
  ✓ on_change   nvim --headless +'Lazy! sync' +qa    2.4s
```

### Writing a hook

Every hook accepts the same shapes:

```toml
[hooks]
post_sync = "fc-cache -f"                         # runs under sh -c
pre_sync  = { run = "test -d ~/.config", shell = "bash -c" }
```

```toml
[targets.editor.hooks]
on_change = { cmd = ["nvim", "--headless", "+Lazy! sync", "+qa"] }
```

`run` goes through a shell, which gives you pipes and `$VAR` expansion. `cmd`
starts the program directly, so every argument arrives as written. An array runs
several commands in order. [hooks](REFERENCE.md#hooks) has the full list of
shapes and variables.

The same command under two shells, or once as `run` and once as `cmd`, counts
as two hooks.

### A worked example

The [dotfiles](https://github.com/srnnkls/dotfiles) repository compiles its
agent skills with a [build source](#building-sources) and checks the result with
`post_sync`:

```toml
[hooks]
post_sync = "scrut test tests/scrut/tropos.md"
```

`post_sync` runs after every target has landed, so the check only ever sees a
finished deployment. If the build fails, the previous output stays deployed and
the sync exits non-zero. The full setup is in
[Generating per-agent skills](USE-CASES.md#generating-per-agent-skills-from-one-canonical-set).

## Templating

A source file named `*.tmpl` is rendered with
[minijinja](https://docs.rs/minijinja) and deployed without the suffix, so
`config.toml.tmpl` becomes `config.toml`. Values come from `[vars]`:

```toml
# phora.toml, committed
[vars]
gobin = "~/go/bin"

# mise/config.toml.tmpl in the source:
#   GOBIN = "{{ gobin }}"
```

```toml
# phora.local.toml, on one machine
[vars]
gobin = "~/.local/go/bin"
```

`phora.local.toml` overrides vars one key at a time. The committed config carries
the shape, and each machine fills in its values.

- A binding widens rendering with `template = ["*.conf"]`, on top of `*.tmpl`, or
  turns it off with `template = false`.
- An undefined variable fails that one artifact. Its siblings still deploy.
- A template that loops forever runs out of its budget and fails the artifact.

`phora verify` checks the rendered files, since those are what you deployed. The
lock records only source bytes, so two machines with different vars write the
same lock. Change a var and the next sync re-renders the affected artifacts
without moving any commit.

`phora preview --files` marks rendered files with `(templated)`.

## Link mode

`deploy = "link"` deploys each artifact as a symlink into the source's working
tree. Edits show up in the target at once, committed or not.

Point the running example at your own checkout of phora, on this machine only:

```toml
# phora.local.toml
[sources.phora]
path = "~/projects/phora"
deploy = "link"
```

The next sync replaces the copies in `./out` with links into
`~/projects/phora`. The `include` from `phora.toml` still applies. A local
`path` with `deploy = "link"` drops the `branch`, because a working tree has no
ref. `phora add --symlink <dir>` declares a linked source in `phora.local.toml`
for you.

- The source must be a local directory. A remote is an error that names the
  source. A relative path counts only if it exists.
- Link mode works in `phora.toml` and in `phora.local.toml`. When `phora.toml`
  declares the source and the linked path is absolute, sync prints a warning
  naming the source, since that path means something else on other machines.
  This includes an overlay like the one above. A relative path never warns.
- With `allow_symlinks = true`, a linked source offers what its symlinks point to.

A linked artifact has no hashes. `phora list` shows it as `linked`, `verify`
skips it, and drift checks never call the content behind it modified. Sync does
compare the link itself with its record: a regular file, a directory or a
re-pointed symlink in its place is a [conflict](#conflicts), and a link recorded
for a source path that has since moved is pointed at the new path. `--prune`
removes the link, and only while it still points where phora pointed it; the
working tree is never touched. If a deployed link goes missing while its
artifact is still offered, the next sync links it again.

A linked source is a live mirror. When a file or directory leaves its offer,
because you deleted, renamed or stopped including it, every sync removes the
managed symlink, dangling or not, forgets its record, removes the directories
that emptied, and lists the removal in the target's row:

```
    - README.md   no longer in the linked source's offer
```

A regular file, directory or re-pointed symlink in place of a dropped artifact
stays put as a conflict of that artifact while the rest of the sync proceeds;
`--force` or `phora eject` settles it. A dropped artifact whose link is already
gone just loses its record. A link that still points where phora recorded moves
with its file to another link source bound to the same target.

Switch back to `deploy = "copy"` and the next sync replaces an unchanged link
with a checked copy.

## History overlay

A history binding deploys a full copy of a repository that still answers
`git log`, `git blame`, `git show` and `git diff`:

```toml
[sources.gitoxide]
host = "github"
repo = "Byron/gitoxide"

[targets.resources]
path = "resources"

[targets.resources.sources.gitoxide]
history = true
```

The deployment lands at `resources/gitoxide`. It is an ordinary copy that phora
hashes and verifies; the git metadata sits on top. This suits a project that pins
third-party code for agents or other tools to read at a fixed commit.

History belongs to the binding. The same source can deploy as a plain copy in one
target and with history in another. You can create the binding from the command
line, for several targets at once:

```bash
phora add --history Byron/gitoxide --to resources
phora bind gitoxide --history --to resources --to docs
```

A history binding is the one thing that makes phora fetch a repository's full
history; every other binding gets only its pinned commits. Once a repository's
mirror has full history it keeps it. `phora sync --frozen` fails when a history
binding meets a mirror that holds only pinned commits, because it can't fetch
the rest.

A history binding takes the whole repository. It cannot be combined with `take`,
`template`, `collapse`, `root`, `include`, `exclude`, `transitive`, link mode, a
URL source, or `preserve_executable = false`. It allows symlinks unless the source
sets `allow_symlinks = false`.

A history deployment is read-only: it shows the pinned commit and nothing else.
When its `HEAD` or index moves off the pin, `phora verify` fails and the next
`phora sync` puts them back, dropping any commit made there. A branch created
inside lands in the shared cache mirror, where every other overlay of that
repository sees it.

To work on the code, eject it:

```bash
phora eject gitoxide --source gitoxide --target resources
```

The deployment becomes a standalone clone: a real `.git` directory with its own
objects, hard-linked from the cache where possible, detached at the pin, with
`origin` set to the upstream and its branches as `origin/*`. Local edits show up
in `git status`. phora stops managing the directory, and `phora uneject` refuses
while the clone's `.git` is there.

Inside your own repository the deployment looks like an embedded repository. Add
its path to `.gitignore` unless you mean to track it.

## Building sources

A `build` source runs a command over pinned inputs, and its output becomes the
source's content. phora commits the output into its cache, so it locks, deploys,
verifies and prunes like any other copy source.

```toml
[sources.input]
path = "./src-input"
include = ["editor/**"]

[sources.output]
build = { inputs = ["input"], run = "cp -R $PHORA_INPUT/input/editor $PHORA_OUTPUT/" }

[targets.deployed]
path = "deployed"
sources.output = { collapse = false }
```

Before the command runs, phora deploys each input into a scratch directory at
`$PHORA_INPUT/<name>`, with the input's offer applied. A transitive input
arrives with its dependencies composed, the same way a binding would deploy it.
The command then writes into `$PHORA_OUTPUT`, which starts empty. It runs in the
project directory, like a hook. phora captures its output, gives the build a row
in the report, and shows the output only when the build fails.

phora reruns the command when the build key changes, or when the locked output
is missing from the cache. The key hashes the command and every input file, so
an `update` of an input that changes its files, or an uncommitted edit to a
link-mode input, triggers a build; a plain `sync` doesn't. When the
generator itself changes, name a command whose output reflects it:

```toml
[sources.output]
build = { inputs = ["input"], run = "gen $PHORA_INPUT $PHORA_OUTPUT", key = "gen --version" }
```

`phora update output` rebuilds unconditionally.

A build that exits non-zero, or writes nothing, never reaches your targets. If
the source has built before, the previous output stays deployed, the report
says `kept the previous output` under the failed build, the sync exits non-zero,
and the next sync tries again. A first build that fails
stops the sync, and so does a failed `phora update` of the build source, which
leaves the deployed files as they were. `--frozen` never runs a build: it deploys the locked output, or
fails when the key no longer matches.

Symlinks in the output are captured as the files they point to.

### Tool builds

A build can run a granted *tool* instead of its own command. `tool` names it as
`<identity>@<version>`, and nothing goes through a shell: `cmd` is argv as
written, and a string `run` is split with shell-style quoting but rejects `;`,
`&`, `|`, `$`, backticks, `<` and `>`. `{input}` and `{output}` expand to
`$PHORA_INPUT` and `$PHORA_OUTPUT`. You grant the tool under `[tools]`:

```toml
[tools."github:srnnkls/henia"]
mise = true                    # or: path = "~/bin/henia"

[sources.tropos]
repo = "srnnkls/tropos"

[sources.henia]
build = { tool = "github:srnnkls/henia@0.1.0-alpha.4", run = "henia build {input}/tropos --output {output}", inputs = ["tropos"] }
```

A grant sets one route. `mise = true` resolves the pinned version through
[mise](https://mise.jdx.dev), with an offline `mise bin-paths` lookup, and runs
`mise install` when the pin is missing, never under `--frozen`. The command's
first word must be an executable that version provides. `path = "…"` runs that
file whatever version the build pins; compatibility is yours.

phora runs the resolved file by absolute path, never through `PATH`, and
refuses a grant that is a shell or interpreter (`sh`, `bash`, `python`,
`node`, `env`, …), since its arguments could say anything. A tool build takes
no `shell` or `key`: the key hashes the tool identity, its version, the argv
and the executable's bytes, so swapping the binary or bumping the pin rebuilds.
`phora.local.toml` can add or override grants.

`offer` binds the transitive inputs with that offer. Without `inputs`, a build
reads one of its own repository's offers, `default` unless `offer` names
another, materialized at `$PHORA_INPUT` itself: the working tree plus the
targets that offer composes.

### Offered builds

A dependency can offer what a build makes from it without handing you a shell
command. Its build runs a tool over one of its own offers, a target places the
output, and an offer selects that target:

```toml
# tropos/phora.toml
[tools."github:srnnkls/henia"]   # for tropos's own syncs; consumers never read it
mise = true

[sources.harnesses]
build = { tool = "github:srnnkls/henia@0.1.0-alpha.4", run = "henia build {input} --output {output}" }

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

The dependency describes the build as data: tool, version and arguments. You
decide whether that tool may run and how it resolves. phora never reads a
dependency's `[tools]`, and never offers a build that runs its own command.
Binding an offer whose tool you haven't granted fails with the grant to add and
a link to the build at the pinned commit, in the same format as a
[hook link](#trusting-a-dependencys-hooks).

The build reads the dependency's pinned commit, or its linked working tree, with
the named offer composed, at `$PHORA_INPUT`. It runs in a scratch directory
instead of your project, and a symlink that resolves outside its input or
output fails it. An offer never contains a build that reads it: tropos's
`default` leaves out the `claude` target here, and an offer that selects its own
build's target is a config error. The output locks and replays under `--frozen`
like any build, and one build serves every offer and binding that places it.

A grant vouches that the tool treats its arguments and input as data. A tool
that executes code named in its arguments, through a plugin flag or an
`--eval`, hands the dependency code execution.

## Transitive dependencies

A *transitive dependency* is a source whose repository is itself a phora
project. Its `phora.toml` is its own config and also says what it publishes:
an *offer*, made of the repository's own files plus the targets it selects. You
bind the source like any other and pick an offer.

[`srnnkls/tropos`](https://github.com/srnnkls/tropos) is a set of agent
skills. Its `loqui` skill expects coding guidelines from a separate repository,
[`srnnkls/loqui`](https://github.com/srnnkls/loqui), under
`skills/loqui/reference/loqui/`. Tropos declares loqui as a source and a target
that places it:

```toml
# srnnkls/tropos: phora.toml
[sources.loqui]
host = "github"
repo = "srnnkls/loqui"
include = ["README.md", "languages/**", "resources/**"]

[targets.loqui]
path = "skills/loqui/reference/loqui"
sources = ["loqui"]

[offers.default]
include = ["skills/**"]
```

You mark tropos `transitive = true` and bind it:

```toml
# your phora.toml
[sources.tropos]
host = "github"
repo = "srnnkls/tropos"
branch = "main"
transitive = true

[targets.claude]
path = "~/.claude"
sources = ["tropos"]
```

`phora sync` fetches tropos, reads its `phora.toml`, fetches loqui, and deploys
tropos's skills plus loqui's files under
`~/.claude/skills/loqui/reference/loqui/`. One binding brings in two
repositories. `transitive = true` alone does nothing; a target has to bind the
source. Inside tropos, a plain `phora sync` deploys loqui to
`skills/loqui/reference/loqui` in the checkout, from the same file.

### Offers

Every repository has a `default` offer without declaring one: all its own files
and every offerable target. `[offers.<name>]` overrides `default` or adds
another offer:

- `root`, `include` and `exclude` shape the own files, like a flat source's
  offer. Without `include`, every file except `phora.toml` and `phora.lock`.
- `targets` selects targets by key. Omitted, it selects every offerable target
  under `root`; `targets = []` offers own files only.
- `root` re-roots the selected targets as well as the files.

```toml
# srnnkls/tropos: phora.toml
[sources.moira]
host = "github"
repo = "srnnkls/moira"
root = "rules/fas"

[targets.moira]
path = "rules/fas/moira"
sources = ["moira"]

[offers.default]
include = ["skills/**", "rules/fas/**"]

[offers.fas]
root = "rules/fas"
targets = ["moira"]
```

Under `default`, moira lands at `rules/fas/moira`; under `fas`, at `moira`.
Every target path is cut from the offer's own files, selected or not, so a
committed copy of what a target deploys never rides along.

A target is offerable when its path is relative to the repository and a
consumer can fetch or build every source it binds: no local `path`, no
`deploy = "link"`, and no build that runs its own command (see
[offered builds](#offered-builds)). A target like `~/.claude` stays out of
`default`. Naming one in `targets` is a config error, and so is naming a target
outside the offer's `root`. Offers belong to the committed `phora.toml`;
`phora.local.toml` can't declare them.

A binding picks an offer with `offer`; without it, the binding gets `default`:

```toml
[targets.fas-rules]
path = "~/.config/fas/rules"
sources.tropos = { offer = "fas" }
```

`phora bind tropos --to fas-rules --offer fas` writes the same binding. Only
sources the chosen offer's targets bind are fetched; under `fas`, loqui is
never cloned.

### Binding a transitive source

Binding refinements apply:

- `branch`, `tag`, `rev` or `version` pick the ref:
  `sources.tropos = { tag = "v2" }`. Bindings on the same ref share one pin, so
  `~/.claude` and `fas-rules` deploy the same tropos commit, and
  `phora update tropos` moves both.
- `offer` picks the offer.
- `take` subsets the offer's output, with paths relative to your target, as on
  a flat binding: `take = ["skills/gestalt/**"]`. Each entry reaches the own
  files or the offered target it falls under; `**/` globs reach all of them.
- `collapse` applies to everything the offer composes. Composed bindings
  default to `collapse = false`.
- An alias binds a second offer into the same target:
  `sources.fas = { source = "tropos", offer = "fas" }`.

`history` and `template` are rejected on a transitive binding, and `offer` on a
flat one. A transitive source cannot set `root`, `include` or `exclude`; its
offers are the repository's to declare.

### How a dependency composes

Your target's path is the *anchor*. The offer's own files land at the anchor,
and each offered target at its path relative to the offer's `root`, joined
under it. That target's own layout applies. You choose where the offer lands;
the offer chooses its shape.

Every dependency keeps its sources to itself. If you and tropos both define
`loqui`, each serves its own targets. An offered target can bind another
transitive source, up to 64 levels deep, and a repository reached twice is
fetched once. If two offered targets resolve to the same path, the sync stops
and names it.

A dependency's files and its `phora.toml` share one pin. `phora sync` keeps it,
`phora update tropos` advances it and removes what the new commit no longer
offers, and `phora sync --frozen` replays it from the cache.
Ownership survives updates and switches between offers that share a `root`.

### Developing a dependency in place

Link a local checkout:

```toml
# phora.local.toml
[sources.tropos]
path = "~/projects/tropos"
deploy = "link"
```

phora now reads the `phora.toml` and the offer's own files from the working
tree, uncommitted files included, and deploys those files as symlinks into it.
It writes nothing into the checkout. A working tree has no pin: a plain sync
records it as `resolved = "link"`, here in `phora.local.lock`, and `update`
leaves it alone. Its remote dependencies still lock and update at
pinned commits. A target in the checkout that binds a linked source is never
offered.

Moving between a pin and a link keeps artifacts owned. One
`phora sync --prune` swaps copies for links, or links for copies, and removes
what only the other snapshot offered.

### Confinement

A dependency's manifest is input you did not write, so its writes stay inside its
anchor. phora rejects:

- an offer `root`, or a target an offer names, whose path is absolute, starts
  with `~`, or climbs out with `..`;
- a write through a symlinked directory under the anchor;
- a write into your `phora.toml`, `phora.local.toml`, their lock files, the
  project's `.git`, or phora's cache and state;
- an inner source with a local or `file://` remote;
- an inner source with `deploy = "link"`.

A dependency's `host` sources resolve against your `[hosts]`, so your config
decides the protocol and forge URLs.

### Trusting a dependency's hooks

A dependency's target can carry an `on_change` hook. That command would run on
your machine, so phora asks first. On a terminal, sync prompts `[y/N]` for each
new hook. Without a terminal, or when you answer no, the hook is stripped: phora
records it and does not run it. A sync that strips hooks on a terminal exits
non-zero; without one it succeeds, since the files are deployed.

Review and approve at your own pace:

```bash
phora trust tropos --list              # each hook, and what changed around it
phora trust tropos --show skills/loqui # print a dependency file or directory
phora trust tropos                     # approve hooks one by one
phora trust tropos --revoke            # drop every approval
```

`--list` shows, for a hook you approved before, which files changed since the
approved commit. For a new hook it lists the files you compose from the
dependency. Both read from the cache, fetching a missing commit or file from
the dependency's remote when the cache lacks it.

Each listed hook links to the line that declares it, at the commit under
review: `defined: https://github.com/<owner>/<repo>/blob/<commit>/phora.toml#L<line>`.
The link comes from the `web` template of the host the dependency's remote
belongs to. The built-in forges ship one and `[hosts.<name>] web = "…"` sets
your own. A remote that matches no host shows
`<remote>/phora.toml:<line> at <commit>` instead.

Approvals live in your `phora.lock` as `[[trusted_hooks]]`, each pinned to the
command and the dependency commit. When the dependency moves to any new commit,
its hooks need approval again. Pinning trust to the commit means a hook that was
safe yesterday cannot change under you today.

An approved hook runs as you, with your full environment and privileges. phora
checks what runs; it does not sandbox it. Vet a dependency in a VM or container
before you approve hooks you would not otherwise run.

`phora sync --no-transitive-hooks` skips dependency hooks and keeps your own.

### Reproducibility

`phora sync --locked` requires every source, including every nested
dependency, to be pinned in the lock; a missing pin fails and names the source
and its depth. It still fetches a locked commit the cache lacks, so it works on
a fresh checkout, which makes it the mode for CI. `phora sync --frozen` adds
that it fetches nothing: every pin must already be in the cache. Link sources
are exempt from both, since they have nothing to pin.

`--frozen` also works on a read-only state directory, as in CI or a container.
There it confirms that the workspace matches the lock, and fails if it would have
to change anything. Another running phora still makes it exit with status `75`.

## Under the hood

### What phora keeps on disk

phora writes four things:

- `phora.lock` in your project: the commit for every source. Commit it.
- `phora.local.lock`: pins for every source named in `phora.local.toml`,
  whether it declares the source or overrides one from `phora.toml`.
- The cache: one mirror per repository, holding just the pinned commits and the
  files you deploy from them, plus imported downloads, build outputs and a
  content store with each deployed file's bytes. You can delete it; the next
  sync fetches the locked commits again and reruns builds.
- The state directory: the registry of what landed where, with hashes, and the
  project root each project's records belong to. It is the only record of what
  phora wrote, so treat it like data.

Both directories follow the XDG conventions and can be moved with `[paths]` or
environment variables. [Files and state](REFERENCE.md#files-and-state) lists the
locations.

Two phora runs in one project never write at once: the second waits for the
first, by default up to 120 seconds, then exits with status `75`. An interrupted
sync is finished or rolled back by the next run.

### Cache and state

phora keeps two trees. The *cache root* holds regenerable git mirrors and file
contents. The *state root* holds per-project records that can't be regenerated.

The cache root contains `git/` and `content/`:

```
<cache>/git/
  <mirror-key>.git/                  bare mirror
  <mirror-key>.git.lock              per-mirror flock
  .<mirror-key>.staging-<pid>-<n>/   clone or import in progress
  .phora-download-<pid>-<n>.tmp      URL download in progress

<cache>/content/
  <xx>/<blake3>                      one file's bytes; a `.x` suffix when executable
  .last-prune                        time of the last automatic prune
```

`<xx>` is the first two hex characters of the hash. `phora cache prune` removes
objects no registry under the state root records, skipping objects written in
the last hour; `--dry-run` lists them. A successful sync runs the same prune
once a week. Deployed files are independent clones, so a prune never changes a
deployment. A project whose `[paths] state` points elsewhere is invisible to
other projects' prunes, so its objects may be removed, and its next sync writes
them again.

The state root contains one directory per project:

```
<state>/projects/<project-id>/
  project.toml                                      the project's root, as last seen
  locks/state.lock                                  per-project lock
  locks/journal.toml                                deploy journal
  targets/<target>/meta.toml                        ejections, hook state
  targets/<target>/artifacts/<identity>/<artifact>.toml   registry record
<state>/state-roots.toml                            other state roots in use, in the default root only
<state>/trash/                                      state dirs being dropped
```

The record path uses the binding *identity*, so two bindings of one source in
the same target keep separate records.

One mirror serves every source that names the same remote. phora maps
equivalent spellings of a remote to one string:

1. Trim whitespace and a trailing `/`.
2. Rewrite scp-style `git@host:owner/repo` to `host/owner/repo`.
3. Otherwise drop the scheme and any `user@` prefix.
4. Strip a trailing `.git`.
5. Lowercase the host.

The mirror key is the first 16 hex characters of the BLAKE3 hash of that
string. HTTPS and SSH spellings of one repository share a mirror.

The project id is the first 16 hex characters of the BLAKE3 hash of the
canonicalized project root. A symlinked checkout and its target resolve to the
same id and share records. Two clones at different paths get different ids.

### Dead state

Each project's state dir records its root in `project.toml`, and a project whose
`[paths] state` is not the default registers that state root in
`state-roots.toml` under the default one. From those records alone, phora
decides whether a state dir is live; it never scans the disk for projects and
applies no age cutoff.

Every `sync`, `update` and `source rm` that holds its project lock and does not
fail reviews every state dir in the default and every registered state root. A
dir that holds no state is dropped. When a project's root is provably deleted,
its link-mode symlinks that point into it and now dangle are removed, and its
dir is dropped once nothing else it deployed remains. Anything else that is not
live is kept, and the run ends with one warning:

```
Warnings
  ! state dirs: 1 stranded; run `phora gc` to review
```

A root counts as deleted only when phora can prove it: the root is missing, it
was recorded on the state dir's volume, and its nearest existing parent is on
that volume now, unencrypted and reached through no symlink. A root on an
unmounted volume, or one moved away and replaced by a symlink, is not deleted.
`sync --frozen` and `cache prune` never review state dirs.

`phora gc` runs the same review on demand, from any directory, and prints each
dir's reason, evidence and planned action. It drops the provably dead dirs, and
with `--eject` also every other dir that is not live, after turning the history
worktrees of a stranded or retired project into standalone clones. It deletes no
deployed file except a dangling link into a deleted root, and lists the files
it leaves behind. It then prunes the content store, keeping every object a
project in any registered state root still uses. [phora gc](REFERENCE.md#phora-gc)
lists every reason and flag.

### Mirrors

A mirror is a bare repository. Resolving a ref looks up a commit id, and reading
a file walks tree objects and reads the blob from the object database. Nothing
is checked out for copy-mode deployment. Two bindings at different refs of one
source are two commit ids in one mirror, sharing every unchanged object.

A mirror is either sliced or full:

- A sliced mirror holds depth-1 slices of the revisions its bindings pin
  (branch, tag, the tag a version range picks, default `HEAD` or commit id),
  merged into one bare repository.
  Its fetches carry the `blob:none` filter, so it holds commits and trees but no
  file contents until something reads them. A `phora-sliced` file in the mirror
  marks it.
- A full mirror holds every head and tag with full history. Only a
  `history = true` binding makes a mirror full, and a full mirror is never
  narrowed again. A mirror without the marker is full.

Selection runs on trees, so phora can list what a sliced mirror offers without
any blobs.

Two exceptions add files outside the object database. A history binding creates
linked-worktree administration inside the mirror and a gitlink in the target
(see [How a history overlay is built](#how-a-history-overlay-is-built)). A
mirror that serves history bindings also carries `refs/phora/worktrees/*` pins.

### Fetching a repository

Before resolving, phora plans one fetch per mirror, with every revision the
mirror's bindings pin and whether any of them sets `history`. One fetch then
serves every source on that mirror.

Refreshing a mirror runs under the mirror's flock:

1. Remove `.<mirror-key>.staging-*` directories whose newest mtime is more than
   an hour old. A younger one may belong to a running clone.
2. Pick the fetch. A planned history binding asks for a full mirror. Otherwise
   the fetch is a slice of the planned revisions plus the requested one.
3. If the mirror opens and is sliced, and a slice is wanted: skip the fetch when
   the mirror already holds the revision, else fetch the slice at depth 1 with
   `blob:none`.
4. If the mirror opens and is full: detach the `HEAD` of every managed linked
   worktree (`worktrees/ph-*`), then fetch with the refspecs
   `+refs/heads/*:refs/heads/*` and `+refs/tags/*:refs/tags/*`.
5. If the fetch reports a rejected ref update, return the error. The mirror
   stays as it is.
6. If the mirror is missing, is not a repository, or the fetch fails for any
   other reason, re-clone. A sliced mirror that now needs history takes this
   path: its commits would be advertised as already present, and the server
   would skip blobs it never sent, so it is re-cloned whole.

A sliced clone initializes a bare repository, saves an `origin` remote, writes
the marker file, and runs one filtered fetch. A full clone is a bare clone with
the mirror refspecs. Either way the new mirror is built in a staging directory.
Before the swap, a re-clone carries over every managed worktree whose pin commit
exists in the new clone: the `worktrees/ph-<id>/` administration directory and
its `refs/phora/worktrees/<id>` pin. Then it removes the old mirror and renames
the staging directory into place. A failed clone leaves the old mirror
untouched. An open failure other than "not a repository" is an error and doesn't
trigger a re-clone, because it may be transient.

The filtered fetch keeps its connection open for the blob fetch that follows.
Blobs arrive in two ways:

- After resolving a source, whether it fetched or reused its lock entry, phora
  fetches the missing blobs of the selected files in one request that names the
  object ids and sends no haves, over the connection the tree fetch left open.
- Any other read of a missing blob (a dependency's `phora.toml`,
  `.gitattributes`, `phora trust --show`) fetches that one blob by id.
  `phora trust` diffs fetch a trusted commit the mirror lacks the same way.

Resolution is a local lookup. A `branch` peels `refs/heads/<name>`, a `tag`
peels `refs/tags/<name>`, a `rev` is parsed as a 40- or 64-hex object id, and a
source with no ref takes the mirror's `HEAD`.

A `version` range is resolved during the fetch: phora lists the remote's tags,
fetches only the one it picks, and records the pick as a symbolic ref under
`refs/phora/versions/`. A cached read follows that ref.

A history binding over a sliced mirror can't use the cached snapshot. On a lock
hit, sync refreshes that mirror anyway. Under `--frozen`, which never fetches,
the run fails.

### Importing a download

A URL source is imported in four steps:

1. Download into `<cache>/git/.phora-download-<pid>-<n>.tmp`. phora follows
   redirects itself, up to 10. A redirect may go to `https`, or to `http` only
   when the original URL was `http`. Connecting times out after 30 seconds and
   reading the body after 5 minutes. A non-2xx status is an error. The temporary
   file is removed on every exit path.
2. Verify. When the source declares a `digest`, hash the downloaded bytes with
   its algorithm (`sha256` or `blake3`) and compare. A mismatch stops here.
3. Extract in memory. The format is detected from the bytes: gzip-compressed
   tar, tar, zip, or a single raw file named after the URL. Each entry path must
   be relative, contain no `..`, backslash or NUL, and not start with a drive
   letter. Extraction stops once the decompressed total passes 1 GiB. A single
   common top-level directory is stripped.
4. Take the mirror's flock and import the entries as git objects. Colliding
   entries, or a file where a directory is expected, are rejected.
   `refs/heads/phora` points at the new commit.

The flock is taken only for step 4, so two runs downloading the same archive
overlap on the slow part.

The import is deterministic. The commit has a fixed author and committer
(`phora <phora@localhost>`), the time 1 second after the epoch, the message
`phora synthetic import`, and no parents. Tree entries are sorted in git order
before writing. The commit id therefore depends only on file paths, modes and
contents. Re-importing unchanged bytes produces the same id and leaves the lock
unchanged.

A URL source resolves to `refs/heads/phora`, or to a pinned commit. Asking it
for a branch, tag or default ref is an error.

### Capturing a working tree

A `deploy = "link"` source is captured before it resolves. phora walks the
canonical working-tree root, skipping a cache directory inside it, and imports
the files into a mirror keyed by the root path, using the same import as URL
sources. The resulting commit id identifies the capture. Projection and
copy-mode reads use that frozen tree. Link artifacts point at the live files.

### The sync pipeline

A sync runs these steps. Each step's progress phase, where it has one, is in
parentheses.

1. Merge `phora.toml` with `phora.local.toml` and validate.
2. Run the `pre_sync` hooks. If one fails, the run ends here.
3. Run build sources (build); see [Builds](#builds).
4. Compose transitive dependencies into the config (compose).
5. Run the workspace pass over every target.

A *workspace pass* runs:

1. Open the journal and run the recovery sweep.
2. Resolve every source (resolve).
3. Project every target (project), check that every recorded artifact is still
   offered, and plan the removal of those a moved pin no longer offers.
4. With `--prune`, sweep stale history-overlay administration.
5. Observe the disk and reconcile it against the projection (observe). Resolve
   conflicts by prompt or policy.
6. Run each target's `pre_deploy` hooks. A failure under
   `pre_deploy_on_fail = "abort"` ends the run; under `"skip"` it skips that
   target.
7. If any `pre_deploy` hook ran, observe and reconcile again (observe). Earlier
   conflict answers are reused.
8. Remove what upstream dropped, then deploy each target's changes (apply).
9. If nothing failed, apply the reconciled removals (prune). With `--prune`,
   these include records the projection no longer produces.
10. Run hooks (hooks): each target's `on_change`, then the global `post_sync`,
    then trusted transitive `on_change` hooks.
11. Unless the run failed or is `--frozen`, review the state dirs of every
    state root (see [Dead state](#dead-state)).

Under `--frozen` on a read-only state root the run holds no lock. If observation
finds anything to write, including a stat refresh, the run stops with an error
naming the state root.

### Builds

Each build source runs through these steps:

1. Build an input workspace under a scratch directory: one target per named
   input, binding a transitive input with the build's `offer` and every input
   with `collapse = false`. A build without `inputs` gets one target at the
   scratch root, binding its own repository with that offer.
2. Run the workspace pass over it with a private registry, overwriting and
   without hooks. Its lock entries join the run's lock, so inputs stay pinned.
3. Hash the command, the `key` output and every materialized file into the build
   key. A tool build hashes the tool identity, version, argv and the resolved
   executable's bytes in place of the command and `key`.
4. If the lock holds an entry with that key and its commit is in the cache,
   reuse it. Otherwise, unless `--frozen`, run the command into an empty output
   directory and import the output as a synthetic commit into one shared build
   mirror. A tool build resolves its grant first, through `mise` or the granted
   path, and runs the executable by absolute path.
5. Delete the scratch directory.

Build outputs share one mirror because their commits are content-addressed and
always read by id. The main workspace pass skips build sources during resolution
and routes their pinned commits into projection directly.

### Resolution and the lock

phora turns the config into resolution units. A unit is one pair of source and
effective ref. Units group by mirror key. Groups resolve in parallel; units
inside a group resolve one after another, so a shared remote is fetched once. A
git unit fetches only if no earlier unit in its group already did. A URL unit
always downloads when it has no lock hit, because each source verifies its own
digest.

The number of parallel workers is `--jobs` when given, else
`min(units, max(50, 2 × cores))`. The ceiling is at least 50 because fetching
waits on the network. `--jobs 0` is rejected.

Composition, staging and applying run on the main thread. Only resolution is
parallel.

`phora.lock` holds one entry per unit. An entry records:

- `name`, `git` (the remote or URL), `resolved` (the effective ref, or `url`, or
  `link`), `commit`;
- `tag`: the tag a `version` range picked, present only for a range;
- `digest`: the BLAKE3 framed digest of the source's offered bytes at that
  commit;
- `config_digest`: BLAKE3 over the source's `include`, `exclude` and `root` and
  its `allow_symlinks` and `preserve_executable` settings, as of the `digest`;
- `ref`: the kind-tagged ref (`branch:x`, `tag:x`, `rev:x`, `version:x`), present
  only when a binding overrides the source's ref;
- `instance`: the owning transitive instance, absent for the consumer's own
  sources.

A binding's `take` never enters the lock. Narrowing a take changes the registry
records and moves no commit. A source listed in `phora.local.toml` locks into
`phora.local.lock`; transitive entries always go to the base lock. When merging
the two, entries match on name, `ref` and `instance`.

A link-mode source has no pin: every sync reads its working tree. A plain sync
records it as `resolved = "link"` and `digest = "link:"`, with the working tree's
`HEAD` as commit, or `link` when it has none. `--locked` and `--frozen` leave
that entry, or its absence, as it is. A `link:` entry never pins the same source
once it deploys copies; its ref then resolves fresh.

The lock also holds `[[trusted_hooks]]` and `[[candidate_hooks]]` for transitive
hooks. Both are omitted when empty.

A unit reuses its entry when:

- git source: the normalized resolved remote and the effective ref match;
- URL source: the normalized URL matches. The synthetic commit is
  content-addressed, so the URL identifies it;
- build source: `config_digest` matches.

On a match, phora resolves the locked commit from the cache. If the commit is
missing, it fetches, unless `--frozen` is set, in which case it errors. The
source digest is reused when the commit and `config_digest` are unchanged; a
changed `config_digest` re-digests the locked commit without moving it. Without
a match, the unit resolves its ref from the network, and `--locked` and
`--frozen` fail naming the source. A link source never matches. `update` drops
the entries it advances before running the same path.

### Staging, applying and recovery

phora writes each artifact into a staging directory first:

```
<parent of the artifact's destination>/.phora-stage/<artifact>-<n>/
```

The staging directory sits beside the artifact's destination so the final rename
stays on one filesystem. For each leaf, staging:

1. skips a destination with a `.git` path component, unless an `include` pattern
   has a `.git` segment or the binding is a history overlay;
2. renders `*.tmpl` files with the effective vars;
3. writes the bytes into the content store, unless an object with that hash is
   already there, and reflinks the object into staging. Each clone is read back
   against the committed bytes; an object that no longer holds them is rewritten,
   and the sync warns with its path. Where the cache and the target can't clone,
   the file is written directly. The executable bit is set when the source had it
   and `preserve_executable` is on. The file keeps the time it was written, as in a
   git checkout, so a file updated by a sync is never older than build output
   made from its previous version;
4. rejects a symlink unless `allow_symlinks` is on (the default for history
   bindings), and rejects one whose target leaves the artifact;
5. rejects two leaves whose deployed names fold to the same path;
6. adds the entry to the manifest (size, mtime, BLAKE3) and to the artifact
   digest.

The artifact digest and the lock's source digest use one framing. Each entry
contributes its path length as a little-endian u64, the path, a type tag
(`\0file\0`, `\0exec\0` or `\0link\0`), the payload length and the payload.
Without the lengths, two different trees could hash alike.

Applying moves a staged artifact into place:

1. Append a journal entry (staging path, destination, record,
   `swap_completed = false`).
2. Rename an existing destination to `.phora-stage/.phora-backup-<name>`.
3. Rename the staging directory onto the destination. If the rename fails with a
   cross-device error, copy instead (reflink when available) and warn.
4. Mark the entry `swap_completed = true`.
5. For a history binding, publish the overlay.
6. Write the registry record.
7. Remove the journal entry.

If step 5 or 6 fails, the destination is removed, the backup is restored, and
the journal entry is dropped. Link-mode artifacts follow the same journal
protocol, staging a symlink in `.phora-stage/`.

phora installs no signal handler. Ctrl-C kills the process, and the journal and
staging directories leave enough to recover on the next run.

The recovery sweep runs at the start of each workspace pass:

1. For each journal entry: if the swap completed, write its record. Otherwise
   restore the backup if one exists and remove the staging path. Then drop the
   entry.
2. Remove `.phora-stage*` entries in the parent of every configured target path,
   or in the confine anchor of a composed target.

Step 1 covers every journaled deploy. Step 2 scans only target parents, so a
staging directory abandoned inside a target directory before its journal entry
was written stays until that directory is next deployed.

Under `--frozen` on a read-only state root, a pending journal entry is an error;
nothing is discarded.

### Registry and drift

A registry record stores the target, identity and artifact name, the underlying
source, the commit, the staged artifact digest, the layout, the export policy,
and a manifest of every file with size, mtime and BLAKE3 hash. Optional fields
cover:

- `directories`: device, inode and mtime of each staged directory, for spotting
  added files without a full walk;
- `linked`, for link-mode artifacts;
- `history`, `worktree_admin_id`, `mirror_key`, `cache_git_root`, for history
  overlays;
- `vars_digest`, for templated artifacts;
- `deploy_root` and `layout_separator`, the target path and prefixed-layout
  separator as they were at deploy time;
- `link_target`, where phora pointed a link-mode artifact;
- `provenance = "rebuilt"`, for a record `phora rebuild-registry` wrote from what
  the disk held.

phora never recomputes `deploy_root` or `layout_separator`, so a record whose
target left the config still names where its files are.

Records are written to a temporary file and renamed into place.

Drift detection classifies each recorded artifact. For every manifest file:

1. Stat without following links. A missing file, or a file that is no longer a
   regular file, is modified.
2. If size and mtime match the manifest, the file is clean without reading it.
3. Otherwise open the file and check that the descriptor has the inode the stat
   saw. Read it, stat the descriptor again, and hash the bytes.
4. If the stat stayed stable and the hash matches, the file is revalidated with
   its new size and mtime. Any read error, inode mismatch or hash mismatch makes
   it modified.

A symlink entry matches when the link target's length and hash match. New files
inside the artifact are found through the `directories` snapshot; history
artifacts use a full scan that ignores `.git`.

The artifact is modified if any file is. Otherwise it is outdated if the commit
or the vars digest changed, revalidated if some file only changed stat, and
clean if nothing changed. `sync` writes revalidated stats back to the record so
the next run takes step 2. A partly modified artifact keeps its old stats.

Step 2 serves `phora list` and a sync with nothing to deploy. Before an update
overwrites an artifact or a removal deletes one, phora hashes every file
regardless of stat. A record `phora rebuild-registry` wrote where none stood
proves nothing about who put the files there, so removing its artifact is a
conflict until a deploy rewrites the record. Rebuilding keeps a file's disk size
and mtime only when its content matches, and writes a link record only where a
symlink or nothing stands; such a record vouches only for a link into its
source's path.

`phora verify` hashes every manifest file regardless of stat, skips linked and
ejected records, and also fails on untrusted transitive hook candidates and on a
history overlay that drifted from its pin. An overlay phora can't inspect is
reported without failing.

Templated artifacts carry two digests that answer different questions:

- The lock's `digest` covers source bytes before rendering. Two machines with
  different vars write the same lock.
- The record's manifest and artifact digest cover rendered bytes. `verify` and
  drift detection compare against what was deployed.

The record's `vars_digest` is BLAKE3 over the effective vars (base overlaid with
local), framed per key. When it differs from the current vars, the artifact is
outdated and redeploys, even though no commit moved. A rendering error fails
only that artifact.

### Locks

- Per project: `sync`, `update`, `eject`, `uneject`, `rebuild-registry` and
  `trust` take an exclusive lock on `locks/state.lock` for the whole command.
  If another process holds it, the command prints
  `phora: waiting for another phora process (state.lock held)` once and retries
  until `--lock-timeout` (or `PHORA_LOCK_TIMEOUT`, default 120 seconds) runs
  out, then exits 75 (`EX_TEMPFAIL`); `0` fails at once. If
  the state root is on a network filesystem (NFS, SMB, CIFS, AFP, WebDAV),
  `sync` prints a one-line warning that the lock may not exclude other machines.
- Per state dir under review: [dead-state](#dead-state) drops take that dir's
  `state.lock` without waiting, and check the dir again before they touch it.
- Per mirror: fetch, URL import, working-tree capture and history-overlay
  changes take a blocking flock on `<mirror-key>.git.lock`. The cache root is
  shared across projects, so this lock serializes two projects fetching one
  remote.

### Hook dispatch

[Hooks](#hooks) come only from your own config files. In a run, hook scopes go
in this order:

1. `pre_sync`, before any source is resolved.
2. `pre_deploy` gates, deploys, `on_change`, `post_sync`, then trusted
   transitive `on_change` hooks.

Commands within a scope are deduplicated by command and shell.

`on_change` fires by comparing digests:

1. Each hook has an id: target name, command, and the shell or `exec` for the
   `cmd` form.
2. On success, phora stores the set of artifact digests in the target at that
   moment (`meta.toml`).
3. On the next run, the hook fires if any current record has a digest outside
   the stored set.

Removing an artifact leaves every remaining digest in the set, so removals alone
don't fire the hook. A failed hook records nothing and fires again next run.
`post_sync` runs on every run that reaches the hook phase. The only accepted
`when` value is `"always"`.

A gate failure (`pre_sync`, or `pre_deploy` with `abort`) ends the run before
any drop, deploy or prune, and later hooks don't run. What the hook itself did
is not undone.

A [transitive hook candidate](#trusting-a-dependencys-hooks) is pinned by a
preimage: BLAKE3 over the command, shell, hook kind and the dependency's
resolved commit. It runs only when a `[[trusted_hooks]]` entry pins that
preimage, or when the user approves it at the prompt. A new dependency commit
changes the preimage and needs approval again.

### Transitive composition

phora walks bindings of `transitive = true` sources one at a time, before
resolution:

1. Resolve the dependency and read its `phora.toml` at that commit. Only
   `[sources]`, `[targets]` with their per-target hooks, and `[offers]` are
   kept; `[tools]`, trust fields and the global `[hooks]` are dropped.
2. Resolve the binding's offer, `default` unless it names another; an
   undeclared `default` offers own files and every offerable target. The own
   files become a namespaced source with a target at the anchor; every target
   path is excluded from them. Each selected target keeps its path relative to
   the offer's `root`.
3. Key the download as a *fetch node*: normalized URL, ref and commit. Two paths
   to the same node fetch once.
4. Key its use as an *instance*: parent, binding identity and anchor target. The
   same node bound twice is two instances with separate names, hooks and
   confinement. The instance key leaves out the commit and the offer, so
   ownership survives updates, links and offer switches.
5. Compose each offered target as a synthetic target at
   `<anchor path>/<placed target path>`, named `<instance>%<offer>%<target>`.
   Two composed targets with one destination are an error. An offered build
   becomes a build source reading the dependency's own offer, after its tool is
   checked against your `[tools]`.
6. Recurse into offered targets that bind transitive sources, up to depth 64.

Offer roots and offered target paths must be relative subpaths. Inner sources
can't use a local path, `file://` remote or `deploy = "link"`; the bound source
itself can be a local checkout or a link.

Every composed write is confined to its anchor. It is also kept out of a
protected set: the project's `phora.toml`, `phora.local.toml`, `phora.lock`,
`phora.local.lock` and `.git`, the state root's `projects/` directory, and the
cache root. [Confinement](#confinement) lists the rest of the rules.

### How a history overlay is built

A [history binding](#history-overlay) deploys the source's whole tree through
normal staging. phora writes the git metadata into the staged tree before the
swap, so the destination arrives as a linked git worktree of the mirror.

The overlay's admin id is the first 16 hex characters of a framed BLAKE3 over
the canonical project root, the deploy root, the target name and the binding
identity. Publishing runs under the mirror's flock:

1. Build the administration in `<mirror>/.ph-<id>.staging-<pid>-<n>/`: `HEAD`
   with the detached commit, `commondir` (`../..`), `gitdir` pointing at
   `<deploy root>/.git`, and an index built from the commit's tree with the stat
   data of the deployed files.
2. Create empty directories in the staged tree for submodule entries.
3. Write a staged gitlink in the staged tree containing
   `gitdir: <mirror>/worktrees/ph-<id>`.
4. Put the administration in place as `worktrees/ph-<id>`. An existing one is
   swapped out atomically where the filesystem supports it, and otherwise moved
   aside to `.ph-<id>.backup-<pid>-<n>` first.
5. Write the pin `refs/phora/worktrees/<id>`, rename the staged gitlink to
   `.git`, and remove the old administration.

The pin keeps the commit reachable in the mirror. Fetches detach each managed
`HEAD` first so a ref update is not rejected, and a re-clone carries the
administration and pins across.

Observation checks that `HEAD`, the gitlink back-pointer and the index still
match the recorded commit. A stale overlay is republished without redeploying
files. A root `.git` entry in the source tree is rejected. If the source has a
`.gitattributes` with `text`, `eol`, `ident` or `filter` attributes, or the
mirror sets `core.autocrlf`, sync warns that `git status` may show changes.

With `--prune`, sync sweeps each mirror that a history record uses: it removes
`worktrees/ph-*` directories whose gitlink no longer points back, their pins,
and leftover staging and backup directories. When the mirror is gone, it removes
the gitlink from the target instead.

## When something looks wrong

Walk the pipeline backwards and stop at the first step that surprises you:

1. `phora check-match --source <s> <path>`: did the source offer the path?
2. `phora explain <target> <source> <path>`: did the binding's `take` keep,
   rename, collapse or drop it?
3. `phora preview`: where would the complete plan put it?
4. `phora list`: how does the plan compare with the registry and the disk?
5. `phora verify`: do the deployed bytes still match their record?

Every later step inherits a mistake from an earlier one. If the registry itself
went wrong, for example after restoring a backup, `phora rebuild-registry`
rebuilds it from the lock and the files on disk. See
[troubleshooting](REFERENCE.md#troubleshooting) for recovery recipes.

## Where to look next

- [REFERENCE.md](REFERENCE.md) lists every command, flag and config key.
- [USE-CASES.md](USE-CASES.md) has complete configs for common setups.
- [`phora.example.toml`](phora.example.toml) is an annotated config to copy from.
- The [scrut suites](tests/scrut/) run real syncs in CI. Start with
  [`showcase.md`](tests/scrut/showcase.md).
- [Under the hood](#under-the-hood) covers what a sync does to your disk, step by step.
