# Art direction

**A voxel world painted like a blue-green landscape (青绿山水).** The reference is the Chinese tradition that runs from Zhan Ziqian to Wang Ximeng's *A Thousand Li of Rivers and Mountains*: azurite and malachite pigments on warm silk, mountains floating in blank mist, small red seals. We take its way of using colour and space, not its brushwork.

![The heart-tree of the old forest, grown around a circle](docs/heart-tree.jpg)

## Rules
1. **Two inks.** Every lit face takes the biome's light ink, every shadow its shadow ink. Never grey or black shadows.
2. **Flat light.** Full light, glancing light, shade. No gradients on objects, no outlines, no textures.
3. **Distance is mist.** Far things turn azurite, then dissolve. Mountains lose their feet before their tops. Empty space is part of the picture.
4. **Cinnabar means something.** Red is only for the hero, gourd lights, and what matters in play (threats, goals).
5. **Nothing stands straight.** Trunks lean, foliage gathers in cloud shapes, rocks twist.
6. **Fine voxels.** Ground 25 cm, foliage about 17 cm, small plants 6 to 9 cm, characters 4 cm.

## Chinese touch, lightly
Shapes come from nature and gardens: karst pillars, scholar's rocks, bamboo, round moon gates, single-arch bridges, scrolling-cloud foliage, gourds as lights. Sylva stays its own world: no temples, dragons, writing or paper lanterns used as shorthand, and nothing sacred used as decoration.

## The wanderer
A lean traveller, weathered rather than cute: torn cinnabar cloak, scarf up to the nose, eyes in the shadow of a hat of bark plates and leaves, a staff that grew around a glowing seed. A living sapling, bent by the wind, grows from the hat. The sapling is the game's emblem.

**Clothes** (a rare piece has its trim soaked in the light of its charm) change the outline first, then the material: silk is pale and veiled, leather is short with a turned-up brim and a feather, bark is a helmet and scales with moss. The lotus hat opens petals around the sapling and the rime cloak ends in icicles. The crane hat is white feathers dipped in ink, the cinder cloak burns along its hem, and briar boots are wound in thorns. Whatever is worn, the sapling, the red scarf and some red on the back stay, so that the hero is always the same traveller and is found at once in the green.

## Enemies
The forest's own things, woken up. At rest they pass for scenery. Whatever burns red on them swells before they strike, and what they throw is ember red too.

**The hollow** is a dead stump that walks on its roots, with arms too long for it. Its mask is pale wood with one cinnabar stroke, and an ember burns where its heart was. The ember swells before it strikes: that is the warning, so nothing that is not a threat may do the same.

**The thistle** is a bulb of dark scales and pale spines on three roots, with a chip of the same mask. It hops, keeps its distance, and its red tuft swells before it spits a thorn.

**The boulder** is a mossy rock like those around it, until its cracks light up. It rolls in a straight line, tears up the ground, and reels when a tree stops it.

**The stalker** is a rare hollow that burns inside: fire shows through cracks in its bark, its claws are embers, and bare horns with pale tips sweep over its mask. It is almost half as large again, and it smokes even at rest, so that nobody takes it for an ordinary one. Before it leaps it crouches with both claws behind it, while a ring of embers on the ground shows where it will land and a second one closes to say when.

**The elder** is the oldest hollow, almost twice as large, crowned with branches that still bear ochre leaves. It guards the heart-tree. Both arms raised means that roots are about to run out all around it, and once badly hurt it smokes with embers.

## What they leave
A seed floats over the heap, in the shape it has in the staff's sockets, with a light and sparks of its own colour. Seeds are told apart by outline before colour: a snow crystal, a hooked burr, a lotus, a curling flame, each with a dark ink edge, and they always show their face. The elder leaves a heart-fruit, a golden gourd. Taking one winds its sparks around the hero.

Weapons lie in the air at a slant. The better they are, the more alive they look: a worn staff is dark, cracked and has lost half its crook, a carved one is pale, a rare one is in leaf with a thread of light wound up to its seed. That light has the colour of its trait.

Everything on the ground floats over a turning ring of light, which grows under what F would take. For weapons its colour is the rarity: white for common, blue for fine, gold for rare. Fine ones send up short threads of light and rare ones tall ones, to be seen from afar. Seeds have their own colour and their own sparks: snow falls, thorns circle, petals drift, fire rises. The sign beside a thing writes its name and rarity, so colour is never the only clue.

**Chests** are hollow logs bound with split bamboo, with moss on the lid and an ochre knob. A closed one cannot keep still: threads of light and sparks slip out under the lid, which knocks when the hero comes near. Once open it is calm.

## Magic
Living light, drawn from seeds: gold and young green, never red, which belongs to threats. Light attacks are seeds that fly, heavy ones wake the roots under the ground. Each seed planted in the staff changes the colour and the shape: pale ice crystals for frost, three branches for thorn, blossom for bloom, amber fire for ember. That fire is yellow and white, never the red of threats. Planted seeds circle the crook.

