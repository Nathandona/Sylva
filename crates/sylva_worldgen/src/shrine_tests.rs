//! Where the shrines are, for a hundred worlds.

use super::*;
use crate::character::Character;
use crate::woods::Placement;
use std::collections::BTreeMap;

const AROUND: [RegionId; 8] = [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1), ivec2(1, 1), ivec2(-1, -1), ivec2(2, 0), ivec2(0, 2)];

fn shrine_of(site: &Site) -> Option<&Find> {
    site.finds.iter().find(|find| find.kind == FindKind::Shrine)
}

/// About a third of the regions, flat, walked to, off the road and away from the rest.
#[test]
fn shrines_are_where_they_should_be() {
    let (mut wanted, mut laid, mut beside) = (0, 0, 0);
    let mut lands: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for seed in 0..100 {
        let terrain = Terrain { seed };
        assert!(!terrain.shrine(crate::HOME) && !terrain.shrine(terrain.first_tree()));
        let id = AROUND[seed as usize % AROUND.len()];
        // Every region that asks for one, to have enough of them to count.
        let Some(id) = (0..8).map(|i| AROUND[(seed as usize + i) % 8]).find(|id| terrain.shrine(*id)).or(Some(id)) else { continue };
        let site = Site::new(terrain, id);
        if !terrain.shrine(id) {
            assert!(shrine_of(&site).is_none(), "seed {seed}");
            continue;
        }
        let land = terrain.character(id).map_or("first".into(), |character: Character| format!("{character:?}"));
        wanted += 1;
        lands.entry(land.clone()).or_default().1 += 1;
        let Some(find) = shrine_of(&site) else { continue };
        laid += 1;
        lands.entry(land).or_default().0 += 1;
        assert_eq!(site.finds.last().unwrap(), find, "seed {seed}: laid last");
        let p = vec2(find.at.x, find.at.z);
        let road = terrain.shape(p.x, p.y).road;
        assert!((RING + 1.0..40.0).contains(&road), "seed {seed}: {road} m from a road");
        let walked = Walked::from(&terrain, vec2(site.heart_tree.x, site.heart_tree.z));
        assert!(walked.reaches(p), "seed {seed}: not reached on foot");
        assert!(site.finds.iter().filter(|other| other.kind != FindKind::Shrine).all(|other| vec2(other.at.x, other.at.z).distance(p) > 20.0), "seed {seed}");
        assert!(site.lairs.iter().all(|(_, at)| vec2(at.x, at.z).distance(p) > 14.0), "seed {seed}: enemies too close");
        assert!(site.chests.iter().all(|(at, _)| vec2(at.x, at.z).distance(p) > 23.0), "seed {seed}: a chest too close");
        if let Some(great) = site.great.as_deref() {
            assert!(!great.comes_within(p, ROOM + APART - 0.5), "seed {seed}: on the great place");
        }
        if let Some(tracks) = &site.tracks {
            beside += 1;
            assert!(tracks.stretches.iter().chain(&tracks.flights).flatten().all(|at| at.distance(p) > TRAIL), "seed {seed}: on the tracks");
            assert!(tracks.rests.iter().all(|rest| vec2(rest.at.x, rest.at.z).distance(p) > REST), "seed {seed}: the fight would send the beast off");
        }
        // Flat enough to fight in, and no trunk inside.
        let trees: Vec<Solid> = (-2..=2).flat_map(|x| (-2..=2).map(move |z| (p / TILE).floor().as_ivec2() + ivec2(x, z))).flat_map(|tile| terrain.trees(tile)).filter_map(|tree: Placement| tree.solid()).collect();
        for i in 0..24 {
            for r in [2.0, 4.0, 5.6] {
                let q = p + Vec2::from_angle(i as f32 * TAU / 24.0) * r;
                assert!((terrain.height(q.x, q.y) - terrain.height(p.x, p.y)).abs() < 1.2, "seed {seed}: too steep");
                assert!(trees.iter().all(|tree| !tree.touches(q, 0.3)), "seed {seed}: a trunk in the ring");
            }
        }
        // The way in is open: from the road to each bowl.
        let way = turned(find.yaw, vec2(0.0, -1.0));
        for i in 0..20 {
            let q = p + way * (i as f32 * 0.5);
            assert!(site.solids.iter().filter(|solid| solid.at.distance(p) < 8.0).all(|solid| !solid.touches(q, 0.3) || solid.at.distance(p) < 1.0 || i < 2), "seed {seed}: the way in is shut at {i}");
        }
    }
    println!("shrines {laid} of {wanted}, {beside} beside tracks");
    assert!(beside > 5, "{beside}");
    for (land, (laid, wanted)) in &lands {
        println!("  {land}: {laid} of {wanted}");
    }
    assert!(laid * 10 >= wanted * 7, "too often no room: {laid} of {wanted}");
}

