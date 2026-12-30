//! The tracks to follow: large prints leave a road and lead through the land to a huge beast that
//! dozes, with a chest on its back. A third of the regions have them, those with neither a caravan
//! nor a tower. All is laid after what was there, from dice of their own, so that nothing moves and
//! worlds begun earlier stay right. What the beast does is in `tracks.rs` of the simulation.

use std::sync::{Mutex, OnceLock};
use crate::detours::turned;
use crate::finds::{Find, FindKind};
use crate::fungi::Cap;
use crate::landmark::CLEAR;
use crate::noise::{Rng, hash, value};
use crate::site::{Dweller, Site};
use crate::terrain::{Biome, CLOUD_LEVEL, RegionId, Terrain, WATER_LEVEL};
use crate::woods::{Solid, TILE};
use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use std::{cmp::Reverse, collections::{BinaryHeap, HashMap}, f32::consts::TAU, ops::Range};

/// The beast seen from above: circles along its length, from its head to its tail (`y` points
/// behind, as for `turned`), and how wide each is.
pub const BODY: [(Vec2, f32); 3] = [(vec2(0.0, -1.55), 1.15), (vec2(0.0, -0.1), 1.6), (vec2(0.0, 1.25), 1.45)];
/// How far to the side of its middle its chest is taken from, once it kneels.
pub const CHEST_SIDE: f32 = 2.25;

/// Where the beast dozes, and where it faces there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    pub at: Vec3,
    pub yaw: f32,
}

/// What says where the trail goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignKind {
    /// A branch in flower, snapped off and fallen the way it went.
    Branch,
    /// A dead trunk with its bark rubbed off on the side it went by.
    Bark,
    /// Stalks laid flat.
    Trampled,
    /// Tufts of moss that fell off its back.
    Moss,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign {
    pub kind: SignKind,
    pub at: Vec3,
    /// Towards where the trail is found again.
    pub yaw: f32,
}

/// One print: a foot to the left or to the right of the way walked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print {
    pub at: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tracks {
    /// From the road to where it dozes first, broken off twice.
    pub stretches: [Vec<Vec2>; 3],
    pub signs: [Sign; 2],
    pub rests: [Rest; 3],
    /// The way it trots from one resting place to the next.
    pub flights: [Vec<Vec2>; 2],
    /// Who lies in wait, among the lairs of the site.
    pub ambush: Range<usize>,
}

/// Metres between two prints, and how far each foot lands from the middle of the way.
const STEP: f32 = 1.7;
const STRADDLE: f32 = 0.55;
/// Metres without a print where the trail stops.
const GAP: f32 = 11.0;
/// The length of the trail, and of a flight.
const TRAIL: (f32, f32) = (154.0, 206.0);
const FLIGHT: (f32, f32) = (44.0, 70.0);
/// The same along the way as it is walked, rounded off.
const FLIGHT_WALKED: (f32, f32) = (40.0, 62.0);
/// What is left between the trail and a great place or its ways in.
const APART: f32 = 6.0;
/// The side of a square of the search, and how many there are from one side to the other.
const CELL: f32 = 3.0;
const SIDE: i32 = 150;
/// The beast must be far from the fight: who lies in wait keeps this far from its resting places.
const UNHEARD: f32 = 45.0;
/// The room that lets a sign be seen.
const SIGN_SEEN: f32 = 4.0;

impl Terrain {
    /// Whether this region has tracks to follow, if there is room for them.
    pub fn tracked(&self, id: RegionId) -> bool {
        id != crate::HOME && id != self.first_tree() && self.detour(id).is_none()
    }
}

impl Tracks {
    /// The prints along a way, one foot after the other.
    pub fn prints(terrain: &Terrain, way: &[Vec2]) -> Vec<Print> {
        way.windows(2).enumerate().map(|(i, pair)| {
            let ahead = (pair[1] - pair[0]).normalize_or(Vec2::Y);
            let p = pair[0] + ahead.perp() * if i % 2 == 0 { STRADDLE } else { -STRADDLE };
            Print { at: vec3(p.x, terrain.surface(p.x, p.y), p.y), yaw: (-ahead.x).atan2(-ahead.y) }
        }).collect()
    }

