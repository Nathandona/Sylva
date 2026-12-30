# Playing together

Co-op is the main way to play, for up to 4 heroes. Playing alone is the same game with one hero. A friend joins the world of another player: there is no server to rent.

## Who decides
The **host** runs the rules (`sylva_sim`), as when playing alone. Everyone else sends an `Intent` and is told what happened. Not lockstep: the rules use floating point numbers, and two different computers would slowly disagree.

- **From a guest to the host**: their `Intent`, every tick, on an unreliable channel, with the last few repeated so that a lost packet loses nothing. Presses (`jump`, `roll`, `attack`, `plant`, `hold`...) are used once and only once: each carries the number of its tick, and the host never uses one twice. The host clamps and checks what arrives. A guest never says where they are or what they hit.
- **From the host to a guest**: entities with the components that are drawn (`Body`, `Vitals`, `Fighter`, `Arms`, foes, shots, chests, what lies on the ground...), the resources that are shown (`Regions`, `Clock`, `Remnants`...), and the messages (`Struck`, `Burst`, `Spelled`...), which the guest writes locally so that sounds, marks and shapes need no change.
- **Never sent**: the land. Both sides build it from the seed. The guest gets the seed and the version of the game when joining, and is turned away with a clear sentence when versions differ.

## Smoothness
- The guest's own hero moves at once: the guest runs the movement rules for that one body with the `Intent` just sent, keeps the last ticks, and starts again from what the host says when it differs. Small differences are eased away, large ones jump.
- Everything else is drawn a little in the past (about 100 ms) between two known positions, written to `Body::before` and `Body::at`, so drawing does not know the difference.
- Hits are decided by the host only. Blows of the guest begin on their screen at once when the rules allow it, their effect comes from the host.

## The line
- A host is reached two ways at once: by its address on the home network (UDP 47631), or by a code of 8 letters and digits, new each time, shown `ABCD-EFGH`. The code is the only secret: the keys are made from it by a hash that is slow on purpose, and a guest proves that they know it.
- With a code, the home network is searched first (a signed question to every real network card, UDP 47632, never a container or a VPN), which needs no internet. The internet is tried at the same time through `iroh`: a direct path where routers allow it, else its public relays. Their addresses are named in `link.rs`; a player who cannot reach them will need their own.
- Either way it is one QUIC connection that carries the channels of replicon. A line silent for 5 s is cut (`Loss::Cut`, the only loss worth trying again by itself); another version, a full game and a host who closes are each said.
- The host speaks 20 times a second and only of what changed (`lean.rs`), messages are squeezed, and foes far from every guest are told of every 15th time.
- If the campus or hotspot keeps machines from hearing each other, typing the host's address still works where they can reach each other at all.

What a guest receives with four heroes at a camp, 21 foes about (`a_fight_at_a_camp_is_light_on_the_line`):

| | kB/s |
| --- | --- |
| Every component, whole, every frame | 712 |
| Only what changed, in few bytes, 20 a second, squeezed | 38 |

## Code
- `crates/sylva_net`: everything about the network, on `bevy_replicon`. The link itself (sockets) is behind one module.
- `sylva_sim` knows nothing of the network. It only gains `serde` on what is sent.
- `Me` (client) is the `Player` this window belongs to. `Player(0)` is the host, never "me".
- `SimPlugin` is always there, and its rules rest while the window is a guest. So a window hosts, joins and comes home without starting again.

## What is whose
- A **hero** belongs to the player: weapons, bag, clothes, seeds and how far they grew, health, flasks, feats. A guest writes theirs on their own computer from what the host says, regularly, on leaving and when the line is cut.
- A **world** belongs to its host: the seed, what was planted, chests, waystones, the clock, and for each hero who came, by the id in their file, where they rest, their light, their heart-seeds and what is still owed to them. So four seats at a time, and any number of friends over the years.
- A guest keeps no map of a friend's world, and never writes into a world.
- Whoever drops is taken out of the world. A guest whose line is cut tries again by itself for 30 seconds, and comes back where they stood.
- A hero who is in the world cannot join it twice.

## A group in the world
- Fights scale with the heroes who are near, not with those in the world. More enemies and more blows to answer first, a little health second, never long health bars. One hero alone meets exactly what they meet today.
- What a guardian, a Wanted, an elite or a chest gives is there once for each hero who took part, seen and taken by that hero only. What small enemies leave belongs to whoever takes it. What someone puts down is for anyone.
- A seed found is found by all heroes who are near.
- Planting: the hero who plants decides what the land becomes, and that cannot be undone. Every other hero who is near then gives a seed of their own choice to the same tree, once, and that seed grows for them.
- Nobody waits for a menu: the world only stops for one who plays alone.
- A beaten hero can be helped up. Only when all who are near are down is the fight lost.
- A trial at a freed heart-tree is called by any hero near (their `Intent`, the host decides). All who are near take part, each gets the weapon of a better score, and nobody loses anything by losing. The best score is the world's. Whoever walks away or goes home is out of it: coming back does not put them in it again. A guest whose line was cut is waited for 35 seconds and goes on with the flasks, health and sap they had left.
- A run of the Roots is one at a time, the host decides it (`Intent.roots`): all heroes near the way down go together, one who is far asks to follow and enters at the next room. `Delve` (the run) and each `Delver` (their gifts and offer) are replicated, the room itself is laid by each window from them. The host keeps what each had, so a friend who lost the line lands back in the run with their gifts, or at the way in once it is over. Protocol 4.
- The great places with a rule of their own tell guests what they need: `Dormant` (the eggs of the nest, the buried lizards of the mine), the news `Rattled` (the nest shakes) and `Lamps` (which lamps of a mine burn). A guest lights a lamp with `Intent.reach_out`, like anything else, and a lizard asleep on lit ground is `Fighter.buried`. Protocol 9.

## Steps
- [x] Connection: host, join by address, see each other walk and fight, two copies on one computer
- [x] Rules for a group: scaling, rewards, planting together, menus without a pause
- [x] Heroes and world saved for host and guests, leaving, losing the connection, coming back
- [x] Join with a short code, on one network or through home routers
- [x] Slow and lossy connections (tested with 150 ms and 5% lost)
- [ ] A build for Windows
