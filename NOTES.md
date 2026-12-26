# Status

## 2026-12-26: restart in Rust
- New start, merged into `main`, built on top of the last C++ version (`ef22996`, also on `archive/cpp-latest`).
- Decided: Rust + Bevy, no digging, solo first with co-op kept possible, blue-green landscape art direction with a light Chinese touch.
- Concept images are in `~/Pictures/sylva-directions`. They predate the Chinese direction.

## Milestones
1. **Clearing** (now): walk around one place that looks right.
2. Combat: one weapon, one enemy, dodge, loot.
3. World: streamed terrain, distance detail that follows the player, second biome.
4. Loop: town, dungeon, boss, saves.

## Ideas
- **Sea of clouds** biome (asked for by Nathan, candidate for the second biome): very high peaks standing out of a flat layer of cloud, with floating islands as rare landmarks. Peaks fit the terrain as it is; floating islands need ground above ground, so they should be separate objects with their own floor, like the bridge.

## Known limits
- The world stops 58 m from the middle of the clearing.
- Objects outside the camera's view are skipped (about two thirds of them, 7 ms saved). Objects hidden behind others are still drawn.
- Tree detail is chosen once, by distance from the clearing, not from the player.
- No sound or gamepad yet: they need `alsa-lib-devel` and `systemd-devel` installed.
- The hook (living forest, corrupted regions losing their colour) is suggested, not decided.