    /// Where the beast is, and where it heads, `along` metres into a flight.
    pub fn along(&self, flight: usize, along: f32) -> (Vec2, f32, bool) {
        let way = &self.flights[flight];
        let mut left = along.max(0.0);
        for pair in way.windows(2) {
            let long = pair[0].distance(pair[1]);
            if left < long {
                let ahead = (pair[1] - pair[0]) / long.max(1e-3);
                return (pair[0] + ahead * left, (-ahead.x).atan2(-ahead.y), false);
            }
            left -= long;
        }
        let end = self.rests[flight + 1];
        (vec2(end.at.x, end.at.z), end.yaw, true)
    }
}

/// The ground as the trail sees it: squares that can be walked, asked once each.
struct Ground<'a> {
    terrain: Terrain,
    corner: Vec2,
    /// Whether the middle of each square will do, and how high it is: asked once.
    cells: Vec<Option<(bool, f32, bool)>>,
    /// Squares that a trunk or a stem takes, with that much room around it.
    trunks: Vec<bool>,
    reached: &'a dyn Fn(Vec2) -> bool,
    keep: &'a dyn Fn(Vec2) -> bool,
    /// Where one comes from to each square, in the last search.
    back: Vec<usize>,
}

impl<'a> Ground<'a> {
    fn new(terrain: Terrain, heart: Vec2, reached: &'a dyn Fn(Vec2) -> bool, keep: &'a dyn Fn(Vec2) -> bool) -> Self {
        let corner = heart - Vec2::splat(SIDE as f32 / 2.0 * CELL);
        let count = (SIDE * SIDE) as usize;
        Self { terrain, corner, cells: vec![None; count], trunks: vec![false; count], reached, keep, back: Vec::new() }
    }

    /// Keeps the ways that are searched next this far from every trunk.
    fn stand_off(&mut self, trees: &[Solid], rocks: &[Solid], room: f32) {
        self.trunks.fill(false);
        for (tree, room) in trees.iter().map(|tree| (tree, room)).chain(rocks.iter().map(|rock| (rock, 4.0))) {
            let far = tree.radius + room;
            let from = ((tree.at - Vec2::splat(far) - self.corner) / CELL).floor().as_ivec2();
            let to = ((tree.at + Vec2::splat(far) - self.corner) / CELL).floor().as_ivec2();
            for y in from.y.max(0)..=to.y.min(SIDE - 1) {
                for x in from.x.max(0)..=to.x.min(SIDE - 1) {
                    let i = (y * SIDE + x) as usize;
                    if tree.touches(self.middle(i), room) {
                        self.trunks[i] = true;
                    }
                }
            }
        }
    }

    fn middle(&self, i: usize) -> Vec2 {
        self.corner + (vec2((i as i32 % SIDE) as f32, (i as i32 / SIDE) as f32) + 0.5) * CELL
    }

    fn at(&self, p: Vec2) -> Option<usize> {
        let at = ((p - self.corner) / CELL).floor().as_ivec2();
        (at.min_element() >= 0 && at.max_element() < SIDE).then(|| (at.y * SIDE + at.x) as usize)
    }

    fn cell(&mut self, i: usize) -> (bool, f32, bool) {
        match self.cells[i] {
            Some(cell) => cell,
            None => {
                let cell = self.look(self.middle(i));
                self.cells[i] = Some(cell);
                cell
            }
        }
    }

    /// Whether a spot will do, its height, and whether it is on a road. Asked thousands of times,
    /// so it looks at the land only once. Bare ledges are walked like any ground.
    fn look(&self, p: Vec2) -> (bool, f32, bool) {
        if !(self.keep)(p) || !(self.reached)(p) {
            return (false, 0.0, false);
        }
        let shape = self.terrain.shape(p.x, p.y);
        let low = if shape.clouds > 0.5 { CLOUD_LEVEL + 1.0 } else { WATER_LEVEL + 0.4 };
        // Never along a brink, above the clouds.
        let brink = shape.clouds > 0.4 && [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().any(|way| self.terrain.height(p.x + way.x * 3.0, p.y + way.y * 3.0) < CLOUD_LEVEL + 0.5);
        let dry = shape.river > 6.0 && !shape.pool && shape.height > low && !brink && !self.terrain.near_landmark(p, CLEAR - 3.0);
        (dry, shape.height, shape.road < 4.0)
    }

    /// Dry, firm, reached on foot and away from all that keeps its ground.
    fn open(&mut self, p: Vec2) -> bool {
        self.at(p).is_some_and(|i| !self.trunks[i] && self.cell(i).0)
    }

    /// Whether one walks from a spot to the next with no more than a plain step or jump.
    fn step(&self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / 0.4).ceil().max(1.0) as i32;
        let mut feet = self.terrain.surface(from.x, from.y);
        (1..=steps).all(|i| {
            let p = from.lerp(to, i as f32 / steps as f32);
            let ground = self.terrain.surface(p.x, p.y);
            let fits = (ground - feet).abs() <= 0.8 && ground > WATER_LEVEL + 0.1;
            feet = ground;
            fits
        })
    }

