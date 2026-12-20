---
shell: tests/scrut/fixture
---

# Phora Hooks

Deploying files is rarely the last step — a cache wants rebuilding, a daemon
wants reloading, an index wants refreshing. Hooks are where that work goes. A
target's `on_change` hook runs after a sync that changed that target, its
`pre_deploy` hook gates the target before anything is written to it, and the
global `pre_sync` and `post_sync` hooks bracket the run as a whole.

This suite walks that surface end to end: when each scope fires and in what
order against the deploy, the change set a hook is handed, what a failure does to
the run under each on-fail policy, how `--no-hooks` suppresses execution, and why
hook-shaped config inside a *synced source tree* is inert (INV-1).

Each scenario works in its own project directory beside the others, with a source
repository `src-proj` holding `editor/` and `lint/`. Hooks run in the project
directory and leave observable artifacts (a log file there), so their effect — and
ordering against deploy — is asserted directly. A hook line prints the command's
literal text (it is a format string, not a shell), so `$PHORA_TARGETS` and `$HOME`
stay byte-stable in the report.

## on_change fires once after a changing sync, files first

A target carries an `on_change` hook that appends the *deployed* `editor/init.lua`
to `hook.log`.

```scrut
$ mkdir -p s1/src-proj/editor/lua s1/src-proj/lint && cd s1 && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor", "lint"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> on_change = "cat target-home/editor/init.lua >> hook.log"
> TOML
```

The first sync deploys the included subtrees, then runs the hook once; its line
names the `on_change` scope and how long it ran.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  2 added
    + editor
    + lint

Hooks
  ✓ on_change   cat target-home/editor/init.lua >> hook.log * (glob)

✓ Synced 1 target · 2 added · * (glob)
```

The log holds the deployed file's contents — proof the file landed *before* the
hook read it.

```scrut
$ cat hook.log
-- init
```

`phora list` reflects the clean, in-sync artifacts.

```scrut
$ phora list 2>&1
home:
  dotfiles/editor  ✓ clean
  dotfiles/lint  ✓ clean
```

## A no-op sync runs no hook

Re-syncing with no upstream change deploys nothing new, so the hook does not fire.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  cached * (glob)

Targets
  ✓ dotfiles → home  target-home  up to date

✓ Up to date · 1 target · 2 unchanged · * (glob)
```

The log is unchanged.

```scrut
$ cat hook.log
-- init
```

## A hook is handed the change set

An `on_change` hook rarely wants to redo everything — it wants to know what
moved. phora hands it `$PHORA_CHANGED_NAMES`, the names of the artifacts this
sync touched, and `$PHORA_CHANGED`, the absolute paths they landed at, one per
line in both cases.

```scrut
$ mkdir -p ../s6/src-proj/editor ../s6/src-proj/lint && cd ../s6 && echo '-- init' > src-proj/editor/init.lua && echo '[rules]' > src-proj/lint/rules.toml && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor", "lint"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> on_change = "echo \"$PHORA_CHANGED_NAMES\" > names.log; echo \"$PHORA_CHANGED\" > paths.log"
> TOML
```

```scrut
$ phora sync >/dev/null 2>&1 && echo synced
synced
```

Both included artifacts changed on this first sync, so both are named.

```scrut
$ cat names.log
editor
lint
```

The paths are where the artifacts landed in the target, which the hook could
only be told after the deploy wrote them.

```scrut
$ [ "$(cat paths.log)" = "$(printf '%s\n%s' "$PWD/target-home/editor" "$PWD/target-home/lint")" ] && echo landed
landed
```

## A failed hook fails the sync, keeps files, and re-fires

A fresh project's `on_change` hook only succeeds once `allow` exists.

```scrut
$ mkdir -p ../s2/src-proj/editor && cd ../s2 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> on_change = "test -f allow && echo ran >> hook.log"
> TOML
```

The first sync deploys the files, the hook fails, and the sync exits non-zero with
the failure reported.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

Hooks
  ✗ on_change   test -f allow && echo ran >> hook.log  failed * (glob)

✗ 1 hook failed · everything else is synced
[1]
```

The files are deployed despite the failed hook.

```scrut
$ test -f target-home/editor/init.lua && echo deployed
deployed
```

The failure was *not* recorded, so fixing the cause and re-syncing re-fires the
hook even though no upstream content changed.

```scrut
$ touch allow && phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  cached * (glob)

