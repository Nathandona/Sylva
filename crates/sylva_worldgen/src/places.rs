//! The great places: one in each region of some characters, but not in the first. A place is a
//! list of solid blocks in a frame of its own, turned towards the road it is seen from. What is
//! stood on and what is drawn both come from that list (`Great::columns`, `Great::assembly`), so
//! they cannot disagree.
//!
//! A place is laid last, over what the region already had: nothing there changes place or number.
//! Its own enemies come after those of the region (see `Site::lay_great`).

use crate::character::Character;
use crate::noise::{Rng, hash};
use crate::site::{Dweller, Site, Walked};
use crate::terrain::{CENTRE, HOME, RegionId, Terrain, WATER_LEVEL, stratum};
use crate::world::HEADROOM;
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use glam::{IVec3, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GreatKind {
    /// The fort of the red mesas.
    Fort,
}

impl GreatKind {
    pub fn of(character: Character) -> Option<Self> {
        (character == Character::Mesas).then_some(GreatKind::Fort)
    }

    pub fn name(self) -> &'static str {
        match self {
            GreatKind::Fort => "Mesa fort",
        }
    }
}

/// What a block is made of, which is only how it is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// Courses of the canyon's striped rock, with a walkable top of pale stone.
    Wall,
    /// Rough rock: talus, rubble, the screen before the hidden way.
    Rock,
    /// The mesa a place stands on where the ground is uneven: sand on top, striped rock below.
    Court,
    /// One step of a stair.
    Step,
    /// A tooth of a parapet, or a broken pillar.
    Tooth,
    /// Beams over a way in.
    Wood,
    /// A banner. Drawn, never stood on.
    Banner,
    /// The pole that carries it, drawn only.
    Pole,
}

/// A box, or an upright round, from `bottom` to `top`, in the frame of its place.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub min: Vec2,
    pub max: Vec2,
    pub bottom: f32,
    pub top: f32,
    pub round: bool,
    pub stuff: Stuff,
}

impl Block {
    pub fn holds(&self, q: Vec2) -> bool {
        if q.x < self.min.x || q.y < self.min.y || q.x >= self.max.x || q.y >= self.max.y {
            return false;
        }
        !self.round || {
            let half = (self.max - self.min) / 2.0;
            ((q - self.min - half) / half).length_squared() < 1.0
        }
    }

    pub fn solid(&self) -> bool {
        !matches!(self.stuff, Stuff::Banner | Stuff::Pole)
    }
}

/// Which way the enemies of a place stand, and where the keeper waits.
#[derive(Clone, Debug)]
pub struct Great {
    pub kind: GreatKind,
    /// Its middle. `y` is the height everything is measured from: the highest ground under it.
    pub at: Vec3,
    /// Local -v (the way in) looks this way.
    pub yaw: f32,
    /// Half its size across and in depth, towers, talus and outer stairs included, and the same
    /// without the stairs: that is the ground it asks for.
    pub half: Vec2,
    pub core: Vec2,
    /// The lowest ground under it.
    pub low: f32,
    pub seed: u32,
    pub blocks: Vec<Block>,
    /// The ways in, from outside to where the keeper stands: the gate, then the hidden one.
    pub way: Vec<Vec3>,
    pub hidden: Vec<Vec3>,
    /// Where the keeper waits.
    pub keep: Vec3,
    /// Where the enemies of the place are among those of the region: after all the others.
    pub garrison: Range<usize>,
}

