---
shell: tests/scrut/fixture
---

# Collect an agent's knowledge from two teams

An agent working on the billing service needs the platform team's API
documentation and examples, plus the operations team's incident runbook. Phora
takes the relevant files from each repository, places them in one directory
and combines the documentation and runbook with a hook.

The example Git URLs resolve to local repositories. All files and Phora state
stay in this walkthrough's temporary directory.

## Collect the files

```scrut
$ PLATFORM="$PWD/src-platform" && OPS="$PWD/src-ops" && mkdir -p "$PLATFORM/docs/billing/examples" "$OPS/runbooks/billing" && git init -q "$PLATFORM" && git init -q "$OPS" && git config --global url."$PLATFORM".insteadOf https://github.com/mock/platform.git && git config --global url."$OPS".insteadOf https://github.com/mock/ops.git
```

The platform release contains an unfinished internal document next to the API
documentation.

```scrut
$ printf '# Billing API\n' > "$PLATFORM/docs/billing/api.md" && printf 'curl -X POST /charges\n' > "$PLATFORM/docs/billing/examples/charge.sh" && printf 'draft\n' > "$PLATFORM/docs/billing/internal.md" && git -C "$PLATFORM" add -A && git -C "$PLATFORM" commit -q -m 'billing docs' && git -C "$PLATFORM" tag v2.3.0
```

```scrut
$ printf 'Page the billing on-call.\n' > "$OPS/runbooks/billing/incident.md" && git -C "$OPS" add -A && git -C "$OPS" commit -q -m 'billing runbook'
```

```scrut
$ cat > phora.toml <<'EOF'
> version = 1
> [sources.api]
> git = "https://github.com/mock/platform.git"
> tag = "v2.3.0"
> root = "docs/billing"
> [sources.operations]
> git = "https://github.com/mock/ops.git"
> branch = "main"
> root = "runbooks/billing"
> [targets.knowledge]
> path = "resources/knowledge"
> [targets.knowledge.sources]
> api = { take = ["api.md", "examples/**"] }
> operations = { take = [{ "incident.md" = "runbook.md" }] }
> [targets.knowledge.hooks]
> on_change = "cat resources/knowledge/api.md resources/knowledge/runbook.md > resources/knowledge.txt"
> EOF
```

```scrut
$ phora sync 2>&1
phora sync  * (glob)

Sources
  ✓ * git https://github.com/mock/* (glob)
  ✓ * git https://github.com/mock/* (glob)

Targets
  ✓ api → knowledge         resources/knowledge  2 added
    + api.md
    + examples
  ✓ operations → knowledge  resources/knowledge  1 added
    + runbook.md

Hooks
  ✓ on_change   cat resources/knowledge/api.md resources/knowledge/runbook.md > resources/knowledge.txt * (glob)

✓ Synced 1 target · 3 added · * (glob)
```

The directory holds the selected documentation, the examples and the renamed
runbook. The internal document stays behind.

```scrut
$ find resources | sort
resources
resources/knowledge
resources/knowledge.txt
resources/knowledge/api.md
resources/knowledge/examples
resources/knowledge/examples/charge.sh
resources/knowledge/runbook.md
```

```scrut
$ cat resources/knowledge.txt
# Billing API
Page the billing on-call.
```

## Adopt a newer runbook

The operations team extends the runbook. Updating that source redeploys the
runbook, the hook rebuilds the combined file, and phora reports the pin it
moved. The API documentation stays at its tag.

```scrut
$ printf 'Page the billing on-call, then open an incident channel.\n' > "$OPS/runbooks/billing/incident.md" && git -C "$OPS" commit -q -am 'escalation step'
```

```scrut
$ phora update operations 2>&1
phora update  * (glob)

Sources
  ✓ * git https://github.com/mock/* (glob)
  ✓ * git https://github.com/mock/* (glob)

Targets
  ✓ operations → knowledge  resources/knowledge  1 updated
    ~ runbook.md
  ✓ api → knowledge         resources/knowledge  up to date

Hooks
  ✓ on_change   cat resources/knowledge/api.md resources/knowledge/runbook.md > resources/knowledge.txt * (glob)

✓ Synced 1 target · 1 updated · 2 unchanged · * (glob)
phora: updated operations: main (ad82e03d) → main (6c9fc8c2)
```

```scrut
$ cat resources/knowledge.txt && phora verify
# Billing API
Page the billing on-call, then open an incident channel.
all verified
```
