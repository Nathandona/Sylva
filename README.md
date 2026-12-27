![Sylva](docs/banner.jpg)

Sylva is a third-person voxel action RPG in the making, in the spirit of Cube World and Veloren. Its procedural world is painted like an old Chinese blue-green landscape.

It is early, but the world already has no end: forests, a sea of clouds and a red canyon, day and night, rain, camps to storm, springs, and in each region a heart-tree with its guardian. There are two weapons (a mage's staff and an assassin's daggers), five seeds of magic that change how a weapon behaves, and weapons and clothes that are never twice the same. Beat a guardian, plant a seed in its heart-tree, and the whole region changes with it. [NOTES.md](NOTES.md) says what comes next.

![The game today: the hero on the path to the stone bridge and the heart-tree](docs/clearing.jpg)

## Play

You need [Rust](https://www.rust-lang.org/tools/install) 1.97.1 or newer. The first build takes several minutes.

```sh
git clone https://github.com/Nathandona/Sylva.git
cd Sylva
cargo run
```

On Linux, install these first:

- Fedora: `sudo dnf install gcc pkgconf wayland-devel libxkbcommon-devel alsa-lib-devel`
- Debian and Ubuntu: `sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libasound2-dev`

Click in the window to look around with the mouse, and press Esc to pause. The arrow keys turn the camera too, which helps on laptops that switch the touchpad off while a key is held.

| Action | Key |
|---|---|
| Move | WASD (ZQSD on a French keyboard) |
| Run | Left Shift |
| Jump | Space (hold it to jump higher) |
| Staff: throw seeds of light (up to three in a row), or push back an enemy that is too close | Left click or J |
| Staff: send roots through the ground (hold to charge) | Right click or K |
| Daggers: three quick cuts, twice as strong from behind | Left click or J |
| Daggers: dash through an enemy without being touched, to end up behind it (hold to charge) | Right click or K |
| Plant a seed you have found in your weapon, or take it out: frost, thorn, bloom, ember, gale | 1, 2, 3, 4, 5 |
| Open a chest, light a gourd, pick up what lies on the ground, or take a weapon of another kind at the open root next to where you start | F |
| Bag: your weapons and seeds, what they do, and how they compare | I |
| Map, from which you can travel between heart-trees when you stand at one | M |
| Pause and settings | Esc |
| Roll, which avoids blows | Left Ctrl or C |
| Lock onto an enemy | Tab, L or middle click |
| Move the camera closer or further (it is remembered) | Mouse wheel |

Every key can be changed in the settings.

The seeds and weapons you find and the health you gain are saved in `~/.local/share/sylva/save.ron` (`%APPDATA%\sylva` on Windows). Delete it to start over. Settings are in `settings.ron` beside it.

## Contribute

Ideas, bug reports and code are welcome: start with [CONTRIBUTING.md](CONTRIBUTING.md). The art direction is in [ART.md](ART.md).

Sylva is free software under the [GPL, version 3 or later](LICENSE). It began as a [C++ engine](https://github.com/Nathandona/Sylva/tree/ef22996), kept in the history.
