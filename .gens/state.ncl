# Written by gens sync: what it wrote into each file, and where each value came from.
{
  ".github/jactionlint.yaml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "self-hosted-runner.labels[=\"mini\"]" = { owned = "0e35b86da19b45127d398a2df0b018e4e8277d948ac61dd23bebc374ce698592" },
      },
    },
    origins = {
      "self-hosted-runner.labels[=\"mini\"]" = "jactionlint/jactionlint.outputs.\".github/jactionlint.yaml\".self-hosted-runner.labels",
    },
    registries = {
      jactionlint = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    sources = {
      "self-hosted-runner.labels[=\"mini\"]" = 'project,
    },
    containers = {
      self-hosted-runner = 'Members,
      "self-hosted-runner.labels" = 'Set,
    },
    adopted = [
      "self-hosted-runner.labels[=\"mini\"]",
    ],
  },
  ".github/settings.yml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "actions.can_approve_pull_request_reviews" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "actions.default_workflow_permissions" = { owned = "6f3658822a73dc4c1d09ba64a062d0d1ef89fb250f5f5923c3a1755c2f63b1db" },
        rulesets = { owned = "a920e78c0d2a6056500d006a4aa81ede8dda5744d66a8d3b0995b9748e61ca69" },
        version = { owned = "6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b" },
      },
      containers = [
        "actions",
      ],
    },
    origins = {
      "actions.can_approve_pull_request_reviews" = "gh-settings/gh-settings.outputs.\".github/settings.yml\".actions.can_approve_pull_request_reviews",
      "actions.default_workflow_permissions" = "gh-settings/gh-settings.outputs.\".github/settings.yml\".actions.default_workflow_permissions",
      rulesets = "gh-settings/gh-settings.outputs.\".github/settings.yml\".rulesets",
      version = "gh-settings/gh-settings.outputs.\".github/settings.yml\".version",
    },
    registries = {
      gh-settings = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    containers = {
      actions = 'Members,
    },
    adopted = [
      "rulesets",
    ],
    created = true,
  },
  ".github/workflows/ci.yml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "concurrency.cancel-in-progress" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "concurrency.group" = { owned = "a54c088b6b140772bcd5d81f895caaa34f82a99be678dcf350ac4fd07ff47d69" },
        "jobs.gate.env.CARGO_INCREMENTAL" = { owned = "98089e6d36f78e9766c9ea34d5acb3611f3a92cd81c5eb102095d924ffc7d08b" },
        "jobs.gate.env.MISE_LOCKED" = { owned = "391552c099c101b131feaf24c5795a6a15bc8ec82015424e0d2b4274a369a0bf" },
        "jobs.gate.env.MISE_LOCKED_SCOPES" = { owned = "471cacee86a419f75111098ba664eeb1e7db51b9436a9821c23851df5ed52c15" },
        "jobs.gate.runs-on" = { owned = "143aa7b7add26b5b9dac6a97b3c390d5c93105c52bf6bb961bd28bc38176114a" },
        "jobs.gate.steps" = { owned = "61167f232d5b22b7c1bed0fd5dc0da768a14bb4ed764533fa7708a5996cc4905" },
        "jobs.gate.strategy" = { owned = "374cdd68982bd66d31a13c4a339c6e2ed382affc8dab5c95ccdf65ad1e418890" },
        "jobs.gate.timeout-minutes" = { owned = "624b60c58c9d8bfb6ff1886c2fd605d2adeb6ea4da576068201b6c6958ce93f4" },
        name = { owned = "ef173e6ef1eadabebf697a84c0c819b54cd6176f87a2d15098eb6316e5d84b12" },
        on = { owned = "8a324c0626f6d862860cca96e075031faea73ddbc51d230f2c6ea2d54088c164" },
        "permissions.contents" = { owned = "6f3658822a73dc4c1d09ba64a062d0d1ef89fb250f5f5923c3a1755c2f63b1db" },
      },
      containers = [
        "jobs.gate",
        "jobs.gate.env",
      ],
      comments = {
        "jobs.gate.steps" = [
          {
            within = [
              0,
              "uses",
            ],
            slot = "trailing",
            text = "v7.0.1",
          },
          {
            within = [
              1,
              "uses",
            ],
            slot = "trailing",
            text = "v5.4.0",
          },
        ],
      },
    },
    origins = {
      "concurrency.cancel-in-progress" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".concurrency.cancel-in-progress",
      "concurrency.group" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".concurrency.group",
      "jobs.gate.env.CARGO_INCREMENTAL" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.env.CARGO_INCREMENTAL",
      "jobs.gate.env.MISE_LOCKED" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.env.MISE_LOCKED",
      "jobs.gate.env.MISE_LOCKED_SCOPES" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.env.MISE_LOCKED_SCOPES",
      "jobs.gate.runs-on" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.runs-on",
      "jobs.gate.steps" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.steps",
      "jobs.gate.strategy" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.strategy",
      "jobs.gate.timeout-minutes" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.timeout-minutes",
      name = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".name",
      on = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".on",
      "permissions.contents" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".permissions.contents",
    },
    registries = {
      github-actions = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    sources = {
      "jobs.gate.env.CARGO_INCREMENTAL" = 'project,
      "jobs.gate.steps" = 'project,
      "jobs.gate.strategy" = 'project,
    },
    containers = {
      concurrency = 'Members,
      jobs = 'Members,
      "jobs.gate" = 'Members,
      "jobs.gate.env" = 'Members,
      "jobs.loqui-gate" = 'Members,
      permissions = 'Members,
    },
    adopted = [
      "jobs.gate.strategy",
    ],
  },
  "hk.pkl" = {
    registries = {
      hk = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    text = {
      hash = "eaf15302ae703196653a20fac1b1f4cb588306d33695cf8f341aaf6f9b0e5fa8",
      origin = "hk/hk.outputs.\"hk.pkl\"",
      source = 'project,
    },
  },
  "mise.toml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "hooks.postinstall" = { owned = "b6bf428965e777136c1b0aa4e4ff9d9a6c4c1b50ae743403b7ab6022f6a25249" },
        "settings.experimental" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "settings.lockfile" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "settings.lockfile_platforms[=\"linux-x64\"]" = { owned = "8def0d7e4a8dd04bd853afa8d981a0fad00544bc8fcf500a450912f130bab394" },
        "settings.lockfile_platforms[=\"macos-arm64\"]" = { owned = "b995fbcf0f43e0f868d64448ce086ce9b2be4840e5444a415c01ab493302c60f" },
        "tasks.test.depends[=\"test:*\"]" = { owned = "7f99be9a0fcfe66dd13d5880341407a252bb8192c9b33ffc1434cec9839843c6" },
        "tasks.test.description" = { owned = "b92e650084b966e3007af37522cd4e76db61b293264ce28ddf0feeaf2911f89f" },
        "tools.\"github:noirbizarre/gh-settings\"" = { owned = "a09e2d94133d00d7d72ce4dcb988afb0adf5e34fc0dd8068f9fd582899d63034" },
        "tools.hk" = { owned = "3b269e1ece970ba24802d56fa572af6ef4cd3bc14851156a20bd38ac16b527a0" },
        "tools.jactionlint" = { owned = "4da3a32e407f0547e5f68742271d356c7f9e8fd6a02e1dff1f1c58a6310690e7" },
        "tools.shellcheck" = { owned = "3b86e7201bc6023aba138a7b502b5a3d16d3bcc87fb95b1654b716a8a3ea2f6b" },
        "tools.uv" = { owned = "10002d4ecb244059bd44f5116c08e13293402c4fe56f26fa07acafb0ca99df2d" },
      },
      containers = [
        "hooks",
        "settings",
        "settings.lockfile_platforms",
        "tasks.test.depends",
      ],
    },
    origins = {
      "hooks.postinstall" = "mise/mise.hooks.postinstall",
      "settings.experimental" = "mise/mise.settings.experimental",
      "settings.lockfile" = "mise/mise.settings.lockfile",
      "settings.lockfile_platforms[=\"linux-x64\"]" = "mise/mise.settings.lockfile_platforms",
      "settings.lockfile_platforms[=\"macos-arm64\"]" = "mise/mise.settings.lockfile_platforms",
      "tasks.test.depends[=\"test:*\"]" = "mise/mise.tasks.test.depends",
      "tasks.test.description" = "mise/mise.tasks.test.description",
      "tools.\"github:noirbizarre/gh-settings\"" = "mise/mise.tools.\"github:noirbizarre/gh-settings\"",
      "tools.hk" = "mise/mise.tools.hk",
      "tools.jactionlint" = "mise/mise.tools.jactionlint",
      "tools.shellcheck" = "mise/mise.tools.shellcheck",
      "tools.uv" = "mise/mise.tools.uv",
    },
    registries = {
      mise = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    containers = {
      hooks = 'Members,
      settings = 'Members,
      "settings.lockfile_platforms" = 'Set,
      tasks = 'Members,
      "tasks.\"loqui:check\"" = 'Members,
      "tasks.\"loqui:check-pins\"" = 'Members,
      "tasks.\"loqui:ci\"" = 'Members,
      "tasks.\"loqui:fix\"" = 'Members,
      "tasks.\"loqui:gate-job\"" = 'Members,
      "tasks.\"loqui:gens\"" = 'Members,
      "tasks.\"loqui:protect\"" = 'Members,
      "tasks.\"loqui:update\"" = 'Members,
      "tasks.\"loqui:verify\"" = 'Members,
      "tasks.test" = 'Members,
      "tasks.test.depends" = 'Set,
      tools = 'Members,
    },
  },
  "tests/scrut/fixture" = {
    registries = {
      scrut = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    text = {
      hash = "39e1bfe3f37d5d59722dffd196a8bb9666022996e53ecfb88b5b9d6127209b30",
      origin = "scrut/scrut.outputs.\"tests/scrut/fixture\"",
      source = 'project,
    },
  },
  "tests/scrut/fixture.md" = {
    registries = {
      scrut = {
        registry = "loqui",
        commit = "3f37751f7dec0888bc800ffc96b69a39a259a9a2",
      },
    },
    text = {
      hash = "c7136cd74f133278d950940460bd69487cb8b5950c63c58724c511e45e615bb2",
      seeded = true,
      origin = "scrut/scrut.outputs.\"tests/scrut/fixture.md\"",
      source = 'registry,
    },
  },
}