impl Great {
    /// A point of the world in its frame: across, and from the way in to the back.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        let gap = p - self.at.xz();
        vec2(gap.x * cos - gap.y * sin, gap.x * sin + gap.y * cos)
    }

    pub fn world(&self, q: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        self.at.xz() + vec2(q.x * cos + q.y * sin, -q.x * sin + q.y * cos)
    }

    /// Whether a point lies on the ground it takes, so many metres around it included.
    pub fn covers(&self, p: Vec2, margin: f32) -> bool {
        let q = self.local(p).abs();
        q.x < self.half.x + margin && q.y < self.half.y + margin
    }

    /// The solid blocks over a point, bottom and top.
    pub fn columns(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, f32)> + '_ {
        let p = vec2(x, z);
        let q = self.local(p);
        let near = q.x.abs() <= self.half.x && q.y.abs() <= self.half.y;
        self.blocks.iter().filter(move |block| near && block.solid() && block.holds(q)).map(|block| (block.bottom, block.top))
    }

    /// The highest solid top over a point of its frame.
    pub fn top_at(&self, q: Vec2) -> Option<f32> {
        self.blocks.iter().filter(|block| block.solid() && block.holds(q)).map(|block| block.top).max_by(f32::total_cmp)
    }

    /// Whether anything solid is within this of a point of the world.
    pub fn crowds(&self, p: Vec2, room: f32) -> bool {
        let q = self.local(p);
        [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().any(|way| self.top_at(q + way * room).is_some())
    }

    /// Whether a body gets from point to point in straight lines: no step too high, nothing low
    /// overhead and never a drop. The ways in are tried before a place is kept.
    fn walks(&self, terrain: &Terrain, points: &[Vec3]) -> bool {
        let floor = |p: Vec2, feet: f32| {
            [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().fold(f32::MIN, |most, way| {
                let q = p + way * 0.25;
                let ground = terrain.surface(q.x, q.y);
                self.columns(q.x, q.y).filter(|(bottom, _)| feet + HEADROOM > *bottom).fold(most.max(ground), |most, (_, top)| most.max(top))
            })
        };
        let Some(first) = points.first() else { return false };
        let mut feet = floor(first.xz(), first.y);
        points.windows(2).all(|pair| {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            let count = (a.distance(b) / 0.2).ceil() as i32;
            (1..=count).all(|i| {
                let p = a.lerp(b, i as f32 / count as f32);
                let next = floor(p, feet);
                let fits = next - feet <= 0.55 && feet - next <= 1.0 && self.columns(p.x, p.y).all(|(bottom, _)| bottom <= next || bottom >= next + HEADROOM);
                feet = next;
                fits
            })
        })
    }

    /// Its shape in voxels of this many metres, standing in the world.
    pub fn assembly(&self, voxel: f32) -> Assembly {
        let half = self.half;
        let side = (half * 2.0 / voxel).ceil().as_ivec2();
        let floor = self.low - 1.0;
        let high = self.blocks.iter().map(|block| block.top).fold(floor, f32::max);
        let tall = ((high - floor) / voxel).ceil() as i32;
        // For each column, the blocks that cover it.
        let columns: Vec<Vec<usize>> = (0..side.x * side.y)
            .map(|i| {
                let q = -half + (vec2((i % side.x) as f32, (i / side.x) as f32) + 0.5) * voxel;
                (0..self.blocks.len()).filter(|&b| self.blocks[b].holds(q)).collect()
            })
            .collect();
        let salt = self.seed as i32;
        let model = VoxelModel::from_fn(IVec3::new(side.x, tall, side.y), |p| {
            let y = floor + (p.y as f32 + 0.5) * voxel;
            let column = &columns[(p.z * side.x + p.x) as usize];
            // The last block laid over this place gives its colour.
            let block = column.iter().rev().map(|&b| &self.blocks[b]).find(|block| y > block.bottom && y < block.top)?;
            let q = -half + (vec2(p.x as f32, p.z as f32) + 0.5) * voxel;
            Some(self.paint(block, q, y, voxel, salt))
        });
        let corner = vec3(-half.x, floor, -half.y);
        let mut out = Assembly::default();
        out.push(Part::new(model, -vec3(corner.x, 0.0, corner.z) / voxel, vec3(self.at.x, floor, self.at.z), Quat::from_rotation_y(self.yaw), voxel));
        out
    }

    fn paint(&self, block: &Block, q: Vec2, y: f32, voxel: f32, salt: i32) -> Mat {
        let world = self.world(q);
        let top = y + voxel > block.top;
        let speck = |scale: f32, salt: i32| hash((q.x * scale).floor() as i32, salt + (y * scale).floor() as i32, (q.y * scale).floor() as i32);
        match block.stuff {
            // Great courses of stone, their joints in shadow, striped as the cliffs are.
            Stuff::Wall | Stuff::Tooth => {
                if top && block.stuff == Stuff::Wall {
                    return if speck(1.1, salt + 3) > 0.82 { Mat::Ochre } else { Mat::Path };
                }
                let course = (y / 0.75).floor();
                let along = q.x + q.y + course * 0.9;
                let joint = (y / 0.75).fract() < 0.3 * voxel / 0.25 || (along / 1.6).rem_euclid(1.0) < 0.12 * voxel / 0.25;
                let lip = y + 0.5 > block.top;
                match () {
                    _ if block.stuff == Stuff::Tooth && top => Mat::Path,
                    _ if joint => Mat::RockDark,
                    _ if lip => Mat::Ochre,
                    _ if speck(0.55, salt + 5) > 0.93 => Mat::Earth,
                    _ => stratum(y, world).1,
                }
            }
            Stuff::Court => match () {
                _ if top && speck(0.45, salt + 17) > 0.8 => Mat::MossDark,
                _ if top && speck(0.9, salt + 19) > 0.78 => Mat::Path,
                _ if top => Mat::Moss,
                _ => stratum(y, world).1,
            },
            Stuff::Rock => match () {
                _ if top && speck(0.9, salt + 7) > 0.75 => Mat::MossDark,
                _ if speck(0.8, salt + 9) > 0.62 => Mat::RockDark,
                _ => stratum(y, world).1,
            },
            Stuff::Step => {
                if top { Mat::Path } else if speck(0.9, salt + 11) > 0.7 { Mat::RockDark } else { Mat::Rock }
            }
            Stuff::Wood => {
                if speck(2.0, salt + 13) > 0.72 { Mat::BarkDark } else { Mat::Bark }
            }
            Stuff::Banner => {
                if y - block.bottom < 0.4 + speck(3.0, salt + 15) * 0.6 { Mat::Ochre } else { Mat::CinnabarDark }
            }
            Stuff::Pole => Mat::BarkDark,
        }
    }
}

/// How uneven the ground under a place on its own mesa may be, in metres.
const RUGGED: f32 = 7.0;

/// Laid out once and kept: it costs a whole site, and several threads ask.
type Kept = HashMap<(i32, RegionId), Option<Arc<Great>>>;

fn kept() -> &'static Mutex<Kept> {
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT.get_or_init(Default::default)
}

