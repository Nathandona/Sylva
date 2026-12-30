# Status

## 2026-12-26: restart in Rust
- New start, merged into `main`, built on top of the last C++ version (`ef22996`).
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
- [x] Pause menu and settings (mouse speed, graphics, keys). Volumes are under "Sound" in the settings
- [x] Tips that teach the keys one at a time, when they are of use (`tips.rs`). They can be shown again from the settings
- [ ] Playtest how often weapons come, how strong they get (power 10 to 20) and whether one slot is a good start

### 4. Test the hook: plant a seed in the world
- [x] Concept images of the clearing planted with Frost and with Bloom (`~/Pictures/sylva-directions/planted`)
- [x] The elder leaves a heart-seed as long as the region is wild. F at the heart-tree plants it, and the player chooses Frost or Bloom, if found (`region.rs` in the simulation)
- [x] What the player gains: that seed is stronger for good, in every weapon (25% more, `DEEPER` in `arms.rs`, written on the boards)
- [x] The clearing changes around the hero: a wave of colour (`old_forest_frost.ron`, `old_forest_bloom.ron`, `grown.rs`), ice crystals or great lotuses, and one rule each. Frost: the stream is ice, and everyone slides on it. Bloom: lotuses heal whoever stands in them, enemies too, until they are empty
- [x] The price: with Frost, enemies slow whom they hit. With Bloom, a hit on a hero heals the enemies around
- [x] Armor that only a planted region gives: the rime cloak and the lotus hat, left by the elder once something grows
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
- [x] Biomes that change from region to region with a soft border. One noise (height) chooses the sea of clouds and a second (dryness) the red canyon
- [x] Second biome: sea of clouds, with the crane, the ram, the bell, the lion that guards it, and the Gale seed. The road behind the first heart-tree leads there. A fall ends on the last firm ground, with a wound
- [x] Enemies stronger with distance, and finds with higher numbers
- [x] Heart-trees as distant landmarks and fast travel
- [x] A small map in relief at the top right with the name of the land, a map (M) that fills in as one explores, from which to travel
- [x] The map opens wider and shows every region around with its borders. Land nobody has seen is dark, without its roads, peaks or places (`Sight` in `chart.rs`)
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
- [x] Nathan saw the land change shape while walking (2026-12-28). One level of detail now passes into the next over half a second, grass comes out of the ground, and `--monkey swap` measures what still jumps
- [ ] Playtest: is it calm enough now (`TAKES` in `fade.rs`, `reaches` in `stream.rs`)?

### 7. Depth of the fight: sap and spells
Decided on 2026-12-27: depth before new classes. The numbers are first guesses, to be settled by playing.
The rules are in `spell.rs` of the simulation, and what they look like in `spells.rs` of the client. All of it is built, none of it is played yet: `cargo run -- --try spells`.
- [x] **Sap**, a second bar of 100, empty at first. It never fills by itself: light hit 3, heavy hit 8, perfect dodge 20, shot sent back 25, reaction 10. A spell costs 40 to 60
- [x] **One spell for each seed in the weapon**, on Q, E and R in the order of the slots (since the skill tree, the keys hold any three spells known). A spell is one idea, and each weapon only changes how it comes out, so a new class does not need five new spells from nothing
- [x] **Perfect dodge**: a blow that would have landed in the first 0.15 s of a roll gives sap and leaves its owner open for a second. Time never slows, because of co-op
- [x] **Reactions.** Only spells prepare an enemy, and only a blow or another spell sets it off, so that none happens by accident. It works between two heroes. Shatter: heavy attack on a frozen enemy. Ignite: fire on a bleeding one deals the rest of the bleeding at once. Firestorm: wind carries fire to the others. Slam: thrown into a tree or another enemy, it is stunned
- [x] The push of the staff sends shots back
- [x] Seeds are changed out of fights only, like weapons, and from the bag. Keys 1 to 5 are free again
- [x] First test: staff only, with Frost, Ember and Gale, and `--try spells` that gives a weapon with three slots
- [x] Then Thorn and Bloom, then all five for the daggers
- [ ] Playtest: is each spell worth its price, is sap drawn fast enough, can the marks on an enemy be read in the thick of a fight, and do the daggers' leaps feel good with the camera?

| Seed | Spell | Staff | Daggers |
|---|---|---|---|
| Frost | Ice prison | Placed at a distance | Around the hero, who leaps back |
| Thorn | Brambles | A wall across the way | A trail behind the dash |
| Bloom | Lotus | A healing circle to hold | Drains whoever is marked |
| Ember | Fire seed | A blast that falls from above | Stuck on an enemy, set off by the next strike in the back |
| Gale | Whirlwind | Pulls enemies together | Throws the hero up, for a strike from above |

**Go on when** the staff test is more fun than the fight of today, and spells are used by choice and not as soon as they are ready.

### 8. Risk
- [x] **Health never comes back by itself.** Three flasks, 40% of health each, a second to drink while walking slowly. A fourth and a fifth come with the second and fourth region freed. Heart-trees fill them, and springs do too
- [x] Ordinary enemies stay beaten until a hero rests at a heart-tree, instead of coming back after 25 s
- [x] **Bloom gives back only health lost in the last 5 seconds**: strike back at once or lose it. Otherwise weak enemies would be walking flasks
- [x] Other rules that change with it: the leather cloak and the lotus hat need a new cost, and Harvest, lotuses and seeds found again need new numbers
- [x] **Dying** leaves the sap and any heart-seed where the hero fell, under a light seen from afar and on the map. The heart-seed waits there for good and is saved. Weapons, clothes and seeds are never lost
- [x] In co-op: friends revive each other

