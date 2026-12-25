# phora reference

Every command, flag, configuration key, environment variable and exit code. For the model behind
them, read [GUIDE.md](GUIDE.md); for complete configs, read [USE-CASES.md](USE-CASES.md).

## Synopsis

```
phora [-C <DIRECTORY>] <COMMAND> [OPTIONS]
```

Phora works on the project in the current directory: `phora.toml`, an optional `phora.local.toml`
overlay, and their lock files. `phora help <COMMAND>` prints the built-in help for any command.

## Global options

| Option | Meaning |
| --- | --- |
| `-C`, `--directory <DIRECTORY>` | run in this project directory; relative paths and hooks resolve from it |
| `--lock-timeout <SECONDS>` | wait this long for another phora process holding the project lock; `0` fails at once; default 120, or `PHORA_LOCK_TIMEOUT` |
| `-h`, `--help` | print help |
| `-V`, `--version` | print the version |

## Commands

These commands read the merged view of `phora.toml` and `phora.local.toml`: `sync`, `update`,
`list`, `verify`, `preview`, `explain`, `rebuild-registry`, `bind`, `eject`, `uneject` and `target
rm`. `add` reads `[defaults] auto_target` from the merged view. `rm` and `source rm` read and edit
both files. `add`, `bind` and `unbind` check the merged view before they write. The others read
`phora.toml` alone.

### phora sync

Deploy every target from the sources pinned in the lock.

```
phora sync [--prune] [--force] [--locked | --frozen] [--no-hooks] [--no-transitive-hooks]
           [--no-progress] [--json] [-j <N>]
```