impl Terrain {
    /// Notes what a site that was laid out for another reason found, so that nobody lays it again.
    pub(crate) fn keep_great(&self, id: RegionId, great: Option<Arc<Great>>) {
        let mut kept = kept().lock().expect("never poisoned");
        if kept.len() > 512 {
            kept.clear();
        }
        kept.insert((self.seed, id), great);
    }

    /// The great place of a region if it is known already: never waits.
    pub fn known_great(&self, id: RegionId) -> Option<Option<Arc<Great>>> {
        kept().lock().expect("never poisoned").get(&(self.seed, id)).cloned()
    }

    /// The great place of a region, if it has one.
    pub fn great(&self, id: RegionId) -> Option<Arc<Great>> {
        if id == HOME || id == self.first_tree() || self.character(id).and_then(GreatKind::of).is_none() {
            return None;
        }
        if let Some(known) = self.known_great(id) {
            return known;
        }
        let found = Site::new(*self, id).great;
        self.keep_great(id, found.clone());
        found
    }

    /// Whether a great place takes this ground, or close to it: nothing grows there.
    pub fn on_great(&self, p: Vec2, margin: f32) -> bool {
        let region = self.region(p);
        self.great(region).is_some_and(|great| great.covers(p, margin))
    }
}

/// Where a place may stand, and what of the region it must keep clear of.
struct Ground<'a> {
    site: &'a Site,
    walked: &'a Walked,
}