**Go on when** Nathan sometimes turns back to a heart-tree by choice, and a death makes them want to try again at once.

### 9. Enemies worth reading
- [x] Two or three attacks for each ordinary enemy instead of one: a delayed one, a low sweep to jump over, two in a row. All are announced, with a sign of their own for each kind
- [x] **Balance**, a bar on guardians, stalkers and elites, filled by heavy attacks, reactions, perfect dodges and shots sent back, emptied by time. Once full they fall for 3 seconds. It replaces the flinch every 6 seconds
- [x] Groups with roles: one that shields, one that heals, one that calls. Which to beat first becomes a question
- [x] A real second phase for the elder and the lion: new attacks and a changed arena, not only more speed
- [x] Elites of every ordinary enemy, each with one rule of its own
- [x] Enemies answer to spells: some break ice, some are fed by fire
- [x] Something that only comes out at night, and leaves what the day does not

**Go on when** each enemy is beaten in its own way, and the same light combo no longer beats all of them.

### 10. First sounds
- [x] Hits, spells, perfect dodge, and warnings that can be heard from behind. Then steps, wind and water (all made in code; to playtest by ear: balance of the volumes, the warning, the ten spells)

### 10b. What Nathan found missing (2026-12-27)
Before the sword and shield. In his words: moving is boring, the world is flat, the last boss and the bag feel cheap, and something flashes on the screen.
- [x] Flashes on the screen while the land loads (`--monkey flash` looks for them)
- [x] **Moving is fun**: a glider, columns of rising air (`drafts.rs`), climbing, and a stride that grows on long runs
- [ ] Playtest: does the glider feel right (dive, pull, A and D), is climbing ever unwanted, can the drafts be seen well enough (`--try glide`)
- [x] **Height**: massifs, cliffs and valleys everywhere, and islands above the clouds that one can stand on, with something worth it on top
  - Built: massifs 56 to 82 m where four regions meet (cliffs of up to about 14 m with ledges, faces never above 21 m), 5 to 9 islands in one or two chains above each cloud region with an arch, one more chest a region (crown or highest island), 3 to 6 drafts a region. Rock overhead stops whoever rises (`raised` in `movement.rs`). To playtest: the climbs and the glides between islands
- [x] **The Gardener again**: a colossus in a garden of raked stone under the roots of the First Tree, instead of a man on a lawn
- [x] **A bag that looks like it belongs to a hard game**: the hero in the middle, large pieces, real comparisons, darker boards
- [x] Numbers of the fight against those of other games of the kind: a roll protects for 0.52 s (Elden Ring 0.47), a drink takes 1 s (Dark Souls 2 about 2). By calculation an ordinary enemy takes 6 to 9 light hits and kills in 5 or 6, from the start to the First Tree. Beyond it, enemies and finds stop growing (`growth` in `foe.rs`): they used to kill in one or two
- [x] A player made of numbers (human reactions and mistakes) fights hundreds of times, to settle difficulty while nobody can play (`docs/balance.md`: enemies are far hardier; guardians are still won too often by a usual player, and the first hour is too short)

### 10c. The order from here (2026-12-27)
Nathan cannot play for now and asked to go on by measuring. Cube World, the closest game to this one, was blamed for having no goal, for first hours where everything kills you, and for gear that became useless in the next region.
1. [ ] **The first hour**: it teaches the game, the first fights are fair, and a first seed is planted early
   - [x] Each new journey starts somewhere else, by its seed (asked by Nathan): always a calm place, the same for every player of that world. A death still brings back to a heart-tree (before the first one is reached, to the start)
   - [x] The chest and the root for tests leave the start, and the stalker and the elder are no longer 40 m from it
   - [x] The road from the start teaches one thing at a time (hollow, chest with a first seed, boulder, thistle and rock, spring, two together), and a line says what to do next
   - [ ] Playtest: is each lesson understood? How long to the first heart-seed? (by distances and fights, less than the 15 to 25 minutes hoped for)
2. [ ] **Regions with a character** (Nathan, 2026-12-28: "it looks repetitive"). Two regions of one biome look the same today. Each biome gets 4 or 5 kinds of region, chosen by the seed, with their own trees, ground, light, mix of enemies and one landmark seen from afar
   - [x] Forest: old wood, bamboo valley, land of lakes, giant roots to walk under, misty marsh, overgrown ruins
   - [x] Clouds: windy islands, stone arches, drowned temple, fields of white flowers
   - [x] Canyon: mesas, deep gorge, salt flats, forest of pillars, oasis
   - [x] No clear line between two of them (Nathan): the passage from one to the next is long and irregular, in the world as on the map. The lines of the map are gone
   - [ ] Playtest: is each known at a glance, is the landmark seen and walked to, does a border still show?
   - [ ] Then rarer places on the road: a merchant, a lone warrior to duel, a buried temple, a sleeping giant
