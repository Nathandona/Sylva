//! Two places that not every region has: a caravan under attack beside the road, and an old tower
//! to climb. They are laid after all the rest, from dice of their own, so that nothing that was
//! there before moves or changes number: worlds begun earlier stay right.

use crate::finds::{Find, FindKind};
use crate::fungi::Cap;
use crate::landmark::CLEAR;
use crate::noise::{Rng, hash};
use crate::site::Site;
use crate::terrain::{RegionId, Terrain};
use crate::tower::Tower;
use crate::woods::{Solid, TILE};
use glam::{Vec2, Vec3, ivec2, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Flat and free ground around the middle of each, in metres, and how much it may rise.
const CART: (f32, f32) = (6.0, 1.0);
const FOOT: (f32, f32) = (6.0, 0.6);
/// What is left between either of them and a great place or its ways in.
const APART: f32 = 6.0;
/// Trunks keep this far from the middle of a tower, so that their crowns stay off its stairs.
const CROWNS: [f32; 4] = [9.0, 7.5, 6.5, 5.8];
/// Places of its own, around a cart: where its chest spills out, and how far the guards stand.
const CHEST: Vec2 = vec2(2.3, -0.7);
const GUARD: (f32, f32) = (3.7, 4.8);
/// Where the two porters cower, on the far side of the cart from the road, then where bales lie.
pub const PORTERS: [Vec2; 2] = [vec2(-0.75, 1.6), vec2(0.6, 1.75)];
pub const BALES: [Vec2; 4] = [vec2(-2.4, -0.5), vec2(-1.7, -1.9), vec2(1.0, -2.2), vec2(2.5, 1.1)];
/// The two ends of the cart, which stop whoever walks into them.
const ENDS: [Vec2; 2] = [vec2(-0.75, 0.0), vec2(0.75, 0.0)];

/// A spot of a place of its own: `x` to its side, `y` behind it (a `yaw` of 0 looks towards -z).
pub fn turned(yaw: f32, local: Vec2) -> Vec2 {
    let (sin, cos) = yaw.sin_cos();
    vec2(cos * local.x + sin * local.y, cos * local.y - sin * local.x)
}

impl Terrain {
    /// Which of the two this region may hold: about a third have a caravan, a third a tower.
    pub fn detour(&self, id: RegionId) -> Option<FindKind> {
        let roll = hash(id.x, self.seed + 604, id.y);
        match () {
            _ if id == crate::HOME || id == self.first_tree() => None,
            _ if roll < 1.0 / 3.0 => Some(FindKind::Caravan),
            _ if roll < 2.0 / 3.0 => Some(FindKind::Tower),
            _ => None,
        }
    }
}

impl Site {
    /// Adds the caravan or the tower of this region, if it has one and there is room for it.
    pub(crate) fn lay_detour(&mut self, good: &dyn Fn(Vec2) -> bool, trees: &[Solid]) {
        let Some(kind) = self.terrain.detour(self.id) else { return };
        let mut rng = Rng::new((hash(self.id.x, self.terrain.seed + 605, self.id.y) * 16_000_000.0) as u32 + 1);
        let Some((at, way)) = self.room_for(&mut rng, kind, good, trees) else { return };
        let ground = |p: Vec2| vec3(p.x, self.terrain.surface(p.x, p.y), p.y);
        let chest = self.chests.len();
        let first = self.lairs.len();
        match kind {
            FindKind::Caravan => {
                // Its side faces the road, give or take.
                let yaw = (-way.x).atan2(-way.y) + rng.range(-0.3, 0.3);
                let spot = |local: Vec2| at + turned(yaw, local);
                let folk = self.terrain.character_at(at).folk();
                let count = 4 + rng.index(2);
                // Around it, but not where the porters hide.
                let lairs: Vec<_> = (0..count)
                    .map(|i| {
                        let turn = FRAC_PI_2 + 0.9 + (TAU - 1.8) * (i as f32 + rng.range(0.2, 0.8)) / count as f32;
                        let out = Vec2::from_angle(turn) * rng.range(GUARD.0, GUARD.1);
                        (folk[rng.index(folk.len())], ground(spot(out)))
                    })
                    .collect();
                self.lairs.extend(lairs);
                let front = CHEST - vec2(0.0, 1.0);
                let ahead = turned(yaw, front - CHEST);
                self.chests.push((ground(spot(CHEST)), (-ahead.x).atan2(-ahead.y)));
                self.solids.extend(ENDS.iter().map(|end| Solid::round(spot(*end), 0.75)));
                self.solids.extend(BALES.iter().map(|bale| Solid::round(spot(*bale), 0.42)));
                self.solids.push(Solid::round(spot(CHEST), 0.5));
                let marks = PORTERS.iter().chain(&BALES).map(|local| ground(spot(*local))).collect();
                self.finds.push(Find { kind, at: ground(at), yaw, marks, chest: Some(chest), lairs: first..self.lairs.len() });
            }
            _ => {
                // Its first stair faces the road.
                let yaw = way.x.atan2(way.y);
                let tower = Tower { at: ground(at), yaw };
                let (spot, facing) = tower.chest();
                self.chests.push((spot, facing));
                self.solids.push(Solid::round(vec2(spot.x, spot.z), 0.5));
                self.finds.push(Find { kind, at: tower.at, yaw, marks: Vec::new(), chest: Some(chest), lairs: first..first });
                self.tower = Some(tower);
            }
        }
    }

    /// A spot off a road, and the way from it to the road. Less is asked where a land is crowded.
    fn room_for(&self, rng: &mut Rng, kind: FindKind, good: &dyn Fn(Vec2) -> bool, trees: &[Solid]) -> Option<(Vec2, Vec2)> {
        let (terrain, id) = (self.terrain, self.id);
        let tower = kind == FindKind::Tower;
        let (room, rise) = if tower { FOOT } else { CART };
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        // Each point of a road, with the way the road goes there.
        let line = terrain.along_roads(id, 5.0);
        let roads: Vec<(Vec2, Vec2)> = line.windows(2).filter(|pair| pair[0].1 < pair[1].1).map(|pair| (pair[0].0, (pair[1].0 - pair[0].0).normalize_or(Vec2::X))).filter(|(at, _)| (45.0..230.0).contains(&at.distance(heart))).collect();
        if roads.is_empty() {
            return None;
        }
        let flat = |at: &Vec3| vec2(at.x, at.z);
        let finds: Vec<Vec2> = self.finds.iter().map(|find| flat(&find.at)).collect();
        let chests: Vec<Vec2> = self.chests.iter().map(|(at, _)| flat(at)).chain(self.sight.iter().map(|(at, _)| flat(at))).chain(self.high.iter().map(|(at, _)| flat(at))).collect();
        let lairs: Vec<Vec2> = self.lairs.iter().map(|(_, at)| flat(at)).chain(self.wanted.iter().map(flat)).collect();
        // Where a planted seed brings something out of the ground.
        let sown: Vec<Vec2> = self.sprouts.iter().chain(&self.lotuses).chain(self.crystals.iter().map(|(at, _)| at)).map(flat).collect();
        // The great caps of the hollow are wider than their stems.
        let caps: Vec<Cap> = {
            let middle = (heart / TILE).floor().as_ivec2();
            let tiles = ((260.0 + 20.0) / TILE) as i32;
            (-tiles..=tiles).flat_map(|z| (-tiles..=tiles).map(move |x| middle + ivec2(x, z))).flat_map(|tile| terrain.trees(tile)).filter_map(|plant| Cap::of(&plant)).collect()
        };
        let far = |all: &[Vec2], p: Vec2, gap: f32| all.iter().all(|at| at.distance(p) > gap);
        for (step, (apart, foes, free)) in [(46.0, 22.0, CROWNS[0]), (36.0, 18.0, CROWNS[1]), (26.0, 15.0, CROWNS[2]), (20.0, 14.0, CROWNS[3])].into_iter().enumerate() {
            let free = if tower { free } else { room };
            let foes = if tower { foes - 4.0 } else { foes };
            // A tower takes the most open of the spots, a cart the first.
            let mut best: Option<(f32, Vec2, Vec2)> = None;
            let mut seen = 0;
            for _ in 0..1500 {
                // To one side of a road, or the other.
                let (from, along) = roads[rng.index(roads.len())];
                let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                let out = if tower { rng.range(room + 5.0, 26.0) } else { rng.range(room + 2.5, room + 12.0) };
                let p = from + along.perp() * side * out + along * rng.range(-4.0, 4.0);
                let from_heart = p.distance(heart);
                if !(55.0..215.0).contains(&from_heart) || terrain.region(p) != id || terrain.shape(p.x, p.y).road < room + if tower { 3.5 } else { 2.0 } {
                    continue;
                }
                if !far(&finds, p, apart) || !far(&chests, p, 24.0) || !far(&lairs, p, foes) || !far(&sown, p, room + 1.0) {
                    continue;
                }
                if !good(p) || terrain.near_landmark(p, CLEAR) || trees.iter().any(|tree| tree.at.distance(p) <= tree.reach(p) + free) {
                    continue;
                }
                if !self.level(p, room, rise) || tower && !self.level(p, 4.0, rise * 0.7) {
                    continue;
                }
                // The ground at the foot of the first stair is that of the tower, give or take a step.
                let stair = p + turned((from - p).x.atan2((from - p).y), vec2(-5.25, 4.25));
                if tower && (terrain.height(stair.x, stair.y) - terrain.height(p.x, p.y)).abs() > 0.25 {
                    continue;
                }
                // Those around a cart stand on ground that is walked to.
                if !tower && !(0..24).all(|i| good(p + Vec2::from_angle(i as f32 * TAU / 12.0) * if i < 12 { GUARD.0 } else { GUARD.1 })) {
                    continue;
                }
                // The great place of the region was laid first: it keeps its ground and its ways in.
                if self.great.as_ref().is_some_and(|great| great.comes_within(p, room + APART)) {
                    continue;
                }
                // Nothing hangs over it.
                if self.isles.iter().any(|isle| { let (middle, reach) = isle.bounds(); middle.distance(p) < reach + room }) || caps.iter().any(|cap| cap.at.distance(p) < cap.radius() + room - step as f32) {
                    continue;
                }
                let way = (from - p).normalize_or(Vec2::Y);
                if !tower {
                    return Some((p, way));
                }
                // Not down behind a hill from the road, nor crowded by trunks.
                let climbs = terrain.height(p.x, p.y) - terrain.height(from.x, from.y);
                let halfway = (p + from) / 2.0;
                if step < 3 && (!(-3.0..4.0).contains(&climbs) || terrain.height(halfway.x, halfway.y) > terrain.height(from.x, from.y) + 3.0) {
                    continue;
                }
                // The crown of a giant reaches far wider than its trunk says.
                let nearest = trees.iter().map(|tree| tree.at.distance(p) - if tree.radius > 1.0 { 8.0 } else { 2.0 }).fold(16.0, f32::min);
                let score = nearest + climbs.max(0.0) - (p.distance(from) - 16.0).abs() * 0.25;
                if best.is_none_or(|(most, ..)| score > most) {
                    best = Some((score, p, way));
                }
                seen += 1;
                if seen == 120 {
                    break;
                }
            }
            if let Some((_, p, way)) = best {
                return Some((p, way));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::GreatKind;
    use crate::woods::Placement;

    const AROUND: [RegionId; 8] = [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1), ivec2(1, 1), ivec2(-1, -1), ivec2(2, 0), ivec2(0, 2)];

    fn detour_of(site: &Site) -> Option<&Find> {
        site.finds.iter().find(|find| matches!(find.kind, FindKind::Caravan | FindKind::Tower))
    }

    /// About a third each, on dry ground that is walked to, off the road and away from the rest.
    #[test]
    fn caravans_and_towers_are_where_they_should_be() {
        let (mut wanted, mut laid) = ([0, 0], [0, 0]);
        for seed in 0..100 {
            let terrain = Terrain { seed };
            assert!(Site::new(terrain, crate::HOME).finds.iter().all(|find| !matches!(find.kind, FindKind::Caravan | FindKind::Tower)));
            let id = AROUND[seed as usize % AROUND.len()];
            let site = Site::new(terrain, id);
            let Some(kind) = terrain.detour(id) else {
                assert!(detour_of(&site).is_none() && site.tower.is_none());
                continue;
            };
            let which = (kind == FindKind::Tower) as usize;
            wanted[which] += 1;
            let Some(find) = detour_of(&site) else { continue };
            laid[which] += 1;
            assert_eq!((find.kind, site.finds.iter().rfind(|find| find.kind != FindKind::Shrine).unwrap()), (kind, find), "seed {seed}: laid last");
            let p = vec2(find.at.x, find.at.z);
            let road = terrain.shape(p.x, p.y).road;
            assert!((7.0..36.0).contains(&road), "seed {seed}: {road} m from a road");
            let walked = crate::site::Walked::from(&terrain, vec2(site.heart_tree.x, site.heart_tree.z));
            assert!(walked.reaches(p), "seed {seed}: not reached on foot");
            assert!(site.finds.iter().filter(|other| other.at != find.at).all(|other| vec2(other.at.x, other.at.z).distance(p) > 19.0), "seed {seed}");
            let chest = find.chest.unwrap();
            assert_eq!(chest, site.chests.len() - 1);
            assert_eq!(site.tower.is_some(), kind == FindKind::Tower);
            if kind == FindKind::Caravan {
                assert!((4..=5).contains(&find.lairs.len()) && find.lairs.end == site.lairs.len() && find.marks.len() == 6, "seed {seed}");
                for (_, at) in &site.lairs[find.lairs.clone()] {
                    let at = vec2(at.x, at.z);
                    assert!(walked.reaches(at) && at.distance(p) < 5.0, "seed {seed}");
                    assert!(site.solids.iter().all(|solid| !solid.touches(at, 0.4)), "seed {seed}: an enemy stands in something");
                }
                let trees: Vec<Solid> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (p / TILE).floor().as_ivec2() + ivec2(x, z))).flat_map(|tile| terrain.trees(tile)).filter_map(|tree: Placement| tree.solid()).collect();
                assert!(find.marks.iter().all(|mark| trees.iter().all(|tree| !tree.touches(vec2(mark.x, mark.z), 0.3))), "seed {seed}: a porter in a trunk");
            }
        }
        println!("caravans {}/{}, towers {}/{}", laid[0], wanted[0], laid[1], wanted[1]);
        assert!((15..55).contains(&wanted[0]) && (15..55).contains(&wanted[1]), "{wanted:?}");
        assert!(laid[0] * 10 >= wanted[0] * 8 && laid[1] * 10 >= wanted[1] * 7, "too often no room: {laid:?} of {wanted:?}");
    }

    /// In the first region of each character with a great place that may also hold one of these,
    /// for 100 worlds: neither touches the other, and the garrison and chest come one after the
    /// other.
    #[test]
    fn detours_keep_clear_of_the_great_places() {
        let (mut both, mut bare) = ([0, 0], [0, 0]);
        for seed in 0..100 {
            let terrain = Terrain { seed };
            for (which, kind) in [GreatKind::Fort, GreatKind::Temple].into_iter().enumerate() {
                let near = (-4..=4).flat_map(|x| (-4..=4).map(move |y| ivec2(x, y)));
                let Some(id) = near.filter(|id| terrain.detour(*id).is_some() && terrain.character(*id).and_then(GreatKind::of) == Some(kind)).min_by_key(|id| (id.abs().max_element(), id.x, id.y)) else { continue };
                let site = Site::new(terrain, id);
                let Some(great) = site.great.as_deref() else { continue };
                let Some(find) = detour_of(&site) else {
                    bare[which] += 1;
                    continue;
                };
                both[which] += 1;
                let flat = |at: Vec3| vec2(at.x, at.z);
                let chest = flat(site.chests[find.chest.unwrap()].0);
                let guards = site.lairs[find.lairs.clone()].iter().map(|(_, at)| flat(*at));
                for p in guards.chain([chest, flat(find.at)]).chain(find.marks.iter().map(|mark| flat(*mark))) {
                    assert!(!great.comes_within(p, APART - 1.0), "seed {seed}: {kind:?} of {id} touched by {:?}", find.kind);
                }
                assert!(find.lairs.is_empty() || great.garrison.end <= find.lairs.start, "seed {seed}");
            }
        }
        println!("forts and temples beside a detour {both:?}, with no room left for one {bare:?}");
        assert!(both[0] > 10 && both[1] > 10, "{both:?} {bare:?}");
    }
}
