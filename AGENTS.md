# Notes for AI coding agents

This project is a port of [Marlow's Crystal Optimizer](https://modrinth.com/mod/marlow-crystal-optimizer) (MIT) to Sunrise. Read `README.md` first.

## Where things are

- `src/lib.rs`: the `Hooks` impl. Each `TODO` says what the original did in that hook.
- `sunrise-mod.toml`: the manifest, pinned to the Sunrise build Dec 2 (814d486).
- `.sunrise/sdk/`: the pinned SDK, fetched the first time the mod tool runs. In `.sunrise/sdk/api/crates/sunrise-mod-vocab/`: `src/hooks/` has one file per hook, `src/host/` the host functions (`host.x(...)`), and `generated/` the methods on handles such as `PlayerRef` and `MenuRef`.

## Rules

1. **Port from the original's public source code** at https://github.com/Bram1903/MarlowsCrystalOptimizer, which its MIT license allows. **Never decompile the jar.**
2. **Only use names that exist in the pinned SDK.** Look a hook or function up in `.sunrise/sdk/` before you use it; don't guess. If Sunrise has no API for something, leave a `// TODO:` saying so instead of faking it. If the mod tool can't fetch the SDK, stop and tell the person you work for: don't pin another build or copy an SDK from somewhere else to get around it.
3. **Keep the credits.** Leave the original's license (`LICENSE`, when there is one) and the `credits` line in `sunrise-mod.toml` as they are, and keep the project's license the same as the original's.
4. **Change the manifest only where it says TODO** (your name in `authors`). Keep the pinned build unless the person you work for picks another one.
5. **It isn't done until it was tested in game.** Say what you couldn't port or test.

## Checking your work

Run `cargo sunrise-mod check` after every edit, then `cargo sunrise-mod build`. Fix every error and warning they give. Sunrise's page for coding agents, <https://playsunrise.net/docs/modding/for-agents>, says how to install the tool and where to look things up. Then the person you work for tests it in game.