3. [x] **A reason to go somewhere**: step 12, seeds spread out and neighbours that say what they hold
4. [x] **The mushroom hollow** (step 15), the first new biome, dark and glowing
   - [x] The land, its three kinds of region (great caps one can climb, lantern pools, coral terraces), within two regions of every start
   - [x] The puffball, the shellcap, the glimmer and the moth queen, their elites, sounds and music, the looks of the five planted seeds (tuned by bot, `docs/balance.md`)
   - [ ] Playtest: is the dark readable while fighting, does the lure fool anyone, is the way up onto the caps found?
5. [ ] **Crafting**, proposed and wanted "complex", first version not detailed with him yet: a weapon of three parts (heart, body, binding), few materials that come from how one fights, results that change with what is planted in the region, hidden combinations kept in a book, recipes found in the world, traits grafted from one weapon to another. Staff and daggers, 6 materials and about 10 combinations to begin with
6. [ ] Step 11, then step 14
The first hour comes before anything else.

### 10d. A world worth walking in (decided with Nathan, 2026-12-28)
He finds the regions empty and flat, and the same once one is done. True: each aims for the same six places (2 camps, 2 springs, lanterns, a waystone) and nobody lives there. In this order, before crafting:
First wave, decided with Nathan on 2026-12-29, to be walked by him before the other kinds: the **fort on the red mesas** (climb and fight, a strong elite at the end) and the **sunken temple of the land of lakes** (go in, a puzzle), each with one rare piece for certain, once for each world. Then four small places: a caravan under attack, a cursed shrine, tracks to follow, a tower to climb.
Order decided with Nathan on 2026-12-29: four more great places first, one in each biome (the 12 others little by little after crafting), the look of each agreed with him before it is built, and a shared kit for places. The caravan and the tower are built before his walk, the great places after it.
- [x] First wave built: the fort and the temple (`--try fort`, `--try temple`), with one rare piece for each hero who was there
- [ ] Playtest the fort: is the climb worth it, is the keeper a fair fight alone and in a group, is the hidden way found
- [ ] Playtest the temple: is the trap understood without a word, is the water too slow, does one look for the wheel.
- [ ] Two more second halls for the temple, each with its own trap, once this one is walked
- [ ] **One great place in each region**, of its own kind for each character: seen from afar, gone into, climbed, with a fight or a secret (a fort on the mesas, a sunken temple in the lakes, a nest in the giant roots, a mine in the gorge)
- Decided with Nathan (2026-12-30): the next four great places are a giant nest (giant roots), an abandoned mine (deep gorge), a broken bridge crossed partly by gliding (windy isles) and a climb inside a giant mushroom (great caps). Each great place, the fort and the temple too, has a named item with one special rule
- Agreed with Nathan (2026-12-30), plans and items: nest (false eggs that breathe, a boulder as keeper), mine (goes up inside the rock, lamps lit by hand keep lizards in the ground), bridge (glide, ride the wind, a ram on the deck that climbs back badly hurt, the first across lets down a rope bridge), mushroom (soft caps that throw one up, the light on top is the keeper). Items: Late Sting (fort), Lily boots (temple), Eggshell cloak (nest), Lamp hat (mine), Ram's Fall (bridge), Wandering Light (mushroom). The first place of a kind gives its item, later ones a random rare piece and bring the named weapon up to their power. Each keeper has the elite rule of its kind, each place is painted by its land
- [x] The six named items (`sylva_sim/src/named.rs`, `--try named`, views `named-*`).
- [ ] Playtest the named items: is Late Sting worth taking (bots with daggers win 11 % sooner, with a staff 4 %), are the eggshell and the lamp's price fair, is running on water pleasant. A named item thrown away can be won again in another such place, while the thrown one still lies where it fell
- [ ] Questions for Nathan on the items: does the second strike of Late Sting take the bonus of a dash from behind (not today). The lamp hat costs 1.1 to 2.5 ms a frame at night, measured on a busy machine: to time again when it rests
- [x] The giant nest and the abandoned mine (`--try nest`, `--try mine`)
- [ ] Playtest both: are the eggs that sleep told from the others, is the way up the mine clear, do the lamps make sense without a word, is the camera good in its halls
- [x] A second pass on the mine: the ground a lamp holds is a lit circle, the floor is calm, the mouth has a gantry and a trestle, a buried lizard cannot be struck, a keeper nobody lets near mends (the nest could be shot from its rim), guests are told of the lamps
- [x] The broken bridge (`--try bridge`)
- [x] The giant mushroom (`--try mushroom`), which brings the soft caps: 5 floors of 5 m inside a hollow stem, a great glimmer on top that passes for the light until one is within 5 m, a way round the back by small caps
- [ ] Playtest the mushroom: is the throw pleasant and easy to steer, does the camera hold inside the stem, does the light surprise, is the keeper's dome fair (a new hero wins 78 % and a usual one 98 % on a flat bench, without the edge and the hole)
- [ ] `a_cut_line_keeps_a_guest_in_a_trial_and_going_home_does_not` (`line_tests.rs`) failed once at its first joining (8 s) with every test and two games running at once, then passed 9 times of 9 on a quiet machine
- [ ] Decided with Nathan (2026-12-30), to do after the shrine and the tracks: the bridge's first gap from 6.5 m to about 5 m, the mending of a keeper nobody lets near to 10 % a second after 10 s (6 s and 20 % today), and the sword's all-round sweep also reaches a foe exactly behind
- [ ] Should the ram be stronger (a new hero wins 80 to 94 % on a bench without edges, 58 % against the keeper of the nest): once Nathan has played it
- Decided with Nathan (2026-12-30): **the cursed shrine**, a third of all regions, three bowls to light, each a curse of the far lands and more enemies in its ring; after each one opens the chest or goes on. One bowl gives what a camp does, two better, three a rare piece for certain (the one small place that may). Falling or leaving loses only what was at stake, and it can be tried again the next day. **The tracks**, the regions without a caravan or a tower: footprints to a gentle beast with a chest on its back, reached by standing still when it looks, that runs twice at most and is never fought
- [ ] In work: the three small fixes above
- Left as they are unless Nathan says otherwise (2026-12-30): no shrine in the deep gorges (never flat enough) nor where three laws leave no room for three curses, leaving the game in the middle of a shrine loses the stake, a beast that ran stays where it went
- Bench of the shrine, share of rounds won alone (first, second, third bowl): new 100, 72, 36 %, usual 100, 85, 59 %, good 100, 90, 76 %. A usual pair wins 38 % of the third, four 45 %
- [ ] The mine's mouth is still partly hidden from the road by trees: `shows_mouth` asks the ground only
- [x] The caravan under attack and the tower to climb (`--try caravan`, `--try tower`), about a third of the regions each
- [ ] Playtest both: is the caravan seen from the road, is the tower's way up clear and the camera good on its inner stair
- [x] The tracks to follow (`--try tracks`), in the regions with neither a caravan nor a tower: laid in four of five that should have them (some deep gorges, windy isles and stone arches have no room)
- [ ] Playtest the tracks: are the prints seen from the road, is each sign found within half a minute, is the beast's rhythm (sign 1.5 s, look 2.6 s, seen within 12 m) fair for four and on a real link, does it feel gentle
- Decided with Nathan (2026-12-29): the cart's chest is opened by hand, as a camp's, and hands may climb the lower walls of the tower up to the gallery at 9 m. A quarter of the regions that should have a tower have no room for it
- [ ] Questions for Nathan once he has walked them: is the keeper of the fort too easy (a new hero alone wins 80 % of fights on the bench, against 12 % for the guardian there), is the outside of the temple too much of a plain box, are 8 s of frost on a pad right
- [ ] `--monkey swap` failed once at 0.63 % after the fort and the temple, then passed every time (0.30 to 0.37 %, the limit is 0.45): cause not found
- [x] A shared kit for great places: a new one is a file with its plan and two lines (`AGENTS.md`, "To add a great place")
- [ ] To decide with the next four: each keeper its own elite rule (all have the venom of the scorpion today), and walls painted by their land (`Wall`, `Court` and `Rock` carry the stripes of the canyon everywhere)
- [ ] The network tests built alone (`cargo test -p sylva_net`) let the guest's hero jump by metres on a busy machine (18 of 27 runs), never when built with the whole workspace (0 of 27), on the kit and before it alike. Find which feature differs, and whether a slow computer could show it in the game
- [ ] **About 12 kinds of small places** instead of 4, each region with only some of them (a caravan under attack, a cursed shrine, tracks to follow, a tower to climb, a race on the wind)
- [ ] **Villages, few of them, that grow where a heart-seed is planted**: people come back, the look follows the seed, with a smith (crafting goes there), someone who gives hunts, and a place to meet friends
- [ ] **Height on the way**: hills, cliffs and bridges at the road, not only far from it

