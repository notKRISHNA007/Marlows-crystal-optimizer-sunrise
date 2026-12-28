# Marlow's Crystal Optimizer for Sunrise

Ported to Sunrise by Krishna. The original [Marlow's Crystal Optimizer](https://modrinth.com/mod/marlow-crystal-optimizer) (MIT) is by Bram and Marlow. Not affiliated with the original.

![A crystal is hit, disappears at once, and the next one is placed](page/demo.gif)

> **Playing on servers?** This Sunrise build needs one extra line in `sunrise-mods.txt`, or most servers refuse you. See [Joining servers](#joining-servers).

## What it does

An end crystal you break disappears at once instead of when the server answers, and you can aim and place past it right away. The crystal is hidden, never removed. If the server didn't accept the hit, it shows again, at the latest after 30 ticks (1.5 seconds).

It only hides crystals your hit would really break, and it is client-side. A server can turn it off for its players with the original mod's opt-out message.

The settings are in **Options > Mods**:

- **Keep Render**: keep drawing a broken crystal until the server removes it.
- **Update Source** and **Experimental Builds**: where to look for new versions of the original mod.

## Install

This is a native mod for exactly one Sunrise build: Dec 2 (`814d486`).

1. Download [`download/marlowcrystal.smod`](download/marlowcrystal.smod) and install that Sunrise build in the launcher: beside **Play**, choose **A specific version…**, turn on **Dev** and pick `814d486`.
2. With a profile on that build, open **Mods**, then the **Installed** tab, and choose **Add from source** > **Local `.smod` file**.
3. The launcher warns that the mod is unreviewed native code. Choose **Install unreviewed mod**, turn the mod on and start the game.

### Joining servers

Do this once, or joining most servers fails with `incompatible payload geckolib:block_entity_anim_trigger`:

1. Close the game.
2. In the launcher, go to **Home**, open your profile's menu and choose **Open profile folder**.
3. Open `sunrise-mods.txt` in a text editor. If it isn't there, create it (not `sunrise-mods.txt.txt`).
4. Add this on its own line and keep the other lines:

   ```
   mod.geckolib:false
   ```

5. Save and start the game.

This is a Sunrise problem, not one of this mod: with any native mod installed, this Sunrise build also switches on its GeckoLib library, then refuses every server that doesn't have it. The line switches GeckoLib off, which this mod doesn't need. A mod can't do it for you. A mod that needs GeckoLib switches it back on, and a server that uses GeckoLib needs the line removed.

### Building it yourself

Run `cargo sunrise-mod build` with the mod tool of the same Sunrise build. A newer tool packs a manifest that this build refuses (``unknown field `game` ``).

## Differences from the original

The port follows version 2.0.1 of the original's source. These parts differ because Sunrise works differently:

- Hidden crystals still show their F3+B hitbox. Sunrise has no way for a mod to change that in this build.
- Sunrise doesn't tell a mod which entity an attack packet is for. If another mod attacks something else during the same click, the wrong crystal could be hidden, for at most 30 ticks.
- Piercing attacks (spears) don't hide crystals.
- That the server rejected a hit is noticed at the next tick or click, not the moment its answer arrives.
- Settings are kept by Sunrise, so there is no `marlowcrystal.json` and no YACL or Cloth Config screen.
- A new version is only written to the log. It is a version of the original mod, not of this port.
- The mod tells the server about itself after joining, not while connecting. Its version message says 2.0.1, with a loader number that is neither Fabric nor NeoForge.
- A malformed challenge message is ignored with a warning in the log; the original disconnects.

## Testing

`cargo test` runs the tests that need no game. To play it, make the resources from your own Minecraft 26.3 as described in [Sunrise's guide](https://playsunrise.net/docs/modding/start/first-mod), then run:

```sh
cargo sunrise-mod run --resources <folder>
```

On a server, try these:

1. Break a crystal and place a new one on the same obsidian as fast as you can.
2. Break two crystals that stand one behind the other.
3. Do 1 again with the crystals in the off hand and a sword in the main hand.
4. Hit a crystal where the server forbids it (spawn protection, for example). It has to come back.
5. Turn on Keep Render: the crystal stays visible, and you can still place past it.
6. Turn the mod off in Options > Mods: everything is as without it.

## How it's built

- `src/crystals.rs` and `src/kept.rs`: which crystals are hidden, and what happens on a click.
- `src/mixins/`: the code that runs inside the game. The click functions accept no mixin in this build, so the hooks enter the game through a small setter (`request.rs`, `support.rs`).
- `src/attack_damage.rs`: whether a hit breaks a crystal.
- `src/session.rs`, `src/protocol.rs`, `src/notice.rs`: the messages to and from the server.
- `src/settings.rs`, `src/update.rs`, `src/version.rs`: the settings and the update check.

## Publishing

The page in Sunrise's registry comes from `page.toml` and `page/`. **Don't release for Sunrise `814d486`.** Since Dec 21 the registry's release workflow packs with a tool that writes a `game` line into the manifest, and that build refuses it (``unknown field `game` ``). Move the mod to a newer Sunrise build first. Until then, `download/marlowcrystal.smod` is the way to install it.

Before the first release:

1. Test the mod in game, see [Testing](#testing).
2. Check the pictures in `page/` and their captions in `page.toml`. The registry takes PNG and JPEG only, so `page/demo.png` is the animated PNG of `page/demo.gif`.
3. Make this repository public and register it at <https://playsunrise.net/mods/submit>.
4. Run `cargo sunrise-mod release patch --check`, then the same without `--check`. It sets the version, pushes the tag, and GitHub builds the release.

## License

MIT, as the original. See [LICENSE](LICENSE).