Targets
  ✓ dotfiles → home  target-home  up to date

Hooks
  ✓ on_change   test -f allow && echo ran >> hook.log * (glob)

✓ Up to date · 1 target · 1 unchanged · * (glob)
```

```scrut
$ cat hook.log
ran
```

Now that the success is recorded, a further no-op sync does not re-fire.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  cached * (glob)

Targets
  ✓ dotfiles → home  target-home  up to date

✓ Up to date · 1 target · 1 unchanged · * (glob)
```

```scrut
$ cat hook.log
ran
```

## --no-hooks suppresses execution

A fresh project carries the same `on_change` hook as the first.

```scrut
$ mkdir -p ../s3/src-proj/editor/lua ../s3/src-proj/lint && cd ../s3 && echo '-- init' > src-proj/editor/init.lua && echo 'return {}' > src-proj/editor/lua/opts.lua && echo '[rules]' > src-proj/lint/rules.toml && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor", "lint"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> on_change = "cat target-home/editor/init.lua >> hook.log"
> TOML
```

A sync with `--no-hooks` deploys the files but runs no hook.

```scrut
$ phora sync --no-hooks 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  2 added
    + editor
    + lint

✓ Synced 1 target · 2 added · * (glob)
```

```scrut
$ test -f target-home/editor/init.lua && echo deployed
deployed
```

No log is written.

```scrut
$ test -e hook.log && echo fired || echo suppressed
suppressed
```

## INV-1 inertness and global post_sync

Hooks come only from your own config, never from a synced source tree — a
downloaded repo that happens to carry its own `phora.toml` is inert content, read
as files and never executed. Here the source tree carries a hook-shaped
`phora.toml` under `payload/`.

```scrut
$ mkdir -p ../s4/src-evil/payload ../s4/target-home && cd ../s4 && echo hi > src-evil/payload/data.txt && cat > src-evil/payload/phora.toml <<'TOML'
> version = 1
> [targets.x.hooks]
> on_change = "touch PWNED"
> TOML
```

```scrut
$ git init -q src-evil && git -C src-evil add -A && git -C src-evil commit -q -m fixture
```

