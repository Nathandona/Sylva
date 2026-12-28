# The skill tree

Five branches, one for each seed. What is planted decides who a hero becomes: plant Bloom and heal, plant Ember and burn. Made for a group first, whole when alone. Combinations may be wildly strong: finding them is the fun.

## Points
- Planting a region, or giving a seed to a friend's tree, gives **3 points** in the branch of that seed. Beating the Wanted of a region where that hero has a seed gives **1** more, once, whether it was beaten before or after planting.
- Points are never stored. They are counted from what the hero planted in every world (`Carried`, and `Regions` in this one), so nothing can be lost, doubled or go out of step. There is no most: the cap of 4 on how deep a seed grows (`DEEPER`) is another matter and stays.
- Spent at a heart-tree, taken back there for free, a whole branch at a time, never in a fight.
- A whole branch costs 23. The way to the First Tree gives about 15 to 20: one branch deep, or two halves.

## Rows

| Row | Price each | Opens when this much is spent in the branch | What |
| --- | --- | --- | --- |
| Spell | free | the seed was found | the spell the seed has today |
| Boosts | 1 | 0 | four small ones |
| Changes | 2 | 2 | four that change how the branch plays |
| New spells | 3 | 5 | two |
| Last | 5 | 10 | one of two, never both |

## Three spells
- Q, E and R hold any three spells known, from any branches. They are chosen at a heart-tree, like the points. One key each from the start, however many places the weapon has.
- A seed in the weapon changes only its two attacks from now on. It no longer decides the spells. Older saves: the seeds that were in the weapon keep their spell on the same key.
- What is always on (boosts, changes, last ones) works without its spell on a key.
- Each spell takes the shape of the weapon in hand: the staff puts it where one aims, the daggers move with it, the sword and shield put it around the hero.

## Rules for all
- Percentages of one kind add up, they do not multiply. Nothing here changes how fast an enemy warns.
- The tough (guardians, elites, stalkers, Wanted, the Gardener) are never fully held for longer than 1.2 s by one spell, and never put to sleep, moved far or turned.
- Friends are never hurt by friends.
- Everything a spell gives a friend goes to the caster too when nobody else is near.
- Numbers are named constants, to be tuned by the bots (`docs/balance.md`).

## Bloom, who keeps the others standing

**Spell** (built): lotus on the ground (staff), mark that heals whoever hits it (daggers), lotus on the shield (sword).

| | Name | What it does |
| --- | --- | --- |
| Boost | Deep roots | Bloom spells heal 25% more |
| Boost | Wide petals | Bloom spells reach 25% wider and last 25% longer |
| Boost | Morning dew | Bloom spells cost 10 less sap |
| Boost | Kind hands | You help a friend up in half the time, and they rise with twice the health |
| Change | Overflow | What heals beyond full health becomes a skin of petals, up to 30, gone after 8 s |
| Change | Drowsy pollen | Enemies your Bloom spells touch hit 20% weaker for 4 s |
| Change | Shared sap | A friend healed by your spell gains 15 sap, once a cast |
| Change | Second bloom | Casting any spell heals the most wounded hero within 12 m by 12 |
| New spell | **Swarm of petals** (45 sap) | Petals fly to the three most wounded heroes within 14 m and heal 30 each. Staff: they jump once more to another. Daggers: whoever they reach runs 20% faster for 3 s. Sword: they stop the next blow |
| New spell | **Sleeping flower** (50 sap) | A bud opens after 1.2 s and puts enemies within 3 m to sleep for 3 s. The hit that wakes one hurts half as much again. The tough are slowed by half instead. Staff: where one aims. Daggers: left behind while leaping back. Sword: around the hero, at once, 2 m |
| Last | Second spring | A hero who falls within 15 m, you as well, rises at once with half their health. Once every 120 s |
| Last | Blood lotus | What your spells heal also hurts the nearest enemy within 6 m by as much |

## Ember, who ends fights

