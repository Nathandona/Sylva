//! The sunken temple of the land of lakes: a garden of stone on a plinth, with two roofless halls
//! half under water. The water of each hall stands low or high, lily pads float on it, and a
//! stone wheel turns one into the other. What the pads do is a rule of the game (`sylva_sim`); this
//! module says where everything is.
//!
//! In its frame `u` runs across and `v` from the way in to the back. Every height is over the bed
//! of the halls. The first hall teaches the wheel. In the second the prize is on a balcony behind a
//! wall whose round gate is under water when the water is high.

use crate::noise::hash;
use crate::places::{Block, Great, GreatKind, Stuff};
use crate::terrain::Terrain;
use glam::{Vec2, Vec3, vec2, vec3};

/// The two levels of the water, and how far over it a pad is stood on.
pub const LOW: f32 = 1.0;
pub const HIGH: f32 = 3.5;
pub const PAD: f32 = 0.25;
/// The floor one comes in on is as high as a pad on high water, and the stone walks as low as one
/// on low water.
pub const UPPER: f32 = HIGH + PAD;
pub const WALKS: f32 = LOW + PAD;
/// Side of the square of water a pad takes.
pub const CELL: f32 = 4.0;
/// The walls are low enough for the eye to pass over them, and high enough not to be jumped. The
/// round gate at the way in is tall and its keystone has fallen, so that the eye passes through it,
/// and the door between the halls has no arch for the same reason.
const WALL: f32 = UPPER + 2.25;
const FRAME: f32 = UPPER + 3.25;
const GATE: f32 = UPPER + 5.0;

/// One hall: its water, where a pad can lie, and what turns the water. Another hall is only another
/// of these.
#[derive(Clone, Debug)]
pub struct Hall {
    /// The water, between two corners.
    pub min: Vec2,
    pub max: Vec2,
    /// The middle of each square a pad can lie on.
    pub cells: Vec<Vec2>,
    /// Squares a blow moves a pad between, both ways. The flag: through a gate that high water
    /// covers.
    pub links: Vec<(u8, u8, bool)>,
    /// Where the pad lies at the start.
    pub start: u8,
    /// The posts of its wheels.
    pub wheels: Vec<Vec2>,
    /// The floor to be reached, between two corners.
    pub goal: (Vec2, Vec2),
}

/// The ground the temple takes, without its blocks yet. It is turned by quarters, so that the
/// squares of its water stay square to the world.
pub(crate) fn plan(seed: u32, middle: Vec2, yaw: f32) -> Great {
    let quarter = std::f32::consts::FRAC_PI_2;
    Great {
        kind: GreatKind::Temple,
        at: vec3(middle.x, 0.0, middle.y),
        yaw: (yaw / quarter).round() * quarter,
        // Known once it is raised.
        half: vec2(13.0, 17.0),
        core: vec2(13.0, 16.0),
        low: 0.0,
        seed,
        blocks: Vec::new(),
        way: Vec::new(),
        hidden: Vec::new(),
        keep: Vec3::ZERO,
        garrison: 0..0,
        halls: Vec::new(),
    }
}

/// The side the hidden way lies on: a temple or its mirror.
fn side(seed: u32) -> f32 {
    if hash(seed as i32, 7, 5) < 0.5 { -1.0 } else { 1.0 }
}

struct Builder<'a> {
    great: &'a mut Great,
    base: f32,
    foot: f32,
    s: f32,
}