### 10e. Cleanup before the places (decided with Nathan, 2026-12-29)
The four crates are well separated, but some functions and files grew too long. The game must not change.
- [x] A fingerprint of fixed fights, to prove that nothing changed
- [x] A file for each new spell, and its long functions split
- [x] A file for each page of the menu
- [x] The other long functions (`capture.rs::run` and `act`, `gardenerfolk.rs::animate` left as they are: they read from top to bottom)
- [x] Named phases for the rules, and Bevy's check for systems whose order is not fixed

### 11. Sword and shield
- [x] Block and parry, which feed sap and balance. Its five spells. Found in chests, as a Wanted prize and in planted regions, taken up at a great tree
- [ ] Playtest (`cargo run -- --try spells` or `armor`): does the knight feel heavy and safe, is the parry too easy or too strict (`PARRY` in `shield.rs`), can one tell which blows a shield stops
- [x] **Mastery through feats**, for each weapon: "ten perfect dodges with daggers", never a number of kills. Each feat opens a choice of one out of two, on their own page of the pause menu. Choices are changed at a heart-tree. (A list of four for each weapon, not yet a voxel tree)
- [ ] Playtest: is each feat understood, can it be done without trying too hard, does each change play differently

### The skill tree (`docs/skills.md`)
- [x] Points from what each hero planted, the page, three spell keys, saves and co-op, with the Bloom and Ember branches whole
- [ ] Playtest: does the page read at a glance, is a branch worth climbing, are Meteor and the sleeping flower fair to use (`--try spells`, then the heart-tree)

