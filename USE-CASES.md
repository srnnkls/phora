# phora, by use case

Pick the situation closest to yours; the sections don't depend on each other.
Every flag and key is in the [reference](REFERENCE.md), and the model behind
them is in the [guide](GUIDE.md).

`larkspur-labs` and `mira-sato` are fictional repository owners used in the
examples. Replace their repository names and refs with your own. The linked
[Scrut walkthroughs](tests/scrut/) create local repositories and run without
accessing those URLs.

## Contents

- [Reference repositories for agents](#reference-repositories-for-agents)
- [Dotfiles](#dotfiles)
- [Shared configuration across repositories](#shared-configuration-across-repositories)
- [Pinned agent skills across projects](#pinned-agent-skills-across-projects)
- [Disposable agent workspaces](#disposable-agent-workspaces)
- [Customer-specific agent bundles](#customer-specific-agent-bundles)
- [Controlled inputs for agent evaluations](#controlled-inputs-for-agent-evaluations)
- [Maintained knowledge collections](#maintained-knowledge-collections)
- [Release assets, without curl | tar](#release-assets-without-curl--tar)
- [Vendoring a subtree from a larger repo](#vendoring-a-subtree-from-a-larger-repo)
- [Generating per-agent skills from one canonical set](#generating-per-agent-skills-from-one-canonical-set)
- [Smaller situations](#smaller-situations)
- [Where to look next](#where-to-look-next)

## Reference repositories for agents

Agents answer better when they can read the code you depend on, so repositories
get cloned into a `resources/` directory in project after project. Each clone
sits at whatever commit it was cloned at, carries its full history, and collects
build output, and the same repository ends up cloned twice. phora keeps one
content-addressed store per machine and gives each project a pinned
slice of it.

```toml
[sources.duckdb]
repo = "duckdb/duckdb"
tag = "v1.3.2"
include = ["/README.md", "src/include/"]

[sources.axum]
repo = "tokio-rs/axum"
tag = "axum-v0.8.4"

[targets.resources]
path = "resources"
layout = "by-source"
sources.duckdb = {}
sources.axum = { history = true }
```

```
$ phora list
resources:
  axum/axum  history, ✓ clean
  duckdb/README.md  ✓ clean
  duckdb/src  ✓ clean
```

`resources/duckdb` holds the README and the public headers at `v1.3.2`, and
nothing else. The store fetched that one commit without history, and file
contents only for what you selected: its duckdb mirror takes 1.7 MB, where a
full clone takes hundreds of megabytes. `resources/axum` is a whole checkout
with its history, so `git log` and `git blame` work inside it.
The history lives in the store, and the checkout's `.git` file points there.

Put the same `phora.toml` in a second project and its sync deploys from the
same store. Each project deploys its own 11 MB of files, and the one cache
holding both mirrors, axum's full history included, stays at 9.7 MB.

Each project moves on its own schedule: `phora update axum` advances only the
project you run it in. `phora verify` flags any edit, so a reference can't
quietly turn into a scratch area.

Add `resources/` to the project's `.gitignore`, or git treats `resources/axum`
as an embedded repository. A history checkout is not a workspace: `phora verify`
flags an edit, a plain sync keeps it as a local change, and `phora sync --force`
puts the checkout back at the pin. A history binding takes the whole repository and rejects
`take`, `collapse` and `template`. See
[History overlay](GUIDE.md#history-overlay) and
[Under the hood](GUIDE.md#under-the-hood).

The store saves fetching and history; each project still gets its own copy of
the files it deploys, and on a copy-on-write filesystem those copies share
blocks. To work on a dependency, `phora eject` the history
checkout into a standalone clone.

## Dotfiles

You keep one directory per tool in a dotfiles repository, and every machine
should get the same pinned version under `~/.config`. When a deployed file
drifts from what you committed, you want to hear about it.

```
dotfiles/
  nvim/        # → ~/.config/nvim
  helix/       # → ~/.config/helix
  zsh/         # → ~/.config/zsh
  git/         # → ~/.config/git
```

All four destinations share a parent, so one target covers them:

```toml
[sources.dotfiles]
repo = "mira-sato/dotfiles"     # owner/repo on GitHub
branch = "main"
include = ["nvim", "helix", "zsh", "git"]

[targets.config]
path = "~/.config"
sources = ["dotfiles"]
```

`phora sync` copies the four directories into `~/.config` and pins the commit
in `phora.lock`. The repo's loose root files, like its `README.md`, stay behind.
`phora list` shows one artifact per directory:

```
config:
  dotfiles/git  ✓ clean
  dotfiles/helix  ✓ clean
  dotfiles/nvim  ✓ clean
  dotfiles/zsh  ✓ clean
```

A destination outside the shared parent gets its own source with a `root`, and
the subtree's contents land directly at the target path:

```toml
[sources.nvim]
repo = "mira-sato/dotfiles"
branch = "main"
root = "nvim"

[targets.nvim]
path = "~/.config/nvim"
sources = ["nvim"]
```

Upstream changes arrive when you run `phora update`. A plain `sync` keeps the
locked commit.

### Different tools on each machine

The laptop wants nvim and git; the build box only needs zsh. Declare the source
in `phora.toml` and let each machine's `phora.local.toml` own the target and
`take` its tools:

```toml
# phora.toml
[sources.dotfiles]
repo = "mira-sato/dotfiles"
branch = "main"
```

```toml
# phora.local.toml on the build box
[targets.config]
path = "~/.config"
sources.dotfiles = { take = ["zsh/**"] }
```

Adding a tool to one machine is one `take` entry. A directory taken whole still
collapses to one artifact.

### When a file drifts

`phora verify` re-hashes every deployed file and exits non-zero on a mismatch:

```
$ phora verify
dotfiles/nvim: init.lua (content mismatch)
```

You have three ways out. Port the edit back to the repo and run `phora update`.
Run `phora sync --force` to put back the locked version. Or `phora eject` the
artifact and manage it by hand from then on.

A plain `sync` makes you choose. On a terminal it asks
`[s]kip/[o]verwrite/[e]ject/[a]bort?` for each modified artifact. Without a
terminal, in a script or CI, it skips the artifact and names the files in the
sync report:

```
Targets
  ! dotfiles → config  ~/.config  1 skipped
    ! nvim  skipped, modified locally

Warnings
  ! skipping locally modified dotfiles:nvim
    init.lua
    use --force to overwrite
```

### Per-machine values

A file whose name ends in `.tmpl` is rendered with your `[vars]` and deployed
without the suffix, so `git/config.tmpl` becomes `~/.config/git/config`. Set the
shared value in `phora.toml` and override it in `phora.local.toml`, which stays
out of version control:

```toml
# phora.toml
[vars]
git_email = "mira@sato.example"
```

```toml
# phora.local.toml
[vars]
git_email = "mira@larkspur.example"
```

Changing a variable re-renders on the next sync without moving the pin. A
template that uses an undefined variable fails that artifact. See
[Templating](GUIDE.md#templating).

The same overlay can re-point a source or narrow an `include` on one machine,
so the dotfiles repo never needs a `work` branch.

### Post-install steps

A target hook runs after the files land:

```toml
[targets.config.hooks]
on_change = "fc-cache -f"
```

`on_change` runs once per sync, and only when that target's content changed. If
it exits non-zero, the sync fails, the files stay, and the hook runs again next
time. For a check that must pass before anything is written, use `pre_deploy`.
See [Hooks](GUIDE.md#hooks).

### Editing live

While you tune a config, change-sync-check gets slow. Point the source at your
checkout and deploy it by link:

```toml
# phora.local.toml
[sources.dotfiles]
path = "~/dev/dotfiles"
deploy = "link"
```

Each artifact becomes a symlink into `~/dev/dotfiles`, so edits show up without
a sync. `phora list` labels them `linked`, and `verify` skips them. phora warns
that the absolute path isn't portable across machines, so the block belongs in
the local overlay. `phora add --symlink ~/dev/dotfiles` writes it for you. Delete the block and the next sync puts verified copies back. See
[Link mode](GUIDE.md#link-mode).

Under link, a directory taken whole becomes one directory symlink. A tool that
writes backups or state into its own config directory then writes into your
checkout. `collapse = false` links each file instead, so the directory stays
real and those writes stay out of the repo:

```toml
# phora.local.toml
[targets.config]
path = "~/.config"
sources.dotfiles = { take = ["karabiner/**", "zsh/**"], collapse = false }
```

A file you add to the repo then needs one sync to appear. See
[Collapse](GUIDE.md#collapse).

If the repo commits symlinks, for example `.zprofile` pointing at `.zshrc`, set
`allow_symlinks = true` on the source. Otherwise that artifact fails to deploy
and phora names the file.

phora has no secret storage, no encryption, and no machine facts; a template
sees only the `[vars]` you write. If you need those, [dotter](https://github.com/SuperCuber/dotter)
or [chezmoi](https://www.chezmoi.io) fits better. Coming from dotter, its
`recurse = false`, which links a whole directory, corresponds to phora's
`collapse = true`. dotter's default, `recurse = true`, links each file.

## Shared configuration across repositories

A dozen repositories carry diverging copies of the same lint and editor
settings. You want one canonical copy, pinned per repository, with upgrades you
can review.

```
configs/
  lint/        # ruff.toml, eslint.config.mjs, …
  ci/          # reusable workflow fragments
  editor/      # editorconfig and friends
```

Each consuming repo declares what it takes:

```toml
[sources.configs]
repo = "larkspur-labs/configs"
tag = "v7"
include = ["lint", "editor"]

[targets.configs]
path = "etc"
sources = ["configs"]
```

You get `etc/lint` and `etc/editor`; `ci` stays behind. Point your tools at
those paths. Files that must sit at the repo root or under `.github/workflows`
need their own targets, and renames where the names differ.

Each repo has its own lock, so `v8` rolls out one repository at a time: set
`tag = "v8"`, run `phora sync && git diff`, then commit. State is keyed by
project directory, so two checkouts of the same repo on one machine track their
deployments separately. In CI, `phora verify` fails the build when someone
hand-edits a deployed file.

### Two versions side by side

Before you move to stricter rules, deploy both and compare. Bindings are keyed
by identity, and each can pin its own ref:

```toml
[sources.configs]
repo = "larkspur-labs/configs"
tag = "v7"
include = ["lint"]

[targets.configs]
path = "etc"
layout = "by-source"

[targets.configs.sources]
current = { source = "configs" }              # the source's v7
next    = { source = "configs", tag = "v8" }
```

`phora preview` shows where each lands:

```
configs -> etc
  current@648f923b lint/ -> etc/current/lint
  next@439ad9ff lint/ -> etc/next/lint
```

`diff -r etc/current etc/next` shows what changes. When `v8` holds up, move the
source's tag forward, go back to a single binding, and run `phora sync --prune`
to remove what the config no longer names. See [Bindings](GUIDE.md#bindings).

### When upstream removes something

If a directory you take disappears upstream, for example when you move the tag
to `v9`, the sync follows the move and deletes it:

```
Targets
  ✓ configs → configs  etc  1 updated · 1 removed
    - editor  removed upstream
    ~ lint

Warnings
  ! configs moved for target configs: v8 (439ad9ff) → v9 (d63d7cd5)
```

Eject it first if you want to keep it. A removal deletes only files that still
match what phora deployed. A copy someone edited locally is kept and reported as
a conflict on every sync until you `--force` its removal or eject it:

```
Warnings
  ! keeping configs:editor (removed upstream) at etc/editor: it was modified locally
    .editorconfig
    use --force to delete it, or `phora eject` to keep it unmanaged
```

phora can't merge a shared base with per-repo overrides. A repo that needs to
differ takes a separate artifact, renders the difference from a `.tmpl`, or
ejects the file.

### Standards owned by different teams

Your platform team maintains a review workflow, and your security team maintains
a release checklist. Each keeps its files in its own repository. A service can
bring both into its agent's skills directory:

```toml
[sources.platform]
repo = "larkspur-labs/platform-practices"
tag = "v4"
root = "skills"

[sources.security]
repo = "larkspur-labs/security-practices"
tag = "v2"
root = "skills"

[targets.skills]
path = ".agents/skills"
sources.platform = { take = ["review/**"] }
sources.security = { take = ["release-checklist/**"] }
```

The service chooses which skills and versions to use; each team continues to
maintain its own files. To adopt a new security release, change the security
source's tag and run `phora update security`. Review the configuration, lockfile
and deployed files together. Other services stay on their chosen versions.

If several services need the same combination, publish it as a
[transitive package](GUIDE.md#transitive-dependencies) that declares those
dependencies once.

## Pinned agent skills across projects

Claude Code skills accumulate, and each project ends up with its own
copy-pasted fork. You want every project and machine to get a chosen set at a
known version.

Keep the skills in one repository, one directory each:

```
skills/
  scope/
  implement/
  review/
  test/
```

In each consuming project:

```toml
[sources.skills]
repo = "mira-sato/skills"
tag = "v3"               # or branch = "main" to track
root = "skills"

[targets.skills]
path = ".claude/skills"
sources = ["skills"]
```

```
$ phora list
skills:
  skills/implement  ✓ clean
  skills/review  ✓ clean
  skills/scope  ✓ clean
  skills/test  ✓ clean
```

Commit `phora.toml` and `phora.lock`. Everyone who clones the project and runs
`phora sync` gets the same skills at the same commit, and each project moves to
a new version with `phora update` when it's ready.

### A subset per project

A binding's `take` narrows what one target gets, without touching the source or
other consumers:

```toml
[targets.skills]
path = ".claude/skills"

[targets.skills.sources]
skills = { take = ["scope/**", "review/**"] }
```

A typo in a literal path fails with a suggestion:

```
error: sync error: selection: reveiw/SKILL.md — not present in the offer; `take` may not widen the offer
matched against: the offer set
did you mean: review/SKILL.md, test/SKILL.md
remedy: name a leaf the source offers, or add it to the source's include
to debug: phora explain <target> <source> <path>
```

A glob that matches nothing shows up as a warning in `phora preview`. See
[take](REFERENCE.md#take).

### Several bundles in one directory

Team skills and your own can share `.claude/skills` under a `by-source` layout,
each in a directory named after its binding:

```toml
[targets.skills]
path = ".claude/skills"
sources = ["team-skills", "my-skills"]
layout = "by-source"
```

```
skills:
  my-skills/implement  ✓ clean
  my-skills/review  ✓ clean
  my-skills/scope  ✓ clean
  my-skills/test  ✓ clean
  team-skills/deploy-checklist  ✓ clean
```

### Writing a skill

While you work on a skill, link the source to your checkout in
`phora.local.toml`. The `root` from `phora.toml` still applies:

```toml
[sources.skills]
path = "~/dev/skills"
deploy = "link"
```

Edits appear in the consuming project right away. Remove the block and the next
sync restores the pinned copy.

The same shape fits subagent definitions in `.claude/agents`, shared
`CLAUDE.md` fragments, prompt libraries, and MCP server configs: one source per
bundle, one target per destination.

phora treats skill files as bytes. It doesn't check frontmatter or look for a
`SKILL.md`, and `verify` can't tell you whether an agent loads the files.

## Disposable agent workspaces

Each agent task starts in a fresh checkout. Before it can work, it needs a
review skill, the team's instructions and an API reference. Store that setup
in the project's configuration and lockfile, and each new workspace can receive
the same versions—even after the team's repository has changed.

Suppose the team's repository contains:

```text
skills/review/SKILL.md
skills/deploy/SKILL.md
policy/AGENTS.md
references/api.md
```

The project selects the review skill and its supporting files, then maps them
into the workspace:

```toml
[sources.team]
repo = "larkspur-labs/agent-workspace"
branch = "main"
include = ["skills", "policy", "references"]

[targets.workspace]
path = "workspace"
sources.team = { take = [
  { "skills/review/" = ".agents/skills/review" },
  { "policy/AGENTS.md" = "AGENTS.md" },
  { "references/api.md" = "reference/api.md" },
] }
```

Run `phora sync` to create the workspace, then commit `phora.toml` and
`phora.lock`. The result is:

```text
workspace/
  AGENTS.md
  .agents/skills/review/SKILL.md
  reference/api.md
```

Only the review skill is selected. In a fresh checkout, `phora sync --locked`
fetches and deploys the versions recorded in the lockfile, and fails if the
lockfile doesn't pin a source. When those versions are already cached,
`phora sync --frozen` recreates the workspace without fetching anything.

If an agent edits the deployed `AGENTS.md`, `phora verify` reports the change.
Run `phora sync --force` to restore the locked version. To adopt newer files
from the team's repository, run `phora update team` in that project. Other
checkouts keep their existing versions.

Save the configuration and lockfile with the task's results so you can identify
the files it received.

The [workspace walkthrough](tests/scrut/agent-workspaces.md) creates two
workspaces, changes the source repository, restores an edited policy and
updates just one workspace.

## Customer-specific agent bundles

A support agent serves two customers. Both use the same escalation skill;
each has its own terminology and procedures. Keep the shared skill and the
customer documents together:

```text
skills/support/SKILL.md
customers/acme/terminology.md
customers/acme/procedure.md
customers/birch/terminology.md
customers/birch/procedure.md
```

Give each customer a target that selects the shared skill and that customer's
documents:

```toml
[sources.bundles]
repo = "larkspur-labs/support-bundles"
branch = "main"
include = ["skills", "customers"]

[targets.acme]
path = "acme"
sources.bundles = { take = [
  { "skills/support/" = ".agents/skills/support" },
  { "customers/acme/" = "context" },
] }

[targets.birch]
path = "birch"
sources.bundles = { take = [
  { "skills/support/" = ".agents/skills/support" },
  { "customers/birch/" = "context" },
] }
```

After `phora sync`, both directories contain the support skill. Acme's
`context/` contains Acme's terminology and procedure; Birch's contains Birch's.
The agent can use the same file paths in either deployment.

When the shared skill changes, run `phora update bundles` to update both
deployments. Each target continues to receive only its selected customer
documents. For separate release schedules, give each deployment its own project
and lockfile, or use [binding refs](#two-versions-side-by-side).

Both targets read from the same repository and cache. If access to customer
documents must be restricted, keep them in separate private repositories with
separate credentials; file selection controls deployment, not access.

The [customer bundle walkthrough](tests/scrut/customer-bundles.md) shows which
files each customer receives and checks that a shared skill update preserves
their separate documents.

## Controlled inputs for agent evaluations

You are revising an agent's review instructions and want to compare the new
version with the old one. Both runs need the same test cases and expected
answers. Give each run a target, select a different instruction version for
each, and share one pinned set of cases:

```toml
[sources.instructions]
repo = "larkspur-labs/review-instructions"
tag = "baseline"
include = ["AGENTS.md"]

[sources.fixtures]
repo = "larkspur-labs/review-cases"
tag = "v1"
include = ["cases"]

[targets.baseline]
path = "runs/baseline"
sources.baseline = { source = "instructions" }
sources.fixtures = {}

[targets.candidate]
path = "runs/candidate"
sources.candidate = { source = "instructions", tag = "candidate" }
sources.fixtures = {}
```

For example, the baseline asks the agent to report each defect's file and line.
The candidate also asks for steps to reproduce it. Both receive the same
`cases/auth.json`:

```json
{"request":"GET /admin","role":"guest","expected_status":403}
```

Run `phora sync` to prepare the two directories. Each has its chosen
`AGENTS.md` and an identical copy of `cases/`. Run your evaluator against each
directory with the same model and tool settings. Save `phora.toml` and
`phora.lock` with the results.

Use `phora verify` to check that the instructions and cases have not changed
since deployment. `phora sync --locked` deploys the locked versions again on any
machine, and `phora sync --frozen` does so without fetching once they are cached. Keep evaluation output outside those managed paths
so it does not alter the inputs. The files are repeatable; model responses may
still vary.

The [evaluation walkthrough](tests/scrut/evaluation-inputs.md) prepares both
versions, compares their cases, repeats the sync from the lockfile and detects
a case edited by the runner.

## Maintained knowledge collections

An agent working on the billing service needs its API documentation, incident
runbook and code examples. The platform and operations teams maintain these
in separate repositories. Bring the relevant files into the service's project
and record which versions it uses:

```toml
[sources.api]
repo = "larkspur-labs/platform"
tag = "v2.3.0"
root = "docs/billing"

[sources.operations]
repo = "larkspur-labs/ops"
branch = "main"
root = "runbooks/billing"

[targets.knowledge]
path = "resources/knowledge"
sources.api = { take = ["api.md", "examples/**"] }
sources.operations = { take = [{ "incident.md" = "runbook.md" }] }

[targets.knowledge.hooks]
on_change = "cat resources/knowledge/api.md resources/knowledge/runbook.md > resources/knowledge.txt"
```

The API documentation and examples land in `resources/knowledge/`, alongside
the incident document renamed to `runbook.md`. After the files change, the hook
combines the API documentation and runbook into `resources/knowledge.txt`.
That generated file sits outside the managed directory, keeping it separate
from the source documents.

Run `phora update operations` to adopt a newer runbook and rebuild the combined
file. If the agent needs a search index, the hook can run an indexer instead.
The [knowledge walkthrough](tests/scrut/knowledge-collections.md) collects the
files from both repositories and rebuilds the combined file after a runbook
update. The [hook walkthrough](tests/scrut/hooks.md) shows when hooks run and
how a failed hook is retried.

To version and verify the generated output as well, use a
[build source](GUIDE.md#building-sources). Phora supplies the pinned inputs,
runs the build and deploys its output. The
[per-agent skills example](#generating-per-agent-skills-from-one-canonical-set)
uses this approach, and the [build walkthrough](tests/scrut/build.md)
demonstrates it with local files.

## Release assets, without curl | tar

You install a tool from a release tarball with `curl | tar` and then lose track
of which version you have. You want the download pinned, checked, and
verifiable later.

```toml
[sources.fzf-bin]
url = "https://github.com/junegunn/fzf/releases/download/v0.55.0/fzf-0.55.0-linux_amd64.tar.gz"
digest = "sha256:4df2393776942780ddab2cea713ddaac06cd5c3886cd23bc9119a6d3aa1e02bd"
include = ["fzf"]

[targets.bin]
path = "~/.local/bin"
sources = ["fzf-bin"]
```

phora checks the digest before it extracts anything, validates every archive
path, and keeps the executable bit:

```
$ phora list
bin:
  fzf-bin/fzf  ✓ clean
```

`phora where --source fzf-bin` traces the binary back to its source, and
`phora verify` catches later tampering. See [Sources](REFERENCE.md#sources) for
what a URL source accepts.

To upgrade, change the URL and the digest together, then run `phora sync`. The
lock records the URL, so a new one triggers a download, and the sync reports the
move:

```
Warnings
  ! fzf-bin moved for target bin: url (242b8dc5) → bdc18d7c
```

`phora update` downloads and checks the digest again even when the URL hasn't
changed.

This pins one URL for one platform. phora doesn't discover versions, pick a
platform, or manage `PATH`, and the digest is your only guard against what the
URL serves next.

## Vendoring a subtree from a larger repo

Several repos copy protobuf definitions out of a monorepo by hand. Nobody can
say which version any given copy is at.

The producing repo needs no changes. Each consumer declares its slice:

```toml
[sources.platform]
repo = "larkspur-labs/platform"
tag = "v2.3.0"
root = "protos"

[targets.protos]
path = "vendor/protos"
sources = ["platform"]
```

The version lives in the consumer's `phora.lock`, under version control.
The monorepo's size barely matters: phora fetches the tagged commit without
history, and only the contents of the files under `protos`.

Check what would ship before you sync:

```
$ phora preview
protos -> vendor/protos
  platform@5d52f43a billing/ -> vendor/protos/billing
  platform@5d52f43a identity/ -> vendor/protos/identity
```

Each directory taken whole becomes one artifact. `phora preview --files` lists
the files inside, and `phora explain protos platform billing/invoice.proto`
says why one path is included. See [Collapse](GUIDE.md#collapse),
[preview](REFERENCE.md#phora-preview), and [explain](REFERENCE.md#phora-explain).

Upgrades are per consumer, and the
[two-versions pattern](#two-versions-side-by-side) works here when a migration
needs both in the tree at once.

phora delivers the files. It doesn't run `protoc`, regenerate stubs, or notice
that a new schema breaks your code.

## Generating per-agent skills from one canonical set

You keep your agent skills, agents and instructions in one repository, and each
harness (Claude Code, Codex, pi) wants them in its own format and directory. A
compiler can translate them, but it needs pinned inputs before it runs, and its
output still has to land in each harness's home. A build source covers both
ends.

This is how [srnnkls/dotfiles](https://github.com/srnnkls/dotfiles) deploys
[tropos](https://github.com/srnnkls/tropos), compiled by
[henia](https://github.com/srnnkls/henia). Tropos is a phora package: its
default offer publishes the canonical files and vendors one dependency under
the skill that needs it.

```toml
# tropos/phora.toml
[sources.loqui]
git = "https://github.com/srnnkls/loqui.git"
branch = "main"
include = ["README.md", "languages/**", "resources/**"]

[targets.loqui]
path = "skills/loqui/reference/loqui"
sources = ["loqui"]

[offers.default]
include = ["skills/**", "agents/**", "instructions/**", "rules/fas/**", "henia.toml", ".henia/harnesses/**", "phora.toml"]
```

The dotfiles repository compiles that package into a build source:

```toml
# dotfiles/phora.toml
[hooks]
post_sync = "scrut test tests/scrut/tropos.md"

[sources]
tropos = { repo = "srnnkls/tropos", branch = "main", transitive = true }
henia = { build = { inputs = ["tropos"], run = "henia build $PHORA_INPUT/tropos --output $PHORA_OUTPUT --harness claude,codex,pi", key = "henia --version" } }
```

Home directories are machine-local, so the deploy targets live in
`phora.local.toml`. Each one takes its harness's slice of the compiled output
and re-roots it at the target:

```toml
# dotfiles/phora.local.toml
[targets]
claude = { path = "~/.claude", sources.henia = { take = [{ "claude/" = "." }], collapse = false } }
codex = { path = "~/.codex", sources.henia = { take = [{ "codex/" = "." }], collapse = false } }
pi = { path = "~/.pi/agent", sources.henia = { take = [{ "pi/" = "." }], collapse = false } }
```

One `phora sync` then runs:

1. phora deploys tropos at its pinned commit into a scratch directory, with
   loqui under `skills/loqui/reference/loqui`.
2. henia compiles that tree into `$PHORA_OUTPUT/claude`, `codex` and `pi`, and
   phora commits the output into its cache.
3. Each harness's files are copied into its home. `{ "claude/" = "." }` turns
   `claude/skills/bash/SKILL.md` into `~/.claude/skills/bash/SKILL.md`.
4. `post_sync` runs a scrut check on the finished deployment.

`phora preview --target claude` shows the rename for each file:

```
claude -> ~/.claude
  henia@3f9c21ab claude/CLAUDE.md -> CLAUDE.md -> ~/.claude/CLAUDE.md
  henia@3f9c21ab claude/agents/reviewer.md -> agents/reviewer.md -> ~/.claude/agents/reviewer.md
  henia@3f9c21ab claude/skills/bash/SKILL.md -> skills/bash/SKILL.md -> ~/.claude/skills/bash/SKILL.md
```

henia runs again only when the files it reads from tropos or loqui change, or
`henia --version` prints something new. Its output is locked and hashed, so
`phora verify` catches a hand edit in `~/.claude`. If henia fails, the previous
output stays deployed and the sync exits non-zero.

To work on tropos itself, point the package at a checkout in
`phora.local.toml`. The build then reads the working tree, uncommitted edits
included, and reruns whenever a file changes:

```toml
[sources.tropos]
path = "~/projects/tropos"
deploy = "link"
```

To move to a newer tropos, run `phora update tropos`. It removes the skills the
new output no longer offers. See
[Building sources](GUIDE.md#building-sources),
[Developing a dependency in place](GUIDE.md#developing-a-dependency-in-place) and
[Renaming](GUIDE.md#renaming).

phora runs henia and deploys what it writes; it doesn't know the harness
formats. Tropos could instead offer the compiled output itself, as a build that
runs henia as a granted tool; see [Offered builds](GUIDE.md#offered-builds).

## Smaller situations

Git hook scripts copied into every repository. Deploy a pinned set and let a
target hook wire it up once the files land:

```toml
[sources.git-hooks]
repo = "larkspur-labs/git-hooks"
tag = "v1.2.0"

[targets.githooks]
path = ".githooks"
sources = ["git-hooks"]

[targets.githooks.hooks]
on_change = "git config core.hooksPath .githooks"
```

Runbooks in a separate ops repo that responders have to go looking for during
an incident. Give each service repository the runbooks for its own service:

```toml
[sources.runbooks]
repo = "larkspur-labs/ops"
branch = "main"
root = "runbooks"
include = ["billing"]

[targets.runbooks]
path = "docs/runbooks"
sources = ["runbooks"]
```

## Where to look next

- The [reference](REFERENCE.md) for every command, flag, and config key.
- The [guide](GUIDE.md) for how phora works.
- [`phora.example.toml`](phora.example.toml) and
  [`phora.local.example.toml`](phora.local.example.toml) for annotated configs.
- The scrut suites under [`tests/scrut/`](tests/scrut), each a runnable
  walkthrough checked in CI: [showcase](tests/scrut/showcase.md) end to end,
  [agent-workspaces](tests/scrut/agent-workspaces.md) for repeatable task inputs,
  [customer-bundles](tests/scrut/customer-bundles.md) for shared and selected context,
  [evaluation-inputs](tests/scrut/evaluation-inputs.md) for controlled comparisons,
  [selection](tests/scrut/selection.md) for offer and take,
  [mapped](tests/scrut/mapped.md) for renaming,
  [versions](tests/scrut/versions.md) for two versions side by side,
  [templates](tests/scrut/templates.md), [hooks](tests/scrut/hooks.md),
  [drift](tests/scrut/drift.md), [orphans](tests/scrut/orphans.md),
  [release-assets](tests/scrut/release-assets.md),
  [history](tests/scrut/history.md) for the history overlay,
  [build](tests/scrut/build.md) for build sources,
  [transitive](tests/scrut/transitive.md) for composed dependencies,
  [lifecycle](tests/scrut/lifecycle.md) for the core add-sync-verify loop,
  [manage](tests/scrut/manage.md) for eject, update and rebuild-registry, and
  [query](tests/scrut/query.md) for `where`, `check-match` and list states.
