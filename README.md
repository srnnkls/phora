# phora

*φορά • a carrying, motion*

> From the zero-grade φρ- of φέρω (phérō, "to carry, bear")
>
> Pronunciation: /ˈfo.ra/

## About

Phora is an artifact manager and multiplexer. It treats ordinary files in git repositories, local
checkouts and HTTPS downloads the way a package manager treats packages, and fans one source out
to any number of directories that consume it. Each source publishes an offer of paths, and each
target takes the slice it wants. `phora.lock` pins every source to one commit, the registry
records a blake3 digest per deployed file, and an interrupted run resumes where it stopped.

Underneath sits one content-addressed store per machine. Every repository is fetched once into a
shared git mirror that holds only the commits you pin and the files you select, and every project
gets a verified copy of its slice, reflinked from one store of file contents so copies of the same
bytes share blocks on a copy-on-write filesystem. A binding that asks for history reads it from the
same store, so ten projects that reference one repository keep one copy of its history.

Reach for it when shared configuration, editor setups, prompt or skill bundles, or release assets
live in one or more repositories but have to show up wherever other tools look for them, or when
repositories cloned for context have piled up across your projects.

## Installation

### Shell (Linux, macOS)

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/srnnkls/phora/releases/latest/download/phora-installer.sh | sh
```

### Homebrew

```sh
brew install srnnkls/phora/phora
```

### mise

```sh
mise use -g github:srnnkls/phora
```

Drop `-g` to pin phora in a project's `mise.toml` instead.

### Cargo

```sh
cargo install phora
```

### Prebuilt binaries

Download an archive for your platform from the [releases page](https://github.com/srnnkls/phora/releases). Prebuilt targets:

- `x86_64-unknown-linux-gnu`
- `aarch64-unknown-linux-gnu`
- `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-musl`
- `x86_64-apple-darwin`
- `aarch64-apple-darwin`

Every release artifact ships with a SHA-256 checksum and an SLSA build-provenance attestation,
which you can check with `gh attestation verify <file> --repo srnnkls/phora`.

### From source

```sh
cargo install --path .
```

Run this from a checkout. It needs Rust 1.96 or newer.

## Getting started

Make a throwaway project:

```sh
mkdir phora-quickstart
cd phora-quickstart
cat > phora.toml <<'TOML'
[sources.phora]
repo = "srnnkls/phora"
branch = "main"
include = ["README.md"]

[targets.demo]
path = "./out"
sources = ["phora"]
TOML
```

The source is this public repository and the target is `./out`, so it runs as written:

```console
$ phora sync
phora sync  ~/phora-quickstart

Sources
  ✓ phora  github srnnkls/phora @ main  fetched    5.3s

Targets
  ✓ phora → demo  ./out  1 added
    + README.md

✓ Synced 1 target · 1 added · 5.4s

$ phora preview
demo -> ./out
  phora@82c38683 README.md -> ./out/README.md

$ phora list
demo:
  phora/README.md  ✓ clean

