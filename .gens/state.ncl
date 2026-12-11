# Written by gens sync: what it wrote into each file, and where each value came from.
{
  ".github/workflows/ci.yml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "concurrency.cancel-in-progress" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "concurrency.group" = { owned = "a54c088b6b140772bcd5d81f895caaa34f82a99be678dcf350ac4fd07ff47d69" },
        "jobs.gate.runs-on" = { owned = "143aa7b7add26b5b9dac6a97b3c390d5c93105c52bf6bb961bd28bc38176114a" },
        "jobs.gate.steps" = { owned = "1843d843f218cf3919cad858767f82579dcb0a21ceab73f0d6ce3679288c78c2" },
        "jobs.gate.strategy" = { owned = "d1f762664e38c7550a50c49a164e7693608568e9be0acc7e4652134fe00a3243" },
        "jobs.gate.timeout-minutes" = { owned = "624b60c58c9d8bfb6ff1886c2fd605d2adeb6ea4da576068201b6c6958ce93f4" },
        name = { owned = "ef173e6ef1eadabebf697a84c0c819b54cd6176f87a2d15098eb6316e5d84b12" },
        on = { owned = "8a324c0626f6d862860cca96e075031faea73ddbc51d230f2c6ea2d54088c164" },
        "permissions.contents" = { owned = "6f3658822a73dc4c1d09ba64a062d0d1ef89fb250f5f5923c3a1755c2f63b1db" },
      },
      containers = [
        "jobs.gate",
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
      "concurrency.cancel-in-progress" = "ci/ci.outputs.\".github/workflows/ci.yml\".concurrency.cancel-in-progress",
      "concurrency.group" = "ci/ci.outputs.\".github/workflows/ci.yml\".concurrency.group",
      "jobs.gate.runs-on" = "ci/ci.outputs.\".github/workflows/ci.yml\".jobs.gate.runs-on",
      "jobs.gate.steps" = "ci/ci.outputs.\".github/workflows/ci.yml\".jobs.gate.steps",
      "jobs.gate.strategy" = "ci/ci.outputs.\".github/workflows/ci.yml\".jobs.gate.strategy",
      "jobs.gate.timeout-minutes" = "ci/ci.outputs.\".github/workflows/ci.yml\".jobs.gate.timeout-minutes",
      name = "ci/ci.outputs.\".github/workflows/ci.yml\".name",
      on = "ci/ci.outputs.\".github/workflows/ci.yml\".on",
      "permissions.contents" = "ci/ci.outputs.\".github/workflows/ci.yml\".permissions.contents",
    },
    registries = {
      ci = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    sources = {
      "jobs.gate.steps" = 'project,
    },
    containers = {
      concurrency = 'Members,
      jobs = 'Members,
      "jobs.gate" = 'Members,
      "jobs.loqui-gate" = 'Members,
      permissions = 'Members,
    },
  },
  ".loqui/check-pins.py" = {
    registries = {
      common = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    text = {
      hash = "480a2a784bb96e065e8f2ff06a92c99bc8c84e682a6010aff4eb955d80d99433",
      origin = "common/common.check-pins",
      source = 'registry,
    },
  },
  ".loqui/hk/gate.pkl" = {
    registries = {
      common = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    text = {
      hash = "4394735e278ccbbcf57fde7f56279b77c6c8f8fe1bbfc0efac0bfcfe3a593737",
      origin = "common/common.gate",
      source = 'registry,
    },
  },
  ".loqui/hk/languages.pkl" = {
    registries = {
      hk = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    text = {
      hash = "97c85ea19cba13e612045df5b5d51fac8a18ff5b848f733dc108cc9a36c5a729",
      origin = "hk/hk.outputs.\".loqui/hk/languages.pkl\"",
      source = 'registry,
    },
  },
  ".loqui/replay-ci.sh" = {
    registries = {
      common = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    text = {
      hash = "c62f67c478764ff6fa18ffd991e82c4120975a5c7a7119d32757a6ae4e64777f",
      origin = "common/common.replay-ci",
      source = 'registry,
    },
  },
  "mise.toml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "hooks.postinstall" = { owned = "b6bf428965e777136c1b0aa4e4ff9d9a6c4c1b50ae743403b7ab6022f6a25249" },
        "settings.experimental" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "tasks.\"loqui:check\".description" = { owned = "ef57634316abf85ea4da028e0d69ff1ee56b78a812585820069828470cb1a31a" },
        "tasks.\"loqui:check\".run" = { owned = "5279561bde224d4b3842854b8e4a49397b7a18b2c5550d733ed2c75247d2d559" },
        "tasks.\"loqui:check-pins\".description" = { owned = "2363c502699f5a9b594f6160f9dcd7299f908c54a4505b5da7ff988f760ca1ef" },
        "tasks.\"loqui:check-pins\".run" = { owned = "92f6adbae22c7ffc2d985563dee97fd813d1f5a851562b48a526ee1a00503ed4" },
        "tasks.\"loqui:ci\".description" = { owned = "d26b3e42ed15b99c4123c1212b8785a9aff356a07fb1bfcb313f53e6e31838b3" },
        "tasks.\"loqui:ci\".run" = { owned = "351791a464044473cf520aa86c314427a05333598a98d3353c1d9b583b4d78c8" },
        "tasks.\"loqui:fix\".description" = { owned = "22e91fa51d633448a800c0b457ab2b4fa886c65f8466ee5d8b71be64bcbe59fa" },
        "tasks.\"loqui:fix\".run" = { owned = "5284668fa597cdfaa399691423defc1bec20cdccbfbbe94cea329287a4e3f9e5" },
        "tasks.\"loqui:update\".description" = { owned = "fa78cb24be05877e83e9656d913e2e193fcc14d8ab1d521c7d314016fb9d8687" },
        "tasks.\"loqui:update\".run" = { owned = "1539729d2831ec12ec02babb61884aee6ac946d747dbf2eebe798d6eb290ce20" },
        "tasks.\"loqui:verify\".description" = { owned = "8357e207dadf8da37a05815b3ecfba0efae75afad6fdeae7aa772ecd2548116c" },
        "tasks.\"loqui:verify\".run" = { owned = "c62765df7a8c49f4725c47879ae6237fe34c95e1aa52ff0d57f89bd0f5f53614" },
        "tasks.test.depends[=\"test:*\"]" = { owned = "7f99be9a0fcfe66dd13d5880341407a252bb8192c9b33ffc1434cec9839843c6" },
        "tasks.test.description" = { owned = "b92e650084b966e3007af37522cd4e76db61b293264ce28ddf0feeaf2911f89f" },
        "tools.\"github:srnnkls/gens\"" = { owned = "64e08b43ca2517517353d15a4fef1b69ca0480c917bba1dfce1f45534ae3f12d" },
        "tools.hk" = { owned = "3b269e1ece970ba24802d56fa572af6ef4cd3bc14851156a20bd38ac16b527a0" },
        "tools.jactionlint" = { owned = "b9ee16917afb7bb24688826eabed6df6bcb6974115222eb318e4d565cfaa291e" },
        "tools.shellcheck" = { owned = "3b86e7201bc6023aba138a7b502b5a3d16d3bcc87fb95b1654b716a8a3ea2f6b" },
        "tools.uv" = { owned = "10002d4ecb244059bd44f5116c08e13293402c4fe56f26fa07acafb0ca99df2d" },
      },
      containers = [
        "hooks",
        "settings",
        "tasks.\"loqui:check\"",
        "tasks.\"loqui:check-pins\"",
        "tasks.\"loqui:ci\"",
        "tasks.\"loqui:fix\"",
        "tasks.\"loqui:update\"",
        "tasks.\"loqui:verify\"",
        "tasks.test.depends",
      ],
    },
    origins = {
      "hooks.postinstall" = "common/common.mise.hooks.postinstall",
      "settings.experimental" = "common/common.mise.settings.experimental",
      "tasks.\"loqui:check\".description" = "common/common.mise.tasks.\"loqui:check\".description",
      "tasks.\"loqui:check\".run" = "common/common.mise.tasks.\"loqui:check\".run",
      "tasks.\"loqui:check-pins\".description" = "common/common.mise.tasks.\"loqui:check-pins\".description",
      "tasks.\"loqui:check-pins\".run" = "common/common.mise.tasks.\"loqui:check-pins\".run",
      "tasks.\"loqui:ci\".description" = "common/common.mise.tasks.\"loqui:ci\".description",
      "tasks.\"loqui:ci\".run" = "common/common.mise.tasks.\"loqui:ci\".run",
      "tasks.\"loqui:fix\".description" = "common/common.mise.tasks.\"loqui:fix\".description",
      "tasks.\"loqui:fix\".run" = "common/common.mise.tasks.\"loqui:fix\".run",
      "tasks.\"loqui:update\".description" = "common/common.mise.tasks.\"loqui:update\".description",
      "tasks.\"loqui:update\".run" = "common/common.mise.tasks.\"loqui:update\".run",
      "tasks.\"loqui:verify\".description" = "common/common.mise.tasks.\"loqui:verify\".description",
      "tasks.\"loqui:verify\".run" = "common/common.mise.tasks.\"loqui:verify\".run",
      "tasks.test.depends[=\"test:*\"]" = "common/common.mise.tasks.test.depends",
      "tasks.test.description" = "common/common.mise.tasks.test.description",
      "tools.\"github:srnnkls/gens\"" = "common/common.mise.tools.\"github:srnnkls/gens\"",
      "tools.hk" = "common/common.mise.tools.hk",
      "tools.jactionlint" = "common/common.mise.tools.jactionlint",
      "tools.shellcheck" = "common/common.mise.tools.shellcheck",
      "tools.uv" = "common/common.mise.tools.uv",
    },
    registries = {
      common = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    containers = {
      hooks = 'Members,
      settings = 'Members,
      tasks = 'Members,
      "tasks.\"loqui:check\"" = 'Members,
      "tasks.\"loqui:check-pins\"" = 'Members,
      "tasks.\"loqui:ci\"" = 'Members,
      "tasks.\"loqui:fix\"" = 'Members,
      "tasks.\"loqui:gate-job\"" = 'Members,
      "tasks.\"loqui:protect\"" = 'Members,
      "tasks.\"loqui:update\"" = 'Members,
      "tasks.\"loqui:verify\"" = 'Members,
      "tasks.test" = 'Members,
      "tasks.test.depends" = 'Set,
      tools = 'Members,
    },
  },
}
