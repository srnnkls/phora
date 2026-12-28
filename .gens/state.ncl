# Written by gens sync: what it wrote into each file, and where each value came from.
{
  ".github/arbitre.yaml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "self-hosted-runner.labels[=\"mini\"]" = { owned = "0e35b86da19b45127d398a2df0b018e4e8277d948ac61dd23bebc374ce698592" },
      },
      containers = [
        "self-hosted-runner",
        "self-hosted-runner.labels",
      ],
    },
    origins = {
      "self-hosted-runner.labels[=\"mini\"]" = "arbitre/arbitre.outputs.\".github/arbitre.yaml\".self-hosted-runner.labels",
    },
    registries = {
      arbitre = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
    },
    sources = {
      "self-hosted-runner.labels[=\"mini\"]" = 'project,
    },
    created = true,
  },
  ".github/settings.yml" = {
    record = {
      scheme = 'meros-1,
      entries = {
        "actions.can_approve_pull_request_reviews" = { owned = "b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b" },
        "actions.default_workflow_permissions" = { owned = "6f3658822a73dc4c1d09ba64a062d0d1ef89fb250f5f5923c3a1755c2f63b1db" },
        "rulesets[name=\"ci\"]" = { owned = "eb8b0f0d421f689aaf2b268ea54e0b012830c0842b61c8cbc4820f84e5c29d8e" },
        "rulesets[name=\"ci\"].bypass_actors" = { owned = "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945" },
        "rulesets[name=\"ci\"].conditions" = { owned = "e7cd9f1f298c8048e74d304de6f73be077701353caa4cc0c01bd19e0ce5a376a" },
        "rulesets[name=\"ci\"].enforcement" = { owned = "db0fb2bf5ebc424454c3e11b5ee8bfb43af24a52e561aa49e94143831dc6fd93" },
        "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"]" = { owned = "93cb6910f51f24cd3c4bdc4cb25a543fd547c677da98fceb6dcaf50df9148536" },
        "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"].parameters" = { owned = "876041c54d86c314e72d1c49bac0d85d625538e617b3cb2276bee135a687c4f5" },
        "rulesets[name=\"ci\"].target" = { owned = "fcce49047e714afffc4f1581b5ce472263ed7631521c9c8d5bcded98d3988d6d" },
        version = { owned = "6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b" },
      },
      containers = [
        "actions",
        "rulesets",
        "rulesets[name=\"ci\"]",
        "rulesets[name=\"ci\"].rules",
        "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"]",
      ],
    },
    origins = {
      "actions.can_approve_pull_request_reviews" = "gh-settings/gh-settings.actions.can_approve_pull_request_reviews",
      "actions.default_workflow_permissions" = "gh-settings/gh-settings.actions.default_workflow_permissions",
      "rulesets[name=\"ci\"]" = "gh-settings/gh-settings.rulesets.ci",
      "rulesets[name=\"ci\"].bypass_actors" = "gh-settings/gh-settings.rulesets.ci.bypass_actors",
      "rulesets[name=\"ci\"].conditions" = "gh-settings/gh-settings.rulesets.ci.conditions",
      "rulesets[name=\"ci\"].enforcement" = "gh-settings/gh-settings.rulesets.ci.enforcement",
      "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"]" = "gh-settings/gh-settings.rulesets.ci.rules.required_status_checks",
      "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"].parameters" = "gh-settings/gh-settings.rulesets.ci.rules.required_status_checks.parameters",
      "rulesets[name=\"ci\"].target" = "gh-settings/gh-settings.rulesets.ci.target",
      version = "gh-settings/gh-settings.version",
    },
    registries = {
      gh-settings = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
    },
    adopted = [
      "rulesets[name=\"ci\"]",
      "rulesets[name=\"ci\"].bypass_actors",
      "rulesets[name=\"ci\"].conditions",
      "rulesets[name=\"ci\"].enforcement",
      "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"]",
      "rulesets[name=\"ci\"].rules[type=\"required_status_checks\"].parameters",
      "rulesets[name=\"ci\"].target",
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
        "jobs.gate.steps" = { owned = "12bcc43aad076d95e6dcc62a0f253958eefe9ee88bee9ce06424fd4f0f006f19" },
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
      "concurrency.cancel-in-progress" = "github-actions/github-actions.workflow.concurrency.cancel-in-progress",
      "concurrency.group" = "github-actions/github-actions.workflow.concurrency.group",
      "jobs.gate.env.CARGO_INCREMENTAL" = "github-actions/github-actions.workflow.jobs.gate.env.CARGO_INCREMENTAL",
      "jobs.gate.env.MISE_LOCKED" = "github-actions/github-actions.workflow.jobs.gate.env.MISE_LOCKED",
      "jobs.gate.env.MISE_LOCKED_SCOPES" = "github-actions/github-actions.workflow.jobs.gate.env.MISE_LOCKED_SCOPES",
      "jobs.gate.runs-on" = "github-actions/github-actions.workflow.jobs.gate.runs-on",
      "jobs.gate.steps" = "github-actions/github-actions.outputs.\".github/workflows/ci.yml\".jobs.gate.steps",
      "jobs.gate.strategy" = "github-actions/github-actions.workflow.jobs.gate.strategy",
      "jobs.gate.timeout-minutes" = "github-actions/github-actions.workflow.jobs.gate.timeout-minutes",
      name = "github-actions/github-actions.workflow.name",
      on = "github-actions/github-actions.workflow.on",
      "permissions.contents" = "github-actions/github-actions.workflow.permissions.contents",
    },
    registries = {
      github-actions = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
    },
    sources = {
      "jobs.gate.env.CARGO_INCREMENTAL" = 'project,
      "jobs.gate.steps" = 'project,
      "jobs.gate.strategy" = 'project,
    },
    adopted = [
      "jobs.gate.strategy",
    ],
  },
  "hk.pkl" = {
    registries = {
      hk = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
    },
    text = {
      hash = "65b706c047fdef6a72a40ff9fe0b8dc35bd10fda477ad6848418ca4e690d9351",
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
        "tools.arbitre" = { owned = "536c8d78e8a0acbef96c0881c0b313c1dc7090176417df5982b2c7c82423ca16" },
        "tools.hk" = { owned = "3b269e1ece970ba24802d56fa572af6ef4cd3bc14851156a20bd38ac16b527a0" },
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
      "hooks.postinstall" = "hk/hk.mise.hooks.postinstall",
      "settings.experimental" = "mise/mise.settings.experimental",
      "settings.lockfile" = "mise/mise.settings.lockfile",
      "settings.lockfile_platforms[=\"linux-x64\"]" = "mise/mise.settings.lockfile_platforms",
      "settings.lockfile_platforms[=\"macos-arm64\"]" = "mise/mise.settings.lockfile_platforms",
      "tasks.test.depends[=\"test:*\"]" = "mise/mise.tasks.test.depends",
      "tasks.test.description" = "mise/mise.tasks.test.description",
      "tools.\"github:noirbizarre/gh-settings\"" = "gh-settings/gh-settings.mise.tools.\"github:noirbizarre/gh-settings\"",
      "tools.arbitre" = "mise/mise.tools.arbitre",
      "tools.hk" = "hk/hk.mise.tools.hk",
      "tools.shellcheck" = "mise/mise.tools.shellcheck",
      "tools.uv" = "mise/mise.tools.uv",
    },
    registries = {
      gh-settings = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
      hk = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
      mise = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
    },
  },
  "tests/scrut/fixture" = {
    registries = {
      scrut = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
      },
    },
    text = {
      hash = "b028a8ea993e77276980cb3ced8fa28d1cd347c270259decc9e4c6c90a50d9ee",
      origin = "scrut/scrut.outputs.\"tests/scrut/fixture\"",
      source = 'project,
    },
  },
  "tests/scrut/fixture.md" = {
    registries = {
      scrut = {
        registry = "loqui",
        commit = "003becd662f1c7e7a78886002478942f189cfec9",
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
