# Written by gens sync: what it wrote into each file, and where each value came from.
{
  ".github/rulesets/loqui-gate.json" = {
    record = {
      scheme = 'meros-1,
      entries = {
        bypass_actors = { owned = "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945" },
        conditions = { owned = "e7cd9f1f298c8048e74d304de6f73be077701353caa4cc0c01bd19e0ce5a376a" },
        enforcement = { owned = "db0fb2bf5ebc424454c3e11b5ee8bfb43af24a52e561aa49e94143831dc6fd93" },
        name = { owned = "388615c55a88720c1cc956e1211eedddf96a20bd3a75c1eb357e1eef5fbdf6e7" },
        rules = { owned = "197490e1027a7d38c4ef3392457c496c29d38784ea598eb360422f0538d09dac" },
        target = { owned = "fcce49047e714afffc4f1581b5ce472263ed7631521c9c8d5bcded98d3988d6d" },
      },
    },
    origins = {
      bypass_actors = "github/github.outputs.\".github/rulesets/loqui-gate.json\".bypass_actors",
      conditions = "github/github.outputs.\".github/rulesets/loqui-gate.json\".conditions",
      enforcement = "github/github.ruleset.enforcement",
      name = "github/github.ruleset.name",
      rules = "github/github.outputs.\".github/rulesets/loqui-gate.json\".rules",
      target = "github/github.ruleset.target",
    },
    registries = {
      github = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    created = true,
  },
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
        "jobs.loqui-gate.if" = { owned = "3e7f2749e07c18b0aa14980a447b58bf0b46118730da1f6cd1be390d64332b4f" },
        "jobs.loqui-gate.needs" = { owned = "e484ea92d0ae096a79a7fc55741d620c91de56d74b0122e4a2b0377de58906bb" },
        "jobs.loqui-gate.runs-on" = { owned = "a89f3a1c7e4302eb4860a8ef69b915548d36d68425a4fba174fcc2fcf1036018" },
        "jobs.loqui-gate.steps" = { owned = "ffd7c6c0c5ccf723edc5cfe7dd6093be9bf65d68b9942c2a296c91160c58678a" },
        "jobs.loqui-gate.timeout-minutes" = { owned = "ef2d127de37b942baad06145e54b0c619a1f22327b2ebbcfbec78f5564afe39d" },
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
      "jobs.loqui-gate.if" = "github/github.job.\"if\"",
      "jobs.loqui-gate.needs" = "github/github.outputs.\".github/workflows/ci.yml\".jobs.loqui-gate.needs",
      "jobs.loqui-gate.runs-on" = "github/github.job.runs-on",
      "jobs.loqui-gate.steps" = "github/github.outputs.\".github/workflows/ci.yml\".jobs.loqui-gate.steps",
      "jobs.loqui-gate.timeout-minutes" = "github/github.job.timeout-minutes",
      name = "ci/ci.outputs.\".github/workflows/ci.yml\".name",
      on = "ci/ci.outputs.\".github/workflows/ci.yml\".on",
      "permissions.contents" = "ci/ci.outputs.\".github/workflows/ci.yml\".permissions.contents",
    },
    registries = {
      ci = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
      github = {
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
  ".loqui/forge/github.py" = {
    registries = {
      github = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    text = {
      hash = "bbfb581da24e1986a81d1cc7cfa50daa4602c85ecf4858e7c7ed5bb800f7146b",
      origin = "github/github.script",
      source = 'registry,
    },
  },
  ".loqui/hk/forge.pkl" = {
    registries = {
      github = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
    },
    text = {
      hash = "0184a30a6aaf6575db1a7bc1c8b4dcc0e5f02180ad44b77eb64327f3e6009f32",
      origin = "github/github.hk",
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
      hash = "885687a9d52f0d75224d48bb4f9c2883dea60715a122b199b5e03720ad7eb0cb",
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
        "tasks.\"loqui:gate-job\".description" = { owned = "7aa7f717d16e9888068267bdea357f0268eac55370de5feb171072a4657d2f73" },
        "tasks.\"loqui:gate-job\".run" = { owned = "c3f459e2762ccabd9778d32e801e9d30cdda79b798a3a6e326d8aae7ed402d8e" },
        "tasks.\"loqui:protect\".description" = { owned = "e3db4471c23198c39794c80aad743f4c5d9c2f0563b3ee2677200c797338b759" },
        "tasks.\"loqui:protect\".run" = { owned = "37402e307cd9484b6a95eefc1f8026a3eb4d336a7acad9e02b427047ecea9c2d" },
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
        "tools.yq" = { owned = "1039b6c995b129aa3b28918dd651b5a5480182b890ee49a6ec66c6905103d5a4" },
      },
      containers = [
        "hooks",
        "settings",
        "tasks.\"loqui:check\"",
        "tasks.\"loqui:check-pins\"",
        "tasks.\"loqui:ci\"",
        "tasks.\"loqui:fix\"",
        "tasks.\"loqui:gate-job\"",
        "tasks.\"loqui:protect\"",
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
      "tasks.\"loqui:gate-job\".description" = "github/github.tasks.\"loqui:gate-job\".description",
      "tasks.\"loqui:gate-job\".run" = "github/github.tasks.\"loqui:gate-job\".run",
      "tasks.\"loqui:protect\".description" = "github/github.tasks.\"loqui:protect\".description",
      "tasks.\"loqui:protect\".run" = "github/github.tasks.\"loqui:protect\".run",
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
      "tools.yq" = "github/github.tools.yq",
    },
    registries = {
      common = {
        registry = "loqui",
        commit = "b8ac522abb4c1387eab7ee5fffc19a3ded80f586",
      },
      github = {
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
