//! The tables of the player made of numbers. See `docs/balance.md`.
//!
//! `cargo run -p sylva_sim --example duel -- [what] [--heroes N] [--fights N] [--threads N]`, where `what` is
//! `main` (default), `shrine` (one, two and three bowls of the cursed shrine), `only <names> <far>`, `fort|nest|mine|bridge|mushroom [seed]` (the keeper of that place beside the guardian and the wanted of its region), `roots [1,2,4]` (runs of the Roots, how deep), `matrix`, `weapons [parts]`, `seeds`, `blows`, `hour`, `first`, `wanted [part]`, or
//! `tree [names] [--scenes a,b] [--heroes 1,2]` (the skill tree and strong mixes at 0, 6, 18 and 23 points), `log <scene> <skill> <far> <seed> [daggers|sword]`.

use sylva_sim::{
    arms::{Knack, Seed, Weapon},
    bot::Skill,
    bout::*,
    roots::play,
    skills::{Row, Skill as Knot},
};
use std::time::Instant;
use sylva_worldgen::{Dweller, GreatKind, Law, Laws, Odd, RegionId, Terrain};

const STAFF: Weapon = Weapon::Staff;
const DAGGERS: Weapon = Weapon::Daggers;
const SWORD: Weapon = Weapon::Sword;

fn both(far: u32, seeded: bool) -> Vec<Kit> {
    Weapon::HELD.map(|weapon| Kit::at(far, weapon, seeded)).to_vec()
}

/// The first guardian meets the hero of the glade, the others a hero of their distance.
fn guardian_kits(far: u32, weapons: &[Weapon]) -> Vec<Kit> {
    weapons.iter().map(|weapon| if far == 0 { Kit::glade(*weapon) } else { Kit::at(far, *weapon, true) }).collect()
}

/// The distance at which each guardian is first likely to be met.
fn home_of(kind: Dweller) -> u32 {
    match kind {
        Dweller::Elder => 0,
        Dweller::Mantis | Dweller::Moth => 1,
        _ => 2,
    }
}

fn scenes(far: u32) -> Vec<(Scene, Vec<Kit>)> {
    // The start: the worn weapon and nothing else.
    let kits = |_: &Scene| both(far, far > 0);
    let mut all: Vec<Scene> = ORDINARY.into_iter().map(alone).collect();
    all.push(Scene::new("strider", &[Who::Plain(Dweller::Strider)]));
    all.extend(groups());
    all.extend(elites());
    let mut all: Vec<(Scene, Vec<Kit>)> = all.into_iter().map(|scene| (scene.clone(), kits(&scene))).collect();
    all.extend(GUARDIANS.into_iter().map(|kind| (alone(kind), guardian_kits(far, &Weapon::HELD))));
    all
}

fn cells(scenes: &[(Scene, Vec<Kit>)], far: u32) -> Vec<Cell> {
    scenes.iter().flat_map(|(scene, kits)| Skill::ALL.map(|skill| Cell { scene: scene.clone(), far, kits: kits.clone(), skill })).collect()
}

fn three(tallies: &[Tally], f: impl Fn(&Tally) -> f32) -> String {
    tallies.iter().map(|t| format!("{:4.0}", f(t))).collect::<Vec<_>>().join(" ")
}

fn share(t: &Tally, i: usize) -> f32 {
    100.0 * t.dealt[i] / t.dealt.iter().sum::<f32>().max(1.0)
}

/// One line for each scene: wins, seconds and health lost by skill, then the usual player in detail.
fn table(title: &str, scenes: &[(Scene, Vec<Kit>)], far: u32, fights: u32, threads: usize) {
    let tallies = measure(&cells(scenes, far), fights, threads);
    println!("\n== {title} ({fights} fights a cell, new usual good) ==");
    println!("{:24} {:14}  {:14}  {:14}  | usual: fla dod brk  light heavy spell react  sap-wasted", "scene", "won %", "seconds", "health lost %");
    for ((scene, _), t) in scenes.iter().zip(tallies.chunks(3)) {
        let u = &t[1];
        println!(
            "{:24} {}  {}  {}  | {:5.1} {:3.1} {:3.1}  {:4.0}% {:4.0}% {:4.0}% {:4.0}%  {:5.0}",
            scene.name,
            three(t, Tally::win),
            three(t, Tally::time),
            three(t, |t| 100.0 * t.each(t.lost)),
            u.each(u.flasks),
            u.each(u.dodges),
            u.each(u.breaks),
            share(u, 0),
            share(u, 1),
            share(u, 2),
            share(u, 3),
            u.each(u.wasted),
        );
    }
}

