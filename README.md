![Sylva](docs/banner.jpg)

**Sylva is a voxel action RPG in an endless world, for one to four players.** Explore, fight, find better gear, and go further, in lands painted like an old Chinese blue-green landscape.

![Six of the eighteen kinds of region](docs/regions.jpg)

## Plant a seed, change the land

Beat the guardian of a region, plant a seed of magic in its great tree, and the whole region changes with it. Below is the same place left wild, planted with Frost, then with Bloom.

![The same place wild, planted with Frost and planted with Bloom](docs/planting.jpg)

## What you do

- **Explore** eighteen kinds of region, from bamboo valleys to glowing mushroom hollows. Climb the cliffs, glide off them, and ride the rising air to islands in the sky.
- **Fight** with a staff, daggers, or a sword and shield. Your weapon is your class, and every blow of an enemy can be read and answered.
- **Build your hero** with five seeds. Each one changes your weapon and has its own spells and its own branch in the skill tree.
- **Play together**, up to four. Invite friends with a short code, and bring your own hero into their world.
- **Reach the First Tree**, where the Gardener fights back with the seeds you planted. Then go down into the Roots, a run that gets harder the deeper you go.

![The Gardener, a fire seed about to fall, two friends in a bamboo valley, and the skill tree](docs/play.jpg)

## Play

Sylva is in development. An early version for Linux is ready to play: **[download Sylva 0.1.0](https://github.com/Nathandona/Sylva/releases/tag/v0.1.0)**, unpack it and run `./sylva` in its folder. You need a graphics card with Vulkan.

### Build it yourself

You need [Rust](https://www.rust-lang.org/tools/install) 1.97.1 or newer. The first build takes several minutes.

```sh
git clone https://github.com/Nathandona/Sylva.git
cd Sylva
cargo run
```

On Linux, install these first:

- Fedora: `sudo dnf install gcc pkgconf wayland-devel libxkbcommon-devel alsa-lib-devel`
- Debian and Ubuntu: `sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libasound2-dev`

**To play with friends**, everyone needs the same version. The host presses Esc and chooses "Invite friends", and the others choose "Join a friend" on the title screen and type the code.

## Controls

| | |
|---|---|
| Move, run | WASD, Left Shift |
| Jump, then glide | Space, then Space again in the air |
| Climb | Walk into a cliff |
| Light and heavy attack | Left and right click |
| Roll | Left Ctrl or C |
| Spells | Q, E, R |
| Lock onto an enemy | Tab or middle click |
| Drink | X |
| Open, take, rest at a great tree | F |
| Bag, map, pause | I, M, Esc |

Every key can be changed in the settings.

## Contribute

Ideas, bug reports and code are welcome: start with [CONTRIBUTING.md](CONTRIBUTING.md). [NOTES.md](NOTES.md) says what comes next, and [ART.md](ART.md) how the game should look.

Sylva is free software under the [GPL, version 3 or later](LICENSE).