Sync never moves an existing pin. It resolves only what the lock does not pin: a new source, or
one whose remote, URL, `branch`, `tag` or `rev` changed, or a binding that names a new ref. An
edited [`version` range](#version-ranges) keeps the pin while it allows the locked tag. Each such
move is reported per binding as the warning
`<source> moved for target <target>: <old> → <new>`. Every other source deploys at its locked
commit. Editing `include`, `exclude`, `root`, `allow_symlinks` or
`preserve_executable` keeps the locked commit and only re-digests it. A build source is keyed by
its config. When nothing changed, a sync fetches nothing.

When a pin moves, artifacts the new commit no longer offers are removed (`upstream_dropped` in
`--json`). `--prune` removes the other kind: artifacts you stopped selecting, or whose target or
binding you removed. Both removals follow the rules under [Removal](#removal).

| Flag | Meaning |
| --- | --- |
| `--prune` | delete artifacts the configuration no longer selects, or whose target or binding is gone; skipped when a deploy failed |
| `--force` | overwrite locally modified and foreign files, and delete the listed files of a changed artifact a removal would keep, without asking; sources stay at their locked commits |
| `--locked` | refuse a source the lock does not pin, nested dependencies and build outputs included; locked pins missing from the cache are still fetched |
| `--frozen` | like `--locked`, and fetch nothing: every pin must already be cached; fails when a history binding's mirror holds only pinned commits; also runs against a read-only state root when nothing needs writing |
| `--no-hooks` | run no hooks at all |
| `--no-transitive-hooks` | run your own hooks, but none from transitive dependencies |
| `--no-progress` | never draw live progress |
| `--json` | print one JSON record per event on stdout (NDJSON) |
| `-j`, `--jobs <N>` | number of resolver threads; must be at least 1 |

Without `--jobs`, phora starts one thread per source ref, capped at the larger of 50 and twice the
core count. With `--json`, the stream ends with one `summary` or `aborted` record, and
human-readable messages go to stderr.

When a modified or foreign file sits where an artifact should land, a terminal prompts
`[s]kip/[o]verwrite/[e]ject/[a]bort?`. Without a terminal, phora skips the file and says so.

A link source has no pin: every sync reads its working tree. Under `--locked` and `--frozen` its
lock entry, or the absence of one, stays as it is.

```console
$ phora sync
phora sync  ~/dotfiles

Sources
  ✓ configs  github me/configs @ main  fetched    1.2s

Targets
  ✓ configs → home  ~/.config  2 added
    + editor
    + lint

✓ Synced 1 target · 2 added · 1.3s
```

The report lists each source with how it was obtained, each binding with what changed in its target
(`+` added, `~` updated, `-` removed, `!` skipped), then `Hooks`, `Builds` and `Warnings` sections
when there is something to show, and ends with one summary line. On a terminal, sync draws live
progress while it runs.

See also: [phora update](#phora-update), [phora preview](#phora-preview), [hooks](#hooks),
[Environment](#environment).

#### Removal

`--prune`, a pin that moves past an artifact, `phora rm` and a link source that stops offering a
file all remove through one path, which deletes only what phora can prove it deployed unchanged:

- A copy loses the files its record lists, each while its bytes still hash to the record. Files are
  hashed before a removal deletes them or an update overwrites them; an unchanged size and
  timestamp don't count. An entry the record doesn't list stays, also under `--force`, and the
  directories it keeps are reported as `kept directory <path>` (`prune_kept_directory`).
- A link is removed while it still points where phora pointed it. A record written before v0.5.0,
  or one `phora rebuild-registry` wrote, vouches only for a link into its source's path.
- A [history](#history) deployment is removed like a copy, and a file or directory you added to it
  is a conflict too, since it may be work in progress.
- An ejected artifact is never deleted; only its record is forgotten.

An edited listed file, a symlink in place of a listed file or of a directory above it, a file or
directory that replaced a link, and a re-pointed link are each a conflict of that artifact. A copy
whose record `phora rebuild-registry` wrote where none stood is one as well, until a deploy rewrites
it. A terminal prompts `[s]kip/[d]elete/[e]ject/[a]bort?`, where eject forgets the record and keeps
the files. Otherwise the artifact stays on disk with its record, the rest of the sync proceeds, and
every sync reports it (`kept_local_change` in `--json`):

```
Warnings
  ! keeping configs:editor (removed upstream) at ~/.config/editor: it was modified locally
    .editorconfig
    use --force to delete it, or `phora eject` to keep it unmanaged
```

`--force` deletes the listed entries. It leaves a directory standing in a listed file's place and
whatever lies behind a symlink, and in a history deployment it leaves what you added.

Only a deletion is reported as removed; a record whose files were already gone is forgotten without
a line. A record forgotten while its files stay is a warning: `orphan_record_path_unknown` when
phora cannot reconstruct its path, `released_under_live` when a live artifact holds the path. Files
of a retiring record that lie inside another artifact's deployment are that artifact's. A directory
the removal emptied and cannot delete is reported (`prune_left_directory`) and the sync succeeds. A
`--prune` that leaves orphans in place counts them (`orphans_kept_by_prune`).

When a target's path is a symlink, removals delete through it, within the target's recorded root. A
removal through a symlinked directory below the target path is refused, also with `--force`, and so
is one through a target path that links into a source's local checkout. A composed target follows no
link. A symlinked directory you keep inside a target is followed before a removal deletes, so a file
a live artifact reaches by another path stays.

A target or source renamed in config takes over what its old name deployed at the same place, also
when the path is respelled by case or through a symlink. Unchanged files are redeployed under the new
name, an edited file is a conflict, and an ejected file stays ejected; the next `--prune` moves its
record.

### phora update

Move pins to the newest commit of each ref, and to the newest tag in each `version` range, then
sync. `update` is the only command that advances an existing pin.

```
phora update [SOURCE] [--prune]
```

With no argument, every source is re-resolved. With a source name, that source and every
transitive dependency it composes are re-resolved; your other sources stay pinned. A URL source is
downloaded again, and its pin moves only if the content changed. Artifacts the new commit no
longer offers are removed as in [phora sync](#phora-sync).

| Flag | Meaning |
| --- | --- |
| `--prune` | also delete artifacts the configuration no longer selects |

```console
$ phora update configs
phora update  ~/dotfiles

Sources
  ✓ configs  github me/configs @ main  fetched    1.1s

Targets
  ✓ configs → home  ~/.config  1 updated · 1 removed
    ~ lint
    - editor  removed upstream

✓ Synced 1 target · 1 updated · 1 removed · 1.2s
phora: updated configs: main (3e2eca18) → main (ced6479d)
```

See also: [phora sync](#phora-sync), [Files and state](#files-and-state).

### phora list

Show each target's artifacts and their state.

```
phora list [--orphans]
```

| Flag | Meaning |
| --- | --- |
| `--orphans` | list registry records whose binding is gone, with their paths on disk |

A record is an orphan when its target no longer holds the binding that deployed it, judged by the
binding's identity (the `[targets.<t>.sources]` key), or when the target itself is gone. Removing one
of two bindings of a source orphans that binding's records alone; renaming the source a binding
points at orphans nothing. A plain `sync` warns about orphans (`orphaned_records`) and leaves them;
`sync --prune` removes them.

| State | Meaning |
| --- | --- |
| `✓ clean` | deployed bytes match the record |
| `outdated` | the lock moved past the deployed commit, or `[vars]` changed since a template rendered |
| `modified` | files changed outside phora: inside a copied directory, also a file, symlink, directory, fifo or socket phora did not put there |
| `foreign` | a file phora did not deploy sits where the artifact belongs |
| `missing` | recorded, but gone from disk |
| `ejected` | no longer managed; files kept |
| `linked` | a live symlink into a working tree |

`list` compares size and timestamp first, then hashes; `phora verify` always hashes. A history
binding prefixes the state with `history,`. What a transitive binding composes is listed
under the target that binds it, grouped as `via <binding>/<dependency target>`.

```console
$ phora list
demo:
  phora/README.md  ✓ clean
```

See also: [phora verify](#phora-verify), [phora where](#phora-where).

### phora verify

Re-hash every deployed file against its recorded digest.

```
phora verify
```

Exits 1 on a content mismatch, a missing file, a path that now holds a different kind of entry, or
when a composed dependency has untrusted hooks that were stripped. Linked artifacts have no digests
and are skipped. A history overlay that drifted from its pin also fails; a sync keeps the edit as a
local change, and `phora sync --force` puts the pin back.

```console
$ phora verify
phora/README.md: README.md (content mismatch)
```

See also: [phora list](#phora-list), [phora trust](#phora-trust).

### phora where

Look up deployed artifacts in the registry.

```
phora where [--source <NAME>] [--artifact <NAME>] [--commit <SHA>] [--digest <DIGEST>]
```

Filters combine with AND. With none, every deployed artifact is listed.

| Flag | Meaning |
| --- | --- |
| `--source <NAME>` | artifacts from the [binding](#bindings) with this identity |
| `--artifact <NAME>` | the artifact with exactly this name |
| `--commit <SHA>` | artifacts deployed at this commit |
| `--digest <DIGEST>` | artifacts with this content digest |

```console
$ phora where --source phora
Artifact: phora/README.md (commit 2198be09, digest blake3:1314b48decbf57e8622c507b728eb178b1e26ee02c049b835b6a1f04c2944b6e)
  - demo
```

See also: [phora list](#phora-list).

### phora preview

Show what a sync would deploy, without touching the network.

```
phora preview [--target <NAME>] [--source <NAME>] [--files] [--json]
```

Commits come from the lock and trees from the cache mirror. A collapsed directory ends in `/`. A
source phora cannot plan offline is marked `not locked`, `needs sync` or `link working tree gone`,
and the command still exits 0.

| Flag | Meaning |
| --- | --- |
| `--target <NAME>` | only this target |
| `--source <NAME>` | only this source |
| `--files` | list the files inside each artifact |
| `--json` | print the plan as JSON |

```console
$ phora preview --files
demo -> ./out
  phora@2198be09 README.md -> ./out/README.md
    README.md
```

See also: [phora explain](#phora-explain), [phora sync](#phora-sync).

### phora explain

Show why a path is or isn't deployed to a target, offline.

```
phora explain <TARGET> <SOURCE> [PATH]
```

With a path, it names the `include` or `exclude` rule that decided the offer and what the binding's
`take` did with it. Without one, it summarizes the whole offer. `<TARGET>` is a configured target or
a composed id that `phora preview` prints for a transitive dependency's target, such as
`d88b8686303f1b5e%`.

```console
$ phora explain demo phora README.md
phora under demo
  offer: `README.md` allowed by include `README.md`
  take: kept at `README.md`
```

See also: [phora check-match](#phora-check-match), [take](#take).

### phora check-match

Test one path against a source's `include` and `exclude` rules.

```
phora check-match --source <SOURCE> <PATH>
```

It ignores bindings, so it tells an offer problem apart from a `take` problem.

```console
$ phora check-match --source phora README.md
artifact `README.md`: allowed
path `README.md`: allowed
include: ["README.md"]
exclude: []
```

See also: [phora explain](#phora-explain), [sources](#sources).

### phora add

Add a source from a URL or path, and bind it to targets.

```
phora add <URL> [--to <TARGET>]... [--name <NAME>]
          [--branch <BRANCH> | --tag <TAG> | --version <RANGE>] [--root <PATH>]
          [--include <GLOB>]... [--exclude <GLOB>]... [--as <IDENTITY>]
          [--history] [-y] [--local | --symlink]
```

| Flag | Meaning |
| --- | --- |
| `--to <TARGET>` | bind the source into this target; repeatable |
| `--name <NAME>` | source name; defaults to one derived from the URL |
| `--branch <BRANCH>` | pin to a branch |
| `--tag <TAG>` | pin to a tag |
| `--version <RANGE>` | follow the newest version tag in a [range](#version-ranges) |
| `--root <PATH>` | set the source's `root` |
| `--include <GLOB>` | add to the source's `include`; repeatable |
| `--exclude <GLOB>` | add to the source's `exclude`; repeatable |
| `--as <IDENTITY>` | binding identity; needs exactly one `--to` |
| `--history` | write `history = true` on each binding |
| `-y`, `--yes` | create a missing `--to` target without asking |
| `--local` | write the path as a source in `phora.local.toml`, and bind nothing |
| `--symlink` | like `--local`, and set `deploy = "link"` |

URL forms:

| Input | Written as |
| --- | --- |
| `owner/repo` | `host = "github"` and `repo` |
| `gitlab:owner/repo` | that forge's `host` and `repo` |
| `gitlab.com/owner/repo` | the forge whose domain matches, and `repo` |
| `https://…`, `http://…`, `ssh://…` | `git`, with `.git` appended |
| an `https://…` URL that serves no git repository | `url` |
| `…/owner/repo/tree/<ref>/<path>` | `git`, plus `branch = "<ref>"` and `root = "<path>"` |
| `git@host:path` | `git`, as written |
| an existing directory or absolute path | `path`, made absolute and canonical |

An https URL is a git remote by shape when it has a `.git` repository segment, a built-in or
configured forge's `owner/repo`, or a `…/tree/<ref>` path. Any other is checked with one git
smart-HTTP discovery request (`<url>/info/refs?service=git-upload-pack`): an upload-pack
advertisement or a `401` keeps it a git remote, anything else declares a `url` source. When no
server answers, `add` notes it and keeps the git remote.

In the shorthand forms, segments after `owner/repo` become `root`; a deeper repository path belongs
in the config's `repo` key.

With `--local` or `--symlink`, `add` writes only the source into `phora.local.toml`. Otherwise,
without `--to`, the source is bound into `[targets.default]` (path `.`, flat layout), which is
created if missing; `[defaults] auto_target = false` turns that off. A `--to` target that does not
exist is created at `./<name>` with a flat layout when that directory already exists or `--yes` is
given. Otherwise a terminal asks `[Y/n]`, and a non-interactive run fails with a
`phora target add` hint.

`--history` conflicts with `--root`, `--include`, `--exclude`, `--local` and `--symlink`.
`--local` and `--symlink` reject `--to` and `--as`. A failed command leaves both files as they were.

```sh
phora add srnnkls/dotfiles --to neovim --as nvim --branch main
```

See also: [phora source](#phora-source), [phora bind](#phora-bind), [defaults](#defaults).

### phora rm

Remove a source and every binding to it.

```
phora rm <NAME>
```

Scrubs `phora.toml` and `phora.local.toml` together, so it takes no `--local`, then removes what the
source deployed: a sync whose `--prune` covers only that source's records deletes its files, registry
records and history worktrees, and nothing else. Its records are those of every binding that named
the source before the edit, also ones deployed while the source had another name, and the composed
targets of a transitive source. A file you changed locally is kept and reported as under
[Removal](#removal). Same as `phora source rm`.

A source removed by editing `phora.toml` by hand leaves its deployments as orphans: `sync` reports
them, `phora list --orphans` lists them, and `phora sync --prune` removes them.

```sh
phora rm dotfiles
```

See also: [phora unbind](#phora-unbind).

### phora source

Add, remove, list or show sources.

```
phora source add <URL> [--name <NAME>] [--branch <BRANCH> | --tag <TAG> | --version <RANGE>]
                 [--root <PATH>] [--include <GLOB>]... [--exclude <GLOB>]...
                 [--local | --symlink]
phora source rm <NAME>
phora source list
phora source show <NAME>
```

| Subcommand | Meaning |
| --- | --- |
| `add` | `phora add` without binding: it takes no `--to`, `--as`, `--history` or `--yes` |
| `rm` | same as [`phora rm`](#phora-rm) |
| `list` | each source's name, remote and ref |
| `show` | one source's settings and the targets that bind it |

```sh
phora source add https://github.com/junegunn/fzf.git --tag v0.55.0 --include bin
```

See also: [phora add](#phora-add), [sources](#sources).

### phora target

Add, remove, list or show targets.

```
phora target add <NAME> --path <PATH> [--layout <LAYOUT>] [--local]
phora target rm <NAME> [--local] [--force]
phora target list
phora target show <NAME>
```

| Flag | Meaning |
| --- | --- |
| `--path <PATH>` | deployment directory; required by `add` |
| `--layout <LAYOUT>` | `flat`, `by-source` or `prefixed`; defaults to `flat` |
| `--local` | edit `phora.local.toml` |
| `--force` | remove the target even while it still has deployed artifacts |

`list` prints each target's name, path and sources. `show` adds each artifact's state.

```sh
phora target add neovim --path ~/.config/nvim
```

See also: [targets](#targets), [layouts](#layouts).

### phora bind

Bind sources to one or more targets.

```
phora bind <SOURCE>... --to <TARGET> [--to <TARGET>]... [--as <IDENTITY>] [--take <ENTRY>]...
           [--branch <BRANCH> | --tag <TAG> | --rev <SHA> | --version <RANGE>]
           [--offer <OFFER>] [--root <PATH>] [--history] [--local]
```

A plain bind appends the source name to a flat `sources` list, or writes `name = {}` into a keyed
table. Any refinement writes a keyed entry.

| Flag | Meaning |
| --- | --- |
| `--to <TARGET>` | target to bind into; required, repeatable |
| `--as <IDENTITY>` | binding identity; one source only |
| `--take <ENTRY>` | a leaf, a glob, or `src=dest`; repeatable |
| `--branch <BRANCH>` | pin this binding to a branch |
| `--tag <TAG>` | pin this binding to a tag |
| `--rev <SHA>` | pin this binding to a full commit id |
| `--version <RANGE>` | follow the newest version tag in a [range](#version-ranges) for this binding |
| `--offer <OFFER>` | the offer of a transitive source to bind; `default` when omitted |
| `--root <PATH>` | set `root` on each named source in the edited file |
| `--history` | set `history = true`; conflicts with `--root` and `--take` |
| `--local` | edit `phora.local.toml` |

Every source and target must already exist in the merged configuration.

```sh
phora bind dotfiles --to neovim --as nvim --take 'nvim/**'
phora bind references --to laptop --to desktop --history
```

See also: [phora unbind](#phora-unbind), [bindings](#bindings), [take](#take).

### phora unbind

Remove bindings from a target by identity.

```
phora unbind <IDENTITY>... --from <TARGET> [--local]
```

| Flag | Meaning |
| --- | --- |
| `--from <TARGET>` | target to edit; required |
| `--local` | edit `phora.local.toml` |

A target left with no bindings deploys nothing, and phora warns.

```sh
phora unbind nvim --from neovim
```

See also: [phora bind](#phora-bind), [phora rm](#phora-rm).

### phora eject

Stop managing an artifact and keep its files.

```
phora eject <ARTIFACT> --source <SOURCE> --target <TARGET>
```

Both flags are required. `--source` takes the [binding](#bindings) identity. `--target` takes a
configured target or a composed id that `phora preview` prints, such as `d88b8686303f1b5e%`.

An ejection also covers artifacts nested above or below the named one, within its source. It is
stored under the name of the record found, however the name was spelled, and ends with `uneject`, or
when a prune forgets the record and nothing bound still matches it. Ejecting an artifact the target
does not manage fails and changes nothing.

Ejecting a [history](#history) deployment turns it into a standalone clone, detached at the pin
with `origin` set to the upstream. `phora uneject` refuses while that clone's `.git` is there.

```sh
phora eject nvim/init.lua --source nvim --target neovim
```

See also: [phora uneject](#phora-uneject).

### phora uneject

Manage an ejected artifact again.

```
phora uneject <ARTIFACT> --source <SOURCE> --target <TARGET>
```

Both flags are required, `--source` takes the binding identity, and `--target` takes a configured
target or a composed id, as for `eject`. Unejecting an artifact that is not ejected fails and changes
nothing. The next sync treats the artifact like any other.

```sh
phora uneject nvim/init.lua --source nvim --target neovim
```

See also: [phora eject](#phora-eject).

### phora trust

Review and approve hooks from transitive dependencies.

```
phora trust [SOURCE] [--list] [--revoke] [--show <PATH>]
```

With no flags, a terminal prompts once per hook; without a terminal it lists them. A source name
narrows everything to that dependency. Listings read the cache mirror. A commit or file the mirror
lacks is fetched from the dependency's remote. Each listed hook carries a `defined:` link to its line
in the dependency's `phora.toml` at the commit under review, built from the host's `web` template.

| Flag | Meaning |
| --- | --- |
| `--list` | list hooks without approving |
| `--revoke` | drop every approval for the named source; needs a source |
| `--show <PATH>` | print a file, or list a directory, of the dependency at its pinned commit; needs a source |

Approvals are stored in `phora.lock` and tied to the command and the dependency commit, so a
changed hook or a new commit asks again.

```sh
phora trust toolkit --show phora.toml
```

See also: [offers](#offers), [hooks](#hooks), [GUIDE: transitive dependencies](GUIDE.md#transitive-dependencies).

### phora rebuild-registry

Rebuild the registry from the lock and what is on disk.

```
phora rebuild-registry
```

It hashes each deployed artifact it finds and prints how many records it rebuilt, plus any modified
or foreign paths. A binding whose source the lock does not pin yet is skipped, except a link source,
which needs no pin: its records are rebuilt from its working tree. A linked record is written only
where a symlink or nothing stands, and records the link target it finds there. It forgets an orphan
whose deployed path is gone, with its history worktree, and prints `forgot [...]`.

```sh
phora rebuild-registry
```

See also: [Files and state](#files-and-state), [Troubleshooting](#troubleshooting).

### phora cache prune

Remove content-store objects that no deployment records.

```
phora cache prune [-n | --dry-run]
```

An object survives when a registry under the project's state root, the default state root or any
registered state root (see [phora gc](#phora-gc)) records its hash, or when it was written in the
last hour. A successful sync runs the same prune once a week. Deployed files are independent clones,
so pruning never changes a deployment. A project whose state root was never registered is invisible
to this check; its next sync rewrites what it needs.

| Flag | Meaning |
| --- | --- |
| `-n`, `--dry-run` | list what would be removed without removing it |

```sh
phora cache prune --dry-run
```

See also: [Files and state](#files-and-state).

### phora gc

Review the state dirs that are not live: drop the dead ones, release their dangling links, and prune
the content store.

```
phora gc [-n | --dry-run] [--eject [-y | --yes]] [--json]
```

It runs from any directory. Each project's state dir records the project's root in `project.toml`,
and a project whose `[paths] state` is not the default registers that state root in
`state-roots.toml` under the default one. From these records alone, gc reviews every state dir in
the default and every registered state root.

| Flag | Meaning |
| --- | --- |
| `-n`, `--dry-run` | print the plan and change nothing |
| `--eject` | also eject the history worktrees of `stranded` and `retired` dirs, then drop every dir that is not live, after a prompt |
| `-y`, `--yes` | confirm `--eject` without a prompt |
| `--json` | print one NDJSON record per dir on stdout |

| Reason | Meaning | `phora gc` | `phora gc --eject` |
| --- | --- | --- | --- |
| `empty` | no records, no target metadata, no pending journal | drop | drop |
| `gone` | root deleted, nothing left outside it but dangling links | drop | drop |
| `stranded` | root deleted, but files outside it, an unresolvable record or a pending journal remain | release links, keep | eject worktrees, drop |
| `retired` | root present without `phora.toml` | keep | eject worktrees, drop |
| `unrooted` | no valid root recorded | keep | drop |
| `abandoned` | the project moved to another state root | keep | drop |
| `unreachable` | the root cannot be proven present or deleted | keep | drop |

Each record names the dir's project id, reason, root, the evidence behind the reason, the planned
action, the deployed files that action leaves behind, and, once applied, its outcome.

A root counts as deleted only when phora can prove it: the root is missing, it was recorded on the
state dir's volume, and its nearest existing parent is on that volume now, unencrypted and reached
through no symlink. A root on an unmounted volume, or one moved away and replaced by a symlink, is
`unreachable`. An `unrooted` dir may be a project not synced since the upgrade that added
`project.toml` (run `phora sync` in it first), and a `retired` dir may be a project checked out on a
branch without `phora.toml`.

gc deletes no deployed file except a link-mode symlink that points into a deleted root and now
dangles. Copies outside a deleted root and files inside a retired root are kept and listed as
`leaves`. `--eject` turns history worktrees into standalone clones before the drop; a worktree whose
mirror is gone keeps its `.git` link and is listed. Without `--yes` and without a terminal,
`--eject` applies only the `empty` and `gone` drops and the link releases, and reports every other
dir as pending. A registered state root that is absent but not provably deleted is listed, and
`--eject` unregisters it after the confirmation. gc then prunes the content store, keeping every
object a project in any registered state root still uses, and exits 0 unless an operation fails.

Every `sync`, `update` and `source rm` that holds the project lock and does not fail runs the same
review: it drops `empty` and `gone` dirs, releases the dangling links of a deleted root, and ends with
one warning such as ``state dirs: 1 stranded; run `phora gc` to review`` for the rest. `sync
--frozen` and `cache prune` never sweep state dirs.

```sh
phora gc --dry-run
```

See also: [phora cache prune](#phora-cache-prune), [Files and state](#files-and-state).

## Configuration

`phora.toml` sits in the project root. Unknown keys are an error in every table except `[vars]`,
which is free-form. [phora.example.toml](phora.example.toml) shows every section below.

### Top-level keys

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `version` | integer | `1` | schema version; `1` is the only one |
| `protocol` | `"https"` \| `"ssh"` | `"https"` | which remote template forge sources use |
| `offers` | table | none | what this repository publishes to dependents; see [offers](#offers) |
| `tools` | table | none | tools builds may run; see [tools](#tools) |

### paths

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `cache` | path | platform cache root | root for git mirrors under `<cache>/git/` and file contents under `<cache>/content/` |
| `state` | path | platform state root | root for per-project state, under `<state>/projects/` |

A relative path resolves from the project root. The value is the root itself; no `phora` directory
is appended.

```toml
[paths]
cache = ".phora/cache"
state = ".phora/state"
```

### defaults

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `auto_target` | bool | `true` | `phora add` without `--to` binds into `[targets.default]`; `false` only declares the source |

```toml
[defaults]
auto_target = false
```

### vars

A flat table of strings for templates. A source file ending in `.tmpl` is rendered with
[minijinja](https://docs.rs/minijinja) and deployed without the suffix.

Rendering is strict: an undefined variable fails that artifact, and the others still deploy. A
binding's `template` key changes which files render. See [GUIDE: templating](GUIDE.md#templating).

```toml
[vars]
email = "me@example.com"
editor = "nvim"
```

### hosts

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `remote` | string \| `{ https, ssh }` | built in for shipped forges | URL templates; a string is the https template |
| `web` | string | built in for shipped forges | file-at-commit link template for [phora trust](#phora-trust) listings and build errors |

`github`, `gitlab`, `codeberg`, `sr.ht` and `bitbucket` are built in with https and ssh templates. A
`[hosts.<name>]` table adds a forge or replaces a built-in's templates.

| Placeholder | Value |
| --- | --- |
| `{path}` | the source's `repo`, as written |
| `{owner}` | the first `/` segment of `repo` |
| `{repo}` | everything after it |
| `{commit}`, `{file}`, `{line}` | in `web` only: the pinned commit, the file and its line |

```toml
[hosts.company]
remote = { https = "https://git.company.com/{path}.git", ssh = "git@git.company.com:{path}.git" }
```

### sources

Each `[sources.<name>]` sets one kind: forge (`repo`, optionally `host`), local (`path`),
git remote (`git`), download (`url`), or generated (`build`).

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `repo` | string | | `owner/repo` on a forge; deeper paths are fine |
| `host` | string | `"github"` | forge name from `[hosts]` or the built-ins |
| `path` | string | | local directory; `~` and `~/` expand to your home directory |
| `git` | string | | git remote: https, `ssh://`, or `git@host:path` |
| `url` | string | | https download imported as one snapshot |
| `digest` | string | | `sha256:<hex>` or `blake3:<hex>`, checked before a `url` is extracted |
| `build` | table | | generator whose output is the source's content; see [build sources](#build-sources) |
| `protocol` | `"https"` \| `"ssh"` | top-level `protocol` | template for this forge source |
| `branch` | string | the remote's default branch | follow a branch |
| `tag` | string | | pin a tag |
| `rev` | string | | pin a full 40- or 64-hex commit id |
| `version` | string | | follow the newest version tag in a range; see [version ranges](#version-ranges) |
| `root` | path | source root | serve the offer from this subdirectory |
| `include` | array of globs | everything except `.git/` | paths to offer, gitignore syntax |
| `exclude` | array of globs | `[]` | paths to withhold; wins over `include`; no `!` patterns |
| `allow_symlinks` | bool | `false`; `true` under `history` | deploy symlinks found in the source |
| `preserve_executable` | bool | `true` | keep the executable bit |
| `deploy` | `"copy"` \| `"link"` | `"copy"` | copy content, or symlink into the local working tree |
| `transitive` | bool | `false` | read the source's own `phora.toml` and compose an offer; see [offers](#offers) |

Set at most one of `branch`, `tag`, `rev` and `version`. A `url` source rejects all four and
`root`; tar, tar.gz, tgz and zip archives are unpacked and a single top-level directory is
stripped. Any other file deploys under the URL's basename.

A `build` source rejects `branch`, `tag`, `rev`, `version`, `digest`, `protocol`, `allow_symlinks`,
`transitive = true` and `deploy = "link"`.

`deploy = "link"` needs a local `path` and works in either config file. Phora warns when
`phora.toml` declares the source and the linked path is absolute. `git = "<local path>"` and
`host` + `path` are deprecated spellings of `path` and `repo`, and phora warns when it reads them.

```toml
[sources.dotfiles]
repo = "me/dotfiles"
branch = "main"
root = "modules"
exclude = ["**/*.bak"]
```

#### Version ranges

`version` picks the newest tag a range allows and locks its commit. Ranges are written and matched
as in Cargo, so a bare version is a caret range:

| Range | Allows |
| --- | --- |
| `"0.1"`, `"^0.1"` | `>=0.1.0, <0.2.0` |
| `"1.2"` | `>=1.2.0, <2.0.0` |
| `"0.0.3"` | `0.0.3` alone |
| `"~1.2.3"` | `>=1.2.3, <1.3.0` |
| `"=0.1"` | every `0.1.x` |
| `">=0.1, <0.3"` | both comparators; the comma is required |
| `"*"` | every release |

npm, Composer and Terraform read a bare version more narrowly. `version` on a Cargo git dependency
only checks the manifest at the commit another key picks; here it picks the tag.

- A tag counts when all of it is a version, as `X.Y.Z` or `vX.Y.Z`. `v1`, `v1.2` and `tool-v1.2.3`
  are ignored. An annotated tag stands for the commit it points at.
- The newest tag is the one with the highest version, whatever its date.
- A prerelease matches only when the range names one of the same version: `"0.2.0-rc.1"` allows
  `v0.2.0-rc.2` and `v0.2.0`, not `v0.2.1-rc.1`.
- A range no tag matches is an error naming the newest version tag.

The lock records the range as `resolved`, the picked `tag` and its `commit`. `sync` keeps that
commit when a newer tag appears and when the tag is moved or deleted. `phora update` picks again
within the range; when the locked tag is gone, that can be a lower version.

Editing a range keeps the pin while the new range allows the locked tag, also under `--locked` and
`--frozen`. A range that excludes the tag resolves afresh, as does a change between `version` and
another ref. Bindings follow the same rule, and an edited binding range takes over only a pin that
no other ref of the source still uses.

```toml
[sources.loqui]
repo = "srnnkls/loqui"
version = "0.1"
```

#### Build sources

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `inputs` | array of source names | this repository | sources deployed under `$PHORA_INPUT/<name>` before the command runs; omitted, this repository's offer is deployed at `$PHORA_INPUT` |
| `offer` | string | `"default"` | the offer transitive inputs, or this repository, are bound with |
| `tool` | string | | run a granted tool instead of a command; see [tool builds](#tool-builds) |
| `run` | string | | command run by `shell` |
| `shell` | string | `"sh -c"` | shell for `run` |
| `cmd` | array | | program and arguments run directly, instead of `run` |
| `key` | command | | runs every sync; its stdout joins the build key |

Set exactly one of `run` and `cmd`. An input must be a declared, non-build source; a transitive
input arrives with its dependencies composed, as a binding would deploy it.

The command runs in the project directory with `PHORA_INPUT`, `PHORA_OUTPUT` (an empty directory)
and `PHORA_SOURCE`. Its stdout goes to stderr. On exit 0, phora commits everything under
`PHORA_OUTPUT` into its cache, with symlinks captured as the files they point to, and deploys that
commit like any copy source.

The build key hashes the command, the stdout of `key`, and every materialized input file. A sync
reruns the command when the key differs from the one in the lock or the locked output is missing
from the cache. If that rerun fails, the previous output stays deployed and the sync exits 1.
`phora update <source>` forces a rerun; if it fails, the sync stops and nothing is deployed.
`--frozen` never runs a build.

```toml
[sources.tropos]
repo = "me/tropos"

[sources.henia]
build = { inputs = ["tropos"], run = "henia build $PHORA_INPUT/tropos --output $PHORA_OUTPUT" }

[targets.claude]
path = "~/.claude"

[targets.claude.sources]
henia = { take = [{ "claude/" = "." }] }
```

#### Tool builds

A build with `tool` runs a granted executable instead of a shell command. `inputs` and `offer` work
as above.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `tool` | `"<identity>@<version>"` | | the tool to run; must be granted under [tools](#tools) |
| `run` | string | | argv, split with shell-style quoting; `;`, `&`, `\|`, `$`, backticks, `<` and `>` are rejected |
| `cmd` | array | | argv as written, instead of `run` |

Set exactly one of `run` and `cmd`; `shell` and `key` are rejected. The first argument names one of
the tool's executables, never a path. `{input}` and `{output}` expand to `$PHORA_INPUT` and
`$PHORA_OUTPUT`. phora runs the resolved executable by absolute path, without a shell. The build key
hashes the tool identity, version, argv and the executable's contents.

A dependency can offer a tool build's output: a target binds the build and an offer selects that
target. The consumer must grant the tool; an ungranted tool fails with the grant to add and a link to
the build at the pinned commit. An offer that selects its own build's target is an error.

```toml
[tools."github:srnnkls/henia"]
mise = true

[sources.tropos]
repo = "srnnkls/tropos"

[sources.henia]
build = { tool = "github:srnnkls/henia@0.1.0-alpha.4", run = "henia build {input}/tropos --output {output}", inputs = ["tropos"] }
```

See [GUIDE: tool builds](GUIDE.md#tool-builds) and [offered builds](GUIDE.md#offered-builds).

### tools

`[tools."<identity>"]` grants a tool that builds may run. Set exactly one key.

| Key | Type | Meaning |
| --- | --- | --- |
| `mise` | `true` | resolve the build's pinned version with `mise bin-paths`, installing it with `mise install` when missing (never under `--frozen`) |
| `path` | path | run this executable, whatever version the build pins |

A grant that resolves to a shell or interpreter (`sh`, `bash`, `python`, `node`, `env`, …) is
refused. `phora.local.toml` may add or override grants per key.

```toml
[tools."github:srnnkls/henia"]
path = "~/bin/henia"
```

### targets

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `path` | path | required | deployment directory; `~` expands |
| `sources` | array \| table | none | bindings; see [bindings](#bindings) |
| `layout` | string \| table | `"flat"` | see [layouts](#layouts) |
| `hooks` | table | none | see [hooks](#hooks) |

`sources` is an allow-list: an omitted key or `[]` deploys nothing.

```toml
[targets.neovim]
path = "~/.config/nvim"
sources = ["dotfiles"]
```

### bindings

A binding connects one source to one target. A flat list, `sources = ["a", "b"]`, binds each
source whole. A keyed table sets options per binding:

```toml
[targets.editor.sources]
nvim = { source = "dotfiles", take = ["nvim/**"] }
helix = { source = "dotfiles", take = ["helix/**"], collapse = false }
```

The key is the binding identity, one safe path component. Bindings are processed in identity
order.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `source` | string | the key | source this binding reads |
| `take` | array | the whole offer | which offered paths to deploy, and where; see [take](#take) |
| `collapse` | bool | automatic | `true` requires one directory artifact; `false` deploys each file separately |
| `template` | array of globs \| `false` | `.tmpl` files only | extra files to render, or `false` to render none |
| `history` | bool | `false` | deploy the whole source as a copy with its pinned git history attached |
| `branch` | string | the source's ref | follow a branch for this binding |
| `tag` | string | the source's ref | pin a tag for this binding |
| `rev` | string | the source's ref | pin a full commit id for this binding |
| `version` | string | the source's ref | follow the newest version tag in a [range](#version-ranges) for this binding |
| `offer` | string | `"default"` | which offer of a transitive source to compose; see [offers](#offers) |

Each distinct binding ref gets its own lock entry. `root`, `include`, `exclude` and `map` are
rejected here; set the first three on the source and rename with `take`.

A change to what a binding selects, its collapse shape (one directory or one artifact per file) or
its `history` flag redeploys the binding at the same commit, where the destination still holds what
phora deployed. A file edited since, or one phora did not deploy there, is a conflict. Files that
replace a directory symlink are written to a real directory in its place, never through the link.

Restrictions:

- A `url` source binding rejects `branch`, `tag`, `rev`, `version` and `template`. Its `take` subsets an
  archive's files or renames a single download: `paper = { take = [{ "2402.01030v4.pdf" = "code-act.pdf" }] }`.
- A `link` source binding rejects `branch`, `tag`, `rev` and `version`.
- A transitive source binding rejects `template` and `history`; `offer` is rejected on any other.
- A `self` binding takes only `offer`, `take` and `collapse`.
- `history = true` rejects `take`, `template` and `collapse`, and its source may not be `url`,
  `link` or `transitive`, set `root`, `include` or `exclude`, or set `preserve_executable = false`.

See [GUIDE: bindings](GUIDE.md#bindings), [collapse](GUIDE.md#collapse) and
[history overlay](GUIDE.md#history-overlay).

### take

| Entry | Example | Deploys |
| --- | --- | --- |
| literal leaf | `"nvim/init.lua"` | that file, at the same path |
| glob | `"nvim/**"` | every offered file it matches |
| rename | `{ "nvim/init.lua" = "init.lua" }` | one offered file at a new path |
| subtree rename | `{ "claude/" = "." }` | every offered file under `claude/`, re-rooted at the destination |

- A literal or rename source that is not offered is an error. `take` never widens the offer.
- A glob that matches nothing prints a warning.
- In a subtree rename, `"."` is the target root. Literal and file renames take precedence over
  subtree renames, and the longest matching subtree prefix wins.
- Subtree-renamed files deploy one by one; `collapse = true` is rejected.
- `take = []` deploys nothing. An omitted `take` deploys the whole offer.

```toml
[targets.agents.sources]
dotfiles = { take = [{ "claude/" = "." }, { "codex/AGENTS.md" = "AGENTS.md" }] }
```

### layouts

A layout places artifact `a` from the binding with identity `i`.

| Layout | Path |
| --- | --- |
| `"flat"` | `a` |
| `"by-source"` | `i/a` |
| `"prefixed"` or `{ type = "prefixed", separator = "-" }` | `i-a`; `separator` defaults to `-` |

```toml
[targets.policies]
path = "~/.policies"
sources = ["loqui"]
layout = { type = "prefixed", separator = "/" }
```

Changing a target's `layout` or `path` moves its artifacts: the next `phora sync` deploys each at
its new destination and removes the files it deployed at the previous one, without `--prune`. A
previous copy modified since deploy stays where it was, with a warning.

### hooks

| Key | Runs | On failure |
| --- | --- | --- |
| `[hooks] pre_sync` | first, before any source is read | the remaining entries still run, then the sync stops and the lock is left alone |
| `[hooks] post_sync` | after your `on_change` hooks, before a transitive dependency's `on_change` | the sync exits 1 |
| `[hooks] when` | reserved; the only value is `"always"` | |
| `[targets.<t>.hooks] pre_deploy` | once per target, before any target is written | see `pre_deploy_on_fail` |
| `[targets.<t>.hooks] pre_deploy_on_fail` | `"abort"` (default) stops the sync; `"skip"` skips that target | |
| `[targets.<t>.hooks] on_change` | after this target's artifacts were added or changed | the sync exits 1 and the hook runs again next time |

A sync runs in this order: `pre_sync`, [build sources](#build-sources), compose offers, resolve,
plan, `pre_deploy`, apply, prune, your `on_change`, `post_sync`, and the trusted `on_change` hooks
of transitive dependencies. A failed `pre_sync` or an aborting `pre_deploy` skips everything after it,
`post_sync` included.

A hook is a string run by `sh -c`, a table, or an array of them run in order with duplicates
dropped. `{ run = "...", shell = "bash -c" }` picks the shell; `{ cmd = ["prog", "arg"] }` runs the
program directly, with no shell.

| Hook | Environment |
| --- | --- |
| `pre_sync` | `PHORA_TARGETS`: every configured target name, space-separated |
| `pre_deploy` | `PHORA_TARGET`; `PHORA_TARGET_PATH`, the target's absolute path |
| `on_change` | `PHORA_TARGET`; `PHORA_CHANGED` and `PHORA_CHANGED_NAMES`, newline-separated absolute deployed paths and artifact names |
| `on_change` from a dependency | `PHORA_TARGET`: the composed target's absolute path |

Hooks inherit phora's environment and run in the project directory. A relative target path is
resolved against the project directory before it reaches a hook. Hook and build output is captured:
the sync lists each hook that ran under `Hooks`, with its scope and duration, and shows the captured
output only for a hook that failed. `on_change` records success,
so it skips a sync where nothing changed; removals alone don't trigger it. Hooks come from your own
config files, and from a transitive dependency once you approve its hooks with
[phora trust](#phora-trust).

```toml
[hooks]
pre_sync = "test -w ~/.config"

[targets.neovim.hooks]
on_change = "nvim --headless '+Lazy! sync' +qa"
pre_deploy = { cmd = ["test", "-d", "/Volumes/work"] }
pre_deploy_on_fail = "skip"
```

See [GUIDE: hooks](GUIDE.md#hooks) and [building sources](GUIDE.md#building-sources).

### history

`history = true` on a binding deploys the source as a verified copy with its pinned git history
attached. The deployed directory gets a `.git` file pointing at a worktree of the cache mirror, so
`git log` works there.

The source must be a whole-repository forge, `git` or `path` source (see the restrictions under
[bindings](#bindings)). Symlinks in the source are deployed unless `allow_symlinks = false`.
`phora verify` fails on an overlay that drifted from its pin. A sync skips an edited tracked file as
modified locally, and `phora sync --force` puts it back at the pin.

Every other binding fetches only its pinned commits, without history, and only the file contents it
deploys. A history binding makes phora fetch the source's full history, and the mirror keeps it from
then on.

```toml
[targets.references.sources]
rust-book = { history = true }
```

See [GUIDE: history overlay](GUIDE.md#history-overlay).

### offers

A repository meant to be a dependency publishes *offers* in its `phora.toml`. An offer is the
repository's own files plus targets it selects from `[targets]`. A consumer marks the source
`transitive = true` and binds it; the binding composes one offer beneath the target's path.

```toml
# the dependency's phora.toml
[sources.moira]
repo = "me/moira"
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

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `root` | path | repository root | serve own files and selected targets from this subdirectory |
| `include` | array of globs | everything except `phora.toml` and `phora.lock` | own files to publish |
| `exclude` | array of globs | `[]` | own files to withhold |
| `targets` | array of target keys | every offerable target under `root` | targets to offer; `[]` offers own files only |

- `default` exists without a declaration: own files and every offerable target. Declaring it
  overrides it. A binding without `offer` gets `default`; any other undeclared offer is an error that
  names the declared ones.
- A selected target lands at its path relative to `root`: `moira` sits at `rules/fas/moira` under
  `default` and at `moira` under `fas`.
- Every target path is excluded from the own files, selected or not.
- A target is offerable when its path is a relative subpath and every source it binds can be
  fetched or built by a consumer: no local `path`, no `deploy = "link"`, and no build except a
  [tool build](#tool-builds) that reads this repository's offer. Naming a target that is not
  offerable, or lies outside `root`, is an error.
- Offer `root` must be relative; absolute, `~` and `..` are rejected.
- Only sources bound by the chosen offer's targets are fetched.
- `phora.local.toml` cannot declare `[offers]`. A dependency's `[tools]` and top-level `[hooks]` are
  never read by a consumer.
- Composed bindings default to `collapse = false`. Hooks on offered targets run in the consumer
  only after [phora trust](#phora-trust).
- Nesting stops at depth 64.

On the consumer side, a transitive source sets only its pin: `root`, `include` and `exclude` are
rejected. Bindings on the same ref share one lock entry. The bound source may be a local checkout
with `deploy = "link"`; phora then reads its working tree, which needs no pin (see
[Local overlay](#local-overlay)).

```toml
[sources.toolkit]
repo = "me/toolkit"
transitive = true

[targets.toolkit]
path = "~/.config/toolkit"
sources.toolkit = { tag = "v1.2.0", take = ["skills/**"] }

[targets.fas-rules]
path = "~/.config/fas/rules"
sources.toolkit = { offer = "fas" }
```

`take` on a transitive binding is relative to the offer's output; each entry reaches the own files or
the offered target it falls under, and `**/` globs reach all of them.

See [GUIDE: transitive dependencies](GUIDE.md#transitive-dependencies).

### Local overlay

`phora.local.toml` has the same schema and overrides `phora.toml` for one machine. Keep it out of
version control. Sources it declares or overrides are locked in `phora.local.lock`.

| Table | Merge |
| --- | --- |
| top level, `[paths]`, `[defaults]`, `[vars]` | per key |
| `[hosts.<name>]` | per key |
| `[sources.<name>]` | per key; a new kind replaces the old one, and any ref key replaces all three |
| `[targets.<name>]` | `path` is required; `sources`, `layout` and `hooks` each replace the base value whole |
| `[hooks]` | replaces the base table whole |

Overriding a source with a local `path` and `deploy = "link"` drops the base ref. A link source has
no pin: a plain `sync` records the working tree's commit as `resolved = "link"`, and `--locked` and
`--frozen` leave that entry, or its absence, as it is. An entry written for a link source never pins
the same source once it deploys copies; its ref then resolves fresh.

```toml
[sources.loqui]
path = "~/dev/loqui"
deploy = "link"

[vars]
email = "me@work.example"
```

`phora add --local <path>` and `phora add --symlink <path>` write this file for you. See
[phora.local.example.toml](phora.local.example.toml) and [GUIDE: link mode](GUIDE.md#link-mode).

## Environment

| Variable | Effect |
| --- | --- |
| `XDG_CACHE_HOME` | cache root, when absolute; `[paths] cache` wins |
| `XDG_STATE_HOME` | state root, when absolute; `[paths] state` wins |
| `HOME` | expands `~` in paths |
| `PHORA_LOCK_TIMEOUT` | default for `--lock-timeout`, in seconds |
| `PHORA_NO_PROGRESS` | any non-empty value turns off live progress |
| `CI` | any non-empty value turns off live progress |
| `TERM=dumb` | turns off live progress |
| `GIT_TERMINAL_PROMPT` | when set, decides phora's own credential prompt; unset, the prompt is off without a terminal on stdin |
| `GCM_INTERACTIVE` | passed to credential helpers; without a terminal on stdin, phora sets `never` unless it is already set |

Live progress also needs stderr to be a terminal. Hooks receive the `PHORA_*` variables listed
under [hooks](#hooks).

## Files and state

| Path | Holds |
| --- | --- |
| `phora.toml` | configuration |
| `phora.local.toml` | machine-local overlay |
| `phora.lock` | commit per source and ref, plus hook approvals; commit it |
| `phora.local.lock` | pins for overlay sources |
| `<cache>/git/` | one bare mirror per remote, shared by all projects; safe to delete |
| `<cache>/content/` | each deployed file's bytes, reflinked into deployments; `phora cache prune` trims it |
| `<state>/projects/<project>/` | this project's registry, journal, `state.lock`, and `project.toml`, the project's recorded root |
| `<default state>/state-roots.toml` | every other state root a project uses, for [phora gc](#phora-gc) |
| `<state>/trash/` | state dirs being dropped; the next sync or `phora gc` deletes what a crash left |

| Root | Linux | macOS |
| --- | --- | --- |
| cache | `~/.cache/phora` | `~/Library/Caches/phora` |
| state | `~/.local/state/phora` | `~/Library/Application Support/phora` |

Precedence is `[paths]`, then `XDG_*`, then the platform default. A sync holds `state.lock` for
the whole run. A second command that needs it waits up to `--lock-timeout`, then exits 75.

## Exit status

| Code | Meaning |
| --- | --- |
| 0 | success |
| 1 | an error; a failed hook or deploy; `verify` found a mismatch or stripped hooks |
| 2 | invalid command line |
| 75 | another phora process held this project's state lock past `--lock-timeout`; retry |

## Troubleshooting

### What would a sync change?

Run `phora preview --files`. It works offline from the lock and the cache mirror.

### Why isn't this file deployed?

Run `phora explain <target> <source> <path>` to see which rule decided it. `phora check-match
--source <source> <path>` tests the source's `include` and `exclude` alone.

### Did something change a deployed file?

`phora verify` names each mismatch and exits 1. `phora list` shows the artifact as `modified`.

### Where did this file come from?

`phora where --artifact <path>` prints the source, commit, digest and targets.

### A sync stops at a file it didn't deploy

On a terminal, phora asks `[s]kip/[o]verwrite/[e]ject/[a]bort?`. Without one, it skips the file:

```console
$ phora sync
...
Targets
  ! configs → home  ~/.config  1 skipped
    ! editor  skipped, modified locally

Warnings
  ! skipping foreign content at ~/.config/editor; use --force to overwrite

✓ Synced 1 target · 1 skipped · 4ms
```

Use `phora sync --force` to overwrite, or `phora eject` to keep the file and stop managing it.

### A sync keeps something it should remove

The artifact changed locally since phora deployed it, so a removal keeps it and reports
`keeping <source>:<artifact> (<why>) at <path>: <what changed>` on every sync. `phora sync --force`
deletes the listed files; `phora eject` keeps them unmanaged. See [Removal](#removal).

### The registry doesn't match the disk

Run `phora rebuild-registry`. `phora list --orphans` shows records whose binding or target is gone,
and `phora sync --prune` deletes them.

### A sync warns about state dirs

``state dirs: 1 stranded; run `phora gc` to review`` means a project's state outlived its root, or
cannot be tied to one. `phora gc --dry-run` lists each dir with its reason and evidence; see
[phora gc](#phora-gc).

### A private fetch fails without a terminal

Without a terminal on stdin, credential prompts are off: phora's own, and Git Credential Manager's
through `GCM_INTERACTIVE=never`. A helper with no stored credential fails the fetch. Store one
from a terminal (run `phora sync` there once, or `git fetch` the repository), set
`credential.<url>.username` when the helper holds several accounts, or use an ssh source.
`GIT_TERMINAL_PROMPT=1` and `GCM_INTERACTIVE=auto` turn the prompts on when something can answer
them.

### Exit 75: another phora process is running

```console
$ phora sync
phora: waiting for another phora process (state.lock held)
error: lock error: another phora process is running for this project (state.lock held); gave up after 120s
```

The other process held the lock for longer than `--lock-timeout`, 120 seconds by default. Wait for
it, then retry, or raise the bound with `--lock-timeout` or `PHORA_LOCK_TIMEOUT`. On NFS, SMB or CIFS the lock is advisory and may not stop a
sync on another machine; phora prints a one-line warning when the state root is on one. If a shared
home directory is mounted on several machines, don't sync the same project from two of them at
once, or set `[paths] state` to machine-local storage.

See [GUIDE: when something looks wrong](GUIDE.md#when-something-looks-wrong).
