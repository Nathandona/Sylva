//! What the great places are built with. A place says where things stand across it (`u`) and from
//! the way in to the back (`v`), with heights over its own ground (`Great::at`); the builder puts
//! them into the frame of the place, mirrored across if the place asks for it.
//!
//! Blocks are laid one over the other: the last one over a spot gives it its colour.

use crate::noise::hash;
use crate::places::{Block, Great, Stuff};
use crate::terrain::Terrain;
use glam::{Vec2, Vec3, vec2, vec3};

/// Snapped to the voxels a place is drawn with.
pub(crate) fn snap(v: f32) -> f32 {
    (v * 4.0).round() / 4.0
}

pub(crate) struct Builder<'a> {
    terrain: &'a Terrain,
    pub great: &'a mut Great,
    /// The height everything is measured from, and how far down a wall goes, both of the world.
    base: f32,
    foot: f32,
    /// 1, or -1 for the mirror of the plan.
    side: f32,
}

impl<'a> Builder<'a> {
    pub fn new(terrain: &'a Terrain, great: &'a mut Great, side: f32) -> Self {
        let (base, foot) = (great.at.y, great.low - 1.5);
        Self { terrain, great, base, foot, side }
    }

    fn across(&self, u: f32, v: f32) -> Vec2 {
        vec2(self.side * u, v)
    }

    fn put(&mut self, stuff: Stuff, a: Vec2, b: Vec2, bottom: f32, top: f32, round: bool) {
        self.great.blocks.push(Block { min: a.min(b), max: a.max(b), bottom, top, round, stuff });
    }

    /// A box between two corners, from `bottom` to `top`.
    pub fn block(&mut self, stuff: Stuff, u: (f32, f32), v: (f32, f32), bottom: f32, top: f32) {
        self.put(stuff, self.across(u.0, v.0), self.across(u.1, v.1), self.base + bottom, self.base + top, false);
    }

    /// The same from under the ground: a wall, a floor, a step.
    pub fn stands(&mut self, stuff: Stuff, u: (f32, f32), v: (f32, f32), top: f32) {
        self.put(stuff, self.across(u.0, v.0), self.across(u.1, v.1), self.foot, self.base + top, false);
    }

    /// An upright round.
    pub fn round(&mut self, stuff: Stuff, at: (f32, f32), radius: f32, bottom: f32, top: f32) {
        let middle = self.across(at.0, at.1);
        self.put(stuff, middle - radius, middle + radius, self.base + bottom, self.base + top, true);
    }

    /// The same from under the ground: a tower, a fallen rock.
    pub fn rock(&mut self, stuff: Stuff, at: (f32, f32), radius: f32, top: f32) {
        let middle = self.across(at.0, at.1);
        self.put(stuff, middle - radius, middle + radius, self.foot, self.base + top, true);
    }

    /// The height of the world at a point, under all that is built.
    fn surface(&self, q: Vec2) -> f32 {
        let p = self.great.world(q);
        self.terrain.surface(p.x, p.y)
    }

    /// The same, or the top of the mound the place stands on.
    fn footing(&self, q: Vec2) -> f32 {
        let court = self.great.blocks.iter().find(|block| block.stuff == Stuff::Court && block.holds(q));
        court.map_or(f32::MIN, |block| block.top).max(self.surface(q))
    }

    /// How high the ground is at a point.
    pub fn ground(&self, u: f32, v: f32) -> f32 {
        self.surface(self.across(u, v)) - self.base
    }

    /// How high one stands there before the walls: on the mound, or the ground.
    pub fn floor(&self, u: f32, v: f32) -> f32 {
        self.footing(self.across(u, v)) - self.base
    }

    fn world(&self, q: Vec2, y: f32) -> Vec3 {
        let p = self.great.world(q);
        vec3(p.x, y, p.y)
    }

    /// A point of the world, at this height over the base: what a way is made of.
    pub fn point(&self, u: f32, v: f32, y: f32) -> Vec3 {
        self.world(self.across(u, v), self.base + y)
    }

    /// A point of the world on the mound or the ground.
    pub fn stand(&self, u: f32, v: f32) -> Vec3 {
        let q = self.across(u, v);
        self.world(q, self.footing(q))
    }

    /// A point of the world on the ground itself, outside the place.
    pub fn outside(&self, u: f32, v: f32) -> Vec3 {
        let q = self.across(u, v);
        self.world(q, self.surface(q))
    }

    /// A wall that runs `long`, across the place or (`along_u` false) towards its back, `thick`
    /// the other way, with a door at each gap. A `sill` is the floor left under each door.
    #[allow(clippy::too_many_arguments)]
    pub fn wall(&mut self, stuff: Stuff, along_u: bool, thick: (f32, f32), long: (f32, f32), doors: &[(f32, f32)], sill: Option<f32>, top: f32) {
        let mut put = |run: (f32, f32), top: f32| {
            let (u, v) = if along_u { (run, thick) } else { (thick, run) };
            self.stands(stuff, u, v, top);
        };
        let mut from = long.0;
        for door in doors {
            put((from, door.0), top);
            if let Some(sill) = sill {
                put(*door, sill);
            }
            from = door.1;
        }
        put((from, long.1), top);
    }

