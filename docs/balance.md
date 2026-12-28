# Balance, measured by a player made of numbers

Nobody can play for now, so difficulty is settled by `bot.rs` (a player) and `bout.rs` (its fights) in `sylva_sim`. Run `cargo run -p sylva_sim --example duel` (`main`), or `matrix`, `weapons`, `seeds`, `blows`, `hour`, `first` (the first guardian against three kinds of gear), `only "elder,camp of 4" <regions>`, `log <scene> <new|usual|good> <regions> <seed> [daggers|sword]`. `--fights N` (200 by default, use 40 for `matrix`). On 4 threads beside other work: `main` about 6 minutes, `matrix --fights 40` about 6 minutes. The test `difficulty_holds` takes under 2 s and only catches large breaks.

## The player

It only writes `Intent`, and sees places, which blow is being wound up and since when, shots, warned ground and its own bars. It never reads an enemy's dice.

| | new | usual | good |
|---|---|---|---|
| reaction to a sign, mean (sd) in s | 0.45 (0.12) | 0.32 (0.08) | 0.25 (0.05) |
| wrong answer | 35% | 15% | 4% |
| spread of timing in s | 0.13 | 0.08 | 0.045 |
| drinks under this health | 30% | 50% | 55% |
| stamina kept for a roll | none | yes | yes |
| spells | seldom | when useful | at once, sets up reactions |

## What the hero is assumed to have

No clothes, 3 flasks, no other help. A third of the fights with each of the staff, the daggers and the sword and shield (the older tables below were measured with the first two only).

- Start (0 regions): worn weapon (power 10, 1 slot), 100 health, no seed.
- First guardian (`Kit::glade`): a fine weapon (power 14, 2 slots), Ember and Frost, 100 health. The first chest, on the road, gives a fine weapon and one seed; the two of the glade give a rare weapon one time in two.
- N regions out: power 16 + 2N (a rare weapon of the region before, see `loot.rs`), 3 slots, the same three seeds, 100 + 20N health (one heart-fruit for each guardian on the way).

## Before and after, at the start unless said (200 fights; new / usual / good)

| fight | won % before | won % after | seconds before | seconds after | health lost %, after |
|---|---|---|---|---|---|
| hollow | 100 100 100 | 100 100 100 | 4 4 4 | 7 7 7 | 7 3 3 |
| thistle | 100 100 100 | 100 100 100 | 3 3 4 | 5 6 7 | 12 9 10 |
| lizard | 100 100 100 | 100 100 100 | 6 7 6 | 9 10 10 | 23 4 2 |
| 2 hollows + thistle | 100 100 100 | 100 100 100 | 14 16 16 | 24 30 29 | 75 25 26 |
| camp of 4 (shield) | 90 96 97 | 58 59 68 | 40 37 34 | 53 49 55 | 175 58 45 |
| stalker | 100 100 100 | 22 86 88 | 16 17 15 | 39 59 62 | 178 85 42 |
| elite thistle | 100 100 100 | 100 100 100 | 5 7 7 | 15 20 19 | 51 33 34 |
| elite boulder | 66 97 92 | 84 98 94 | 34 49 52 | 35 47 50 | 114 50 24 |
| elite lizard | 100 100 100 | 82 77 74 | 12 16 16 | 26 39 40 | 128 59 31 |
| elder | 100 100 100 | 60 100 100 | 11 7 9 | 89 72 67 | 180 47 13 |
| mantis, 1 region out | 99 100 100 | 15 90 98 | 12 9 10 | 80 76 65 | 227 96 65 |
| lion, 2 regions out | 100 100 100 | 17 92 99 | 15 12 12 | 80 79 72 | 243 120 80 |

The elder (2800 health) and the mantis (2600) were lowered after the first round (5000 and 3400): more health only made the fight longer than that with the last boss, without changing who wins. Those two rows and the lion are of 60 fights.

The elder by what one brings (60 fights, `first`), which is why the goal line sends to the chests first:

| gear | won % | seconds | health lost % |
|---|---|---|---|
| straight from the road: power 13, 1 slot, 1 seed | 37 85 98 | 100 83 79 | 225 102 71 |
| after the glade: power 14, 2 slots, 2 seeds | 60 100 100 | 89 72 67 | 180 47 13 |
| lucky: rare, power 17, 3 slots, 3 seeds | 68 100 100 | 59 48 39 | 162 41 20 |