/// Each named weapon against the same weapon without its rule: how much faster the won fights
/// end, and how many more are won, over every scene two regions out.
fn named_weapons(fights: u32, threads: usize) {
    let all = scenes(2);
    let of = |weapon: Weapon, knack: Option<Knack>| {
        let picked: Vec<(Scene, Vec<Kit>)> = all.iter().map(|(scene, kits)| (scene.clone(), kits.iter().filter(|kit| kit.weapon == weapon).map(|kit| Kit { knack, ..kit.clone() }).collect())).collect();
        measure(&cells(&picked, 2), fights, threads)
    };
    println!("\n== named weapons at distance 2: faster kills and more fights won, in %, new | usual | good ==");
    for weapon in Weapon::HELD {
        let without = of(weapon, None);
        for knack in [Knack::LateSting, Knack::RamsFall, Knack::Wandering] {
            let with = of(weapon, Some(knack));
            let row = |from: usize| {
                Skill::ALL.into_iter().enumerate().map(|(skill, _)| {
                    let (mut speed, mut scored, mut wins) = (0.0, 0, 0.0);
                    let scenes = (from..all.len()).map(|i| i * 3 + skill);
                    let count = scenes.len() as f32;
                    for i in scenes {
                        if without[i].won > 0 && with[i].won > 0 {
                            speed += (without[i].time() / with[i].time()).ln();
                            scored += 1;
                        }
                        wins += with[i].win() - without[i].win();
                    }
                    format!("{:+5.1} {:+5.1}", 100.0 * ((speed / scored.max(1) as f32).exp() - 1.0), wins / count)
                }).collect::<Vec<_>>().join("  |  ")
            };
            let guardians = all.iter().position(|(scene, _)| scene.guardian()).unwrap_or(0);
            println!("{:8} {:10}  all {}", format!("{weapon:?}"), format!("{knack:?}"), row(0));
            println!("{:19}  guardians {}", "", row(guardians));
        }
    }
}

/// Which blows hit most: how often each hurts when it is used, by skill, and the hardest it hits.
fn blows(far: u32, fights: u32, threads: usize) {
    let all = scenes(far);
    let tallies = measure(&cells(&all, far), fights, threads);
    let mut by_skill = [Tally::default(), Tally::default(), Tally::default()];
    tallies.iter().enumerate().for_each(|(i, t)| by_skill[i % 3].add(t));
    println!("\n== blows at distance {far}: share of uses that hurt (new usual good), hardest hit in % of health, times it killed ==");
    for (attack, new) in &by_skill[0].blows {
        let of = |t: &Tally| t.blows.get(attack).copied().unwrap_or_default();
        let rate = |t: &Tally| 100.0 * of(t).hit as f32 / of(t).begun.max(1) as f32;
        if new.begun == 0 {
            continue;
        }
        let hardest = by_skill.iter().map(|t| of(t).hardest).fold(0.0, f32::max);
        println!("{attack:12} {:4.0} {:4.0} {:4.0}  {:3.0}%  {:5} {:5} {:5}", rate(&by_skill[0]), rate(&by_skill[1]), rate(&by_skill[2]), 100.0 * hardest, of(&by_skill[0]).killed, of(&by_skill[1]).killed, of(&by_skill[2]).killed);
    }
}