    /// A stair up: steps of half a metre of height, each `run` long towards the back (or towards
    /// the way in, if `run` is negative), from `floor` to `top`. Says how many there are.
    pub fn flight(&mut self, u: (f32, f32), from: f32, run: f32, floor: f32, top: f32) -> i32 {
        let steps = ((top - floor) * 2.0).ceil() as i32;
        for i in 0..steps {
            let v = from + run * i as f32;
            self.stands(Stuff::Step, u, (v, v + run), (floor + 0.5 * (i + 1) as f32).min(top));
        }
        steps
    }

    /// Steps of half a metre from `level` down to the ground, one metre each, going out from
    /// `from` towards `way` (1 or -1): towards the back, or (`along_u`) across. `across` is how
    /// wide they are. Returns how far they reach.
    pub fn descent(&mut self, level: f32, from: f32, across: (f32, f32), along_u: bool, way: f32) -> f32 {
        let mut at = from;
        for i in 0..24 {
            let top = level - 0.5 * (i + 1) as f32;
            let middle = (across.0 + across.1) / 2.0;
            let here = |k: f32| {
                let (u, v) = if along_u { (at + way * 0.5, k) } else { (k, at + way * 0.5) };
                self.ground(u, v)
            };
            let low = here(across.0).min(here(middle)).min(here(across.1));
            // One step under the ground, so that the foot of the stair never hangs.
            if top + 0.5 <= low {
                break;
            }
            let reach = (at, at + way);
            let (u, v) = if along_u { (reach, across) } else { (across, reach) };
            self.stands(Stuff::Step, u, v, top);
            at += way;
        }
        at
    }

    /// A round opening in a wall that runs across: stone above it, stepped into an arch. A broken
    /// one has lost its keystone.
    pub fn arch(&mut self, middle: f32, v: (f32, f32), half: f32, crown: f32, top: f32, broken: bool) {
        for (from, to, drop) in [(0.0, 0.5, 0.0), (0.5, 0.75, 0.25), (0.75, 0.9, 0.5), (0.9, 1.0, 1.0)].into_iter().skip(usize::from(broken)) {
            for way in [-1.0, 1.0] {
                self.block(Stuff::Arch, (middle + way * from * half, middle + way * to * half), v, crown - drop, top);
            }
        }
    }

    /// An old pillar on its base, `tall` over `foot`. One that still stands `whole` has a capital.
    pub fn pillar(&mut self, (u, v): (f32, f32), foot: f32, tall: f32, whole: f32) {
        self.round(Stuff::Garden, (u, v), 0.8, foot, foot + 0.25);
        self.round(Stuff::Pillar, (u, v), 0.55, foot, foot + tall);
        if tall >= whole {
            self.block(Stuff::Garden, (u - 0.75, u + 0.75), (v - 0.75, v + 0.75), foot + tall, foot + tall + 0.35);
        }
    }

    /// Creepers that hang from the head of a face, `u` or `v` thin, of lengths the seed gives.
    pub fn creepers(&mut self, along_u: bool, face: (f32, f32), from: f32, to: f32, top: f32, salt: i32) {
        let mut at = from;
        for i in 0.. {
            at += 1.0 + hash(salt, i, 41) * 3.0;
            if at + 0.75 > to {
                break;
            }
            for k in 0..3 {
                let long = 0.5 + hash(salt, i * 3 + k, 43) * 1.75;
                let strip = (at + k as f32 * 0.25, at + (k + 1) as f32 * 0.25);
                let (u, v) = if along_u { (strip, face) } else { (face, strip) };
                self.block(Stuff::Leaf, u, v, top - long, top + 0.25);
            }
        }
    }

    /// A small round tree in a stone tub, its crown `tall` over `foot`.
    pub fn tree(&mut self, (u, v): (f32, f32), foot: f32, tall: f32) {
        self.round(Stuff::Garden, (u, v), 1.5, foot, foot + 0.5);
        self.block(Stuff::Wood, (u - 0.25, u + 0.25), (v - 0.25, v + 0.25), foot + 0.5, foot + tall);
        self.round(Stuff::Leaf, (u, v), 2.0, foot + tall, foot + tall + 0.75);
        self.round(Stuff::Leaf, (u + 0.5, v - 0.25), 1.4, foot + tall + 0.75, foot + tall + 1.5);
        self.round(Stuff::Leaf, (u - 0.25, v + 0.25), 0.7, foot + tall + 1.5, foot + tall + 2.0);
    }

    /// A stone lantern lit at `high` over `foot`: a post sunk under it, the light and a cap, each
    /// with its half width.
    pub fn lantern(&mut self, (u, v): (f32, f32), foot: f32, sunk: f32, high: f32, [post, light, cap]: [f32; 3]) {
        let mut piece = |stuff, half: f32, from: f32, to: f32| self.block(stuff, (u - half, u + half), (v - half, v + half), from, to);
        piece(Stuff::Garden, post, foot - sunk, foot + high);
        piece(Stuff::Lamp, light, foot + high, foot + (high + 0.5));
        piece(Stuff::Garden, cap, foot + (high + 0.5), foot + (high + 0.75));
    }

    /// Where the teeth of a broken parapet start between two ends.
    pub fn teeth(from: f32, to: f32) -> impl Iterator<Item = f32> {
        (0..((to - from) / 2.75) as i32).map(move |i| from + 0.75 + i as f32 * 2.75)
    }
}