impl Ground<'_> {
    /// Lowest and highest ground under a footprint, if it will bear a place.
    fn bears(&self, great: &Great) -> Option<(f32, f32)> {
        let terrain = self.site.terrain;
        let heart = self.site.heart_tree.xz();
        if great.at.xz().distance(heart) < 55.0 || great.at.xz().distance(CENTRE) < 200.0 {
            return None;
        }
        let mut range = (f32::MAX, f32::MIN);
        let steps = ((great.core + 0.5) / 3.0).ceil().as_ivec2();
        // The corners and the middle first: most places are refused there.
        let quick = [vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0)];
        let all = (-steps.x..=steps.x).flat_map(|i| (-steps.y..=steps.y).map(move |j| vec2(i as f32 / steps.x as f32, j as f32 / steps.y as f32)));
        for share in quick.into_iter().chain(all) {
                let p = great.world(share * (great.core + 0.5));
                let shape = terrain.shape(p.x, p.y);
                if terrain.region(p) != self.site.id || shape.road < 2.5 || shape.river < 6.0 || shape.pool || shape.crag > 0.5 || shape.clouds > 0.4 || shape.height < WATER_LEVEL + 0.4 {
                    return None;
                }
                range = (range.0.min(shape.height), range.1.max(shape.height));
                if range.1 - range.0 > RUGGED {
                    return None;
                }
        }
        terrain.landmark(self.site.id).is_none_or(|sight| !great.covers(sight.at.xz(), 12.0)).then_some(range)
    }

    /// Whether what the region has leaves room for these blocks, and they can be walked to.
    fn free(&self, great: &Great) -> bool {
        let site = self.site;
        let points = site.chests.iter().map(|(at, _)| (at.xz(), 2.5))
            .chain(site.lairs.iter().map(|(_, at)| (at.xz(), 1.5)))
            .chain(site.sight.iter().map(|(at, _)| (at.xz(), 3.0)))
            .chain(site.wanted.iter().map(|at| (at.xz(), 3.0)))
            .chain([(site.spawn.xz(), 3.0), (site.rest.xz(), 3.0)]);
        if points.into_iter().any(|(p, room)| great.covers(p, room) && great.crowds(p, room)) {
            return false;
        }
        // A camp or a ring of gourds inside a fort would be two places at once.
        let finds = site.finds.iter().flat_map(|find| find.marks.iter().copied().chain([find.at]));
        if finds.into_iter().any(|at| great.covers(at.xz(), 4.0)) {
            return false;
        }
        let reached = |p: Vec3| (-1..=1).any(|x| (-1..=1).any(|z| self.walked.reaches(p.xz() + vec2(x as f32, z as f32) * 2.0)));
        let ways = [&great.way, &great.hidden];
        ways.into_iter().all(|way| {
            let mut points = way.clone();
            points.push(great.keep);
            way.first().is_some_and(|p| reached(*p)) && great.walks(&site.terrain, &points)
        })
    }
}

impl Site {
    /// Lays the great place of this region over what is there, and its enemies after the others.
    pub(crate) fn lay_great(&mut self, walked: &Walked) {
        let Some(kind) = self.terrain.character(self.id).and_then(GreatKind::of) else { return };
        let GreatKind::Fort = kind;
        let found = self.seek(walked);
        let Some(mut great) = found else { return };
        let first = self.lairs.len();
        let folk = self.terrain.character(self.id).map_or(&[Dweller::Scorpion][..], Character::folk);
        let mut rng = Rng::new(great.seed + 71);
        for (band, spots) in crate::fort::garrison(&great, &mut rng).into_iter().enumerate() {
            let from = self.lairs.len();
            for (i, q) in spots.into_iter().enumerate() {
                // Coal throwers hold the walls.
                let who = if band == 1 && i == 0 { Dweller::Whirl } else { folk[rng.index(folk.len())] };
                let p = great.world(q);
                let y = great.top_at(q).filter(|top| *top > self.terrain.surface(p.x, p.y)).unwrap_or_else(|| self.terrain.surface(p.x, p.y));
                self.lairs.push((who, vec3(p.x, y, p.y)));
            }
            self.bands.push(from..self.lairs.len());
        }
        great.garrison = first..self.lairs.len();
        self.great = Some(Arc::new(great));
    }

    /// A place for it, off the road and seen from it.
    fn seek(&self, walked: &Walked) -> Option<Great> {
        let (terrain, id) = (self.terrain, self.id);
        let ground = Ground { site: self, walked };
        let heart = self.heart_tree.xz();
        let seed = (hash(id.x, terrain.seed + 960, id.y) * 16_000_000.0) as u32 + 1;
        let mut rng = Rng::new(seed);
        let roads: Vec<Vec2> = terrain.along_roads(id, 6.0).into_iter().map(|(p, _)| p).collect();
        let nearest = |p: Vec2| roads.iter().copied().min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap_or(heart);
        for _ in 0..9000 {
            if roads.is_empty() {
                break;
            }
            let from = roads[rng.index(roads.len())];
            let middle = from + Vec2::from_angle(rng.angle()) * rng.range(20.0, 90.0);
            let facing = (nearest(middle) - middle).normalize_or(Vec2::Y);
            let mut great = crate::fort::plan(seed, middle, (-facing.x).atan2(-facing.y));
            let Some((low, high)) = ground.bears(&great) else { continue };
            crate::fort::raise(&terrain, &mut great, low, high);
            if ground.free(&great) {
                return Some(great);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    /// The first regions of this character from the start, for each of so many worlds.
    fn places(seeds: i32, each: usize) -> impl Iterator<Item = (Terrain, RegionId)> {
        (0..seeds).flat_map(move |seed| {
            let terrain = Terrain { seed };
            let near = (-4..=4).flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y)));
            let mut ids: Vec<RegionId> = near.filter(|id| *id != HOME && *id != terrain.first_tree() && GreatKind::of(terrain.character(*id).unwrap_or(Character::OldWood)).is_some()).collect();
            ids.sort_by_key(|id| (id.abs().max_element(), id.x, id.y));
            ids.truncate(each);
            ids.into_iter().map(move |id| (terrain, id))
        })
    }

