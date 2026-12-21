---
shell: tests/scrut/fixture
---

# Share a skill across customer deployments

A consultancy maintains one support skill and separate documents for each
customer's terminology and escalation procedure. Each deployment receives the
shared skill and its own customer's documents. Both deployments read from the
same source repository, so anyone with access to that source can read both
customers' files.

The example Git URL resolves to a local repository. All files and Phora state
stay in this walkthrough's temporary directory.

## Prepare the customer deployments

```scrut
$ BUNDLES="$PWD/src-bundles" && mkdir -p "$BUNDLES/skills/support" "$BUNDLES/customers/acme" "$BUNDLES/customers/birch" && printf 'Read the customer procedure before replying.\n' > "$BUNDLES/skills/support/SKILL.md" && printf 'Acme calls customers members.\n' > "$BUNDLES/customers/acme/terminology.md" && printf 'Escalate outages to Acme operations.\n' > "$BUNDLES/customers/acme/procedure.md" && printf 'Birch calls customers subscribers.\n' > "$BUNDLES/customers/birch/terminology.md" && printf 'Escalate outages to Birch support.\n' > "$BUNDLES/customers/birch/procedure.md" && git init -q "$BUNDLES" && git -C "$BUNDLES" add -A && git -C "$BUNDLES" commit -q -m 'customer bundles' && git config --global url."$BUNDLES".insteadOf https://github.com/mock/bundles.git
```

```scrut
$ cat > phora.toml <<'EOF'
> version = 1
> [sources.bundles]
> git = "https://github.com/mock/bundles.git"
> branch = "main"
> include = ["skills", "customers"]
> [targets.acme]
> path = "acme"
> layout = "flat"
> [targets.acme.sources.bundles]
> take = [{ "skills/support/" = ".agents/skills/support" }, { "customers/acme/" = "context" }]
> [targets.birch]
> path = "birch"
> layout = "flat"
> [targets.birch.sources.bundles]
> take = [{ "skills/support/" = ".agents/skills/support" }, { "customers/birch/" = "context" }]
> EOF
```

```scrut
$ phora sync
✓ Synced 2 targets · 6 added · * (glob)
```

```scrut
$ cat acme/context/terminology.md acme/context/procedure.md birch/context/terminology.md birch/context/procedure.md
Acme calls customers members.
Escalate outages to Acme operations.
Birch calls customers subscribers.
Escalate outages to Birch support.
```

```scrut
$ find acme birch -type f | LC_ALL=C sort
acme/.agents/skills/support/SKILL.md
acme/context/procedure.md
acme/context/terminology.md
birch/.agents/skills/support/SKILL.md
birch/context/procedure.md
birch/context/terminology.md
```

```scrut
$ cat acme/.agents/skills/support/SKILL.md && cmp acme/.agents/skills/support/SKILL.md birch/.agents/skills/support/SKILL.md
Read the customer procedure before replying.
```

## Update the shared skill

Add an instruction to cite the incident identifier, then update both
deployments. Each receives the revised skill; its customer documents stay
unchanged.

```scrut
$ cp -R acme/context acme-before && cp -R birch/context birch-before && printf 'Read the customer procedure and cite the incident identifier before replying.\n' > "$BUNDLES/skills/support/SKILL.md" && git -C "$BUNDLES" commit -q -am 'support update'
```

```scrut
$ phora update > update.log 2>&1 && cat acme/.agents/skills/support/SKILL.md && cmp acme/.agents/skills/support/SKILL.md birch/.agents/skills/support/SKILL.md && diff -r acme-before acme/context && diff -r birch-before birch/context
Read the customer procedure and cite the incident identifier before replying.
```

```scrut
$ find acme birch -type f | LC_ALL=C sort
acme/.agents/skills/support/SKILL.md
acme/context/procedure.md
acme/context/terminology.md
birch/.agents/skills/support/SKILL.md
birch/context/procedure.md
birch/context/terminology.md
```

```scrut
$ phora verify
all verified
```
