//! The cursed shrine: a ring of leaning stones off the road, a tall figure without a face that
//! holds a chest, and three bowls before it. About a third of all regions have one, by dice of its
//! own, laid after all that was there before, so that nothing moves or changes number. What it does
//! is in `shrine.rs` of the simulation.

use crate::detours::turned;
use crate::finds::{Find, FindKind};
use crate::fungi::Cap;
use crate::landmark::CLEAR;
use crate::laws::{Law, Laws};
use crate::noise::{Rng, hash};
use crate::site::{Site, Walked};
use crate::terrain::{RegionId, Terrain};
use crate::woods::{Solid, TILE};
use glam::{Vec2, Vec3, ivec2, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// How far from its middle one is in the ring, in metres: the stones stand on this circle.
pub const RING: f32 = 6.6;
/// Ground that must be flat and free around the middle.
const ROOM: f32 = 7.2;
/// Where the figure stands, in the frame of the shrine: `x` to its side, `y` behind it. The way
/// in is towards -y.
pub const FIGURE: Vec2 = vec2(0.0, 4.5);
/// Where one stands to open the chest in the figure's body.
pub const CHEST: Vec2 = vec2(0.0, 2.7);
/// The three bowls, in the order they are lit.
pub const BOWLS: [Vec2; 3] = [vec2(-2.5, 1.3), vec2(0.0, 0.5), vec2(2.5, 1.3)];
/// The stones of the ring, as turns from straight behind.
pub const STONES: [f32; 8] = [0.42, -0.42, 1.1, -1.1, 1.82, -1.82, 2.58, -2.58];
/// What a stone, the figure and a bowl take of the ground.
pub const STONE_WIDE: f32 = 0.55;
pub const FIGURE_WIDE: f32 = 1.25;
pub const BOWL_WIDE: f32 = 0.36;
/// The curses there can be: the laws of the far lands that can hold inside a ring.
pub const CURSES: [Law; 8] = [Law::Thirst, Law::Still, Law::Burst, Law::Chill, Law::Briar, Law::Squall, Law::Restless, Law::Rising];
/// What is left between a shrine and a great place or its ways in.
const APART: f32 = 6.0;
/// From its middle to the tracks one follows, and to where their beast rests: a fight must not send
/// it off.
const TRAIL: f32 = 11.0;
const REST: f32 = 34.0;

/// Where a stone of the ring stands, in the frame of the shrine.
pub fn stone(turn: f32) -> Vec2 {
    vec2(turn.sin(), turn.cos()) * RING
}

impl Terrain {
    /// Whether this region may hold a shrine: about a third of them do.
    pub fn shrine(&self, id: RegionId) -> bool {
        id != crate::HOME && id != self.first_tree() && hash(id.x, self.seed + 611, id.y) < 1.0 / 3.0 && self.curses(id).is_some()
    }

    /// The curses of the shrine of a region, one for each bowl. None of them asks the opposite of
    /// another, or of a law the region has already. A far region under many laws may leave no
    /// three.
    pub fn curses(&self, id: RegionId) -> Option<[Law; 3]> {
        let own = self.laws(id);
        let mut picked: Vec<Law> = Vec::new();
        for tries in 0..96 {
            let law = CURSES[(hash(id.x, id.y, self.seed.wrapping_add(1400 + tries)) * CURSES.len() as f32) as usize % CURSES.len()];
            let held = picked.iter().fold(own, |all, law| all.with(*law));
            if !held.iter().any(|other| other.clashes(law)) {
                picked.push(law);
                if let [a, b, c] = picked[..] {
                    return Some([a, b, c]);
                }
            }
        }
        None
    }
}

/// The curses that burn once `lit` bowls were lit.
pub fn cursed(curses: [Law; 3], lit: u8) -> Laws {
    curses.into_iter().take(lit as usize).fold(Laws::default(), Laws::with)
}

impl Site {
    /// Adds the shrine of this region, if it has one and there is room for it.
    pub(crate) fn lay_shrine(&mut self, good: &dyn Fn(Vec2) -> bool, walked: &Walked, trees: &[Solid]) {
        if !self.terrain.shrine(self.id) {
            return;
        }
        let mut rng = Rng::new((hash(self.id.x, self.terrain.seed + 612, self.id.y) * 16_000_000.0) as u32 + 1);
        let Some((at, way)) = self.room_for_shrine(&mut rng, good, walked, trees) else { return };
        let ground = |p: Vec2| vec3(p.x, self.terrain.surface(p.x, p.y), p.y);
        // Its way in faces the road.
        let yaw = (-way.x).atan2(-way.y);
        let spot = |local: Vec2| at + turned(yaw, local);
        let stones: Vec<Vec2> = STONES.iter().map(|turn| spot(stone(*turn))).collect();
        self.solids.extend(stones.iter().map(|p| Solid::round(*p, STONE_WIDE)));
        self.solids.push(Solid::round(spot(FIGURE), FIGURE_WIDE));
        self.solids.extend(BOWLS.iter().map(|bowl| Solid::round(spot(*bowl), BOWL_WIDE)));
        let marks = BOWLS.iter().map(|bowl| ground(spot(*bowl))).chain(stones.iter().map(|p| ground(*p))).collect();
        let lairs = self.lairs.len()..self.lairs.len();
        self.finds.push(Find { kind: FindKind::Shrine, at: ground(at), yaw, marks, chest: None, lairs });
    }

    /// A spot off a road for the ring, and the way from it to the road.
    fn room_for_shrine(&self, rng: &mut Rng, good: &dyn Fn(Vec2) -> bool, walked: &Walked, trees: &[Solid]) -> Option<(Vec2, Vec2)> {
        let (terrain, id) = (self.terrain, self.id);
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        let line = terrain.along_roads(id, 5.0);
        let roads: Vec<(Vec2, Vec2)> = line.windows(2).filter(|pair| pair[0].1 < pair[1].1).map(|pair| (pair[0].0, (pair[1].0 - pair[0].0).normalize_or(Vec2::X))).filter(|(at, _)| (45.0..230.0).contains(&at.distance(heart))).collect();
        if roads.is_empty() {
            return None;
        }
        let flat = |at: &Vec3| vec2(at.x, at.z);
        let finds: Vec<Vec2> = self.finds.iter().map(|find| flat(&find.at)).collect();
        let chests: Vec<Vec2> = self.chests.iter().map(|(at, _)| flat(at)).chain(self.sight.iter().map(|(at, _)| flat(at))).chain(self.high.iter().map(|(at, _)| flat(at))).collect();
        let lairs: Vec<Vec2> = self.lairs.iter().map(|(_, at)| flat(at)).chain(self.wanted.iter().map(flat)).collect();
        let sown: Vec<Vec2> = self.sprouts.iter().chain(&self.lotuses).chain(self.crystals.iter().map(|(at, _)| at)).map(flat).collect();
        let caps: Vec<Cap> = {
            let middle = (heart / TILE).floor().as_ivec2();
            let tiles = ((260.0 + 20.0) / TILE) as i32;
            (-tiles..=tiles).flat_map(|z| (-tiles..=tiles).map(move |x| middle + ivec2(x, z))).flat_map(|tile| terrain.trees(tile)).filter_map(|plant| Cap::of(&plant)).collect()
        };
        let (trail, rests): (Vec<Vec2>, Vec<Vec2>) = self.tracks.as_ref().map_or_else(Default::default, |tracks| (tracks.stretches.iter().chain(&tracks.flights).flatten().copied().collect(), tracks.rests.iter().map(|rest| flat(&rest.at)).collect()));
        let far = |all: &[Vec2], p: Vec2, gap: f32| all.iter().all(|at| at.distance(p) > gap);
        // Less is asked where a land is crowded or rough.
        for (apart, foes, rise, open) in [(40.0, 24.0, 0.6, ROOM), (30.0, 20.0, 0.75, ROOM - 0.4), (24.0, 17.0, 0.9, RING), (21.0, 15.0, 1.15, RING - 0.4)] {
            // The most open of the spots, seen from its road.
            let mut best: Option<(f32, Vec2, Vec2)> = None;
            let mut seen = 0;
            for _ in 0..2600 {
                let (from, along) = roads[rng.index(roads.len())];
                let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                let p = from + along.perp() * side * rng.range(ROOM + 2.0, 26.0) + along * rng.range(-5.0, 5.0);
                let from_heart = p.distance(heart);
                if !(55.0..215.0).contains(&from_heart) || terrain.region(p) != id || terrain.shape(p.x, p.y).road < RING + 1.2 {
                    continue;
                }
                if !far(&finds, p, apart) || !far(&chests, p, 24.0) || !far(&lairs, p, foes) || !far(&sown, p, RING + 0.5) || !far(&trail, p, TRAIL) || !far(&rests, p, REST) {
                    continue;
                }
                let middle = terrain.height(p.x, p.y);
                let inside = |r: f32| (0..16).map(move |i| p + Vec2::from_angle(i as f32 * TAU / 16.0) * r);
                if !good(p) || terrain.near_landmark(p, CLEAR) || trees.iter().any(|tree| tree.at.distance(p) <= tree.reach(p) + open) {
                    continue;
                }
                // Flat to fight in, and all of it walked to.
                if !self.level(p, ROOM, rise) || !inside(RING * 0.5).chain(inside(RING)).all(|q| good(q) && (terrain.height(q.x, q.y) - middle).abs() < rise) {
                    continue;
                }
                if self.great.as_ref().is_some_and(|great| great.comes_within(p, ROOM + APART)) {
                    continue;
                }
                if self.isles.iter().any(|isle| { let (middle, reach) = isle.bounds(); middle.distance(p) < reach + ROOM }) || caps.iter().any(|cap| cap.at.distance(p) < cap.radius() + ROOM) {
                    continue;
                }
                let way = (from - p).normalize_or(Vec2::Y);
                // Neither down behind a hill from the road, nor up on one.
                let climbs = middle - terrain.height(from.x, from.y);
                let halfway = (p + from) / 2.0;
                if !(-3.0..4.0).contains(&climbs) || terrain.height(halfway.x, halfway.y) > terrain.height(from.x, from.y) + 2.5 || !walked.reaches(p + way * RING) {
                    continue;
                }
                let nearest = trees.iter().map(|tree| tree.at.distance(p) - if tree.radius > 1.0 { 8.0 } else { 2.0 }).fold(16.0, f32::min);
                let score = nearest + climbs.max(0.0) - (p.distance(from) - 15.0).abs() * 0.3;
                if best.is_none_or(|(most, ..)| score > most) {
                    best = Some((score, p, way));
                }
                seen += 1;
                if seen == 60 {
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

/// How the stones of this shrine lean and how tall each is: the same for every computer.
pub fn lean(at: Vec3, which: usize) -> (f32, f32, f32) {
    let salt = (at.x * 3.0) as i32 + (at.z * 7.0) as i32;
    let dice = |n: i32| hash(salt, which as i32 * 5 + n, 1451);
    let tall = 2.4 + dice(0) * 1.9;
    (tall, (dice(1) - 0.5) * 0.36, (dice(2) - 0.5) * PI * 0.12)
}

#[cfg(test)]
#[path = "shrine_tests.rs"]
mod tests;
