# Sylva

Third-person voxel action RPG in a procedural world: explore, fight, loot, go further (the spirit of Cube World and Veloren). Solo first, co-op later. Rust + Bevy.

Read `ART.md` before touching anything visible, and `NOTES.md` for status.

## Commands
- Play: `cargo run`
- Check the look without a window: `cargo run -- --capture captures` (writes PNGs, prints objects and triangles in view, ms per frame, calm and in the elder's quake, and what each pass costs the graphics card)
- Check the hero's animations without a window: `cargo run -- --motion captures/motion` (walk, run, roll, jump, attacks, wounds as numbered PNGs from three sides; add names such as `combo frost claw` to play only those)
- Try a planted region: `cargo run -- --try frost` (or `thorn`, `bloom`, `ember`, `gale`, `new` to start from nothing, `wild` to start with a heart-seed to plant, `armor` to have one of every piece of clothing and some weapons, different each time, `spells` to have a rare staff with three seeds in it, rare daggers, every seed and a full bar of sap, `dusk`, `night` or `rain`). It uses the saved hero and saves nothing. `--capture captures frost 1-spawn` draws only the views named, and `night`, `rain` or `dusk` in place of `frost` changes the sky
- Title screen without a window: `cargo run -- --capture captures title title-journeys title-new` (also `title-clouds`, `title-canyon`, and `night title`)
- Look for crashes without a window: `cargo run -- --monkey 1` (random keys for a minute of play; it must end with "still standing". Another number plays another game at another hour, odd ones in the rain, from 100 on in the sea of clouds and from 200 on in the red canyon)
- Check the title screen and the journeys without a window: `XDG_DATA_HOME=<folder> cargo run -- --monkey title` (continue, leave, begin, erase, with real files: `<folder>/sylva/` must hold a copy of a save, never the real one. It must end with "still standing")
- Hear the sound without speakers: `SYLVA_WAV=/some/folder cargo test -p sylva_client write_wavs -- --ignored` (every sound, a few scenes, a minute of each music). `--monkey` prints what mixing cost, `--capture` and `--motion` are silent
- Tests: `cargo test --workspace`

## Structure
- `crates/sylva_worldgen`: seed in, world out. `terrain.rs` says where regions, roads and rivers are, `site.rs` what stands around a heart-tree, `finds.rs` the places between two of them, `woods.rs` what grows in between, `skyland.rs` the shapes of what grows and stands above the sea of clouds, `world.rs` keeps the part that is needed. No Bevy.
- `crates/sylva_sim`: the rules, on a fixed 60 Hz tick. Bevy ECS only, no rendering, no input devices. `arms.rs` lists weapons, attacks and seeds with their numbers, `fight.rs` plays them, `magic.rs` holds what flies or grows, `spell.rs` sap, the spell of each seed, perfect dodges, shots sent back and reactions, `foe.rs` how enemies think, `canyon.rs` which attack those of the red canyon pick and the vents of its mantis, `forest.rs` and `clouds.rs` the same for the forest and the sea of clouds, what each blow asks of the hero (`Tell`) and the grounds that the elder and the lion change, `loot.rs` what they leave, `region.rs` what a seed planted in the heart-tree changes, `ground.rs` the brambles, fire pods and winds it brings out, `wild.rs` who lives near the heroes, travel and falls, `finds.rs` camps, gourd rings, springs and waystones, `hours.rs` the clock and the weather, `risk.rs` flasks, rest at a heart-tree, the light where a hero falls and friends helping up, `wear.rs` what clothes give and cost (shapes in `clothes.rs`, texts in `words.rs`, client). A new seed also needs a spell and its cost in `spell.rs`, a name in `save.rs`, texts in `words.rs`, a shape in `seeds.rs`, its spell drawn in `spells.rs`, and a look for each biome listed in `look.rs` (client), with as many `looks` in `look.wesl`.
- `crates/sylva_client`: rendering, camera, animation, input. `stream.rs` builds the land around the camera on other threads. `spells.rs` draws what spells and reactions look like, `stage.rs` plays them out for the views `s70` to `s86` of `--capture`, `finds.rs` draws the places, `flask.rs` the gourds beside the health bar, `remnant.rs` the light where a hero fell, `fauna.rs` the animals, which are no part of the rules, `skyfolk.rs` and `canyonfolk.rs` the enemies of the sea of clouds and of the canyon, `mist.rs` the thin clouds that pass at foot level over the sea of clouds, `signs.rs` the warning signs and `arena.rs` the walls of roots and the closing clouds. `title.rs` is the title screen. `journey.rs` keeps three journeys (`journey-N/` with `save.ron`, `map.ron` and `journey.ron`, which holds the world seed) and `reset` throws one world away for another: whatever remembers something of a world is renewed there, and an entity spawned at startup that depends on the world carries `Bound`. `synth.rs` makes every sound in code (no audio file), `mixer.rs` plays them with the beds of the land, `music.rs` composes, and `sound.rs` asks for them from what the simulation says: a new attack that is slow or new creature needs its omen there (those with a `Tell` share the sound of their sign), a new spell its sound. `audit.rs` measures them. `chart.rs` (map), `compass.rs`, `menu.rs`, `notice.rs` and `tips.rs` lay out boards drawn by `board.rs` with the alphabet of `letters.rs`. Keys go through `Do` in `settings.rs`, never through a `KeyCode` in a system, and are shown with `Labels`. What cannot be undone asks twice.
- `assets/icon`: the icon, drawn by `draw.py` from the colours of the old forest. `install.sh` puts the game among the applications of a Linux desktop.
- `assets/biomes/*.ron`: the look of a biome, reloaded when saved. `_frost`, `_thorn`, `_bloom`, `_ember` and `_gale` are what a planted seed turns it into, `hours.ron` what dusk, night and rain do to all of them. `assets/shaders/*.wesl`: Bevy 0.20 uses WESL (`import a::b;`, `@if(...)`).

## Rules
- Nathan works alone: commit straight to `main`, no branches or pull requests unless asked. Run the tests first.
- No digging or terrain editing. Terrain stays a pure function of seed and position.
- Co-op must stay possible: clients only write `Intent`, the simulation decides. Never assume one player. Nothing random or time-based in worldgen except through the seed.
- Hits are decided in the simulation, which sends `Struck`. The client only shows them.
- Colours belong in the biome file, never in code. A new `Mat` also needs an entry in the `Palette` of `look.rs`, in the same order.
- Everything visible is voxels, leaning freely off the grid. No textures, no smooth meshes.
- Target machine: Intel Iris Xe at 1080p. Measure with `cargo run -- --capture captures` before adding anything heavy.
- Detailed trees never cast shadows themselves (it cost 34 ms a frame). Rough stand-ins on the `SUN_ONLY` layer do.
- Shapes of the land go through `standing(...).packed()` (`meshing.rs`): no faces inside other parts, half the memory, nothing kept by the processor. `mesh_of` is for what moves or is changed later. What stands on its own needs a rougher shape for each distance (`grow` and `sharp` in `stream.rs`).
- Everything else that has a mesh is hidden beyond 120 to 240 m (`hide_far` in `stream.rs`), unless it carries `Landmark`.
- The fragment shader runs four times for each pixel of the screen, because the forest hides itself: test distances before doing anything dear there. Asking every lamp at every pixel cost 5.6 ms a frame.
- Never change the shared `InkMaterial` every frame: it is sent again for every object (7 ms a frame). Lights that move, the hour and the rain go through `flashes` in `look.rs`.
- Never swap an entity from one type of material to another: spawn a new one instead. It crashed the renderer when the hero died.
- Bevy is pinned. Upgrade only between milestones.
- Sylva is GPL-3.0-or-later. Learn from Veloren, but do not copy its code or assets: Sylva stays its own game.

The C++ engine: last version at commit `ef22996` (branch `archive/cpp-latest`). `archive/cpp` holds older uncommitted edits from this machine.
