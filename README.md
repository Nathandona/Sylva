# Sylva

A third-person voxel adventure set in a world painted like an old blue-green landscape.

![A small wanderer in a red cloak facing a forest clearing, with a stone bridge, a tree grown around a circle and misty peaks](docs/clearing.jpg)

Sylva is an action RPG in the making, in the spirit of Cube World and Veloren: pick a landmark on the horizon, travel there, fight, find something worth keeping, then go further. The world is generated from a seed, and its look comes from Chinese *qinglu shanshui* painting, with malachite and azurite on warm silk and mountains dissolving into mist.

It is at a very early stage. You can walk around one forest clearing. There is no combat, no loot and no endless world yet.

## Play

You need [Rust](https://www.rust-lang.org/tools/install) 1.97.1 or newer and a graphics card with Vulkan, Metal or DirectX 12.

```sh
git clone https://github.com/Nathandona/Sylva.git
cd Sylva
cargo run
```

The first build compiles the Bevy engine and takes several minutes. On Linux you also need a C compiler, `pkg-config`, and the Wayland and xkbcommon development packages:

- Fedora: `sudo dnf install gcc pkgconf wayland-devel libxkbcommon-devel`
- Debian and Ubuntu: `sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev`

| Action | Key |
|---|---|
| Look around | click in the window, then move the mouse (Esc to release it) |
| Move | WASD, or ZQSD on a French keyboard |
| Run | Left Shift |
| Jump | Space |
| Roll | Left Ctrl or C |
| Zoom | mouse wheel |

## Change the colours

Every colour of the forest is in [`assets/biomes/old_forest.ron`](assets/biomes/old_forest.ron). Save the file while the game runs and the world repaints itself.

## How it is built

| Folder | Role |
|---|---|
| `crates/sylva_worldgen` | Grows the world from a seed: terrain, trees, rocks, layout |
| `crates/sylva_sim` | The rules of the game, on a fixed tick, with no rendering |
| `crates/sylva_client` | Rendering, camera, animation and controls, with [Bevy](https://bevy.org) |
| `assets` | Biome colours and shaders |

[ART.md](ART.md) describes the art direction and [NOTES.md](NOTES.md) says what is done and what comes next.

Sylva began as a [C++ and OpenGL engine](https://github.com/Nathandona/Sylva/tree/ef22996), which is still in the history.

## Contribute

Ideas, bug reports and code are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and please follow the [code of conduct](CODE_OF_CONDUCT.md).

## Licence

Sylva is free software under the [GNU General Public License](LICENSE), version 3 or later. You can use, change and share it, as long as what you share stays under the same terms.
