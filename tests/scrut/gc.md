---
shell: tests/scrut/fixture
---

# Phora State Garbage Collection

`phora gc` lists every state dir that is not live, with its class, reason, root,
the evidence behind the reason and the planned action, then applies the plan.
Drop-class dirs (`gone`, `empty`) go without confirmation; every other drop
needs `--eject` and a confirmation (`--yes` or a TTY answer). `gc` never deletes
a deployed file: the files a drop leaves behind are listed as `leaves`.

Every `gc` runs from scrut's per-document working directory, outside any
project. Project ids are 16 hex digits hashed from the project's path, so the
listings match them with a glob. Each section leaves exactly one dead state
dir, so every listing names one record.

## Setup

The source `src-dots` is a git repository with an `editor` subtree.

```scrut
$ mkdir -p src-dots/editor && echo '-- init' > src-dots/editor/init.lua && git init -q src-dots && git -C src-dots add -A && git -C src-dots commit -q -m fixture
```

A live project deploys the source's `editor` subtree inside its own root.

```scrut
$ mkdir live && cat > live/phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-dots"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "$PWD/live/out"
> sources = ["dotfiles"]
> layout = "flat"
> TOML
```

It syncs once. Its state dir is never listed below.

```scrut
$ (cd live && phora sync >/dev/null 2>&1) && ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
1
```

## A deleted root is planned for a drop

A project deploying only inside its own root syncs, then its root is deleted.

```scrut
$ mkdir gone && cat > gone/phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-dots"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "$PWD/gone/out"
> sources = ["dotfiles"]
> layout = "flat"
> TOML
```

```scrut
$ (cd gone && phora sync >/dev/null 2>&1) && rm -rf gone && ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
2
```

`--dry-run` prints the plan: the dir is `gone`, a Drop-class reason, and the
evidence proves the root deleted.

```scrut
$ phora gc --dry-run 2>&1
* gone (drop) root */gone (glob)
    root: deleted: absent, recorded on the state dir's mount, state-dir path unchanged, nearest ancestor on that mount, unencrypted, no symlinked component
    action: drop
```

A dry run changes nothing: both state dirs remain.

```scrut
$ ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
2
```

## Plain gc drops it without confirmation

Without `--eject` or `--yes`, `gc` applies the Drop-class drop, prunes the
content store and reports the outcome.

```scrut
$ phora gc 2>&1
* gone (drop) root */gone (glob)
    root: deleted: absent, recorded on the state dir's mount, state-dir path unchanged, nearest ancestor on that mount, unencrypted, no symlinked component
    action: drop
phora: pruned 0 content-store object(s), 0 bytes
[0-9a-f]{16}: dropped (regex)
```

Only the live project's state dir remains.

```scrut
$ ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
1
```

## A deleted root with a file outside it is stranded

A project deploying outside its root syncs, then its root is deleted.

```scrut
$ mkdir stranded && cat > stranded/phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-dots"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "$PWD/outside"
> sources = ["dotfiles"]
> layout = "flat"
> TOML
```

Its deployed file outside the root still exists.

```scrut
$ (cd stranded && phora sync >/dev/null 2>&1) && rm -rf stranded && cat outside/editor/init.lua
-- init
```

`--json` prints the plan as one NDJSON record per dir: a `stranded` Release-class
dir, whose evidence lists the present outside destination, planned for a report
only, with that destination left behind and no outcome on a dry run.

```scrut
$ phora gc --dry-run --json 2>&1
{"action":{"eject":[],"keep_linked":[],"kind":"report"},"class":"release","evidence":{"pending_journal_entries":0,"present_outside":["*/outside/editor"],"releasable_links":[],"root":"deleted: absent, recorded on the state dir's mount, state-dir path unchanged, nearest ancestor on that mount, unencrypted, no symlinked component","unresolvable_records":[]},"id":"*","leftovers":["*/outside/editor"],"outcome":null,"root":"*/stranded","state_dir":"*/env/.local/state/phora/projects/*","status":"stranded","type":"gc"} (glob)
```

Plain `gc` keeps a stranded dir and names the command that drops it.

```scrut
$ phora gc 2>&1
* stranded (release) root */stranded (glob)
    root: deleted: absent, recorded on the state dir's mount, state-dir path unchanged, nearest ancestor on that mount, unencrypted, no symlinked component
    present_outside: */outside/editor (glob)
    pending_journal_entries: 0
    action: keep; `phora gc --eject` drops it
    leaves: */outside/editor (glob)
phora: pruned 0 content-store object(s), 0 bytes
```

## Eject needs a confirmation

`--eject` without a TTY and without `--yes` plans the drop but applies nothing:
the dir is reported as pending.

```scrut
$ phora gc --eject </dev/null 2>&1
* stranded (release) root */stranded (glob)
    root: deleted: absent, recorded on the state dir's mount, state-dir path unchanged, nearest ancestor on that mount, unencrypted, no symlinked component
    present_outside: */outside/editor (glob)
    pending_journal_entries: 0
    action: eject the history worktrees, then drop
    leaves: */outside/editor (glob)
phora: pruned 0 content-store object(s), 0 bytes
*: pending; confirm with `phora gc --eject --yes` (glob)
```

```scrut
$ ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
2
```

`--eject --yes` confirms: the stranded dir is dropped.

```scrut
$ phora gc --eject --yes 2>&1
* stranded (release) root */stranded (glob)
    root: deleted: absent, recorded on the state dir's mount, state-dir path unchanged, nearest ancestor on that mount, unencrypted, no symlinked component
    present_outside: */outside/editor (glob)
    pending_journal_entries: 0
    action: eject the history worktrees, then drop
    leaves: */outside/editor (glob)
phora: pruned 0 content-store object(s), 0 bytes
[0-9a-f]{16}: dropped (regex)
```

The state dir is gone, and the file it left behind is untouched.

```scrut
$ ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
1
```

```scrut
$ cat outside/editor/init.lua
-- init
```

## A root without phora.toml is retired

A synced project whose `phora.toml` is removed keeps its root.

```scrut
$ mkdir retired && cat > retired/phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "$PWD/src-dots"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "$PWD/retired/out"
> sources = ["dotfiles"]
> layout = "flat"
> TOML
```

```scrut
$ (cd retired && phora sync >/dev/null 2>&1) && mv retired/phora.toml retired.toml
```

Plain `gc` lists it as `retired`, keeps it, and notes that it may be a live
project on a branch without `phora.toml`.

```scrut
$ phora gc 2>&1
* retired (release) root */retired (glob)
    root: present
    manifest: phora.toml absent
    action: keep; `phora gc --eject` drops it
    leaves: */retired/out/editor (glob)
note: a retired dir may be a live project on a branch without phora.toml
phora: pruned 0 content-store object(s), 0 bytes
```

`--eject --yes --json` drops it and records the outcome; the note goes to
stderr, the record to stdout.

```scrut
$ phora gc --eject --yes --json 2>/dev/null
{"action":{"eject":[],"keep_linked":[],"kind":"eject"},"class":"release","evidence":{"manifest":"phora.toml absent","root":"present"},"id":"*","leftovers":["*/retired/out/editor"],"outcome":"dropped","root":"*/retired","state_dir":"*/env/.local/state/phora/projects/*","status":"retired","type":"gc"} (glob)
```

The deployed file inside the retired root stays.

```scrut
$ ls "$XDG_STATE_HOME/phora/projects" | wc -l | tr -d ' '
1
```

```scrut
$ cat retired/out/editor/init.lua
-- init
```
