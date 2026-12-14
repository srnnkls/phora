let loqui = import loqui in
{
  registries = {
    loqui = {
      git = "github:srnnkls/loqui",
    },
  },
}
& loqui.common
& loqui.ci
& {
  license.terms = 'Mit { holder = "Sören Nikolaus", year = "2026" },
  hk.layers.phora =
    let rust = ["src/**/*.rs", "tests/**/*.rs", "build.rs", "Cargo.toml", "Cargo.lock"] in
    {
      fast = {
        fmt = { glob = rust, check = "cargo fmt --check", fix = "cargo fmt" },
        clippy = { glob = rust, check = "cargo clippy --all-targets -- -D warnings" },
        arch = { glob = ["src/**/*.rs", "scripts/arch-check.sh"], check = "./scripts/arch-check.sh ." },
      },
      heavy = {
        test = { glob = rust, check = "cargo test" },
        integration = {
          glob = ["src/**/*.rs", "tests/scrut/*.md", "tests/scrut/_setup.sh", "Cargo.toml", "Cargo.lock"],
          check = "mise run test-integration",
        },
      },
    },
  github-actions.setup = {
    rust-cache = { uses = "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0" },
    rustup-components = { run = "mise exec -- rustup component add clippy rustfmt" },
  },
}