### 12. A reason to go there
- [x] **Seeds spread out**: two in the first region (the first chest on the road and one of the glade, two of Ember, Frost and Thorn by the seed of the world). Every other region's guardian keeps one, always the same: all five within two regions of the start, and the four beside it hold different ones
- [ ] The clearing stops being a test zone: the first chest and the root move away from the spawn
- [x] Heart-trees and waystones tell what the neighbouring regions hold: the guardian's seed, the Wanted and their reward, a danger. Read on the map by pointing at a heart-tree, and the goal line names them after the first planting
- [x] **Wanted**: a named elite in each region but the first, one of eight odd rules, a lair off the road, a rare piece or weapon for certain, and they do not come back
- [x] Weapons that only a planted region gives: the first rest at its heart-tree after planting gives one of the kind in hand, with a trait of its seed (Rime, Barbed, Nectar, Sunder, Squall)
- [x] The prize of a Wanted and the weapon of a planted region wait where they fell until taken
- [ ] Playtest: is each odd rule seen in time, are the Wanted too easy for a good player, is the choice of a direction felt
- [ ] Two biomes, one at a time, each with its enemies, guardian and a seed or two: red canyon, then mushroom hollow
- [x] Red canyon, without a seed of its own yet: terraced gorges, arches and towers of rock, a scorpion, a lizard, a whirl and the mantis that opens vents below half health, the looks of all five planted seeds. One neighbour of the first region is always a canyon
- [x] Mushroom hollow, without a seed of its own yet
- [ ] A seed or two found only in the red canyon or in the mushroom hollow
- [ ] Playtest: can the mesas be climbed where one wants to? Are the four of the canyon fair (the sting, the burrow, the vents)? Is there always room to dodge in the gorges?

### 13. The ending
The heart-trees all grew from one, the First Tree. Someone tends it who wants a garden where nothing ever changes: the Gardener. Every seed planted in the wild undoes that work.
- [x] **The First Tree**: about six regions from the start, in a direction that the seed of the world decides, seen from very far
- [ ] Roots close it. **Five regions planted** open them, with at least three different seeds. Each one planted visibly breaks a root and wakes a stronger answer: elites on the roads, then guardians who know a new attack. Built: the roots, the seal and the elites after 1, 3 and 4 plantings. Not built: the guardians' new attack
- [x] The way in: one last place without a spring, where every kind of enemy met so far waits
- [x] **The Gardener fights with the seeds the player planted**: one phase for each of the three most planted, with their spells and their reactions. Two players do not meet the same last fight, and planting was also choosing it
- [x] A last choice: which seed grows in the First Tree. It gives its colour to the ending and one lasting law to the world
- [x] A short ending scene, the time and the deaths, then the world stays open
- [x] **The last fight rebuilt** (2026-12-27): a colossus of pruned wood in a sunk stone garden between the roots, reached by an avenue of clipped trees. Nine blows, each with one answer, the mask brought down by a broken balance, its name and a wide bar, three layers of music, and a death that leaves a living tree
- [ ] Playtest: does the Gardener take 3 to 4 minutes of a good player, is each of its blows and spells read in time, and is the way there worth it (`--try ending` at the way in, `--try gardener` in the arena)
- Aim: 8 to 12 hours the first time

### 14. Endgame
**After the ending, rules grow and numbers do not.** Health and damage of enemies stop growing at the distance of the First Tree, and so does the power of weapons (built: `growth` in `foe.rs`). What gets harder is what one has to do.

- [x] **Far lands** (built, to playtest): beyond the First Tree each region has a law, from 9 out two, from 11 out three, from the seed of the world only (`sylva_worldgen/src/laws.rs`). Two guardians; the fallen rise again unless a reaction felled them; always night; flasks and springs heal nothing, a perfect dodge does; blows carry frost, thorns or wind; the fallen burst; breath only returns standing still; the ground rises under whoever stays put. Told on the map card, under the name of the land and by a notice on crossing; shown by motes in the air and by the sky. Its guardian leaves a weapon at its finest. `--try far`
- [x] **Trials** (built, to playtest), at any freed heart-tree: its guardian again, with hardships chosen on a small board (one flask, swift, time limit, no spells, no helping up, two guardians, great thirst, short breath). Each adds to a score from 1 to 20 that decides the weapon won, once for each better score. The best is kept with the world and seen over the heart-tree and on the map. Nothing is lost by losing. `--try trial`
- [ ] Winning a trial also allows another seed to be planted at that tree
- [ ] **Grafts**: two neighbouring regions planted with different seeds can be joined, and give a grafted seed that takes one slot and has a spell of its own. Frost and Ember: steam that hides. Thorn and Bloom: brambles that feed. Gale and Ember: a wall of fire that walks. Four to begin with, ten in all
- [x] **The Roots**, the run to come back to: rooms under the First Tree in six shapes, seven goals, mixed enemies with roles, elites and laws, a guardian with a hardship every fifth room, 32 gifts, gear after each guardian, depth kept by hero and world, a board at the end, co-op with joining between rooms and coming back after a lost line (`--try roots`, `duel roots`, captures `roots`, `--monkey 500` and up)
  - [ ] Playtest: 20 to 30 minutes for a usual group? (the bots take 6 to 7, a person is slower), are the gifts fun together, are the rooms different enough, is 30 s enough to choose
- [ ] **Weapons with a name**, about ten, each changes a rule (a staff whose spells cost health instead of sap, daggers that can only strike from behind). Each comes from one known feat, never from luck alone
- [ ] A page of everything done: guardians, trials, grafts, depth, named weapons. Looks for the hero as rewards, that give no power

