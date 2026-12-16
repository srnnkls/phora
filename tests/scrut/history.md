---
shell: tests/scrut/fixture
---

# History overlay

A history binding remains a content-verified copy deployment while exposing its
pinned Git history in the deployed directory.

The source is a git repository with one file; the target binds it with `history = true`.

```scrut
$ mkdir -p src-history target-home && echo '-- init' > src-history/history && git init -q src-history && git -C src-history add -A && git -C src-history commit -q -m fixture
```

```scrut
$ cat > phora.toml <<TOML
> version = 1
> 
> [sources.history]
> path = "$PWD/src-history"
> branch = "main"
> 
> [targets.home]
> path = "$PWD/target-home"
> layout = "flat"
> 
> [targets.home.sources.history]
> history = true
> TOML
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ history  local */src-history @ main  fetched * (glob)

Targets
  ✓ history → home  target-home  1 added
    + history

✓ Synced 1 target · 1 added · * (glob)
```

The deployed artifact is shown as history-enabled and clean.

```scrut
$ phora list 2>&1
home:
  history/history  history, ✓ clean
```

```scrut
$ phora verify 2>&1
all verified
```

Preview identifies the current history deployment.

```scrut
$ phora preview 2>&1
home -> */target-home (glob)
  history@9bf8c168 history -> */target-home/history (glob)
```