Nothing magic is a loose cloud of cubes. A bolt is a pointed seed with fins and a comet's tail: a thick bright line with two threads wound close around it, a ring of splinters where it leaves and where it lands. A charge is told three times: a ring of light and roots closes on the ground, threads run up to a bud on the staff that opens, and a pulse says that it is full. Letting go breaks the ring outwards.

Daggers are a pair of pale bamboo leaves on red cord. At a run they swing low with the arms, and in a dash they spread like wings. Their wakes take the colours of the seeds planted, which circle the hero instead of the weapon. A dash draws the hero out into threads, red from the cloak and light wound around it. A blade in the back leaves two long crossing cuts.

## Spells and reactions
Every spell is known by its shape alone, says on the ground at once how far it reaches, arrives fast and a little too far, and leaves by sinking or closing, never by vanishing. It never hides who is caught in it. **Frost** is a ring of crystals leaning out. **Thorn** is a woven wall of arching stems with lit thorns. **Bloom** is a great lotus that opens, smaller as it empties. **Fire** is a seed that falls inside a ring that closes on it, then tongues of flame and scorched ground. **Wind** is long strokes and leaves turning, orange once it burns. A mark left on an enemy stands clear of its body, to be seen from the front: a crust of ice, a thorny coil, a lotus on the back, a lit seed over the head.

A reaction is the loudest thing in a fight: a star, a flash, a kick of the camera, and a burst of its own (splinters, a column of fire, a spiral of flames, stones and dust). A perfect dodge leaves a pale image of the hero in a bright ring, and a shot sent back changes colour and grows.

## Bars and marks
The hero's own are one row of square blocks of lacquer at the middle of the foot of the view (`row.rs`), in the style of the boards: left click, right click, then a block for each socket of the weapon, then the gourd. The two attacks show a small picture in voxels of what the weapon in hand does, under a tiny mouse with its button lit, and dim when there is no breath left for them. A charged attack fills its block with gold from the foot. A spell block shows its seed with its key in gold; until there is sap enough the seed is dim and amber rises behind it, then it takes its colours, pops and keeps a line of amber at its foot. An empty socket is a hollow with its key. A block sinks while its key is held and shakes when a spell is refused. The gourd shows how many sips are left, lifts and tips as it is drunk from, and rattles when empty.

Over the row, stamina is a thin bar across the two attacks and sap one across the spells, each over what it pays for. Health is closest to the eye: one thick bar above them, cut into red blocks of ten, longer with more health but never past the row, darker red where a bloom seed can still win some back, and beating like a heart when it runs low. A lost block hops off. The whole row slides out of sight when there is nothing to tell. Plain colours that light does not change. Over enemies: thin bars in frames of bark and a red mark on the one locked.

## Boards
Menus and messages are made of blocks, like the world behind them: thick slabs of near-black green lacquer with stepped corners, one row of light along the top edge and a dark underside. No outlines, no gold corners, no bark, no rounded or cute shapes. What can be chosen is a smaller block on the slab. Under the mouse it only gets lighter, in its own colour, in 90 ms, and goes dark again in 160. Pressed, it sinks into the slab with all that stands on it. The arrow keys are answered at once. Nothing grows, tilts, slides or is underlined. The world stays in sight behind a menu, only a little darker, because one is still in the game.

Things are shown as the objects they are, and turn all around while they are pointed at. The rarity of a thing is the colour of its whole block: plain lacquer, dark malachite when fine, dark gold when rare. Titles and large numbers are cut like wood with a chisel (`titles.rs`), everything else is our own pixel alphabet (`letters.rs`), always on whole pixels: a point of a menu is two pixels at 1080p. Pale silk for what matters, dimmer silk for the rest, gold for keys and what waits for an answer, sprout green for what gets better, `warn` for what gets worse. Full sentences, few of them. The colours are in the biome files (`lacquer`, `silk`, `malachite`, `gold`, `warn`). The title screen keeps its planks of pale wood.

Boards fade in while growing a little, in place, and another page is on the back: the board turns over. All of it is short (0.3 s at most), never makes the player wait, and can be switched off.

Menus are for a mouse and a keyboard. A click takes or puts on a thing, a second click puts it back, and the bag stays open. A thing can be dragged onto the hero to wear it and out of the bag to drop it, a seed onto the key it should answer to. A line under the bag always says what the mouse and the keys would do right now. Escape lets go first, then closes.

There is one spacing for all of it, in points, kept in `board.rs` and checked by the tests: 12 from the edge of a board to anything on it, 3 or 4 between cells, 6 between buttons, 12 between groups. The title stands at the top left, what can be done with the board at the top right. A board is only as high and as wide as what it holds. A heading is closer to what it names than to what comes before.

The words by things in the world and the bar of the Gardener are the same lacquer with pale letters. A teaching tip stands above the row at the foot of the view, the bar of the Gardener at its top, a notice under that, and nothing covers anything.