    /// The shortest ways from a spot, up to `most` metres long: for each square, how long the walk
    /// to it is and where one comes from. They wander a little, as an animal does.
    fn ways(&mut self, from: Vec2, most: f32) -> Vec<(usize, f32)> {
        let Some(start) = self.at(from) else { return Vec::new() };
        let count = (SIDE * SIDE) as usize;
        let (mut cost, mut long, mut back) = (vec![f32::MAX; count], vec![0.0f32; count], vec![usize::MAX; count]);
        let mut next = BinaryHeap::from([Reverse((0u32, start))]);
        cost[start] = 0.0;
        let mut reached = Vec::new();
        while let Some(Reverse((paid, i))) = next.pop() {
            if paid > (cost[i] * 16.0) as u32 {
                continue;
            }
            reached.push(i);
            let (here, height) = (self.middle(i), self.cell(i).1);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let p = here + vec2(dx as f32, dy as f32) * CELL;
                let Some(j) = self.at(p) else { continue };
                let length = long[i] + here.distance(p);
                let wander = 1.0 + value(p.x * 0.055, p.y * 0.055, self.terrain.seed + 741) * 1.3;
                // A road is left at once: along it, nobody has anything to track.
                let road = if self.cell(j).2 && from.distance(p) > 9.0 { 4.0 } else { 1.0 };
                let price = cost[i] + here.distance(p) * wander * road;
                if length > most || price >= cost[j] || !self.open(p) || (self.cell(j).1 - height).abs() > 1.7 {
                    continue;
                }
                (cost[j], long[j], back[j]) = (price, length, i);
                next.push(Reverse(((price * 16.0) as u32, j)));
            }
        }
        // Where one comes from is kept for those asked for later.
        self.back = back;
        reached.into_iter().map(|i| (i, long[i])).collect()
    }

    /// The way of the last search to a square: rounded off, then a point every step. Nothing if a
    /// step of it asks too much.
    fn way(&self, from: Vec2, end: usize) -> Option<Vec<Vec2>> {
        let mut way = vec![self.middle(end)];
        let mut i = end;
        while self.back[i] != usize::MAX {
            i = self.back[i];
            way.push(self.middle(i));
        }
        *way.last_mut().expect("it has its end") = from;
        way.reverse();
        for _ in 0..5 {
            for i in 1..way.len().saturating_sub(1) {
                way[i] = (way[i - 1] + way[i] * 2.0 + way[i + 1]) / 4.0;
            }
        }
        let way = even(&way, STEP);
        let dry = way.iter().step_by(2).all(|p| self.look(*p).0);
        (dry && way.windows(2).all(|pair| self.step(pair[0], pair[1]))).then_some(way)
    }
}

