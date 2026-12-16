---
shell: tests/scrut/fixture
---

# The suite's shell

Scrut runs each block of this document in the shell its frontmatter names,
`tests/scrut/fixture`. The shell clears the variables git exports to its hooks, so
a block run from a hook builds its repositories in its own directory, and gives the
document a home of its own, `$TMPDIR/env`, so no block reads or writes the user's.

```scrut
$ GIT_DIR=/nonexistent/.git GIT_WORK_TREE=/nonexistent "$TESTDIR/fixture" -c 'git init -q && git rev-parse --git-dir'
.git
```

```scrut
$ echo "$HOME"
*/env (glob)
```