$ phora verify
all verified
```

`phora sync` resolves `main` to a commit, records it in `phora.lock`, and copies `README.md` into
`out`. `phora preview` shows what a sync would deploy, from the locked commit to each file's
destination, without touching the network; before the first sync it reports the source as
`not locked`. `phora list` reports what landed, and `phora verify` re-hashes it and exits 1 if
anything changed.

Next, try `phora add` and `phora bind` to edit the configuration from the command line.

## Commands

| Command | Does |
| --- | --- |
| [`sync`](REFERENCE.md#phora-sync) | deploy every target from the locked sources |
| [`update`](REFERENCE.md#phora-update) | move pins to the newest commits, then sync |
| [`list`](REFERENCE.md#phora-list) | show each artifact and its state |
| [`verify`](REFERENCE.md#phora-verify) | re-hash deployed files against the registry |
| [`where`](REFERENCE.md#phora-where) | find where an artifact came from and where it went |
| [`preview`](REFERENCE.md#phora-preview) | show what a sync would deploy, offline |
| [`explain`](REFERENCE.md#phora-explain) | show why a path is or isn't deployed |
| [`check-match`](REFERENCE.md#phora-check-match) | test a path against a source's include and exclude rules |
| [`add`](REFERENCE.md#phora-add) | add a source from a URL or path and bind it |
| [`rm`](REFERENCE.md#phora-rm) | remove a source, its bindings and what it deployed |
| [`source`](REFERENCE.md#phora-source) | add, remove, list or show sources |
| [`target`](REFERENCE.md#phora-target) | add, remove, list or show targets |
| [`bind`](REFERENCE.md#phora-bind) | bind sources to targets |
| [`unbind`](REFERENCE.md#phora-unbind) | remove bindings from a target |
| [`eject`](REFERENCE.md#phora-eject) | stop managing an artifact and keep its files |
| [`uneject`](REFERENCE.md#phora-uneject) | manage an ejected artifact again |
| [`trust`](REFERENCE.md#phora-trust) | review and approve hooks from transitive dependencies |
| [`rebuild-registry`](REFERENCE.md#phora-rebuild-registry) | rebuild the registry from the lock and the disk |
| [`cache prune`](REFERENCE.md#phora-cache-prune) | remove content-store objects no deployment records |
| [`gc`](REFERENCE.md#phora-gc) | drop the state of projects that are gone, and review what remains |

Every command accepts `-C <directory>` to run in another project, and `--lock-timeout <seconds>`
to bound its wait for another phora process.

## Concepts

| Term | Meaning |
| --- | --- |
| *source* | a git repository, local directory or HTTPS download, pinned by `branch`, `tag` or `rev` |
| *offer* | the files a source makes available after `root`, `include` and `exclude` |
| *target* | a directory that artifacts deploy into, listing the sources it uses |
| *binding* | one source used by one target, with an optional `take` |
| *take* | which offered files a binding deploys, and under which names |
| *artifact* | one offered file, deployed and tracked as a unit; a directory taken whole may collapse into one directory artifact |
| *layout* | where an artifact's path lands inside its target |
| *lock* | `phora.lock`, the commit pinned for each source; `sync` keeps every pin, and only `update` advances one |
| *registry* | the machine-local record of what was deployed where, at which commit and digest |

A source with its own `phora.toml` can publish *offers*: its own files plus the targets that place
its dependencies. Bind it as a transitive source and the chosen offer deploys beneath your target.
[GUIDE.md](GUIDE.md#transitive-dependencies) covers how that composes.

## Documentation

- [GUIDE.md](GUIDE.md) explains how phora works, starting at [How phora works](GUIDE.md#how-phora-works).
- [USE-CASES.md](USE-CASES.md) shows how to manage dotfiles, shared configuration, release
  binaries and vendored code. It also covers [agent workspaces](USE-CASES.md#disposable-agent-workspaces),
  [customer bundles](USE-CASES.md#customer-specific-agent-bundles),
  [evaluation inputs](USE-CASES.md#controlled-inputs-for-agent-evaluations) and
  [knowledge collections](USE-CASES.md#maintained-knowledge-collections).
- [REFERENCE.md](REFERENCE.md) lists every command, flag, key, environment variable and exit code.
- [phora.example.toml](phora.example.toml) and [phora.local.example.toml](phora.local.example.toml)
  show every configuration section.

## Development

```sh
hk check --all              # the CI gate: managed files, tool lock, workflows, lint, tests, scrut
mise run check              # clippy (pedantic, -D warnings), rustfmt --check, tests
mise run test               # cargo test
mise run test-integration   # scrut suites in tests/scrut/ against a release build
mise run test-lifecycle     # the random lifecycle model, 800 sequences
mise run fmt                # cargo fmt
mise run build              # cargo build
```

The scrut suites run the shipped binary end to end, and
[tests/scrut/showcase.md](tests/scrut/showcase.md) walks through a full session.
[docs/architecture.md](docs/architecture.md) is the design document, with its decisions and
invariants, and [docs/RELEASING.md](docs/RELEASING.md) describes the release process.

Where the code lives:

- `src/cli/`: argument parsing, command dispatch, config editing, rendering, progress and JSON
  sinks, trust prompts, exit codes.
- `src/config/`: `phora.toml` DTOs and their parsed forms.
- `src/projection/`: offer selection, take resolution, collapse, projection building and
  diagnostics.
- `src/source/`: the `SourceStore` trait, which `RouterBackend` implements by routing URL sources
  to `HttpBackend` and git and working-tree sources to `GitBackend`; git fetch (filtered fetches
  drive gix-protocol directly in `fetch.rs`), URL download and import, working-tree capture,
  history overlay administration and framed hashing.
- `src/sync/`: the pipeline, resolution, composition, preparation, observation, reconciliation,
  staging, applying, journal and recovery, prune, hooks, and persistent state under `state/`.
- `src/lock.rs`, `src/paths.rs`, `src/digest.rs`, `src/diagnostic.rs`, `src/mount.rs`,
  `src/error.rs`: lock files, cache and state roots, URL integrity digests, selection diagnostics,
  mount and deletion proofs for state roots, the error type.
- `scripts/arch-check.sh`: the import and I/O lint.

The `trace` cargo feature prints timing spans for the fetch and resolve path to stderr:

```sh
cargo build --release --features trace
RUST_LOG=phora=info target/release/phora sync     # phora's fetch and resolve spans
RUST_LOG=trace target/release/phora sync          # also gix's detail spans
```