The consumer config includes that subtree and declares only a global `post_sync`
hook (no target hooks).

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-evil"
> branch = "main"
> include = ["payload"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [hooks]
> post_sync = "echo post >> post.log"
> TOML
```

Syncing runs only the consumer's global `post_sync` hook.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-evil @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + payload

Hooks
  ✓ post_sync   echo post >> post.log * (glob)

✓ Synced 1 target · 1 added · * (glob)
```

The source tree's `phora.toml` lands as ordinary inert content.

```scrut
$ test -f target-home/payload/phora.toml && echo present
present
```

INV-1: the synced tree's hook never executed, neither in the project nor in the
deployed tree.

```scrut
$ test -e PWNED -o -e target-home/payload/PWNED && echo PWNED || echo inert
inert
```

`post_sync` ran once.

```scrut
$ cat post.log
post
```

A second sync changes no content, yet the global `post_sync` (default
`when = always`) runs again.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-evil @ main  cached * (glob)

Targets
  ✓ dotfiles → home  target-home  up to date

Hooks
  ✓ post_sync   echo post >> post.log * (glob)

✓ Up to date · 1 target · 1 unchanged · * (glob)
```

```scrut
$ cat post.log
post
post
```

## A failing pre_sync hook aborts the whole sync before any file deploys

A global `pre_sync` hook that exits non-zero must gate the entire sync: pre_sync
runs after fetch but before the deploy loop.

```scrut
$ mkdir -p ../p1/src-proj/editor && cd ../p1 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [hooks]
> pre_sync = "exit 1"
> TOML
```

The pre_sync failure is reported with its scope, the closing line says nothing was
deployed, and the sync exits non-zero.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Pre-sync hooks
  ✗ pre_sync    exit 1  failed * (glob)

✗ 1 hook failed · nothing was deployed
[1]
```

No file was deployed — the gate aborted before the deploy loop ran.

```scrut
$ test -e target-home/editor/init.lua && echo deployed || echo absent
absent
```

## A passing pre_sync runs before deploy and sees PHORA_TARGETS

A global `pre_sync` hook records its `PHORA_TARGETS` env, then the sync proceeds
to deploy.

```scrut
$ mkdir -p ../p2/src-proj/editor && cd ../p2 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [hooks]
> pre_sync = "echo \"$PHORA_TARGETS\" > pre.log"
> TOML
```

Its line names the hook's `pre_sync` scope and how long it ran.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Pre-sync hooks
  ✓ pre_sync    echo "$PHORA_TARGETS" > pre.log * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

The deploy ran after the passing gate.

```scrut
$ test -e target-home/editor/init.lua && echo deployed
deployed
```

`PHORA_TARGETS` listed the target that would deploy.

```scrut
$ cat pre.log
home
```

## --no-hooks suppresses pre_sync too

A fresh project carries the same `pre_sync` hook.

```scrut
$ mkdir -p ../p3/src-proj/editor && cd ../p3 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [hooks]
> pre_sync = "echo \"$PHORA_TARGETS\" > pre.log"
> TOML
```

`--no-hooks` deploys the files but runs no pre_sync hook, so no gate report
appears.

```scrut
$ phora sync --no-hooks 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

✓ Synced 1 target · 1 added · * (glob)
```

```scrut
$ test -e target-home/editor/init.lua && echo deployed
deployed
```

No log is written.

```scrut
$ test -e pre.log && echo fired || echo suppressed
suppressed
```

## Exec form runs shell-free with no $VAR expansion

A target's `on_change` is the shell-free argv form `{ cmd = [...] }`. The argv
carries a literal `$HOME` token, and the two entries are identical.

```scrut
$ mkdir -p ../s5/src-proj/editor && cd ../s5 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> on_change = [{ cmd = ["touch", "exec_ran_$HOME"] }, { cmd = ["touch", "exec_ran_$HOME"] }]
> TOML
```

The report names the hook with `cmd.join(" ")` as the command, and the two
identical entries dedupe to a single line.

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ dotfiles  local src-proj @ main  fetched * (glob)

Targets
  ✓ dotfiles → home  target-home  1 added
    + editor

Hooks
  ✓ on_change   touch exec_ran_$HOME * (glob)

✓ Synced 1 target · 1 added · * (glob)
```

No shell ran, so `touch` received the `$HOME` token verbatim and named the file
after it.

```scrut
$ test -e 'exec_ran_$HOME' && echo verbatim
verbatim
```

## A passing pre_deploy runs before its target's deploy and sees PHORA_TARGET(_PATH)

A target at an absolute path carries a `pre_deploy` hook that records
`PHORA_TARGET` and `PHORA_TARGET_PATH`, then probes whether the target file
already exists.

```scrut
$ mkdir -p ../d1/src-proj/editor && cd ../d1 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "$PWD/target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> pre_deploy = "echo \"\$PHORA_TARGET \$PHORA_TARGET_PATH\" > predeploy.log; test -e \"\$PHORA_TARGET_PATH/editor/init.lua\" && echo PRESENT-AT-HOOK >> predeploy.log || echo ABSENT-AT-HOOK >> predeploy.log"
> TOML
```

The report names the hook's `pre_deploy` scope.

```scrut
$ phora sync 2>&1 | grep -F 'pre_deploy'
  ✓ pre_deploy  echo "$PHORA_TARGET $PHORA_TARGET_PATH" > predeploy.log; * (glob)
```

`PHORA_TARGET` was the deploying target's name.

```scrut
$ head -1 predeploy.log | cut -d' ' -f1
home
```

`PHORA_TARGET_PATH` was that target's exact absolute deploy directory —
`$PWD/target-home`, not merely a path ending in `target-home`.

```scrut
$ [ "$(head -1 predeploy.log | cut -d' ' -f2)" = "$PWD/target-home" ] && echo path-exact
path-exact
```

The hook ran before the deploy — at hook time the target file did not yet exist.

```scrut
$ grep -qx ABSENT-AT-HOOK predeploy.log && echo before-deploy
before-deploy
```

After the passing gate, the deploy landed the file.

```scrut
$ test -e target-home/editor/init.lua && echo deployed
deployed
```

## Hooks of a relative target see its absolute deploy directory

A target at the relative path `target-home` carries a `pre_deploy` hook that
records `PHORA_TARGET_PATH` and an `on_change` hook that records `PHORA_CHANGED`.
The sync runs from the parent directory through `-C`, so the hooks run in the
project and the relative path resolves against it.

```scrut
$ mkdir -p ../d4/src-proj/editor && cd ../d4 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.home]
> path = "target-home"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.home.hooks]
> pre_deploy = "echo \"$PHORA_TARGET_PATH\" > predeploy.log"
> on_change = "echo \"$PHORA_CHANGED\" > changed.log"
> TOML
```

```scrut
$ (cd .. && phora -C d4 sync >/dev/null 2>&1) && test -e target-home/editor/init.lua && echo deployed
deployed
```

`PHORA_TARGET_PATH` named the project's `target-home`, absolute.

```scrut
$ [ "$(cat predeploy.log)" = "$PWD/target-home" ] && echo path-absolute
path-absolute
```

`PHORA_CHANGED` listed the deployed `editor` artifact under that same absolute
directory.

```scrut
$ [ "$(cat changed.log)" = "$PWD/target-home/editor" ] && echo changed-absolute
changed-absolute
```

## A failing pre_deploy with default on-fail aborts the whole sync

Two targets share one source, named so `aaa` deploys first and `zzz` second.
`zzz`'s `pre_deploy` exits non-zero under the default `abort`.

```scrut
$ mkdir -p ../d2/src-proj/editor && cd ../d2 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.aaa]
> path = "target-aaa"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.zzz]
> path = "target-zzz"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.zzz.hooks]
> pre_deploy = "exit 1"
> 
> [hooks]
> post_sync = "echo post >> post.log"
> TOML
```

Every target's `pre_deploy` gate runs before any target mutates, so the gate halts
the entire sync before the first deploy: the failure names its `pre_deploy` scope,
the closing line says nothing was deployed, and the sync exits non-zero.

```scrut
$ phora sync > sync.log 2>&1
[1]
```

```scrut
$ grep -E 'pre_deploy|^✗' sync.log
  ✗ pre_deploy  exit 1 * failed * (glob)