    /// Walks in straight lines from point to point, as a body does: no step too high, nothing
    /// overhead and nothing in the way. Says where it was stopped.
    fn walk(world: &World, points: &[Vec3]) -> Result<f32, String> {
        let floor = |p: Vec2, feet: f32| [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().map(|way| world.floor(p.x + way.x * 0.25, p.y + way.y * 0.25, feet)).fold(f32::MIN, f32::max);
        let mut feet = floor(points[0].xz(), points[0].y);
        for (leg, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            let count = (a.distance(b) / 0.1).ceil() as i32;
            for i in 1..=count {
                let p = a.lerp(b, i as f32 / count as f32);
                let next = floor(p, feet);
                if next - feet > 0.55 || world.ceiling(p.x, p.y, next).is_some_and(|over| over < next + HEADROOM) {
                    return Err(format!("leg {leg}, at {p}: from {feet} to {next}"));
                }
                if world.blocked(p, 0.35) {
                    return Err(format!("leg {leg}, at {p}: something stands in the way"));
                }
                if next < feet - 1.0 {
                    return Err(format!("leg {leg}, at [{}, {}]: dropped from {feet} to {next}", p.x, p.y));
                }
                feet = next;
            }
        }
        Ok(feet)
    }

    /// Both ways lead from outside to the keeper, the hidden one without the court.
    #[test]
    fn the_keeper_is_reached_by_both_ways() {
        let mut seen = 0;
        for (terrain, id) in places(12, 2) {
            let Some(great) = terrain.great(id) else { continue };
            let mut world = World::new(terrain.seed);
            world.follow(&[great.at.xz(), terrain.heart(id)]);
            for (name, way) in [("way", &great.way), ("hidden", &great.hidden)] {
                let mut points = way.clone();
                points.push(great.keep);
                let top = walk(&world, &points).unwrap_or_else(|why| panic!("seed {}, {id}, {name}: {why} (local {:?}, base {}, way {:?})", terrain.seed, why.split_once('[').and_then(|(_, at)| at.split_once(']')).map(|(at, _)| { let (x, z) = at.split_once(", ").expect("two"); great.local(vec2(x.parse().expect("x"), z.parse().expect("z"))) }), great.at.y, points.iter().map(|p| (great.local(p.xz()), p.y)).collect::<Vec<_>>()));
                assert!((top - great.keep.y).abs() < 0.1, "seed {}, {id}, {name}: ends at {top}, the keep is at {}", terrain.seed, great.keep.y);
            }
            seen += 1;
        }
        assert!(seen > 10, "only {seen}");
    }

    #[test]
    fn two_forts_differ_and_each_is_in_its_place() {
        let (mut all, mut placed, mut shapes) = (0, 0, std::collections::HashSet::new());
        for (terrain, id) in places(100, 1) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            placed += 1;
            shapes.insert((great.half.x as i32, great.half.y as i32, great.garrison.len(), great.way.len(), (great.local(great.keep.xz()).x > 0.0), great.blocks.len()));
            let site = Site::new(terrain, id);
            assert_eq!(terrain.region(great.at.xz()), id, "seed {}", terrain.seed);
            for q in [vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
                let p = great.world(q * great.core);
                let shape = terrain.shape(p.x, p.y);
                assert!(shape.road > 1.0 && shape.height > WATER_LEVEL, "seed {}, {id}: a road or water at {p}", terrain.seed);
            }
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the fort stands on what was there at {at}", terrain.seed);
            }
            assert!(great.garrison.len() >= 6 && great.garrison.end == site.lairs.len(), "seed {}, {id}", terrain.seed);
        }
        assert!(placed * 100 >= all * 75, "only {placed} of {all} have a fort");
        assert!(shapes.len() > placed / 3, "{} shapes for {placed} forts", shapes.len());
        println!("{placed} of {all} mesa regions have a fort, {} shapes", shapes.len());
    }
}
