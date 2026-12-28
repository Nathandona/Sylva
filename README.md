![Sylva](docs/banner.jpg)

Sylva is a third-person voxel action RPG in the making, in the spirit of Cube World and Veloren. Its procedural world is painted like an old Chinese blue-green landscape.

The world has no end, and each journey begins somewhere else in it. The old forest, the sea of clouds, the red canyon and the dark mushroom hollow hold eighteen kinds of region between them, from bamboo valleys and drowned temples to salt flats, and one land fades into the next. You can climb the cliffs, open a leaf to glide off them, and ride the rising air up to islands in the sky.

![Six of the eighteen kinds of region](docs/regions.jpg)

- **Your weapon is your class.** A mage's staff, an assassin's daggers or a knight's sword and shield, each with feats that change how it plays, and you can change at any great tree.
- **Seeds of magic change how a weapon behaves.** Each of the five also brings a spell, and some react with each other.
- **Planting changes the land.** Beat the guardian of a region, plant a seed in its great tree, and the whole region changes with it.
- **Every direction has its reason.** The map tells what the regions around you hold: the seed their guardian keeps, a named enemy that is wanted and what it leaves, and what to beware of.
- **There is an end.** Plant five regions, with at least three different seeds, to open the First Tree, where the Gardener fights back with the seeds you planted.

Fights are meant to be hard but fair: every blow is announced, and health does not come back by itself. It is played alone for now, and co-op is planned. The game is still in development, and [NOTES.md](NOTES.md) says what comes next.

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
| Glide | Space again in the air |
| Climb | Walk into a cliff, and Space to leap off |
| Staff: throw seeds of light (up to three in a row), or push back an enemy that is too close | Left click or J |
| Staff: send roots through the ground (hold to charge) | Right click or K |
| Daggers: three quick cuts, twice as strong from behind | Left click or J |
| Daggers: dash through an enemy without being touched, to end up behind it (hold to charge) | Right click or K |
| Sword and shield: three weighty cuts that reach wide | Left click or J |
| Sword and shield: hold the shield up, raise it at the last moment to parry, let go to strike back | Right click or K |
| Cast the spells of the seeds in your weapon | Q, E, R |
| Drink from a flask | X |
| Open a chest, light a gourd, pick up what lies on the ground, or rest at a great tree | F |
| Bag: your weapons, clothes and seeds, and how they compare | I |
| Map, from which you can travel between great trees when you stand at one | M |
| Pause and settings | Esc |
| Roll, which avoids blows | Left Ctrl or C |
| Lock onto an enemy | Tab, L or middle click |
| Move the camera closer or further (it is remembered) | Mouse wheel |

Every key can be changed in the settings.

You can keep three journeys, and begin or erase them from the title screen. They are saved in `~/.local/share/sylva` (`%APPDATA%\sylva` on Windows), with your settings beside them.

On a Linux desktop, `sh assets/icon/install.sh` puts the game among your applications once it is built.

## Contribute

Ideas, bug reports and code are welcome: start with [CONTRIBUTING.md](CONTRIBUTING.md). The art direction is in [ART.md](ART.md).

Sylva is free software under the [GPL, version 3 or later](LICENSE). It began as a [C++ engine](https://github.com/Nathandona/Sylva/tree/ef22996), kept in the history.