#[test]
fn about_a_third_of_regions_ask_for_one() {
    // Near the start, where no law holds.
    let mut count = 0;
    let all = 8 * 13 * 13;
    for seed in 0..8 {
        for x in -6..=6 {
            for y in -6..=6 {
                count += Terrain { seed }.shrine(ivec2(x, y)) as u32;
            }
        }
    }
    assert!((all / 4..all * 2 / 5).contains(&count), "{count} of {all}");
}

#[test]
fn curses_differ_and_never_clash_with_the_land() {
    let mut met = Laws::default();
    let mut none = 0;
    for x in 0..60 {
        for y in -5..5 {
            let terrain = Terrain { seed: 3 };
            let id = ivec2(x, y);
            let Some(curses) = terrain.curses(id) else {
                assert_eq!(terrain.laws(id).len(), 3, "{id}: only a land under three laws may leave none");
                none += 1;
                continue;
            };
            assert_eq!(Some(curses), Terrain { seed: 3 }.curses(id));
            let own = terrain.laws(id);
            let all = cursed(curses, 3);
            assert_eq!(all.len(), 3, "{id}: {curses:?}");
            assert!(curses.iter().all(|law| !own.has(*law) && !own.iter().any(|other| other.clashes(*law))), "{id}: {curses:?} over {own:?}");
            assert!(curses.iter().enumerate().all(|(i, law)| curses[..i].iter().all(|other| !other.clashes(*law))));
            assert!(!all.has(Law::Night) && !all.has(Law::Twins));
            met = met.and(all);
        }
    }
    assert_eq!(met.len(), CURSES.len());
    println!("{none} of 600 regions far out leave no three curses");
}

/// The lists that worlds begun before remember by their index, as `main` had them.
#[test]
fn nothing_that_was_there_has_moved() {
    const PAIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (2, 0), (0, 2)];
    let mut all = 0xcbf29ce484222325u64;
    let mut shrines = 0;
    for seed in 0..60 {
        for i in 0..2 {
            let (x, y) = PAIRS[(seed as usize + i * 3) % 8];
            let mut s = Site::new(Terrain { seed }, ivec2(x, y));
            if let Some(find) = shrine_of(&s).cloned() {
                shrines += 1;
                assert_eq!(s.finds.pop(), Some(find));
                s.solids.truncate(s.solids.len() - (STONES.len() + 1 + BOWLS.len()));
            }
            if let Some(tracks) = s.tracks.take() {
                assert_eq!(s.finds.pop().map(|find| find.kind), Some(FindKind::Tracks));
                s.chests.pop();
                s.lairs.truncate(tracks.ambush.start);
                let stand = tracks.signs.iter().filter(|sign| matches!(sign.kind, crate::tracks::SignKind::Branch | crate::tracks::SignKind::Bark)).count();
                s.solids.truncate(s.solids.len() - stand);
            }
            let text = format!("{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}", s.chests, s.high, s.sight, s.lairs, s.finds, s.sprouts, s.wanted, s.solids.len());
            for b in text.bytes() {
                all = (all ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
    }
    assert!(shrines > 10, "{shrines}");
    assert_eq!(all, 0x9555e40301ac81c9, "something of an old world moved");
}