The corner at the top right is a **piece of the world, cut out and held up**: a round block of the land around, seen at a slant, with hills, water, pale roads and little crowns of trees in relief, and earth in two layers on its cut side above a thin lip of lacquer. No frame. Up is where one looks, a small N goes round the edge, the hero is a red arrow, and what is worth walking to stands on it as the signs of the map, waiting at the edge when further. Under it the name of the land in carved letters, and in small ones what is straight ahead and how far. Letters here have a dark rim of one voxel in place of a board. With the small map off, a dark round dial takes the place of the land.

The large map is the same piece of the world: known land stands out of it as a block, its hills raised and its edge cut down to the earth, over a dark and flat rumour of what nobody has seen. What a region holds is told on a small card beside its tree.

The title screen has one board of the same blocks as every other, under the wooden name.

Boards say only what helps to choose or what cannot be undone. An empty place says that it is empty, and nothing is told when nothing is known.

**Rising air** is a funnel of brushed ribbons that winds up and opens, with a few leaves in it: never loose strokes.

The bag is three slabs side by side in the middle of the view, not over all of it. On the left is what is carried. In the middle stands the hero in person, turning slowly or dragged with the mouse, in what is worn and in what is pointed at, with the weapon and clothes around them, and under them the places for seeds, each with its key, and the seeds found. On the right is the thing pointed at: its name, one large number, what would change, and the hero's numbers now and with it.

## Death and return
Nothing fades or shrinks away: bodies come apart into the voxels they are made of. The hero's fly into the camera and fill the view, hat at the top and boots at the bottom, then go back and build the hero again. Enemies crumble into a heap while their embers rise, and later gather from the ground.

## Heart-trees
One per region, seen from far away. Each has its own strange silhouette. The old forest's grew around a full circle, then twisted two trunks into one. Never heart-shaped.

In front of it one root opens like a hand around a bed of light, its tips still growing. The weapon left behind floats above it. The key to press is cut in a slice of wood with a plank that says what for, seen only from close by.

## Places on the way
Each is told by its silhouette before its details. A **camp** is a wall of sharpened logs around a fire, with red rags at the way in and smoke above the trees: dark, leaning, against the light. **Gourds of stone** stand on short pillars, grey until they are lit, then red and gold like those of the heart-trees, and they tremble before they go out. A **spring** is a round of mossy rocks with lily leaves. A **waystone** is a leaning slab with a tree cut in it, dark ink that turns to living green once it was read. A chest that somebody keeps is tied with red rope under a strip of paper. Along the roads small gourd lights stand now and then, more useful at night than by day.

Animals are small and quick to leave: spotted deer, hares, magpies with blue tails. They never carry red, so nobody takes them for a threat.

## Hours and weather
A planted seed repaints a region, and each one must be told apart at a glance. **Frost** is snow on pale blue. **Bloom** is pink blossom under a peach sky. **Thorn** is deep malachite, creepers and lime shoots under a jade sky. **Ember** is gold and rust, an autumn that never ends, under smoky blue. **Gale** is silver green and wisteria. What hurts says so before it does: thorns shine, and a red ring lies on the ground where something is about to explode.

The colours of things never change, only the light, the distance and the sky. **Dusk** is persimmon light on plum shadows. **Night** is indigo, never black: one must see who comes. The moon has a halo of two flat washes, stars are small squares, and fireflies light up one after the other. Gourds, embers and seeds keep their full colour, so the heart-tree and every threat stand out more than by day. **Rain** takes the sun away and brings the mist closer, in thin threads and small crowns on the ground. Where Frost grows it snows. Above the clouds nothing falls: only the mist rises.

## Biomes
| Biome | Light / shadow | Status |
|---|---|---|
| Old forest | silk gold / azurite | in game |
| Sea of clouds | warm gold / azurite | in game |
| Red canyon | pale gold / violet | in game |
| Frozen pines | pale rose / deep blue | concept |
| Mushroom hollow | mint / aubergine | in game |

**The red canyon** is the warm half of the same scroll: cliffs striped in rose, rust and ochre, pale sand, jade pools, twisted pines and dry yellow grass. The rock is never the red of the hero and of threats. Terraced mesas, winding gorges, towers left standing and arches over the roads. Its enemies are dark against the pale ground, with ember eyes: a scorpion of stone and root, a lizard that goes under the sand, a whirl of grit that carries a brazier, and a great mantis of petrified wood that guards the heart-trees.

**The mushroom hollow** is the night page of the scroll, dim even at noon: deep blue-violet and teal, wide sunken bowls, stepped caps as broad as a house with glowing gills, still pools, coral terraces of shelf fungus, spores that drift. What shines is painted as shining (the palette), never a lamp for each mushroom. So that the dark stays readable, the ground underfoot and the road are pale, the hero keeps their red, and the enemies are pale or ink against it with points of light: a puffball, a walking cap, a glimmer that passes for harmless lights, and a moth queen whose lantern goes out at half health.