**Spell** (built): falling fire seed (staff), seed stuck on an enemy (daggers), burning charge (sword).

| | Name | What it does |
| --- | --- | --- |
| Boost | White heat | Ember spells hurt 15% more |
| Boost | Wide fire | Explosions of spells reach 20% wider |
| Boost | Dry wood | Ember spells cost 10 less sap |
| Boost | Embers | Explosions of spells leave hot ground for 3 s, 6 health a second |
| Change | Chain | An enemy your spells kill explodes for 30, and that can kill as well |
| Change | Tinder | Setting a bleeding enemy alight gives three times the rest of the bleeding at once, not one and a half |
| Change | Sparks | Explosions of spells throw three sparks that burst for 30% of it |
| Change | Fever | Under 35% health your Ember spells hurt half as much again |
| New spell | **Trail of cinders** (45 sap) | The ground burns for 5 s, 14 health a second, and sets what is there alight. Staff: a line of 9 m ahead. Daggers: behind your steps for 4 s. Sword: a ring around you, 3 m |
| New spell | **Meteor** (90 sap) | After 2 s a rock falls: 170 within 5 m, half at the edge, and it hurts its caster too, by 40. Staff: where one aims. Daggers: it follows the enemy that was aimed at. Sword: the hero leaps and falls with it, unhurt |
| Last | Glass heart | Everything of yours hurts 40% more, and your health is a third lower |
| Last | Endless fuse | An explosion that touches three enemies or more, or one of the tough twice in 4 s, gives back 30 sap |

## Frost, who decides when

**Spell** (built): ice prison (staff), leap back in ice (daggers), fan of ice (sword).

| | Name | What it does |
| --- | --- | --- |
| Boost | Long winter | You hold and slow 20% longer |
| Boost | Wide winter | Frost spells reach 20% wider |
| Boost | Clear water | Frost spells cost 10 less sap |
| Boost | Cold skin | For 4 s after a Frost spell, blows hurt you 15% less |
| Change | Brittle | The frozen suffer 20% more from everyone |
| Change | Spreading cold | Shattering one freezes those within 3 m for 1 s, which does not spread again |
| Change | Thin ice | Frost spells leave ice for 5 s: enemies are 40% slower on it, heroes 15% faster |
| Change | Patience | The tough are held half as long again, never beyond 1.2 s, and lose balance meanwhile |
| New spell | **Hail** (55 sap) | It hails for 4 s within 3.5 m: 8 a stone, twice a second, and every third stone on one enemy freezes it for 0.8 s. Staff: where one aims. Daggers: around you, as you move. Sword: ahead, in the fan |
| New spell | **Ice double** (45 sap) | A statue of you stands for 5 s, draws the enemies, and bursts when it breaks: those near freeze for 1 s. Staff: where one aims. Daggers: where you stood, while you are unseen for 1.5 s. Sword: with twice the health, at your side |
| Last | Absolute zero | A perfect dodge or a parry freezes everyone within 4 m for 1.2 s. Once every 8 s |
| Last | Ice billiards | The frozen slide when thrown: 45 to whoever they strike, who freezes and slides on |

## Thorn, who stands in front

**Spell** (built): wall of brambles (staff), dash that leaves brambles (daggers), ring of brambles (sword).

| | Name | What it does |
| --- | --- | --- |
| Boost | Long thorns | Your bleeding hurts 25% more |
| Boost | Old brambles | Brambles stand 2 s longer and are a quarter longer |
| Boost | Rich soil | Thorn spells cost 10 less sap |
| Boost | Bark | Near your own brambles, blows hurt you 15% less |
| Change | Hungry brambles | A tenth of what your bleeding hurts comes back as health |
| Change | Provoke | Whoever touches your brambles hunts you for 3 s |
| Change | Hooks | Whoever leaves your brambles is pulled back, once |
| Change | Hedge | Heroes near your brambles suffer 15% less |
| New spell | **Skin of bark** (45 sap) | For 6 s blows hurt 40% less, and whoever gives them bleeds. Staff: also on the friend aimed at. Daggers: 3 s, and the first blow does nothing. Sword: also on friends within 5 m |
| New spell | **Grasping roots** (50 sap) | Roots pull up to four enemies together and hold them for 0.8 s. Staff: to where one aims. Daggers: they pull you to your target. Sword: to you |
| Last | Punching bag | Half of what you suffer is stored, 120 at most, and your next heavy attack gives it back three times, to all within 4 m |
| Last | Old oak | A quarter of what friends within 10 m suffer goes to you instead, and you have 40 more health |