**What brings someone back**: a run of the Roots for 30 minutes, a trial for 5, a far region for an evening.

### 15. More of the world
None of it is needed for the ending. Each comes only if the steps above are good.
- [ ] Bow, then dual swords, with their spells and feats
- [ ] Frozen pines, and seeds up to 10 or 12
- [ ] Village: moved to step 10d
- [x] Glider and climbing (built in step 10b)
- [x] Music for each biome (a first, generative form: a mode for each land, a theme on the title screen, drums in a fight; to judge by ear)

- [x] The cursed shrine (built, to playtest): whether the first bowl feels safe and the third tempting and dangerous, whether two rounds feel worth stopping at, whether the warnings on the ground are read in time, how it sounds, and whether it looks wrong enough from the road. `--try shrine`

### 16. Share it
- [x] Title screen, heroes and worlds apart (six of each), and "Leave to title" (to playtest: glide, voxel fade and arrival were not seen moving)
- [x] Playing together from the menus: join a friend, invite friends, names, coming back after a cut line (not tried with two real windows: typing, pasting and copying a code were not tried either)
- [ ] First few minutes that teach the game, and hero customisation
- [ ] Gamepad
- [ ] Builds for Windows and Linux
  - [x] First release on GitHub: 0.1.0, early version, Linux only, published on 2026-12-29 from `10b48bd`. The next one: `package.sh`, then the archive packed again with `--owner=0 --group=0 --numeric-owner`, and the version in `Cargo.toml` and the README
- [ ] **Testers other than Nathan: the first two or three already after step 9**, more after the ending
- [ ] Co-op, with the healer. Before step 14 if friends are to play the endgame together. From the menus ("Invite friends", "Join a friend") with a code, on one network or over the internet, with rules for groups of up to 4. What is left is listed in `docs/coop.md`
- [ ] Playtest co-op with two real windows, then two computers: only the automatic check has played it. A guest now receives about 38 kB/s in a fight (`docs/coop.md`). Joining by code was tried only between two processes of one computer, behind a VPN: not yet between two computers, on a campus network, on a phone hotspot or from China. Not seen yet: a guest while the host plants, the ending. The bot beats the Gardener every time with one hero as with four (`docs/balance.md`): how hard it is for a group of people is not known. A far land and a trial were never played by a person, alone or together
- [ ] Steam page and trailer

## Plan for the classes
Decided on 2026-12-26 unless marked as open.
- **The weapon is the class, and nobody is stuck.** Pick up a staff and you are a mage. Each weapon has its own mastery that grows with use.
- **Seeds change how a weapon behaves**, up to three at a time. The same seed acts differently on each weapon. Finding them is what makes adventures differ.
- **One skill tree with a branch for each seed** (`docs/skills.md`, approved by Nathan on 2026-12-28): planting gives points in the branch of that seed. The feats of each weapon stay as they are.
- **Changing the kind of weapon happens at heart-trees only**, never in a fight, so choosing one matters and heart-trees are worth coming back to.
- **Healing is a seed (Bloom) for now.** The healer class comes with co-op.

| Weapon | Class | What sets it apart | When |
|---|---|---|---|
| Staff | Mage | Controls space from medium range | now |
| Daggers | Assassin | Dashes, strikes from behind | now |
| Sword and shield | Knight | Blocks and parries | now |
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
| Leather, to roll | 25 to 65% more damage right after a roll, 15% less otherwise | Rolls cost 25 to 60% less, a drink takes half as long again | Rolls 15 to 40% further, thrown twice as far |
| Bark, to stand | Attacks are not interrupted, blows hurt 5 to 25% less meanwhile, stamina back 30% slower | Blows hurt 10 to 30% less, 12% slower | Pushed 40 to 100% less, no sliding on ice, rolls 25% shorter |
| Planted region | Lotus (Bloom): healing gives 25 to 60% more, one flask fewer | Rime (Frost): whoever strikes up close freezes for 0.8 to 1.6 s, blows hurt 15% more | Briar (Thorn): enemies a roll goes past bleed for 2 to 5 s, blows hurt 15% more |
| Planted region | Crane (Gale): attacks reach 12 to 30% further, thrown twice as far | Cinder (Ember): each roll leaves an explosion, 40 to 90% of a heavy attack, rolls cost 50% more | |

- **About 10 to 12 seeds in the end**, some found only in one biome. The game says what a seed does when it is picked up, and a page lists them all, with an outline for those not found.
- **Few drops, so that each one is news** (`Luck` in `loot.rs`). What is left depends on who was beaten, not on how many: an ordinary enemy leaves a weapon one time in forty, never a rare one. A stalker does one time in four (the first always), and two in five of those are rare. The elder always leaves a rare one. New seeds never come from ordinary enemies: in the clearing, Ember, Frost and Thorn are in the three chests and the stalker leaves Bloom. Every other chest holds one thing: rarer in a ring of gourds (seven in ten) than in a camp (one in two) or in a hidden one (four in ten). A seed everyone has is left one time in eight, for a little health. Chests stay open for good (`opened` in `save.ron`: empty it to fill them again).
- **F takes everything**: chests, weapons, seeds, heart-fruits, the closest first (`in_reach` in `loot.rs`, asked by the rules, the sign and the menu alike). Nothing is picked up by walking over it, so nobody takes a thing by accident.
- **A hero carries one kind of weapon, and the heart-tree keeps the others.** A better one of the same kind can be taken from the bag anywhere, 4 seconds after the last blow, so that finding one is a joy at once. Weapons and clothes can be dropped, even those that are worn: they stay on the ground until the game is closed, and any hero can take them. Weapons of another kind go to the tree by themselves, and taking one there is how a hero changes class.
- The five traits: winter (the third hit in a row freezes), reaper (more damage to weak enemies), spring (charges faster), harvest (kills heal), breath (attacks cost half the stamina). See `Knack` in `arms.rs`.

