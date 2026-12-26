# Status

## 2026-12-26: restart in Rust
- New start on `rust-clearing`, built on top of the last C++ version (`ef22996`, also on `archive/cpp-latest`).
- Decided: Rust + Bevy, no digging, solo first with co-op kept possible, blue-green landscape art direction with a light Chinese touch.
- Concept images are in `~/Pictures/sylva-directions`. They predate the Chinese direction.

## Milestones
1. **Clearing** (now): walk around one place that looks right.
2. Combat: one weapon, one enemy, dodge, loot.
3. World: streamed terrain, distance detail that follows the player, second biome.
4. Loop: town, dungeon, boss, saves.

## Known limits
- The world stops 58 m from the middle of the clearing.
- Objects outside the camera's view are skipped (about two thirds of them, 7 ms saved). Objects hidden behind others are still drawn.
- Tree detail is chosen once, by distance from the clearing, not from the player.
- No sound or gamepad yet: they need `alsa-lib-devel` and `systemd-devel` installed.
- The hook (living forest, corrupted regions losing their colour) is suggested, not decided.