/// The three weapons on the same enemies.
fn weapons(fights: u32, threads: usize, only: Option<&str>) {
    for far in [0, 2] {
        let mut all = scenes(far);
        all.retain(|(scene, _)| only.is_none_or(|parts| parts.split(',').any(|part| scene.name.contains(part))));
        let split = |weapon: Weapon| -> Vec<(Scene, Vec<Kit>)> { all.iter().map(|(scene, kits)| (scene.clone(), kits.iter().filter(|kit| kit.weapon == weapon).cloned().collect())).collect() };
        let each = Weapon::HELD.map(|weapon| measure(&cells(&split(weapon), far), fights, threads));
        println!("\n== staff | daggers | sword at distance {far}: won %, seconds, health lost %, usual and good ==");
        for (i, (scene, _)) in all.iter().enumerate() {
            let row = |t: &[Tally]| format!("{} {} {}", three(&t[i * 3 + 1..i * 3 + 3], Tally::win), three(&t[i * 3 + 1..i * 3 + 3], Tally::time), three(&t[i * 3 + 1..i * 3 + 3], |t| 100.0 * t.each(t.lost)));
            println!("{:24} {}", scene.name, each.each_ref().map(|t| row(t)).join("  |  "));
        }
        // All the scenes, then the guardians alone.
        for (name, from) in [("all", 0), ("guardians", all.iter().position(|(scene, _)| scene.guardian()).unwrap_or(all.len()))] {
            if from == all.len() {
                continue;
            }
            for (skill, at) in [("usual", 1), ("good", 2)] {
                let mean = |t: &[Tally], f: &dyn Fn(&Tally) -> f32| (from..all.len()).map(|i| f(&t[i * 3 + at])).sum::<f32>() / (all.len() - from) as f32;
                let line = |f: &dyn Fn(&Tally) -> f32| each.each_ref().map(|t| format!("{:5.1}", mean(t, f))).join(" | ");
                println!("mean, {name}, {skill}: won {} %, seconds {}, health lost {} %", line(&Tally::win), line(&Tally::time), line(&|t| 100.0 * t.each(t.lost)));
            }
        }
    }
}

/// Runs of the Roots: how deep one, two and four heroes get, new, usual and good. `only` keeps
/// the parties of that size, such as `1` or `2,4`.
fn roots(runs: u32, threads: usize, only: Option<&str>) {
    let heroes: Vec<u8> = [1u8, 2, 4].into_iter().filter(|n| only.is_none_or(|only| only.split(',').any(|part| part == n.to_string()))).collect();
    println!("{runs} runs a line: the room each ended in, of {} at most", play::DEEPEST);
    for heroes in heroes {
        for skill in Skill::ALL {
            let next = std::sync::atomic::AtomicU32::new(0);
            let done = std::sync::Mutex::new(Vec::new());
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| {
                        let mut world = play::land();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if i >= runs {
                                break;
                            }
                            let kit = Kit::at(6, Weapon::HELD[i as usize % 3], true);
                            let (went, back) = play::play(world, &kit, heroes, skill, i * 613 + 11);
                            world = back;
                            done.lock().unwrap().push(went);
                        }
                    });
                }
            });
            let mut went = done.into_inner().unwrap();
            went.sort_by_key(|went| went.depth);
            let n = went.len().max(1);
            let past = |depth| 100 * went.iter().filter(|went| went.depth > depth).count() / n;
            let mean = |f: &dyn Fn(&play::Went) -> f32| went.iter().map(f).sum::<f32>() / n as f32;
            println!(
                "{heroes} {:6} depth median {:2} mean {:4.1} ({:2} to {:2}), past the first guardian {:3}%, past the second {:3}%, {:4.1} min, stuck {}",
                skill.name(),
                went[n / 2].depth,
                mean(&|went| went.depth as f32),
                went[0].depth,
                went[n - 1].depth,
                past(5),
                past(10),
                mean(&|went| went.seconds) / 60.0,
                went.iter().filter(|went| went.stuck).count(),
            );
            for went in went.iter().filter(|went| went.stuck) {
                println!("    stuck at {} in {:?}", went.depth, went.task);
            }
        }
    }
}

/// The first guardian against a hero straight from the road, from the glade, and one who was lucky.
fn first(fights: u32, threads: usize) {
    let kits: [(&str, fn(Weapon) -> Kit); 3] = [("elder, from the road", Kit::road), ("elder, from the glade", Kit::glade), ("elder, lucky", Kit::thorough)];
    let scenes: Vec<_> = kits.into_iter().map(|(name, kit)| (Scene::new(name, &[Who::Plain(Dweller::Elder)]), Weapon::HELD.map(kit).to_vec())).collect();
    table("the first guardian", &scenes, 0, fights, threads);
}

/// Who may be wanted: every kind a region can hold.
const WANTED_KINDS: [Dweller; 11] = [Dweller::Hollow, Dweller::Thistle, Dweller::Boulder, Dweller::Crane, Dweller::Bell, Dweller::Ram, Dweller::Scorpion, Dweller::Lizard, Dweller::Puffball, Dweller::Shellcap, Dweller::Glimmer];

