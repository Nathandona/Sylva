# Status

## 2026-12-26: restart in Rust
- New start, merged into `main`, built on top of the last C++ version (`ef22996`, also on `archive/cpp-latest`).
- Decided: Rust + Bevy, no digging, solo first with co-op kept possible, blue-green landscape art direction with a light Chinese touch.
- Concept images are in `~/Pictures/sylva-directions`. They predate the Chinese direction.

## To do
In order. Each step should be playable before the next one starts.

### 1. Clearing
- [x] Forest clearing, stream, bridge, heart-tree
- [x] Walk, run, jump, roll, third-person camera
- [x] Playtest and tune the camera, movement and roll

### 2. First fight (now)
- [x] One weapon with a light and a heavy attack
- [x] One enemy that chases, warns before it hits, and can die
- [x] Health, stamina, damage, a roll that avoids hits, target lock
- [x] Impact: short freeze, knockback, particles, camera shake
- [x] Death and return to a safe place
- [x] Health and stamina bars, bodies that break into voxels
- [ ] Playtest and tune the fight (numbers are in `Attack::blow` in `fight.rs` and at the top of `foe.rs`)
- [ ] Basic sounds
- [ ] Gamepad

### 3. Reasons to continue
- [ ] Loot on the ground, inventory, equipment that shows on the hero
- [ ] Levels and a few skills
- [ ] 3 or 4 enemies that fight differently, and one boss
- [ ] Save and load
- [ ] Pause menu and settings (mouse speed, volume, graphics, keys)

### 4. Endless world
- [ ] Terrain that loads around the player and unloads behind
- [ ] Tree and rock detail that follows the player
- [ ] Biome map from noise (temperature, humidity, height) with soft borders
- [ ] Second biome: sea of clouds
- [ ] Heart-trees as distant landmarks and fast travel
- [ ] Map and compass
- [ ] Day, night and weather

### 5. Full loop
- [ ] Village with people, a shop and crafting
- [ ] Quests, camps and small discoveries between landmarks
- [ ] Dungeon with a boss
- [ ] Glider and climbing
- [ ] Red canyon, frozen pines, mushroom hollow
- [ ] Music and ambient sound for each biome
- [ ] Choose the hook (living forest, regions losing their colour) and tell the story through it

### 6. Share it
- [ ] Hero customisation and a first few minutes that teach the game
- [ ] Builds for Windows and Linux, and testers other than Nathan
- [ ] Co-op
- [ ] Steam page and trailer

## Ideas
- **Sea of clouds** biome (second biome): very high peaks standing out of a flat layer of cloud, with floating islands as rare landmarks. Peaks fit the terrain as it is; floating islands need ground above ground, so they should be separate objects with their own floor, like the bridge.

## Known limits
- The world stops 58 m from the middle of the clearing.
- Objects outside the camera's view are skipped (about two thirds of them, 7 ms saved). Objects hidden behind others are still drawn.
- Tree detail is chosen once, by distance from the clearing, not from the player.
- No sound or gamepad yet: they need `alsa-lib-devel` and `systemd-devel` installed.
- The hook (living forest, corrupted regions losing their colour) is suggested, not decided.