pub(crate) fn length(way: &[Vec2]) -> f32 {
    way.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

/// Points at every `step` metres along a line.
fn even(way: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = vec![way[0]];
    let mut owed = step;
    for pair in way.windows(2) {
        let long = pair[0].distance(pair[1]);
        let mut at = owed;
        while at <= long {
            out.push(pair[0].lerp(pair[1], at / long.max(1e-3)));
            at += step;
        }
        owed = at - long;
    }
    // It ends where the line ends.
    let end = way[way.len() - 1];
    if out[out.len() - 1].distance(end) > step / 4.0 {
        out.push(end);
    } else {
        *out.last_mut().expect("it has its start") = end;
    }
    out
}

/// The great caps of the hollow are wider than their stems: none hangs where the beast rests.
fn clear_of_caps(terrain: &Terrain, p: Vec2) -> bool {
    let middle = (p / TILE).floor().as_ivec2();
    !(-1..=1).flat_map(|x| (-1..=1).map(move |z| middle + ivec2(x, z))).flat_map(|tile| terrain.trees(tile)).filter_map(|plant| Cap::of(&plant)).any(|cap| cap.at.distance(p) < cap.radius() + 2.0)
}

fn heading(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
}

/// The chest of a beast that rests here, on one side (1) or the other (-1): where it is taken from
/// and where it faces.
pub fn chest_spot(rest: Vec2, yaw: f32, side: f32) -> (Vec2, f32) {
    let out = turned(yaw, vec2(side, 0.0));
    (rest + out * CHEST_SIDE, heading(out))
}

/// How many places along the roads are tried for each thing asked.
const STARTS: usize = 6;

/// What is asked of the land, from the most to the least: the room between the trail and a trunk,
/// around a resting place, and how far from the road the trail ends.
const ASKED: [(f32, f32, f32); 3] = [(1.2, 3.6, 80.0), (0.5, 2.8, 56.0), (0.2, 2.4, 34.0)];

impl Site {
    /// Lays the tracks of this region, if it has them and there is room for them.
    pub(crate) fn lay_tracks(&mut self, reached: &dyn Fn(Vec2) -> bool, good: &dyn Fn(Vec2) -> bool, trees: &[Solid], rocks: &[Solid]) {
        if !self.terrain.tracked(self.id) {
            return;
        }
        let mut rng = Rng::new((hash(self.id.x, self.terrain.seed + 740, self.id.y) * 16_000_000.0) as u32 + 1);
        let Some((mut tracks, lairs)) = self.tracks_for(&mut rng, reached, good, trees, rocks) else { return };
        let ground = |p: Vec2| vec3(p.x, self.terrain.surface(p.x, p.y), p.y);
        let chest = self.chests.len();
        let first = self.lairs.len();
        self.lairs.extend(lairs);
        self.bands.push(first..self.lairs.len());
        tracks.ambush = first..self.lairs.len();
        let (spot, facing) = chest_spot(vec2(tracks.rests[0].at.x, tracks.rests[0].at.z), tracks.rests[0].yaw, 1.0);
        self.chests.push((ground(spot), facing));
        let way = &tracks.stretches[0];
        let marks = tracks.rests.iter().map(|rest| rest.at).collect();
        self.finds.push(Find { kind: FindKind::Tracks, at: ground(way[0]), yaw: heading(way[1] - way[0]), marks, chest: Some(chest), lairs: first..first });
        // Those that stand stop whoever walks into them.
        let stands = tracks.signs.iter().filter(|sign| matches!(sign.kind, SignKind::Branch | SignKind::Bark));
        self.solids.extend(stands.map(|sign| Solid::round(vec2(sign.at.x, sign.at.z), 0.3)));
        self.tracks = Some(tracks);
    }

    fn tracks_for(&self, rng: &mut Rng, reached: &dyn Fn(Vec2) -> bool, good: &dyn Fn(Vec2) -> bool, trees: &[Solid], rocks: &[Solid]) -> Option<(Tracks, Vec<(Dweller, Vec3)>)> {
        let (terrain, id) = (self.terrain, self.id);
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        let flat = |at: &Vec3| vec2(at.x, at.z);
        let finds: Vec<Vec2> = self.finds.iter().map(|find| flat(&find.at)).collect();
        let chests: Vec<Vec2> = self.chests.iter().map(|(at, _)| flat(at)).chain(self.sight.iter().map(|(at, _)| flat(at))).chain(self.high.iter().map(|(at, _)| flat(at))).collect();
        let lairs: Vec<Vec2> = self.lairs.iter().map(|(_, at)| flat(at)).chain(self.wanted.iter().map(flat)).collect();
        let isles: Vec<(Vec2, f32)> = self.isles.iter().map(|isle| isle.bounds()).collect();
        let far = |all: &[Vec2], p: Vec2, gap: f32| all.iter().all(|at| at.distance(p) > gap);
        // The great place of the region keeps its ground and its ways in, the others a little room.
        let keep = |p: Vec2| {
            terrain.region(p) == id
                && p.distance(heart) > 32.0
                && far(&finds, p, 14.0)
                && far(&chests, p, 8.0)
                && far(&lairs, p, 12.0)
                && !self.great.as_ref().is_some_and(|great| great.comes_within(p, APART))
                && isles.iter().all(|(middle, reach)| middle.distance(p) > reach + 2.0)
        };
        let roads: Vec<Vec2> = terrain.along_roads(id, 7.0).into_iter().map(|(p, _)| p).filter(|p| (48.0..212.0).contains(&p.distance(heart))).collect();
        if roads.is_empty() {
            return None;
        }
        let mut grown: HashMap<IVec2, Vec<&Solid>> = HashMap::new();
        for tree in trees {
            let square = (tree.at / 8.0).floor().as_ivec2();
            (-1..=1).flat_map(|x| (-1..=1).map(move |z| square + ivec2(x, z))).for_each(|at| grown.entry(at).or_default().push(tree));
        }
        let mut ground = Ground::new(terrain, heart, reached, &keep);
        for (room, free, out) in ASKED {
            ground.stand_off(trees, rocks, room);
            // A resting place: level, wide enough for it, with nothing over it.
            let glade = |ground: &mut Ground, p: Vec2| {
                far(&finds, p, 17.0) && far(&chests, p, 11.0) && far(&lairs, p, 15.0)
                    && ground.open(p)
                    && terrain.shape(p.x, p.y).road > 11.0
                    && grown.get(&(p / 8.0).floor().as_ivec2()).is_none_or(|near| near.iter().all(|tree| tree.at.distance(p) > tree.reach(p) + free))
                    && !self.great.as_ref().is_some_and(|great| great.comes_within(p, APART + 5.0))
                    && !terrain.near_landmark(p, CLEAR)
                    && self.level(p, 3.5, 1.1)
                    && (0..8).all(|i| ground.open(p + Vec2::from_angle(i as f32 * TAU / 8.0) * 3.0))
                    && (self.biome != Biome::Hollow || clear_of_caps(&terrain, p))
            };
            // Those of the roads one may set out from.
            let open: Vec<Vec2> = roads.iter().copied().filter(|p| ground.open(*p)).collect();
            for _ in 0..if open.is_empty() { 0 } else { STARTS } {
                let start = open[rng.index(open.len())];
                let reached = ground.ways(start, TRAIL.1);
                let mut ends: Vec<usize> = reached.into_iter().filter(|(i, long)| *long >= TRAIL.0 + 8.0 && ground.middle(*i).distance(start) >= out).map(|(i, _)| i).collect();
                let mut chosen = Vec::new();
                for _ in 0..90 {
                    if ends.is_empty() || chosen.len() == 4 {
                        break;
                    }
                    let end = ends.swap_remove(rng.index(ends.len()));
                    let p = ground.middle(end);
                    if glade(&mut ground, p) {
                        chosen.push(end);
                    }
                }
                // All of the ways are read before the next search writes over them.
                let trails: Vec<Vec<Vec2>> = chosen.into_iter().filter_map(|end| ground.way(start, end)).collect();
                for trail in trails {
                    if let Some(found) = self.beyond(rng, &mut ground, &glade, good, trail) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }

    /// From the way to the first resting place: where it breaks off, where the beast runs to from
    /// there, and who lies in wait.
    fn beyond(&self, rng: &mut Rng, ground: &mut Ground, glade: &dyn Fn(&mut Ground, Vec2) -> bool, good: &dyn Fn(Vec2) -> bool, trail: Vec<Vec2>) -> Option<(Tracks, Vec<(Dweller, Vec3)>)> {
        let terrain = self.terrain;
        let end = |way: &[Vec2]| (way[way.len() - 1], (way[way.len() - 1] - way[way.len().saturating_sub(4)]).normalize_or(Vec2::Y));
        let lift = |p: Vec2| vec3(p.x, terrain.surface(p.x, p.y), p.y);
        let count = trail.len();
        if (count as f32) * STEP < TRAIL.0 - 10.0 {
            return None;
        }
        let gap = (GAP / STEP / 2.0).round() as usize;
        let cuts = [count * 34 / 100, count * 67 / 100];
        let stretches: [Vec<Vec2>; 3] = [
            trail[..cuts[0] - gap].to_vec(),
            trail[cuts[0] + gap..cuts[1] - gap].to_vec(),
            trail[cuts[1] + gap..count - 2].to_vec(),
        ];
        // The trail is found again from where it stops: no rise stands between.
        for k in 0..2 {
            let (from, to) = (*stretches[k].last()?, stretches[k + 1][0]);
            let middle = (from + to) / 2.0;
            if terrain.height(middle.x, middle.y) > terrain.height(from.x, from.y).max(terrain.height(to.x, to.y)) + 1.2 || from.distance(to) > GAP + 3.0 {
                return None;
            }
        }

        // Two flights, each further from the road it was tracked from.
        let mut rests = Vec::new();
        let mut flights: Vec<Vec<Vec2>> = Vec::new();
        let mut rest = |rng: &mut Rng, at: Vec2, came: Vec2| {
            let side = if rng.unit() < 0.5 { 1.15 } else { -1.15 };
            rests.push(Rest { at: lift(at), yaw: heading(-came) + side });
        };
        let (mut here, mut came) = end(&trail);
        rest(rng, here, came);
        let mut resting = vec![here];
        for _ in 0..2 {
            let reached = ground.ways(here, FLIGHT.1);
            let mut ends: Vec<usize> = reached.into_iter().filter(|(_, long)| *long >= FLIGHT.0).map(|(i, _)| i).collect();
            let mut ahead: Vec<(f32, usize)> = Vec::new();
            for _ in 0..200 {
                if ends.is_empty() || ahead.len() == 8 {
                    break;
                }
                let end = ends.swap_remove(rng.index(ends.len()));
                let p = ground.middle(end);
                // Away, and not back along the way it was followed.
                if p.distance(here) < 31.0 || resting.iter().any(|other| other.distance(p) < 26.0) || trail[..count - 8].iter().step_by(3).any(|q| q.distance(p) < 12.0) || !glade(ground, p) {
                    continue;
                }
                ahead.push(((p - here).normalize_or_zero().dot(came), end));
            }
            ahead.sort_by(|a, b| b.0.total_cmp(&a.0));
            // The furthest from the road it was tracked from, among those far enough once walked.
            let way = ahead.into_iter().filter_map(|(_, end)| ground.way(here, end)).find(|way| (FLIGHT_WALKED.0..FLIGHT_WALKED.1).contains(&length(way)))?;
            (here, came) = end(&way);
            rest(rng, here, came);
            resting.push(here);
            flights.push(way);
        }

        // Who lies in wait, on the last stretch or the one before: too far to be heard by the beast.
        let quiet = |p: Vec2| resting[0].distance(p) > UNHEARD && resting[1..].iter().all(|at| at.distance(p) > 36.0) && flights.iter().flatten().all(|at| at.distance(p) > 26.0);
        let waits: Vec<Vec2> = stretches[1].iter().chain(&stretches[2]).copied().filter(|p| quiet(*p)).collect();
        if waits.is_empty() {
            return None;
        }
        let mut lairs = Vec::new();
        for _ in 0..20 {
            let camp = waits[rng.index(waits.len())];
            let folk = terrain.character_at(camp).folk();
            let wanted = 2 + rng.index(2);
            lairs.clear();
            for _ in 0..30 {
                let p = camp + Vec2::from_angle(rng.angle()) * rng.range(1.5, 4.5);
                let apart = lairs.iter().all(|(_, at): &(Dweller, Vec3)| vec2(at.x, at.z).distance(p) > 1.8);
                if lairs.len() < wanted && apart && good(p) && ground.open(p) && quiet(p) && self.solids.iter().all(|solid| !solid.touches(p, 0.9)) {
                    lairs.push((folk[rng.index(folk.len())], lift(p)));
                }
            }
            if lairs.len() >= 2 {
                break;
            }
        }
        if lairs.len() < 2 {
            return None;
        }

        // The signs stand beside the last print before each break.
        let mut kinds = vec![SignKind::Branch, SignKind::Bark, SignKind::Trampled, SignKind::Moss];
        let mut signs = Vec::new();
        for k in 0..2 {
            let last = *stretches[k].last()?;
            let next = stretches[k + 1][0];
            let way = (next - last).normalize_or(Vec2::Y);
            let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
            // Where the least grows around it and between it and who comes along the trail: a sign
            // that a toadstool hides says nothing.
            let grown = grown_around(&terrain, last + way);
            let came = stretches[k][stretches[k].len().saturating_sub(4)];
            let room = |p: Vec2| {
                let line = p - came;
                let off = |at: &Vec2| at.distance(came + line * ((*at - came).dot(line) / line.length_squared().max(0.1)).clamp(0.0, 1.0));
                grown.iter().map(off).fold(SIGN_SEEN, f32::min)
            };
            let mut at = last + way;
            let mut most = -1.0;
            for (on, off) in [(1.0, 1.5), (1.0, 2.4), (0.0, 2.0), (2.2, 1.6), (-0.8, 2.2), (2.2, 2.8), (-2.0, 2.4)] {
                for side in [side, -side] {
                    let p = last + way * on + way.perp() * side * off;
                    if room(p) > most && ground.open(p) {
                        (at, most) = (p, room(p));
                    }
                }
            }
            signs.push(Sign { kind: kinds.swap_remove(rng.index(kinds.len())), at: lift(at), yaw: heading(way) });
        }
        // Nothing is printed on the road itself.
        let [mut first, second, third] = stretches;
        // One that runs along it for long is not one that leaves it.
        let off = first.iter().position(|p| terrain.shape(p.x, p.y).road > 2.2).filter(|off| *off <= 8);
        let off = off?;
        first.drain(..off);
        let tracks = Tracks {
            stretches: [first, second, third],
            signs: [signs[0], signs[1]],
            rests: [rests[0], rests[1], rests[2]],
            flights: [flights.remove(0), flights.remove(0)],
            ambush: 0..0,
        };
        Some((tracks, lairs))
    }
}

/// Where something grows close to a point, solid or not.
fn grown_around(terrain: &Terrain, p: Vec2) -> Vec<Vec2> {
    let middle = (p / TILE).floor().as_ivec2();
    let near = |at: &Vec2| at.distance(p) < SIGN_SEEN + 4.0;
    (-1..=1).flat_map(|x| (-1..=1).map(move |z| middle + ivec2(x, z))).flat_map(|tile| terrain.trees(tile)).map(|plant| vec2(plant.at.x, plant.at.z)).filter(near).collect()
}

/// What the tracks of each region tread down, as its site found it.
type Trodden = HashMap<(i32, RegionId), Vec<(Vec2, f32)>>;

fn trodden() -> &'static Mutex<Trodden> {
    static TRODDEN: OnceLock<Mutex<Trodden>> = OnceLock::new();
    TRODDEN.get_or_init(Default::default)
}

impl Terrain {
    pub(crate) fn keep_tracks(&self, id: RegionId, tracks: Option<&Tracks>) {
        let Some(tracks) = tracks else { return };
        let way = tracks.stretches.iter().chain(&tracks.flights).flatten().map(|p| (*p, 1.8));
        let signs = tracks.signs.iter().map(|sign| (vec2(sign.at.x, sign.at.z), 3.6));
        let rests = tracks.rests.iter().map(|rest| (vec2(rest.at.x, rest.at.z), 3.4));
        let mut kept = trodden().lock().expect("never poisoned");
        if kept.len() > 512 {
            kept.clear();
        }
        kept.insert((self.seed, id), way.chain(signs).chain(rests).collect());
    }

    /// The rounds of a square of land where nothing low stands, for the beast went over them. Only
    /// what is drawn heeds them, and only for sites already laid out: it never waits.
    pub fn trodden(&self, corner: Vec2, side: f32) -> Vec<(Vec2, f32)> {
        let kept = trodden().lock().expect("never poisoned");
        let within = |(at, radius): &&(Vec2, f32)| (*at - corner - side / 2.0).abs().max_element() < side / 2.0 + radius;
        // A trail stays within its region, and a region reaches no further from its heart.
        let regions = self.regions_near(corner + side / 2.0, side + 320.0);
        regions.into_iter().filter_map(|id| kept.get(&(self.seed, id))).flatten().filter(within).copied().collect()
    }
}

#[cfg(test)]
#[path = "tracks_tests.rs"]
mod tests;
