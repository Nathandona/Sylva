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

### 3. Seeds and weapons worth finding
- [x] Three enemies that fight differently (hollow, thistle, boulder) and one boss, the elder. It leaves a heart-fruit: 20 more health, up to 160
- [x] Seeds in chests and on the stalker. One found again gives health: hollows carry Bloom, thistles Thorn, boulders Frost
- [x] Seeds, health and the weapon in hand are saved between games (`save.rs`, in `~/.local/share/sylva/save.ron`)
- [x] Daggers: cuts, back strikes, a dash, and what each seed does to them
- [x] A root of the heart-tree keeps weapons of the other kinds, and shows them (F). It stands next to the spawn while the clearing is a test zone: move it back in front of the heart-tree later (`rest` in `site.rs`)
- [ ] Playtest the enemies and the daggers (character of each enemy at the top of `foe.rs`, attacks in `arms.rs`, dash and back strikes at the top of `fight.rs`)
- [x] Panel that says what a seed or a weapon does when it is picked up (`notice.rs`)
- [x] Bag (`menu.rs`): the weapon in hand, all seeds with an outline and a clue for those not found, and a cell for each weapon. Texts are in `words.rs`
- [x] Weapons with a power, 1 to 3 seed slots, and a trait when rare. The hero starts with a worn one and one slot (`Gear` in `arms.rs`)
- [x] Enemies and chests that leave weapons, a bag of 10, and a different look for better weapons (chances in `loot.rs`)
- [x] Fourth seed: Ember
- [x] An elite, the stalker: a leap onto where its prey stands (`Attack::Pounce`), two swipes in a row, faster below half health. It waits beside the second chest, off the path to the left
- [ ] Playtest the stalker: is it hard and fair?
- [x] Pause menu and settings (mouse speed, graphics, keys). Volume comes with the sound
- [x] Tips that teach the keys one at a time, when they are of use (`tips.rs`). They can be shown again from the settings
- [ ] Playtest how often weapons come, how strong they get (power 10 to 20) and whether one slot is a good start
- [ ] When the clearing stops being a test zone: the first chest and the root move away from the spawn, and new seeds come from guardians

### 4. Test the hook: plant a seed in the world
- [x] Concept images of the clearing planted with Frost and with Bloom (`~/Pictures/sylva-directions/planted`)
- [x] The elder leaves a heart-seed as long as the region is wild. F at the heart-tree plants it, and the player chooses Frost or Bloom, if found (`region.rs` in the simulation)
- [x] What the player gains: that seed is stronger for good, in every weapon (25% more, `DEEPER` in `arms.rs`, written on the boards)
- [x] The clearing changes around the hero: a wave of colour (`old_forest_frost.ron`, `old_forest_bloom.ron`, `grown.rs`), ice crystals or great lotuses, and one rule each. Frost: the stream is ice, and everyone slides on it. Bloom: lotuses heal whoever stands in them, enemies too, until they are empty
- [x] The price: with Frost, enemies slow whom they hit. With Bloom, a hit on a hero heals the enemies around
- [x] Armor that only a planted region gives: the rime cloak and the lotus hat, left by the elder once something grows
- [ ] Weapons that only a planted region gives
- [x] Playtest: Nathan likes it, it stays as the heart of the game
- [x] The same seed planted in several regions adds less each time: 25%, then 15%, 10% and 5% (`DEEPER` in `arms.rs`)

### 5. Armor
- [x] First numbers for the three styles, at the top of `wear.rs`
- [x] Three pieces, hat, cloak and boots, each one seen on the hero (`clothes.rs`). The sapling stays on every hat: it is the emblem of the game
- [x] A page of the bag for them, with what they give and cost in plain words, and what they take the place of
- [x] One in each chest. Otherwise half of the weapons that would be left are clothes instead, half of those of a kind that is missing, so there are no more drops than before
- [x] Every piece and every weapon found is different, and the boards compare them
- [ ] Playtest each style (`cargo run -- --try armor` gives every piece and saves nothing), then settle the numbers
- [x] Enemies that answer to armor: they call each other, strike in turns from several sides, and learn an attack that is repeated
- [x] One bag for weapons and clothes, and anything in it can be dropped for a friend
- [ ] Playtest the balance from nothing (`cargo run -- --try new`: the save is not touched)
- [ ] Playtest