/// Each wanted alone, one region out: every kind with every rule, by the usual player.
fn wanted(fights: u32, threads: usize, only: Option<&str>) {
    let scenes: Vec<Scene> = WANTED_KINDS.into_iter().flat_map(|kind| Odd::ALL.map(|odd| Scene::new(format!("{} {}", name(kind), format!("{odd:?}").to_lowercase()), &[Who::Wanted(kind, odd)]))).filter(|scene| only.is_none_or(|part| scene.name.contains(part))).collect();
    let cells: Vec<Cell> = scenes.iter().map(|scene| Cell { scene: scene.clone(), far: 1, kits: Weapon::HELD.map(|weapon| Kit::at(1, weapon, true)).to_vec(), skill: Skill::Usual }).collect();
    let tallies = measure(&cells, fights, threads);
    println!("\n== the wanted at distance 1, usual player ({fights} fights each): won %, seconds, health lost %, hardest blow % ==");
    for (scene, t) in scenes.iter().zip(&tallies) {
        let hardest = t.blows.values().map(|blows| blows.hardest).fold(0.0, f32::max);
        println!("{:24} {:4.0} {:4.0} {:4.0} {:4.0}", scene.name, t.win(), t.time(), 100.0 * t.each(t.lost), 100.0 * hardest);
    }
}

/// Each seed alone, in a weapon with one slot.
/// Branches of the skill tree and strong mixes, at 0, 6, 18 and 23 points: 18 is all of a branch but
/// its last power, 23 the same with one. `only` keeps the rows of those names (`branches`: no mix),
/// `--scenes` the scenes named and `--heroes 1,2` those sizes of group.
fn tree(fights: u32, threads: usize, only: Option<&str>, chosen: Option<&str>, counts: &[u8]) {
    const NONE: usize = usize::MAX;
    let mut builds: Vec<(String, Vec<(Seed, u16)>, usize)> = Vec::new();
    for seed in Seed::ALL {
        // With no points, its own seed and the free spell of it, as anyone has it.
        for points in [0, 6, 18] {
            builds.push((format!("{seed:?} {points}"), vec![(seed, points)], NONE));
        }
        for (i, last) in Knot::of(seed).filter(|skill| skill.row() == Row::Last).enumerate() {
            builds.push((format!("{seed:?} 23 {last:?}"), vec![(seed, 23)], i));
        }
    }
    let mix = |a: Seed, b: Seed| format!("{a:?}+{b:?}");
    for (a, b) in [(Seed::Ember, Seed::Thorn), (Seed::Frost, Seed::Gale)] {
        builds.push((format!("{} 6", mix(a, b)), vec![(a, 3), (b, 3)], NONE));
    }
    for (a, last, b) in [(Seed::Ember, 0, Seed::Thorn), (Seed::Frost, 1, Seed::Gale), (Seed::Gale, 0, Seed::Ember), (Seed::Bloom, 1, Seed::Thorn), (Seed::Thorn, 1, Seed::Bloom)] {
        builds.push((format!("{} 23", mix(a, b)), vec![(a, 17), (b, 6)], last));
    }
    for (a, b) in [(Seed::Ember, Seed::Gale), (Seed::Frost, Seed::Ember)] {
        builds.push((format!("{} 12+11", mix(a, b)), vec![(a, 12), (b, 11)], NONE));
    }
    if let Some(only) = only {
        builds.retain(|(name, ..)| only.split(',').any(|part| if part == "branches" { !name.contains('+') } else { name.contains(part) }));
    }
    let names: Vec<&str> = chosen.unwrap_or("2 hollows+thistle,camp of 4,stalker,elite lizard,elder,mantis").split(',').collect();
    let mut places: Vec<(Scene, u32)> = scenes(0).into_iter().filter(|(scene, _)| scene.name != "mantis" && names.contains(&scene.name.as_str())).map(|(scene, _)| (scene, 0)).collect();
    if names.contains(&"mantis") {
        places.push((alone(Dweller::Mantis), 1));
    }
    assert_eq!(places.len(), names.len(), "no such scene in {names:?}");
    // All the rows at once, so that no thread waits.
    let cells: Vec<Cell> = builds.iter().flat_map(|(_, branches, last)| {
        let kits: Vec<Kit> = Weapon::HELD.map(|weapon| Kit { seeds: Vec::new(), ..Kit::at(1, weapon, false) }.grown(branches, *last)).to_vec();
        places.iter().map(move |(scene, far)| Cell { scene: scene.clone(), far: *far, kits: kits.clone(), skill: Skill::Usual })
    }).collect();
    let scene_names: Vec<&str> = places.iter().map(|(scene, _)| scene.name.as_str()).collect();
    for &count in counts {
        println!("\n== {count} heroes, {fights} fights each, usual player: {} ==", scene_names.join(" | "));
        println!("wins % and seconds, mean and by scene, then the falls of the first hero in a fight and fights lost to the clock %");
        let results = together(&cells, fights, threads, count);
        for ((name, ..), row) in builds.iter().zip(results.chunks(places.len())) {
            let mean = |f: fn(&Tally) -> f32| row.iter().map(f).sum::<f32>() / row.len() as f32;
            let each: Vec<String> = row.iter().map(|tally| format!("{:3.0} {:3.0}", tally.win(), tally.time())).collect();
            let falls = mean(|t| t.each(t.blows.values().map(|blows| blows.killed).sum::<u32>() as f32));
            let slow = mean(|t| 100.0 * t.each(t.slow as f32));
            println!("{name:28} {:5.1}% {:5.1}s  [{}]  {falls:.2} {slow:3.0}", mean(Tally::win), mean(Tally::time), each.join(" | "));
        }
    }
}