- **Menus are made of blocks, and the bag is three slabs in the middle of the view** (`menu/bag.rs`): what is carried on the left, the hero with the places for seeds in the middle, the thing pointed at on the right. Each seed stays on the key it was given (`sockets` in `arms.rs`), by dragging it there or with the key itself. A click takes a thing and the bag stays open, dragging a thing out of the bag or X drops it. The world is only darkened a little behind
- **One bag** (`BAG` in `arms.rs`, 24 cells, more as regions are freed) for the weapons of the kind in hand and the clothes that are not worn. What is on stands above it, and seeds only say what they do in the weapon in hand.
- **Hard, but fair, and playable alone.** Enemies are hard through what they do, not through long health bars. Whoever sees a hero calls those within 9 m, except for the elder and the stalker, who stay out of it. Two at most strike the same hero, never less than 0.45 s apart alone or 0.34 s in a group, so each blow can be dodged. An enemy hurt 3 or 4 times in a row by the same kind of attack (light or heavy) leaps aside from the next one; the elder and the boulder strike back sooner instead. Changing attacks makes them forget. All in `foe.rs`. Fights are tuned for one hero, then scaled up in co-op: more enemies first, tougher guardians second. Each participant has their own rewards for large fights.

Hook, agreed on 2026-12-26 but still to be tested in step 4: **seeds change the world as they change a weapon.** Seeds that were found stay for good, and planting never takes one out of the weapon. A guardian leaves one heart-seed the first time it is beaten. It is planted in the heart-tree of that region, and the player chooses which of the seeds already found it becomes: one per region, and it stays. Changing it takes a stronger version of the guardian (not built yet). Each friend nearby at planting may return later and choose a seed to strengthen for themselves. Only the first choice changes the land. Regions not yet planted are wild: stranger and more dangerous, never grey.

The order is the one of the list above.

## Ideas
- A seed that only opens under the moon.

## Built by
Which helper wrote what, so that the parts most likely to hide mistakes are read again first. "Reviewed" is ticked once a stronger model or Nathan has read the code, not only when the tests pass. Work before this list was not recorded.

| What | Written by | Main files | Reviewed |
| --- | --- | --- | --- |
| Skill tree, Bloom and Ember | Sonnet 5.6 | `skills.rs`, `newspells.rs`, `menu/tree.rs` | [x] read, 6, 13 and 15 seen to |
| Foes against a group, far lands | Sonnet 5.6 | `crowd.rs`, `laws.rs` | [x] |
| Trials | Sonnet 5.6 | `trials.rs` | [x] read, 9 and 11 fixed |
| Frost and Thorn, the page of the tree | Sonnet 5.6 | `frostthorn.rs`, `menu/tree.rs` | [x] read, 8, 10 and 12 fixed |
| The Roots | Sonnet 5.6 | `roots` in worldgen, sim and client | [x] read but for `rooms.rs`, `play.rs`, `tries.rs`, 12, 16 and 17 fixed |
| Gale | Sonnet 5.6 | `gale.rs` | [x] read, 7 fixed |
| The combinations and their book | Sonnet 5.6 | `book.rs`, `menu/book.rs` | [x] |
| The cleanup before the places | Sonnet 5.6 | `schedule.rs`, `fingerprint.rs`, `spells/`, `menu/` | [x] the rules, their order and the menus by pictures, not every moved line |
| The fixes of the review, prizes kept with the world | Sonnet 5.6 | `trials.rs`, `spell.rs`, `region.rs`, `save.rs`, `lean.rs` | [x] |
| The caravan under attack and the tower to climb | Sonnet 5.6 | `detours.rs` and `tower.rs` of worldgen, `caravan.rs`, `tower.rs`, `detourviews.rs` of the client, `camera.rs`, `detour_tests.rs` | [x] the rules, the placement and the pictures, not every line of the drawing |
| The fort and the sunken temple | Sonnet 5.6 | `places.rs`, `fort.rs`, `temple.rs` in worldgen, sim and client | [x] the rules, the placement and the pictures |
| The six named items of the great places | Sonnet 5.6 | `named.rs` and `named_tests.rs` of the sim, `named.rs` of the client, `fight.rs`, `movement.rs`, `places.rs` of the sim | [x] the rules, what a guest is told and the pictures |
| The shared kit for places | Sonnet 5.6 | `kit.rs`, `places.rs`, `fort.rs`, `temple.rs` of worldgen, `places.rs` of the client | [x] the kit, the table and the client, the plans by their hash (119 places the same as before) |
| The giant nest and the abandoned mine, each keeper's own elite rule | Sonnet 5.6 | `nest.rs`, `mine.rs` in worldgen, `places/nest.rs` and `places/mine.rs` in sim and client | [x] the rules, the plan of the bridge, what a guest is told and the pictures |
| The broken bridge | Sonnet 5.6 | `bridge.rs` in worldgen, `places/bridge.rs` in sim and client, `places.rs` of worldgen, `bridge_tests.rs` of net | [x] the rules, the plan of the bridge, what a guest is told and the pictures |
| The cursed shrine | Sonnet 5.6 | `shrine.rs` of worldgen, sim and client, `shrine_tests.rs` of worldgen, sim and net | [x] the rules, where it is placed and the pictures, not its drawing |
| The giant mushroom and its soft caps | Sonnet 5.6 | `mushroom.rs` in worldgen, `places/mushroom.rs` in sim and client, `movement.rs`, `places.rs` of worldgen and sim, `mushroom_tests.rs` of sim and net | [x] the rules, the pushes in `movement.rs`, where it is placed and the pictures, not its plan nor its drawing |
| The tracks to follow and the beast | Sonnet 5.6 | `tracks.rs` in worldgen, sim and client, `trackviews.rs`, `stream.rs`, `tracks_tests.rs` of worldgen, sim and net | [x] the rules, how the trail is found and the pictures, not the drawing |

