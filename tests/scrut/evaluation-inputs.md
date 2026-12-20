---
shell: tests/scrut/fixture
---

# Compare instructions against the same test cases

Compare two versions of an agent's review instructions using the same test
cases. The baseline asks for each defect's file and line; the candidate also
asks for steps to reproduce it. Phora prepares a directory for each version
and copies the same cases into both, ready for an evaluation runner.

The example Git URLs resolve to local repositories. All files and Phora state
stay in this walkthrough's temporary directory.

## Prepare the two versions

```scrut
$ INSTRUCTIONS="$PWD/src-instructions" && CASES="$PWD/src-cases" && mkdir -p "$INSTRUCTIONS" "$CASES/cases" && git init -q "$INSTRUCTIONS" && git init -q "$CASES" && git config --global url."$INSTRUCTIONS".insteadOf https://github.com/mock/instructions.git && git config --global url."$CASES".insteadOf https://github.com/mock/cases.git
```

```scrut
$ printf 'Report each defect with its file and line.\n' > "$INSTRUCTIONS/AGENTS.md" && git -C "$INSTRUCTIONS" add -A && git -C "$INSTRUCTIONS" commit -q -m baseline && git -C "$INSTRUCTIONS" tag baseline
```

```scrut
$ printf 'Report each defect with its file, line, and a reproducer.\n' > "$INSTRUCTIONS/AGENTS.md" && git -C "$INSTRUCTIONS" commit -q -am candidate && git -C "$INSTRUCTIONS" tag candidate
```

```scrut
$ printf '{"request":"GET /admin","role":"guest","expected_status":403}\n' > "$CASES/cases/auth.json" && git -C "$CASES" add -A && git -C "$CASES" commit -q -m 'evaluation cases' && git -C "$CASES" tag v1
```

```scrut
$ cat > phora.toml <<'EOF'
> version = 1
> [sources.instructions]
> git = "https://github.com/mock/instructions.git"
> tag = "baseline"
> include = ["AGENTS.md"]
> [sources.fixtures]
> git = "https://github.com/mock/cases.git"
> tag = "v1"
> include = ["cases"]
> [targets.baseline]
> path = "runs/baseline"
> layout = "flat"
> [targets.baseline.sources]
> baseline = { source = "instructions" }
> fixtures = {}
> [targets.candidate]
> path = "runs/candidate"
> layout = "flat"
> [targets.candidate.sources]
> candidate = { source = "instructions", tag = "candidate" }
> fixtures = {}
> EOF
```

```scrut
$ phora sync
✓ Synced 2 targets · 4 added · * (glob)
```

```scrut
$ cat runs/baseline/AGENTS.md runs/candidate/AGENTS.md
Report each defect with its file and line.
Report each defect with its file, line, and a reproducer.
```

```scrut
$ cat runs/baseline/cases/auth.json && cmp runs/baseline/cases/auth.json runs/candidate/cases/auth.json
{"request":"GET /admin","role":"guest","expected_status":403}
```

## Keep the chosen versions

Add unreleased changes to both source repositories, leaving their release tags
in place. A frozen sync keeps the lockfile and deployed inputs unchanged.

```scrut
$ cp phora.lock locked && cp -R runs before && printf 'Unreleased instructions.\n' > "$INSTRUCTIONS/AGENTS.md" && git -C "$INSTRUCTIONS" commit -q -am 'next instructions' && printf '{"expected_status":200}\n' > "$CASES/cases/auth.json" && git -C "$CASES" commit -q -am 'next cases'
```

```scrut
$ phora sync --frozen && cmp locked phora.lock && diff -r before runs && phora verify
✓ Up to date · 2 targets · 4 unchanged · * (glob)
all verified
```

## Detect a changed test case

Suppose the runner edits a case in the candidate's directory. `phora verify`
reports the mismatch. The baseline's copy still matches the original.

```scrut
$ printf '{"expected_status":200}' > runs/candidate/cases/auth.json
```

```scrut
$ phora verify 2>&1
fixtures/cases: auth.json (content mismatch)
[1]
```

```scrut
$ cmp before/baseline/cases/auth.json runs/baseline/cases/auth.json && echo baseline-unchanged
baseline-unchanged
```