impl Builder<'_> {
    /// A box between two corners, from `bottom` to `top` over the bed. `u` is mirrored by the side.
    fn block(&mut self, stuff: Stuff, u: (f32, f32), v: (f32, f32), bottom: f32, top: f32) {
        let (a, b) = (vec2(self.s * u.0, v.0), vec2(self.s * u.1, v.1));
        self.great.blocks.push(Block { min: a.min(b), max: a.max(b), bottom: self.base + bottom, top: self.base + top, round: false, stuff });
    }

    /// The same from under the ground.
    fn stands(&mut self, stuff: Stuff, u: (f32, f32), v: (f32, f32), top: f32) {
        self.block(stuff, u, v, self.foot - self.base, top);
    }

    fn round(&mut self, stuff: Stuff, at: (f32, f32), radius: f32, bottom: f32, top: f32) {
        let middle = vec2(self.s * at.0, at.1);
        self.great.blocks.push(Block { min: middle - radius, max: middle + radius, bottom: self.base + bottom, top: self.base + top, round: true, stuff });
    }

    /// A round opening in a wall that runs across: stone above it, stepped into an arch. A broken
    /// one has lost its keystone.
    fn moon(&mut self, middle: f32, v: (f32, f32), half: f32, crown: f32, top: f32, broken: bool) {
        for (from, to, drop) in [(0.0, 0.5, 0.0), (0.5, 0.75, 0.25), (0.75, 0.9, 0.5), (0.9, 1.0, 1.0)].into_iter().skip(usize::from(broken)) {
            for way in [-1.0, 1.0] {
                self.block(Stuff::Arch, (middle + way * from * half, middle + way * to * half), v, crown - drop, top);
            }
        }
    }

    fn ground(&self, terrain: &Terrain, u: f32, v: f32) -> f32 {
        let p = self.great.world(vec2(self.s * u, v));
        terrain.surface(p.x, p.y)
    }

    fn point(&self, u: f32, v: f32, y: f32) -> Vec3 {
        let p = self.great.world(vec2(self.s * u, v));
        vec3(p.x, y, p.y)
    }

    /// Steps of half a metre from `UPPER` down to the ground, going out from a wall. Returns how far
    /// they reach.
    fn descent(&mut self, terrain: &Terrain, from: f32, across: (f32, f32), along_u: bool, way: f32) -> f32 {
        let mut at = from;
        for i in 0..24 {
            let top = UPPER - 0.5 * (i + 1) as f32;
            let middle = (across.0 + across.1) / 2.0;
            let here = |k: f32| {
                let (u, v) = if along_u { (at + way * 0.5, k) } else { (k, at + way * 0.5) };
                self.ground(terrain, u, v)
            };
            let low = here(across.0).min(here(middle)).min(here(across.1));
            // One step under the ground, so that the foot of the stair never hangs.
            if self.base + top + 0.5 <= low {
                break;
            }
            let reach = (at, at + way);
            let (u, v) = if along_u { (reach, across) } else { (across, reach) };
            self.stands(Stuff::Step, u, v, top);
            at += way;
        }
        at
    }
}