fn seeds(fights: u32, threads: usize) {
    let foes = [alone(Dweller::Hollow), groups()[2].clone(), alone(Dweller::Stalker), alone(Dweller::Elder)];
    let mut scenes = Vec::new();
    for seed in std::iter::once(None).chain(Seed::ALL.map(Some)) {
        for weapon in Weapon::HELD {
            let kit = Kit { seeds: seed.into_iter().collect(), power: 14, ..Kit::start(weapon) };
            scenes.extend(foes.iter().map(|scene| (scene.clone(), vec![kit.clone()])));
        }
    }
    let cells: Vec<Cell> = scenes.iter().map(|(scene, kits)| Cell { scene: scene.clone(), far: 0, kits: kits.clone(), skill: Skill::Good }).collect();
    let tallies = measure(&cells, fights, threads);
    println!("\n== one seed at a time, good player, power 14: won %, seconds, casts a fight; hollow, 2 hollows+thistle, stalker, elder ==");
    for (i, seed) in std::iter::once(None).chain(Seed::ALL.map(Some)).enumerate() {
        for (w, weapon) in ["staff", "daggers", "sword"].into_iter().enumerate() {
            let t = &tallies[(i * 3 + w) * 4..][..4];
            let casts: f32 = t.iter().map(|t| t.each(t.casts.values().sum::<u32>() as f32)).sum::<f32>() / 4.0;
            let time = t.iter().map(Tally::time).sum::<f32>();
            println!("{:6} {weapon:8} {}  {}  total {time:5.0} s  casts {casts:.1}", seed.map_or("none".into(), |s| format!("{s:?}").to_lowercase()), three(t, Tally::win), three(t, Tally::time));
        }
    }
}

fn hours(many: u32, threads: usize) {
    println!("\n== the first hour ({many} each) ==");
    for skill in Skill::ALL {
        let hours = first_hours(skill, many, threads);
        let mut to = std::collections::BTreeMap::new();
        hours.iter().flat_map(|hour| &hour.to).for_each(|who| *to.entry(who.clone()).or_insert(0) += 1);
        let mut to: Vec<_> = to.into_iter().collect();
        to.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        to.truncate(6);
        let mut deaths: Vec<u32> = hours.iter().map(|hour| hour.deaths).collect();
        deaths.sort_unstable();
        let down: Vec<f32> = hours.iter().filter(|hour| hour.elder).map(|hour| hour.minutes).collect();
        let at = |share: f32| deaths[((deaths.len() - 1) as f32 * share) as usize];
        println!(
            "{:6} deaths mean {:.1} (10% {}, half {}, 90% {}), elder down {} of {many}, in {:.0} min\n       to: {}",
            skill.name(),
            deaths.iter().sum::<u32>() as f32 / many as f32,
            at(0.1),
            at(0.5),
            at(0.9),
            down.len(),
            down.iter().sum::<f32>() / down.len().max(1) as f32,
            to.iter().map(|(who, times)| format!("{who} {times}")).collect::<Vec<_>>().join(", "),
        );
    }
}