### Found by the review of 2026-12-29
Opus 5.6 read the five features above at `d1fbeec`, without playing. 1 to 5 were fixed first (Sonnet 5.6, read by Opus 5.6), as they damaged saves or lost what a hero carried. The others come after the cleanup (step 10e), which moved the same code: some names below are now in other files.
- [x] 1. Old oak's 40 health is written into the save (`Save::of`), and added again at each load
- [x] 2. A trial or a run of the Roots follows into another world: `journey::clear` forgets `Delve`, `Stash`, `Trials` and `Kept`
- [x] 3. Falling in a trial that is lost still leaves the sap and heart-seeds under a light (`trials::watch`)
- [x] 4. A heart-fruit taken with Old oak or Glass heart gives a wrong maximum of health (`loot::pick`)
- [x] 5. Seats 0 and 4 share one place in the `Stash` of the Roots
- [x] 6. Brambles and lasting fire together ignite on every tick (`spell::resolve`)
- [x] 7. Carried fire does nearly the same with two enemies in a burning whirlwind (`gale::carry`)
- [x] 8. Long winter stretches whatever holds an enemy at each Frost hit, without end (`frostthorn::linger`)
- [x] 9. "No spells" in a trial does not stop spells (`trials::watch` runs after `fight::act`)
- [x] 10. The ice statue can be hurt only once: its `mercy` never runs out
- [x] 11. Leaving during a trial saves the flasks it emptied
- [x] 12. The lotus and two gifts of the Roots take the ice statue for a hero or an enemy
- [x] 13. The 120 s of Second spring are forgotten by leaving and coming back
- [x] 14. `Skills.spring`, `Double.left` and `Trials.age` are sent whole each tick: move them to `lean.rs`
- [x] 15. Second spring may miss a death by the Gardener, the ground or a vent (order of systems, not sure). Checked: it does not. Nothing after it in a tick takes a hero's health
- [x] 16. A high seat number lands far from the mouth of the Roots (`go_home`), and its weapon of a trial falls far from the tree (`trials::watch`)
- [x] 17. The end board of the Roots has 4 rows in the order of seats: friends who left can push someone present off it
- [x] 18. `journey::clear` still keeps an ending scene in progress (`Finale`) and the messages of trials and runs

Answered by Nathan (2026-12-29):
- [x] Whoever leaves a trial is out of that trial, so that coming back never gives flasks again
- [x] Long winter does not lengthen the freeze of the Winter and Rime traits without a Frost seed: kept
- [x] Chain explosions can feed Endless fuse apart from the cast that began them: kept
- The fort and the temple: no climbing on the inner walls of the temple, and their prizes come on top of the rest of the loot until he has played them

Waiting for Nathan's answer (from the fix of the trials, Sonnet 5.6, read by Opus 5.6):
- [ ] A guest still cut off when a trial is won gets no weapon: should it wait for them by the tree?
- [ ] One who is out of a trial can still hit its guardian and help others up, even with "no helping up": block it?

Decided with Nathan from that review (2026-12-29), to build with the fixes above:
- [x] A weapon won in a trial, or left by a guardian of the Roots when the bag is full, is kept with the world until taken, as the prize of a Wanted is (`regions.owed`)
- [x] A fire seed gives its sap back only once, however many sparks or fuses it sets off (Sparks and Endless fuse gave it up to four times)
- [x] After 6 and 7 are fixed, measure the skill tree again (`duel tree`) before touching any number. The table is in `docs/balance.md`:
  - each branch now has a row with its own seed and 0 points
  - Second spring works on the bench. A usual hero with 18 points of Bloom almost never falls, so it has nothing to do
  - the bot hardly casts Step of wind and Updraft against a lone guardian (`bot.rs`): Gale's two new spells are still unmeasured

## Known limits
- Objects outside the camera's view are skipped. Objects hidden behind others are still drawn.
- What is dropped on the ground is lost when the game is closed.
- No gamepad yet: it needs `systemd-devel` installed. Sound needs `alsa-lib-devel` to build.