### 6. Endless world (built, to playtest)
- [x] Terrain that loads around the player and unloads behind (`stream.rs`, `world.rs`)
- [x] Tree and rock detail that follows the player
- [x] Regions, about 440 m apart: each has its heart-tree, its guardian, its chests, its distance from the start and its state, all saved. Roads join the heart-trees
- [x] Biomes that change from region to region with a soft border. One noise (height) chooses between the two there are. Temperature and humidity come with the next biomes
- [x] Second biome: sea of clouds, with the crane, the ram, the bell, the lion that guards it, and the Gale seed. The road behind the first heart-tree leads there. A fall ends on the last firm ground, with a wound
- [x] Enemies stronger with distance, and finds with higher numbers
- [x] Heart-trees as distant landmarks and fast travel
- [x] A compass strip at the top of the screen, a map (M) that fills in as one explores, from which to travel, and a small round map to turn on in the settings
- [x] Larger bags: 6 more places for each region freed from its guardian, up to 48 (`BAG_MORE` in `arms.rs`). Every hero of the game gets them
- [x] Day, night, rain and snow (`hours.rs`, `weather.rs`, colours in `hours.ron`). A day lasts 24 minutes, less than a third of it dark. For the eyes only: no rule of a fight changes
- [x] Places to find, about six in each region, most of them near a road (`finds.rs` in all three crates): camps under a column of smoke, whose chest opens once all who keep it are beaten and which stay empty for good; four gourds of stone to light before the first goes out; springs that heal, then fill again; and waystones, which put every place and every hidden chest of their region on the map
- [x] Life (`fauna.rs`, for the eyes only): deer and hares that flee, magpies that take off, butterflies by day
- [x] On the ground: meadows in flower, mushrooms, stumps and fallen trunks, gourd lights along the roads
- [ ] Playtest: is a camp fair for one hero? Are the four gourds too easy or too hard to light in time (`BURNS`)? Are there enough places, or too many?
- [ ] Playtest: is the walk between two heart-trees too long or too empty? Are the clouds fair? Is the night bright enough?
- [x] Every seed can be planted, in both biomes, each with its look (`_thorn`, `_ember`, `_gale`), its rule for the land (`ground.rs`), its price and a piece of clothing. They come out beside the enemies, where fights are, then all over the region
- [x] Thorn: brambles make whoever touches them bleed, enemies too, and a roll goes through. Hits of enemies make you bleed
- [x] Ember: fire pods explode on everyone 0.9 s after they are touched or shot, and set each other off. Enemies explode 0.8 s after they die
- [x] Gale: a jump in a column of wind carries a hero about 8 m high. Blows of enemies throw much further
- [ ] Playtest: are the brambles, pods and wind useful in a fight, and are the new prices fair? The Gale one near a cliff above all
- [x] Twice as fast and a third of the memory: about 12 ms a frame instead of 22 at 1080p on the Iris Xe (13 in the elder's quake instead of 23), under 700 MB instead of 1.7 GB or more after a minute of play
- [ ] Playtest: do trees or grass visibly change shape as one walks towards them (`SHARP` and `reaches` in `stream.rs`)?

### 7. Full loop
- [ ] Sword and shield, then bow, then dual swords
- [ ] Mastery and a small skill tree for each weapon
- [ ] Red canyon, frozen pines, mushroom hollow, each with enemies, a guardian and seeds, up to 10 or 12 seeds
- [ ] Village with people, a shop and crafting
- [ ] Dungeons, and more kinds of small discoveries between landmarks
- [ ] Glider and climbing
- [ ] Sounds, then music for each biome
- [ ] Gamepad

### 8. Endgame
- [ ] Far regions that change the rules of a fight
- [ ] Neighbouring regions that were planted can combine
- [ ] Rare traits and seeds found only far away
- [ ] Guardians that can be fought again, stronger

### 9. Share it
- [ ] First few minutes that teach the game, and hero customisation
- [ ] Builds for Windows and Linux, and testers other than Nathan
- [ ] Co-op, with the healer
- [ ] Steam page and trailer

## Plan for the classes
Decided on 2026-12-26 unless marked as open.
- **The weapon is the class, and nobody is stuck.** Pick up a staff and you are a mage. Each weapon has its own mastery that grows with use.
- **Seeds change how a weapon behaves**, up to three at a time. The same seed acts differently on each weapon. Finding them is what makes adventures differ.
- **A small skill tree per weapon** (about 10 skills, each branch a choice of one out of two), drawn as a voxel tree that grows. Reset at a heart-tree. Only once changing seeds is fun by itself.
- **Changing the kind of weapon happens at heart-trees only**, never in a fight, so choosing one matters and heart-trees are worth coming back to.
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
| Ember | Shots and roots explode | Third cut and kills set off a blast | Charge leaves fire |

- **Weapons have one power number, 1 to 3 seed slots, and a special trait when rare.** The hero starts with a worn one and a single slot. Better ones look better. No long lists of small percentages.
- **Armor is made for a style, but anyone can wear any of it**, and mix the pieces. Each piece gives one thing and costs one thing, so none is simply the best. Without any, the hero wears a traveller's clothes, which do nothing. Clothes are changed anywhere 4 seconds after the last blow.
- **No two finds are the same, and there is always a better one to look for.** A piece has a number for what it gives (`Wear::range`), its cost is always the same, and a rare one has a charm too: bramble, dew, wind, warmth or shell. Every weapon found has a temper with a number (swift, heavy, light or keen) besides its power, slots and trait. Rare things roll in the better half. With the endless world, far regions will give higher numbers. There is never a single best item, only the best for a build.

| | Hat | Cloak | Boots |
|---|---|---|---|
| Silk, to cast (each: blows hurt 15% more) | Stamina back 25 to 60% faster | Heavy attacks cost 20 to 50% less stamina | Attacking slows the steps 40 to 100% less |
| Leather, to roll | 25 to 65% more damage right after a roll, 15% less otherwise | Rolls cost 25 to 60% less, wounds close later | Rolls 15 to 40% further, thrown twice as far |
| Bark, to stand | Attacks are not interrupted, blows hurt 5 to 25% less meanwhile, stamina back 30% slower | Blows hurt 10 to 30% less, 12% slower | Pushed 40 to 100% less, no sliding on ice, rolls 25% shorter |
| Planted region | Lotus (Bloom): healing gives 25 to 60% more, wounds never close by themselves | Rime (Frost): whoever strikes up close freezes for 0.8 to 1.6 s, blows hurt 15% more | Briar (Thorn): enemies a roll goes past bleed for 2 to 5 s, blows hurt 15% more |
| Planted region | Crane (Gale): attacks reach 12 to 30% further, thrown twice as far | Cinder (Ember): each roll leaves an explosion, 40 to 90% of a heavy attack, rolls cost 50% more | |

- **About 10 to 12 seeds in the end**, some found only in one biome. The game says what a seed does when it is picked up, and a page lists them all, with an outline for those not found.
- **Few drops, so that each one is news** (`Luck` in `loot.rs`). What is left depends on who was beaten, not on how many: an ordinary enemy leaves a weapon one time in forty, never a rare one. A stalker does one time in four (the first always), and two in five of those are rare. The elder always leaves a rare one. New seeds never come from ordinary enemies: in the clearing, Ember, Frost and Thorn are in the three chests and the stalker leaves Bloom. Every other chest holds one thing: rarer in a ring of gourds (seven in ten) than in a camp (one in two) or in a hidden one (four in ten). A seed everyone has is left one time in eight, for a little health. Chests stay open for good (`opened` in `save.ron`: empty it to fill them again).
- **F takes everything**: chests, weapons, seeds, heart-fruits, the closest first (`in_reach` in `loot.rs`, asked by the rules, the sign and the menu alike). Nothing is picked up by walking over it, so nobody takes a thing by accident.
- **A hero carries one kind of weapon, and the heart-tree keeps the others.** A better one of the same kind can be taken from the bag anywhere, 4 seconds after the last blow, so that finding one is a joy at once. Weapons and clothes can be dropped, even those that are worn: they stay on the ground until the game is closed, and any hero can take them. Weapons of another kind go to the tree by themselves, and taking one there is how a hero changes class.
- The five traits: winter (the third hit in a row freezes), reaper (more damage to weak enemies), spring (charges faster), harvest (kills heal), breath (attacks cost half the stamina). See `Knack` in `arms.rs`.

- **One bag** (`BAG` in `arms.rs`, 24 cells, more as regions are freed) for the weapons of the kind in hand and the clothes that are not worn. What is on stands above it, and seeds only say what they do in the weapon in hand.
- **Hard, but fair, and playable alone.** Enemies are hard through what they do, not through long health bars. Whoever sees a hero calls those within 9 m, except for the elder and the stalker, who stay out of it. Two at most strike the same hero, never less than 0.45 s apart, so each blow can be dodged. An enemy hurt 3 or 4 times in a row by the same kind of attack (light or heavy) leaps aside from the next one; the elder and the boulder strike back sooner instead. Changing attacks makes them forget. All in `foe.rs`. Fights are tuned for one hero, then scaled up in co-op: more enemies first, tougher guardians second. Later: a price for dying, friends who can revive each other, and drops of one's own for each player.

Hook, agreed on 2026-12-26 but still to be tested in step 4: **seeds change the world as they change a weapon.** Seeds that were found stay for good, and planting never takes one out of the weapon. A guardian leaves one heart-seed the first time it is beaten. It is planted in the heart-tree of that region, and the player chooses which of the seeds already found it becomes: one per region, and it stays. Changing it takes a stronger version of the guardian (not built yet). Each region planted makes its seed stronger for every hero, so the choice is part of a build: the same seed everywhere, or a mix. In co-op the group plants it together. Regions not yet planted are wild: stranger and more dangerous, never grey.

Open: on death, drop the seeds that are not planted?

The order is the one of the list above.

## Ideas
- Nights that matter: something that only comes out in the dark, or a seed that only opens under the moon.

## Known limits
- Objects outside the camera's view are skipped. Objects hidden behind others are still drawn.
- What is dropped on the ground is lost when the game is closed.
- No sound or gamepad yet: they need `alsa-lib-devel` and `systemd-devel` installed.