Health lost counts every wound of the fight, so it passes 100 when flasks are drunk.

The first hour (60 each), before and after: a new player fell 0.0 then 9.9 times (half of them never, one in ten over 30 times), usual and good 0.0 then 0.0. The elder fell in 6, 5 and 5 minutes before, 13, 8 and 7 after. With the road from a calm start (24 each): 12, 8 and 8 minutes, half of the new players never fall, and one in ten meets the elder over 50 times (the bot never learns, and never leaves to find something better).

## One to four heroes (`group`, usual player, 120 fights)

`group.rs` counts the heroes within 24 m of a fight, alive or down. Each one past the first gives a lone big foe (guardian, elite, Wanted, stalker) half its health and balance bar again, and each member of a group of enemies one more of its kind, up to 15 in all. With one hero nothing changes: the one-hero tables are the same figures as before.

| won % / seconds | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| hollow | 100 / 6 | 100 / 3 | 100 / 2 | 100 / 2 |
| 2 hollows + thistle | 100 / 26 | 100 / 25 | 100 / 26 | 100 / 27 |
| camp | 100 / 27 | 99 / 30 | 100 / 27 | 99 / 27 |
| camp of 4 | 68 / 46 | 73 / 59 | 68 / 60 | 67 / 46 |
| stalker | 93 / 51 | 100 / 30 | 100 / 25 | 100 / 23 |
| elite boulder | 84 / 54 | 98 / 32 | 100 / 26 | 100 / 24 |
| elite lizard | 83 / 29 | 100 / 24 | 100 / 21 | 100 / 20 |
| elder | 94 / 76 | 99 / 60 | 99 / 55 | 100 / 53 |
| mantis, 1 region out | 86 / 94 | 99 / 70 | 100 / 62 | 100 / 58 |
| wanted thistle, 1 region out | 88 / 36 | 100 / 26 | 100 / 21 | 100 / 19 |
| mean | 90 / 44 | 97 / 36 | 97 / 33 | 97 / 30 |

What was learnt:
- More health hardly changes who wins: from 42 to 65% for each friend moved wins by a point or two and only made fights longer. More enemies do change it, so the camp is where the number counts.
- Lone big foes are won almost every time by a group: whoever it is not hunting strikes freely, and friends help each other up. Making them as risky as for one would take long bars, so they were left short.
- The bots of a party are copies with the same weapon and seeds. They help a friend up when no blow is near them, and do not plan anything together.
- The Gardener is not measured.

## The mushroom hollow

Measured one region out (60 fights; new / usual / good), with `duel only <scene> 1`.

| fight | won % | seconds | health lost % |
|---|---|---|---|
| puffball | 100 100 100 | 7 5 5 | 3 0 0 |
| shellcap | 97 100 100 | 40 11 6 | 1 2 1 |
| glimmer | 100 100 100 | 4 3 5 | 3 0 0 |
| elite puffball | 100 100 100 | 24 13 12 | 17 21 23 |
| elite shellcap | 100 100 100 | 7 4 5 | 6 0 0 |
| elite glimmer | 100 100 100 | 10 7 10 | 17 5 1 |
| moth queen | 12 93 97 | 80 76 70 | 231 93 67 |
| mantis, for comparison | 13 90 100 | 81 77 64 | 231 94 62 |

When one of the three is the Wanted of a region (`duel wanted <kind> --fights 40`, one region out, usual player): puffball 44 to 53 s and won 85 to 98%, shellcap 40 to 53 s and 100%, glimmer 32 to 46 s and 95 to 100%.

The bot does not see that a shellcap opens: a new player hits its shell for a long time. It reads a glimmer as any other foe, so the lure is not measured.

## The sword and shield (`weapons`, 60 fights a cell, staff / daggers / sword)

The bot raises the shield before a blow it can stop (0.45, 0.27 or 0.14 s ahead for a new, usual or good player: within 0.2 s is a parry), rolls or jumps from the others, and lets go to strike back.

| mean | won % | seconds | health lost % |
|---|---|---|---|
| all scenes, usual, start | 92 / 99 / 98 | 35.5 / 21.8 / 21.6 | 25 / 37 / 37 |
| all scenes, usual, two regions out | 97 / 98 / 99 | 19.6 / 14.5 / 16.4 | 11 / 19 / 24 |
| guardians, usual, start | 95 / 92 / 94 | 98 / 63 / 67 | 77 / 115 / 101 |
| guardians, usual, two regions out | 99 / 85 / 91 | 84 / 71 / 74 | 58 / 122 / 110 |
| guardians, good, two regions out | 100 / 99 / 96 | 71 / 62 / 66 | 28 / 84 / 73 |

