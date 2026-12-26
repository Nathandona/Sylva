# Contributing to Sylva

Thank you for wanting to help. Sylva is young, so a short conversation before a big change saves everyone time.

## Report a bug or suggest an idea

Open an [issue](https://github.com/Nathandona/Sylva/issues/new/choose). For a bug, say what you did, what happened, and which system and graphics card you use. Security problems go through [SECURITY.md](SECURITY.md) instead.

## Send a change

1. For anything larger than a small fix, open an issue first so we can agree on the direction.
2. Fork the repository and create a branch from `main`.
3. Make one change per pull request.
4. Run the tests: `cargo test --workspace`.
5. If the change is visible, add a picture. This draws the same five views every time, without opening a window:

   ```sh
   cargo run -- --capture captures
   ```

6. Open the pull request and explain why the change is worth making.

## Where things are

| Folder | Role |
|---|---|
| `crates/sylva_worldgen` | Grows the world from a seed: terrain, trees, rocks, layout |
| `crates/sylva_sim` | The rules of the game, on a fixed tick, with no rendering |
| `crates/sylva_client` | Rendering, camera, animation and controls, with [Bevy](https://bevy.org) |
| `assets` | Biome colours and shaders. Save a biome file while the game runs and the world repaints itself |

## What keeps Sylva coherent

- **The look has rules.** Read [ART.md](ART.md) before adding anything visible. Colours belong in the biome file, and red is kept for what matters.
- **The simulation decides.** Clients only send intents. Nothing in `sylva_sim` may render, read a keyboard or assume there is a single player, because co-op comes later.
- **The same seed gives the same world.** World generation may not use the clock, system randomness or anything else that differs between two computers.
- **The ground cannot be dug.** This is a design choice: it keeps worlds light and the horizon far.
- **It must run on modest computers.** The reference is an integrated Intel Iris Xe at 1080p. The capture command prints the time per frame, so compare it before and after your change.

## Code and assets from elsewhere

Only submit work that is yours, or whose licence allows it, and say where it comes from. Sylva is under the GPL, version 3 or later, and your contribution will be too. Projects like Veloren are great to learn from, but Sylva should stay its own game, so please do not bring in their code or assets.