/// Puts up the blocks, over ground that runs from `low` to `high`.
pub(crate) fn raise(terrain: &Terrain, great: &mut Great, low: f32, high: f32) {
    let s = side(great.seed);
    // The bed of the halls lies at the highest ground: nothing is dug.
    let base = (high * 2.0).ceil() / 2.0;
    great.at.y = base;
    great.low = (low * 2.0).floor() / 2.0;
    let mut it = Builder { foot: great.low - 1.5, great, base, s };

    it.stands(Stuff::Court, (-13.0, 13.0), (-15.5, 14.0), 0.0);
    // The long walls of the halls, with a door to each terrace and the crack of the hidden way.
    for way in [-1.0, 1.0] {
        let u = (way * 6.0, way * 7.5);
        let gaps: &[(f32, f32)] = if way > 0.0 { &[(-13.5, -11.75), (-3.0, -1.5)] } else { &[(-13.5, -11.75)] };
        let mut from = -15.5;
        for gap in gaps {
            it.stands(Stuff::Garden, u, (from, gap.0), WALL);
            it.stands(Stuff::Garden, u, *gap, UPPER);
            from = gap.1;
        }
        it.stands(Stuff::Garden, u, (from, 14.0), WALL);
        // The terraces: a garden on each side, as high as the way in.
        it.stands(Stuff::Terrace, (way * 7.5, way * 13.0), (-15.5, 14.0), UPPER);
        for v in [-15.0, -7.0, 1.0, 13.0] {
            it.block(Stuff::Garden, (way * 12.25, way * 13.0), (v - 0.5, v + 0.5), UPPER, UPPER + 0.75);
        }
    }

    // The front wall and its round gate.
    it.stands(Stuff::Garden, (-6.0, -2.25), (-15.5, -14.0), WALL);
    it.stands(Stuff::Garden, (2.25, 6.0), (-15.5, -14.0), WALL);
    it.stands(Stuff::Garden, (-2.25, 2.25), (-15.5, -14.0), UPPER);
    for way in [-1.0, 1.0] {
        it.stands(Stuff::Garden, (way * 2.25, way * 3.25), (-15.5, -14.0), GATE + 0.5);
    }
    it.moon(0.0, (-15.5, -14.0), 2.25, GATE, GATE + 0.5, true);

    // Each hall: a floor to come in on, with steps down its left side to the stone at the water.
    for (from, edge) in [(-14.0, -11.0), (-4.0, -1.0)] {
        it.stands(Stuff::Garden, (-4.0, 6.0), (from, edge), UPPER);
        it.stands(Stuff::Garden, (-6.0, -4.0), (from, edge - 2.5), UPPER);
        for i in 0..5 {
            let v = edge - 2.5 + i as f32 * 0.5;
            it.stands(Stuff::Step, (-6.0, -4.0), (v, v + 0.5), UPPER - 0.5 * (i + 1) as f32);
        }
        it.stands(Stuff::Walk, (-6.0, 6.0), (edge, edge + 1.5), WALKS);
    }

    // Between the halls: the sill of the door, and the door.
    it.stands(Stuff::Garden, (-6.0, -1.75), (-5.5, -4.0), WALL);
    it.stands(Stuff::Garden, (1.75, 6.0), (-5.5, -4.0), WALL);
    it.stands(Stuff::Garden, (-1.75, 1.75), (-5.5, -4.0), UPPER);
    for way in [-1.0, 1.0] {
        it.stands(Stuff::Garden, (way * 1.75, way * 2.75), (-5.5, -4.0), FRAME);
    }

    // The second hall: a stone walk along each side, and the wall across its water with the round
    // gate on the far side of the middle from the steps.
    for way in [-1.0, 1.0] {
        it.stands(Stuff::Walk, (way * 4.0, way * 6.0), (0.5, 9.5), WALKS);
        // The door of the walk through the wall.
        it.stands(Stuff::Garden, (way * 5.75, way * 6.0), (4.5, 5.5), WALL);
        it.block(Stuff::Arch, (way * 4.25, way * 5.75), (4.5, 5.5), WALKS + 2.0, WALL);
    }
    it.stands(Stuff::Garden, (-4.25, 0.0), (4.5, 5.5), WALL);
    it.stands(Stuff::Garden, (4.0, 4.25), (4.5, 5.5), WALL);
    it.moon(2.0, (4.5, 5.5), 2.0, WALKS + 2.25, WALL, false);

    // The balcony, which juts over the water with nothing under it to climb, and the back wall.
    it.block(Stuff::Balcony, (-6.0, 6.0), (9.5, 12.5), UPPER - 0.5, UPPER);
    it.stands(Stuff::Garden, (-6.0, 6.0), (12.5, 14.0), WALL);

    // The wheels.
    let posts = [vec2(1.5, -9.9), vec2(0.0, 0.1), vec2(0.0, 9.9)];
    for post in posts {
        it.round(Stuff::Post, (post.x, post.y), 0.35, 0.0, UPPER + 0.75);
    }

    // The garden: stone lanterns, and small round trees on the terraces.
    for u in [-3.5, 3.5] {
        let v = -16.75;
        let foot = it.ground(terrain, u, v) - base;
        it.block(Stuff::Garden, (u - 0.4, u + 0.4), (v - 0.4, v + 0.4), foot - 1.0, foot + 1.75);
        it.block(Stuff::Lamp, (u - 0.3, u + 0.3), (v - 0.3, v + 0.3), foot + 1.75, foot + 2.25);
        it.block(Stuff::Garden, (u - 0.6, u + 0.6), (v - 0.6, v + 0.6), foot + 2.25, foot + 2.5);
    }
    for (u, v) in [(-12.5, -11.0), (-12.5, 5.0), (12.5, -11.0), (12.5, 9.0)] {
        it.block(Stuff::Garden, (u - 0.35, u + 0.35), (v - 0.35, v + 0.35), UPPER, UPPER + 1.25);
        it.block(Stuff::Lamp, (u - 0.25, u + 0.25), (v - 0.25, v + 0.25), UPPER + 1.25, UPPER + 1.75);
        it.block(Stuff::Garden, (u - 0.5, u + 0.5), (v - 0.5, v + 0.5), UPPER + 1.75, UPPER + 2.0);
    }
    let trees = [(-10.25, -13.0), (-10.0, -2.0), (-10.5, 10.0), (10.5, -8.0), (10.0, 3.5), (10.25, 12.0)];
    for (i, (u, v)) in trees.into_iter().enumerate() {
        let tall = 2.5 + hash(it.great.seed as i32, i as i32, 11) * 1.5;
        it.round(Stuff::Garden, (u, v), 1.5, UPPER, UPPER + 0.5);
        it.block(Stuff::Wood, (u - 0.25, u + 0.25), (v - 0.25, v + 0.25), UPPER + 0.5, UPPER + tall);
        it.round(Stuff::Leaf, (u, v), 2.0, UPPER + tall, UPPER + tall + 0.75);
        it.round(Stuff::Leaf, (u + 0.5, v - 0.25), 1.4, UPPER + tall + 0.75, UPPER + tall + 1.5);
        it.round(Stuff::Leaf, (u - 0.25, v + 0.25), 0.7, UPPER + tall + 1.5, UPPER + tall + 2.0);
    }

    // Up to the gate, and up the side to the crack. How long the stairs are depends on the ground,
    // and so does the room the temple takes.
    let front = it.descent(terrain, -15.5, (-2.25, 2.25), false, -1.0);
    let flank = it.descent(terrain, 13.0, (-3.25, -1.25), true, 1.0);
    it.great.half = it.great.blocks.iter().fold(vec2(13.0, 17.0), |half, block| half.max(block.min.abs()).max(block.max.abs()));

    let spot = |it: &Builder, u: f32, v: f32| {
        let y = it.ground(terrain, u, v);
        it.point(u, v, y)
    };
    let upper = base + UPPER;
    let way = vec![spot(&it, 0.0, front - 1.5), it.point(0.0, -14.75, upper), it.point(0.0, -12.5, upper)];
    let hidden = vec![spot(&it, flank + 1.5, -2.25), it.point(12.0, -2.25, upper), it.point(6.75, -2.25, upper), it.point(2.0, -2.25, upper)];
    let keep = it.point(0.0, 11.0, upper);

    // The squares of the water are mirrored with the rest.
    let at = |u: f32, v: f32| vec2(s * u, v);
    let rect = |u: (f32, f32), v: (f32, f32)| (at(u.0, v.0).min(at(u.1, v.1)), at(u.0, v.0).max(at(u.1, v.1)));
    let (min, max) = rect((-6.0, 6.0), (-13.5, -5.5));
    let first = Hall {
        min,
        max,
        cells: vec![at(-4.0, -7.5), at(0.0, -7.5), at(4.0, -7.5)],
        links: vec![(0, 1, false), (1, 2, false)],
        start: 1,
        wheels: vec![at(posts[0].x, posts[0].y)],
        goal: rect((-4.0, 6.0), (-4.0, -1.0)),
    };
    let (min, max) = rect((-6.0, 6.0), (-3.5, 12.5));
    let second = Hall {
        min,
        max,
        cells: vec![at(-2.0, 2.5), at(2.0, 2.5), at(-2.0, 7.5), at(2.0, 7.5)],
        links: vec![(0, 1, false), (2, 3, false), (1, 3, true)],
        start: 0,
        wheels: vec![at(posts[1].x, posts[1].y), at(posts[2].x, posts[2].y)],
        goal: rect((-6.0, 6.0), (9.6, 12.5)),
    };
    (it.great.way, it.great.hidden, it.great.keep) = (way, hidden, keep);
    it.great.halls = vec![first, second];
}

/// Where the enemies of the temple stand, few and all outside: before the gate and on a terrace.
pub(crate) fn garrison(great: &Great) -> [Vec<Vec2>; 2] {
    let s = side(great.seed);
    [vec![vec2(-s * 4.0, -19.5), vec2(s * 4.5, -20.0)], vec![vec2(-s * 10.0, -6.0), vec2(-s * 10.0, 7.0)]]
}
