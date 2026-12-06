let loqui = import loqui in
{
  registries = {
    loqui = {
      git = "github:srnnkls/loqui",
    },
  },
}
& loqui.common
& loqui.forge
& {
  license = {
    holder = "Sören Nikolaus",
    id = 'Mit,
    year = "2026",
  },
  ci.setup = {
    rust-cache = { uses = "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0" },
    rustup-components = { run = "mise exec -- rustup component add clippy rustfmt" },
  },
}