/// The keeper of a great place (`fort`, `nest`, `mine`, `bridge`, `mushroom`) beside the guardian and the wanted of the
/// same region, in the first three regions of its character that hold both, one hero and four.
/// On flat ground: no eggs beside it, and no lamps.
fn keeper(short: &str, seed: u32, fights: u32, threads: usize) {
    let land = Terrain { seed: seed as i32 };
    let design = GreatKind::ALL.iter().find(|kind| kind.design().short == short).expect("a great place").design();
    let kind = design.keeper.expect("a place with a keeper");
    let mut near: Vec<RegionId> = (-8..=8).flat_map(|x| (-8..=8).map(move |y| RegionId::new(x, y))).filter(|id| land.character(*id) == Some(design.character)).collect();
    near.sort_by_key(|id| (land.far(*id), id.x, id.y));
    for (region, wanted) in near.into_iter().filter(|id| land.great(*id).is_some()).filter_map(|id| land.wanted(id).map(|wanted| (id, wanted))).take(3) {
        let far = land.far(region);
        let guardian = land.biome(region).guardian();
        let scenes = [Scene::new("keeper", &[Who::Keeper(kind)]), alone(guardian), Scene::new(format!("wanted {} {:?}", name(wanted.kind), wanted.odd), &[Who::Wanted(wanted.kind, wanted.odd)])];
        println!("\n== {short}, seed {seed}, region {},{}, distance {far} ({fights} fights a cell): won %, seconds, health lost % ==", region.x, region.y);
        for (count, skill) in Skill::ALL.map(|skill| (1, skill)).into_iter().chain([(4, Skill::Usual)]) {
            let cells: Vec<Cell> = scenes.iter().map(|scene| Cell { scene: scene.clone(), far, kits: guardian_kits(far, &Weapon::HELD), skill }).collect();
            for (scene, t) in scenes.iter().zip(&together(&cells, fights, threads, count)) {
                println!("{count} {:6} {:28} {:4.0} {:4.0} {:4.0}", skill.name(), scene.name, t.win(), t.time(), 100.0 * t.each(t.lost));
            }
        }
    }
}

/// The cursed shrine: one bowl, then two, then three, as they are lit one after the other, with
/// what one has left of health, gourds and sap carried over. In the shrines closest to the start,
/// under their own curses.
fn shrine(fights: u32, threads: usize) {
    let land = Terrain { seed: 7 };
    let mut near: Vec<RegionId> = (-4..=4).flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y))).filter(|id| land.shrine(*id)).collect();
    near.sort_by_key(|id| (land.far(*id), id.x, id.y));
    near.truncate(12);
    let heroes = heroes();
    println!("\n== the cursed shrine, {heroes} heroes, {fights} fights a line, {} shrines at distance {} to {} ==", near.len(), land.far(near[0]), land.far(near[near.len() - 1]));
    println!("{:6} {:20}  {:18}  {:18}", "", "round won %", "cleared from the start %", "health lost % of the round");
    for skill in Skill::ALL {
        let next = std::sync::atomic::AtomicU32::new(0);
        let done = std::sync::Mutex::new([[0.0f32; 3]; 3]);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    let mut bench = Bench::default();
                    bench.heroes = heroes;
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= fights {
                            break;
                        }
                        let id = near[i as usize % near.len()];
                        let far = land.far(id);
                        let kit = Kit::at(far, Weapon::HELD[(i as usize / near.len()) % 3], true);
                        let folk = land.character_at(land.heart(id)).folk();
                        let curses = land.curses(id).expect("a shrine");
                        let turn = i as usize % folk.len();
                        let mut carry = None;
                        for bowl in 1..=3u8 {
                            let foes: Vec<Who> = sylva_sim::shrine::wave(folk, bowl, heroes as usize, turn)
                                .into_iter()
                                .map(|(kind, elite)| if elite && sylva_sim::elites::Elite::of(kind).is_some() { Who::Elite(kind) } else { Who::Plain(kind) })
                                .collect();
                            bench.laws = sylva_worldgen::shrine::cursed(curses, bowl);
                            let scene = Scene::new("bowl", &foes);
                            let tally = bench.fight(&Setup { scene: &scene, far, kit: &kit, skill, seed: i * 613 + bowl as u32 * 29, carry });
                            let mut done = done.lock().unwrap();
                            let at = bowl as usize - 1;
                            done[at][0] += 1.0;
                            done[at][1] += tally.won as f32;
                            done[at][2] += tally.lost;
                            carry = tally.end;
                            if tally.won == 0 {
                                break;
                            }
                        }
                    }
                });
            }
        });
        let done = done.into_inner().unwrap();
        let of = |f: &dyn Fn(&[f32; 3]) -> f32| done.iter().map(|d| format!("{:4.0}", f(d))).collect::<Vec<_>>().join(" ");
        println!("{:6} {}        {}            {}", skill.name(), of(&|d| 100.0 * d[1] / d[0].max(1.0)), of(&|d| 100.0 * d[1] / fights as f32), of(&|d| 100.0 * d[2] / d[0].max(1.0)));
    }
}

