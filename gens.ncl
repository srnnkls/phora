let loqui = import loqui in
{
  gens = "0.3.2",
  registries = {
    loqui = {
      git = "github:srnnkls/loqui",
    },
  },
}
& loqui.common
& loqui.cli
& {
  license.terms = 'Mit { holder = "Sören Nikolaus", year = "2026" },
  scrut.environment = { GIT_AUTHOR_DATE = "@1700000000 +0000", GIT_COMMITTER_DATE = "@1800000000 +0000" },
  hk.layers.phora =
    let rust_glob = ["src/**/*.rs", "tests/**/*.rs", "build.rs", "Cargo.toml", "Cargo.lock"] in
    {
      fast = {
        fmt = { glob = rust_glob, check = "cargo fmt --check", fix = "cargo fmt" },
        clippy = { glob = rust_glob, check = "cargo clippy --all-targets -- -D warnings" },
        arch = { glob = ["src/**/*.rs", "scripts/arch-check.sh"], check = "./scripts/arch-check.sh ." },
      },
      heavy = {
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
  github-actions.workflow.jobs.gate.strategy.matrix.os = ["ubuntu-latest", "mini"],
  jactionlint.self-hosted-runner.labels = ["mini"],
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