✗ 1 hook failed · nothing was deployed
```

The earlier target `aaa` never deployed — the gates run ahead of every deploy, so
an abort leaves the whole run unapplied.

```scrut
$ test -e target-aaa/editor/init.lua && echo first-present || echo first-absent
first-absent
```

The aborting target `zzz` deployed nothing — the gate fired before its deploy.

```scrut
$ test -e target-zzz/editor/init.lua && echo second-deployed || echo second-absent
second-absent
```

The global `post_sync` never ran — the abort halted before the post-deploy hook
phase.

```scrut
$ test -e post.log && echo post-ran || echo post-skipped
post-skipped
```

## A failing pre_deploy with on-fail skip skips only that target and continues

Same two targets, but `zzz` sets `pre_deploy_on_fail = "skip"`.

```scrut
$ mkdir -p ../d3/src-proj/editor && cd ../d3 && echo '-- init' > src-proj/editor/init.lua && git init -q src-proj && git -C src-proj add -A && git -C src-proj commit -q -m fixture
```

```scrut
$ cat > phora.toml <<'TOML'
> version = 1
> 
> [sources.dotfiles]
> path = "src-proj"
> branch = "main"
> include = ["editor"]
> 
> [targets.aaa]
> path = "target-aaa"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.zzz]
> path = "target-zzz"
> sources = ["dotfiles"]
> layout = "flat"
> 
> [targets.zzz.hooks]
> pre_deploy = "exit 1"
> pre_deploy_on_fail = "skip"
> 
> [hooks]
> post_sync = "echo post >> post.log"
> TOML
```

The failing gate skips only `zzz`'s deploy and continues, but the sync still exits
non-zero because a target was skipped.

```scrut
$ phora sync > sync.log 2>&1
[1]
```

The skip is reported with its scope, and the closing line says the rest synced.

```scrut
$ grep -E 'pre_deploy|^✗' sync.log
  ✗ pre_deploy  exit 1 * failed * (glob)
✗ 1 hook failed · everything else is synced
```

The other target `aaa` deployed normally.

```scrut
$ test -e target-aaa/editor/init.lua && echo other-present
other-present
```

The skipped target `zzz` deployed nothing.

```scrut
$ test -e target-zzz/editor/init.lua && echo skipped-deployed || echo skipped-absent
skipped-absent
```

The global `post_sync` still ran — skip continues the sync rather than aborting it.

```scrut
$ cat post.log
post
```

## A skipped target suppresses removals

A skipped pre_deploy target sets `had_failures`, which gates every removal
(`--prune` and upstream drops): none runs, so phora emits the skip notice.

```scrut
$ cd ../d3 && phora sync --prune 2>&1 | grep -F 'skipping removals'
  ! skipping removals because some artifacts failed to deploy
```
