let loqui = import loqui in
{
  gens = "0.5.1",
  registries = {
    loqui = {
      git = "github:srnnkls/loqui",
      version = "0.6",
    },
  },
}
& loqui.common
& loqui.cli
& {
  license.terms = 'Mit { holder = "Sören Nikolaus", year = "2026" },
  scrut.environment = { GIT_AUTHOR_DATE = "@1700000000 +0000", GIT_COMMITTER_DATE = "@1800000000 +0000" },
  hk.hooks =
    let rust_glob = ["src/**/*.rs", "tests/**/*.rs", "build.rs", "Cargo.toml", "Cargo.lock"] in
    {
      pre-commit.steps = {
        fmt = { glob = rust_glob, check = "cargo fmt --check", fix = "cargo fmt" },
        clippy = { glob = rust_glob, check = "cargo clippy --all-targets -- -D warnings" },
      },
      check.steps = {
        test = { glob = rust_glob, check = "cargo nextest run && cargo test --doc" },
        integration = {
          glob = ["src/**/*.rs", "tests/scrut/*.md", "tests/scrut/fixture", "Cargo.toml", "Cargo.lock"],
          check = "mise run test-integration",
        },
      },
    },
}
& loqui.ci
& {
  github-actions.workflow.jobs.gate = {
    env.CARGO_INCREMENTAL = "0",
    strategy.matrix.os = ["ubuntu-latest", "mini"],
  },
  arbitre.self-hosted-runner.labels = ["mini"],
}
& loqui.git
& {
  github-actions.setup = {
    rust-cache = {
      uses = "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0",
      "if" = "runner.environment == 'github-hosted'",
    },
    rustup-components = { run = "mise exec -- rustup component add clippy rustfmt" },
  },
}