Only the knight's numbers were tuned: cuts 11, 11 and 23, riposte 40, bash 22, a block costs 4 stamina and 0.65 for each point of the blow, a parry fills 55 of the balance bar and the third cut 15. The elder is the one guardian where the sword trails (85 and 73% of usual players win, against 100 and 97 to 100): its quake cannot be stopped and catches a long cut.

## Targets that numbers did not reach

- **The usual player beats guardians 88 to 100% of the time** (target 45 to 60, too harsh for a first guardian). No blow may take more than 40% of the health, and three flasks give 220% of it. More health lengthens the fight without changing who wins (elder from 3600 to 5200: usual stays near 98).
- **The new player beats the elder six times in ten**, which is wanted for the first guardian, and the next two less than one time in five.
- **Groups of three are still won** (target usual 85, new 55). Two strike at most, with 0.45 s between them (`foe.rs`): harder groups need more damage from each, which breaks the target for one alone.
- **Elites are won more than 80%** of the time by the usual player, except the lizard, and the plain ones (thistle, bell) last under 25 s.
- **The first hour is too short and too easy for whoever is not new**: the region holds about 10 minutes of fights (target 20 to 40). It needs content, not numbers.
- **Past the first region ordinary enemies fall in 4 to 5 s** and the stalker becomes easy: three seeds in one weapon nearly double what it deals (thorns split in three on a large body, ember adds nearly half).
- **The staff takes longer than daggers**: a mean of 35 s against 22 at the start, 23 against 18 two regions out (wins 94 and 99%). The gap was there before. It may be the bot: it keeps 6 m with the staff and never leaves the back of an enemy with daggers.

## The skill tree (`tree`, usual player, 60 fights each)

Weapons at distance 1 with the branch's seed planted, its free spell on a key and the new spells once learnt. Scenes: stalker, two hollows and a thistle, a camp of four, the elite lizard, the elder, the mantis. 6 points are the four boosts and one change, 12 add the two new spells. Each cell is the share won and the seconds of a fight.

| Points | Bloom alone | Bloom, three | Ember alone | Ember, three |
|---|---|---|---|---|
| 0 | 93% 58 s | 100% 39 s | 89% 38 s | 100% 25 s |
| 6 | 94% 58 s | 100% 39 s | 93% 34 s | 100% 23 s |
| 12 | 96% 58 s | 100% 38 s | 93% 33 s | 100% 22 s |
| 23, first last power | 96% 58 s (Second spring) | 100% 38 s | 91% 24 s (Glass heart) | 99% 17 s |
| 23, second last power | 96% 56 s (Blood lotus) | 100% 38 s | 95% 29 s (Endless fuse) | 100% 21 s |

Nothing wins everything alone: the mantis stays at 57 to 77% for one hero. Three already win nearly all of these without any point, so a group shows only in the time. Bloom changes little in a bot that rarely fights long enough to need healing, and the bot casts the new spells by simple rules.

## The Wanted (`wanted`, distance 1, usual player, 40 fights)

Fights last 36 to 50 s for most (26 to 69), and no blow takes more than 40%. The target of 60 to 90% won is reached by thistles and lizards, and by few others: most are won 95 to 100%, for the same reason as the guardians below. A whirl is never wanted (a staff with Ember and Frost almost never beat it), nor is a gusty crane or lizard.

## What to trust

Solid: how long fights last within about a third, that no blow takes more than 40% (read from the rules), the order of what is dangerous, that guardians used to die in 12 s, what flasks and group sizes allow.

Depends on the bot: shares of wins (they move by 20 points with its habits), the staff against daggers, which blows hit a good player (the lion's five gusts hit it 60% of the time, mostly because it does not look for the gap between them).

Cannot be measured: the camera, whether a sign can be seen and read, the ground beyond the flat glade, how friends play together, fun, and whether a guardian of 80 s with a long health bar is a pleasure.

The Gardener is left out. To add them, put `Dweller::Gardener` in `GUARDIANS` (`bout.rs`), and check that their brain (`gardener.rs`) runs in a bout.