## Gale, who is never there

**Spell** (built): whirlwind (staff), leap and dive (daggers), great sweep (sword).

| | Name | What it does |
| --- | --- | --- |
| Boost | Strong wind | You throw enemies 25% harder |
| Boost | Light feet | You run 10% faster for 4 s after a spell |
| Boost | Thin air | Gale spells cost 10 less sap |
| Boost | Wide wind | Gale spells reach 20% wider |
| Change | Slipstream | You and the friends within 10 m run 10% faster after a spell, and their next roll costs nothing (yours when nobody is near) |
| Change | Tailwind | After a Gale spell your next two rolls cost nothing |
| Change | Hard walls | An enemy thrown against something suffers three times as much and is stunned 0.6 s longer |
| Change | Carried fire | What a Gale spell touches passes its cold, fire and bleeding on to the others it touches |
| New spell | **Step of wind** (30 sap) | You are 8 m further, through everyone, and nothing touches you on the way. Staff: a gust stays where you were. Daggers: you end behind your target. Sword: those you cross are thrown aside |
| New spell | **Updraft** (45 sap) | A column of air rises for 5 s, 3 m wide. Enemies hang in it for 1.2 s, and any hero can ride it up and glide. Staff: where one aims. Daggers: you rise first, and your next dive hurts half as much again. Sword: around you |
| Last | Storm | Every fifth hit in a row sends a blade of wind through everything ahead |
| Last | Eye of the storm | With two enemies or more within 5 m, you attack 25% faster, and rolls cost half |

## Combinations with a name
Found by doing them, then kept in a book on the page of the tree, with who was there. Until then only the names are seen. They give nothing but the pleasure.

| Name | What was done |
| --- | --- |
| The Bomb | Pull four enemies together, then one explosion touches them all |
| Vampire | Win back 100 health in 10 s from bleeding and Blood lotus |
| Immortal coward | Rise by Second spring while nothing had touched you for 5 s before the fall |
| Ice billiards | One frozen enemy sets off three others |
| Punching bag | Give back 300 in one blow |
| Meteor shower | Two meteors, from two heroes, touch the same enemy within 2 s |
| The Gardener's nightmare | Break the balance of the Gardener with a reaction |
| Winter garden | One hero's brambles cut an enemy that another shatters |
| Avalanche | One hero's frozen enemy is thrown into something by another's wind |
| Thorn storm | A whirlwind holds three enemies bleeding from another hero's brambles |
| Snow globe | Hail falls on an enemy hanging in another hero's updraft |
| Borrowed wings | Glide on another hero's updraft |

An explosion is any burst of fire. Punching bag counts 300 over all those the blow struck. "Who was there" is everyone who did a part and every hero within 25 m.

## The page
On the page of the heart-tree, beside the bag, and to be read anywhere from the pause menu. Five branches of a real tree in blocks, the one in the middle that was planted most, its knots lit when they are taken. Pointing at one says in one or two sentences what it does with the weapon in hand. The three keys stand below, spells are dragged there. A branch that has nothing yet shows only its seed.

## Steps
- [x] Points, the page, the three keys, saves, co-op, with Bloom and Ember whole
- [x] Frost and Thorn
- [x] Gale, the combinations and their book
- [ ] The bots spend points, and each last power is measured alone and in a group
