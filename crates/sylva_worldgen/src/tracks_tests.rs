use super::*;
use crate::Character;
use crate::woods::Placement;
use std::collections::BTreeMap;

const AROUND: [RegionId; 8] = [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1), ivec2(1, 1), ivec2(-1, -1), ivec2(2, 0), ivec2(0, 2)];

/// The first of those around the start that may have tracks in this world.
fn tracked(terrain: &Terrain, seed: i32) -> RegionId {
    (0..8).map(|i| AROUND[(seed as usize + i) % 8]).find(|id| terrain.tracked(*id)).unwrap_or(AROUND[0])
}

#[test]
fn tracks_are_where_they_should_be() {
    let (mut wanted, mut laid) = (0, 0);
    let mut by: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for seed in 0..100 {
        let terrain = Terrain { seed };
        assert!(Site::new(terrain, crate::HOME).tracks.is_none());
        let id = tracked(&terrain, seed);
        if !terrain.tracked(id) {
            continue;
        }
        let site = Site::new(terrain, id);
        assert_eq!(Site::new(terrain, id).tracks, site.tracks, "seed {seed}: the same every time");
        wanted += 1;
        let land = format!("{:?}", terrain.character(id).map_or(Character::ALL[0], |c| c));
        let count = by.entry(land).or_default();
        count.1 += 1;
        let Some(tracks) = &site.tracks else { continue };
        count.0 += 1;
        laid += 1;
        let find = site.finds.iter().rfind(|find| find.kind != FindKind::Shrine).unwrap();
        assert_eq!((find.kind, find.chest), (FindKind::Tracks, Some(site.chests.len() - 1)), "seed {seed}: laid last");
        assert_eq!(*site.bands.last().unwrap(), tracks.ambush);
        assert!((2..=3).contains(&tracks.ambush.len()), "seed {seed}");
        let p = vec2(find.at.x, find.at.z);
        assert!(terrain.shape(p.x, p.y).road < 8.0, "seed {seed}: {} m from a road", terrain.shape(p.x, p.y).road);
        let total: f32 = tracks.stretches.iter().map(|way| length(way)).sum::<f32>() + 2.0 * GAP;
        assert!((130.0..215.0).contains(&total), "seed {seed}: {total} m");
        for flight in &tracks.flights {
            assert!((39.0..63.0).contains(&length(flight)), "seed {seed}: {} m", length(flight));
        }
        // Dry, and walked with a plain step or jump.
        let trail: Vec<Vec2> = tracks.stretches.iter().flatten().copied().collect();
        for way in tracks.stretches.iter().chain(&tracks.flights) {
            for pair in way.windows(2) {
                let long = pair[0].distance(pair[1]);
                let steps = (long / 0.5).ceil().max(1.0) as usize;
                let mut feet = terrain.surface(pair[0].x, pair[0].y);
                for i in 1..=steps {
                    let q = pair[0].lerp(pair[1], i as f32 / steps as f32);
                    let ground = terrain.surface(q.x, q.y);
                    assert!(ground > WATER_LEVEL && (ground - feet).abs() <= 1.0, "seed {seed}: {feet} to {ground} at {q}");
                    feet = ground;
                }
            }
        }
        let rests: Vec<Vec2> = tracks.rests.iter().map(|rest| vec2(rest.at.x, rest.at.z)).collect();
        let trees: Vec<Solid> = rests.iter().flat_map(|at| (-1..=1).flat_map(move |x| (-1..=1).map(move |z| (*at / TILE).floor().as_ivec2() + ivec2(x, z)))).flat_map(|tile| terrain.trees(tile)).filter_map(|tree: Placement| tree.solid()).collect();
        for at in &rests {
            assert!(terrain.region(*at) == id && trees.iter().all(|tree| !tree.touches(*at, 2.4)), "seed {seed}: no room to rest");
            assert!(site.great.as_ref().is_none_or(|great| !great.comes_within(*at, APART + 3.0)), "seed {seed}");
        }
        for (_, at) in &site.lairs[tracks.ambush.clone()] {
            let at = vec2(at.x, at.z);
            assert!(at.distance(rests[0]) > UNHEARD && rests.iter().all(|rest| at.distance(*rest) > 34.0), "seed {seed}: the fight would wake it");
        }
        // The trail keeps off the great place and the lairs of others.
        for q in trail.iter().chain(tracks.flights.iter().flatten()) {
            assert!(site.great.as_ref().is_none_or(|great| !great.comes_within(*q, APART - 2.0)), "seed {seed}: through a great place");
            assert!(site.lairs[..tracks.ambush.start].iter().all(|(_, at)| vec2(at.x, at.z).distance(*q) > 7.0), "seed {seed}: through a lair");
        }
    }
    println!("tracks {laid}/{wanted}, by land {by:?}");
    assert!(wanted > 60, "{wanted}");
    assert!(laid * 10 >= wanted * 7, "too often no room: {laid} of {wanted}");
}
