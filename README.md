# Marlow's Crystal Optimizer for Sunrise

Port of Marlow's Crystal Optimizer by Bram, Marlow (MIT, https://modrinth.com/mod/marlow-crystal-optimizer). Not affiliated with Marlow's Crystal Optimizer.

> **Not finished.** This project was made from [Marlow's Crystal Optimizer](https://modrinth.com/mod/marlow-crystal-optimizer)'s Fabric jar: the hooks are in place, but no logic is ported yet. Do the TODOs in `src/lib.rs`, port what is listed below, and test the mod in game before publishing it.

## License

MIT, as the original. **TODO:** the jar had no license file; add the original's license text as `LICENSE`.

## Sunrise build

Pinned to the Sunrise build Dec 2 (814d486) in `sunrise-mod.toml`.

## Not ported

No mapping yet (find the Sunrise way by hand):

- `net.minecraft.world.entity.boss.enderdragon.EndCrystal`: blockPosition, isRemoved
- `com.terraformersmc.modmenu.api.UpdateChannel`: RELEASE
- `net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents`: DISCONNECT
- `net.minecraft.client.multiplayer.prediction.BlockStatePredictionHandler`: currentSequence
- `com.terraformersmc.modmenu.api.UpdateInfo`
- `net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents$Disconnect`

Mixin targets not in the library yet:

- `net.minecraft.world.entity.boss.enderdragon.EndCrystal`
- `net.minecraft.world.item.EndCrystalItem#useOn`