fn find(name: &str) -> Scene {
    let mut all: Vec<Scene> = ORDINARY.into_iter().chain(GUARDIANS).chain([Dweller::Strider]).map(alone).collect();
    all.extend(groups());
    all.extend(elites());
    all.into_iter().find(|scene| scene.name == name).unwrap_or_else(|| panic!("no scene {name}"))
}

fn heroes() -> u8 {
    std::env::args().skip_while(|s| s != "--heroes").nth(1).map_or(1, |n| n.parse::<u8>().expect("heroes").clamp(1, 4))
}

fn measure(cells: &[Cell], fights: u32, threads: usize) -> Vec<Tally> {
    together(cells, fights, threads, heroes())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |flag: &str, or: u32| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(or);
    let (fights, threads) = (number("--fights", 200), number("--threads", 4).min(4) as usize);
    let start = Instant::now();
    match args.first().filter(|a| !a.starts_with("--")).map_or("main", String::as_str) {
        "shrine" => shrine(fights, threads),
        "group" => {
            let names = ["hollow", "2 hollows+thistle", "camp", "camp of 4", "stalker", "elite boulder", "elite lizard", "elder"];
            let mut fights_in = scenes(0).into_iter().filter(|(scene, _)| names.contains(&scene.name.as_str()))
                .map(|(scene, kits)| Cell { scene, kits, far: 0, skill: Skill::Usual }).collect::<Vec<_>>();
            fights_in.push(Cell { scene: alone(Dweller::Mantis), kits: guardian_kits(1, &Weapon::HELD), far: 1, skill: Skill::Usual });
            fights_in.push(Cell { scene: Scene::new("wanted", &[Who::Wanted(Dweller::Thistle, Odd::ALL[0])]), kits: both(1, true), far: 1, skill: Skill::Usual });
            for kind in [Dweller::Lion, Dweller::Moth] {
                fights_in.push(Cell { scene: alone(kind), kits: guardian_kits(home_of(kind), &Weapon::HELD), far: home_of(kind), skill: Skill::Usual });
            }
            fights_in.push(Cell { scene: alone(Dweller::Gardener), kits: guardian_kits(6, &Weapon::HELD), far: 6, skill: Skill::Usual });
            // Only some of them, by a part of their name.
            if let Some(only) = args.get(1).filter(|a| !a.starts_with("--")) {
                fights_in.retain(|cell| only.split(',').any(|part| cell.scene.name == part));
            }
            for count in 1..=4 {
                let results = together(&fights_in, fights, threads, count);
                println!("{count} heroes, {fights} fights each");
                for (cell, tally) in fights_in.iter().zip(&results) {
                    println!("{:24} {:5.1}% {:5.1}s", cell.scene.name, tally.win(), tally.time());
                }
                let mean = |f: fn(&Tally) -> f32| results.iter().map(f).sum::<f32>() / results.len() as f32;
                println!("mean {:5.1}% {:5.1}s", mean(Tally::win), mean(Tally::time));
            }
        }
        // Each law of the far lands beside none, usual player, seven regions out.
        "laws" => {
            let names = ["2 hollows+thistle", "camp of 4", "elite boulder"];
            let mut fights_in: Vec<Cell> = scenes(0).into_iter().filter(|(scene, _)| names.contains(&scene.name.as_str()))
                .map(|(scene, _)| Cell { scene, kits: guardian_kits(6, &Weapon::HELD), far: 7, skill: Skill::Usual }).collect();
            fights_in.push(Cell { scene: alone(Dweller::Elder), kits: guardian_kits(6, &Weapon::HELD), far: 7, skill: Skill::Usual });
            for law in [None].into_iter().chain(Law::ALL.into_iter().filter(|law| !matches!(law, Law::Night)).map(Some)) {
                let results = ruled(&fights_in, fights, threads, 1, law.map_or_else(Laws::default, |law| Laws::default().with(law)));
                println!("{:10} {}", law.map_or("none".into(), |law| format!("{law:?}")), fights_in.iter().zip(&results).map(|(cell, tally)| format!("{} {:3.0}% {:3.0}s lost {:3.0}%", cell.scene.name, tally.win(), tally.time(), 100.0 * tally.each(tally.lost))).collect::<Vec<_>>().join(" | "));
            }
        }
        "tree" => {
            let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
            let counts: Vec<u8> = after("--heroes").map_or_else(|| vec![1, 2, 4], |counts| counts.split(',').map(|n| n.parse().expect("heroes")).collect());
            tree(fights, threads, args.get(1).filter(|a| !a.starts_with("--")).map(String::as_str), after("--scenes"), &counts);
        }
        "roots" => roots(number("--fights", 24), threads, args.get(1).filter(|a| !a.starts_with("--")).map(String::as_str)),
        "main" => {
            let pick = |scenes: Vec<(Scene, Vec<Kit>)>, far: u32| scenes.into_iter().filter(|(scene, _)| !scene.foes[0].kind().guards() || home_of(scene.foes[0].kind()) == far).collect::<Vec<_>>();
            table("distance 0", &pick(scenes(0), 0), 0, fights, threads);
            for far in [1, 2] {
                let guardians: Vec<_> = GUARDIANS.into_iter().filter(|kind| home_of(*kind) == far).map(|kind| (alone(kind), guardian_kits(far, &Weapon::HELD))).collect();
                table(&format!("guardian at distance {far}"), &guardians, far, fights, threads);
            }
        }
        "matrix" => [0, 1, 2, 4, 6].into_iter().for_each(|far| {
            table(&format!("distance {far}, with seeds"), &scenes(far), far, fights, threads);
        }),
        "bare" => [0, 2, 6].into_iter().for_each(|far| {
            let bare: Vec<_> = scenes(far).into_iter().map(|(scene, kits)| (scene, kits.into_iter().map(|kit| Kit { seeds: if far == 0 { vec![Seed::Ember] } else { Vec::new() }, ..kit }).collect())).collect();
            table(&format!("distance {far}, {}", if far == 0 { "with the first seed" } else { "without seeds" }), &bare, far, fights, threads);
        }),
        "weapons" => weapons(fights, threads, args.get(1).filter(|a| !a.starts_with("--")).map(String::as_str)),
        // Some scenes only, by a part of their name.
        "only" => {
            let far = args[2].parse().expect("far");
            let mut picked: Vec<_> = scenes(far).into_iter().filter(|(scene, _)| args[1].split(',').any(|part| scene.name == part || part.ends_with('*') && scene.name.starts_with(part.trim_end_matches('*')))).collect();
            picked.iter_mut().for_each(|(scene, kits)| if scene.name == "stalker" && far == 0 { *kits = both(0, false) });
            table(&format!("distance {far}"), &picked, far, fights, threads);
        }
        "seeds" => seeds(fights, threads),
        "named" => named_weapons(fights, threads),
        place @ ("fort" | "nest" | "mine" | "bridge" | "mushroom") => keeper(place, args.get(1).and_then(|a| a.parse().ok()).unwrap_or(7), fights, threads),
        "wanted" => wanted(fights, threads, args.get(1).filter(|a| !a.starts_with("--")).map(String::as_str)),
        "blows" => [0, 2].into_iter().for_each(|far| blows(far, fights, threads)),
        "hour" => hours(number("--fights", 100), threads),
        "first" => first(fights, threads),
        "log" => {
            let (scene, skill, far, seed) = (find(&args[1]), args[2].as_str(), args[3].parse::<u32>().expect("far"), args[4].parse::<u32>().expect("seed"));
            let skill = Skill::ALL.into_iter().find(|s| s.name() == skill).expect("new, usual or good");
            let weapon = if args.iter().any(|a| a == "daggers") { DAGGERS } else if args.iter().any(|a| a == "sword") { SWORD } else { STAFF };
            let kit = if scene.foes[0].kind().guards() { guardian_kits(far, &[weapon]).swap_remove(0) } else { Kit::at(far, weapon, far > 0) };
            let mut bench = Bench::default();
            bench.heroes = heroes();
            bench.log = Some(Vec::new());
            let tally = bench.fight(&Setup { scene: &scene, far, kit: &kit, skill, seed, carry: None });
            bench.log.iter().flatten().for_each(|line| println!("{line}"));
            println!("won {} in {:.1} s, lost {:.0}%", tally.won, tally.seconds, 100.0 * tally.lost);
        }
        other => panic!("unknown: {other}"),
    }
    eprintln!("({:.1} s)", start.elapsed().as_secs_f32());
}
