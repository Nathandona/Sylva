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

### 2. First fight
- [x] One weapon with a light and a heavy attack
- [x] One enemy that chases, warns before it hits, and can die
- [x] Health, stamina, damage, a roll that avoids hits, target lock
- [x] Impact: short freeze, knockback, particles, camera shake
- [x] Death and return to a safe place
- [x] Health and stamina bars, bodies that break into voxels
- [ ] Playtest and tune the fight (numbers are in `Attack::blow` in `arms.rs` and at the top of `foe.rs`)
- [x] The mage: bolts, roots, a push, and three seeds to try (Frost, Thorn, Bloom)
- [ ] Basic sounds
- [ ] Gamepad

### 3. Reasons to continue (now)
- [x] Seeds dropped by enemies: hollows carry Bloom, thistles Thorn, boulders Frost. One found again gives health
- [ ] Loot on the ground, inventory, equipment that shows on the hero
- [ ] Levels and a few skills
- [x] Three enemies that fight differently (hollow, thistle, boulder) and one boss, the elder. It leaves a heart-fruit: 20 more health, up to 160
- [ ] Playtest them (character of each at the top of `foe.rs`, attacks in `arms.rs`)
- [x] Seeds and health are saved between games (`save.rs`, in `~/.local/share/sylva/save.ron`)
- [x] Daggers: cuts, back strikes, a dash, and what each seed does to them
- [x] A root of the heart-tree keeps the other weapon and swaps it (F). It stands next to the spawn while the clearing is a test zone: move it back in front of the heart-tree later (`rest` in `clearing.rs`)
- [ ] Playtest the daggers (numbers in `arms.rs` and at the top of `fight.rs`)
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

## Plan for the classes
Decided on 2026-12-26 unless marked as open.
- **The weapon is the class, and nobody is stuck.** Pick up a staff and you are a mage. Each weapon has its own mastery that grows with use.
- **Seeds change how a weapon behaves**, up to three at a time. The same seed acts differently on each weapon. Finding them is what makes adventures differ.
- **A small skill tree per weapon** (about 10 skills, each branch a choice of one out of two), drawn as a voxel tree that grows. Reset at a heart-tree. Only once changing seeds is fun by itself.
- **Weapons are swapped at heart-trees only**, never in a fight, so choosing one matters and heart-trees are worth coming back to.
- **Healing is a seed (Bloom) for now.** The healer class comes with co-op.

| Weapon | Class | What sets it apart | When |
|---|---|---|---|
| Staff | Mage | Controls space from medium range | now |
| Daggers | Assassin | Dashes, strikes from behind | now |
| Sword and shield | Knight | Blocks and parries | later |
| Dual swords | Blade dancer | Faster the longer it hits without being hit | later |
| Bow | Hunter | Long range, charged shots, weak spots | later |
| Bell or flute | Healer | Heals and strengthens, sound waves that push | with co-op |

| Seed | Staff | Daggers | Sword and shield |
|---|---|---|---|
| Frost | Shots slow, roots hold | Dash leaves ice | Parry freezes the attacker |
| Thorn | Shots and roots split in three | Cuts bleed | Block hurts the attacker |
| Bloom | Hits heal, roots leave a healing patch | Strike from behind heals | Perfect parry heals |
| Ember | Shots explode | Kills set off a blast | Charge leaves fire |

- **Weapons have one power number, 1 to 3 seed slots, and a special trait when rare.** The hero starts with a worn one and a single slot. Better ones look better. No long lists of small percentages.
- **About 10 to 12 seeds in the end**, some found only in one biome. The game says what a seed does when it is picked up, and a page lists them all, with an outline for those not found.
- Next: the panel and page for seeds, then weapons with power and slots, then the endless world.

Endgame, suggested and not decided: regions far from the start are withered, stronger, and change the rules of a fight. Beating the guardian brings the heart-tree and its region back to life, then opens a harder one further out. Rewards are new traits and seeds more than bigger numbers.

Open: on death, drop the seeds that are not planted?

Order: seed panel, weapons with power and slots, endless world and sea of clouds, other weapons one at a time, co-op with the healer. Sound when Nathan asks for it.

## Ideas
- **Sea of clouds** biome (second biome): very high peaks standing out of a flat layer of cloud, with floating islands as rare landmarks. Peaks fit the terrain as it is; floating islands need ground above ground, so they should be separate objects with their own floor, like the bridge.

## Known limits
- The world stops 58 m from the middle of the clearing.
- Objects outside the camera's view are skipped (about two thirds of them, 7 ms saved). Objects hidden behind others are still drawn.
- Tree detail is chosen once, by distance from the clearing, not from the player.
- No sound or gamepad yet: they need `alsa-lib-devel` and `systemd-devel` installed.
- The hook (living forest, corrupted regions losing their colour) is suggested, not decided.
