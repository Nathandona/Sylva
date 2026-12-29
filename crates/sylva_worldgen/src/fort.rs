//! The fort of the red mesas: a walled court on the ground, a wall walk above it, and a keep at
//! the back that stands higher still, under a beacon. One goes in by the gate and climbs round,
//! or finds the crack behind the fort that leads straight up into the keep.
//!
//! In its frame `u` runs across and `v` from the gate to the back. Its side `s` says which of the
//! two sides has the stair of the court, and the other the stair of the keep.

use crate::noise::{Rng, hash};
use crate::places::{Block, Great, GreatKind, Stuff};
use crate::terrain::Terrain;
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};

/// Heights of the wall walk and of the keep over the highest ground, and how thick the walls are.
pub const WALK: f32 = 3.5;
pub const KEEP: f32 = 7.0;
const WALL: f32 = 3.0;
/// The keep: half its width, and how far in front of the back wall it reaches.
const WIDE: f32 = 6.5;
const DEEP: f32 = 10.0;

struct Plan {
    /// Half the width and depth of the walls.
    w: f32,
    d: f32,
    s: f32,
    /// Where the gate is, across.
    gate: f32,
}

fn measures(seed: u32) -> Plan {
    let dice = |salt: i32| hash(seed as i32, salt, 3);
    Plan {
        w: 12.0 + (dice(1) * 3.0).floor(),
        d: 12.0 + (dice(2) * 3.0).floor(),
        s: if dice(3) < 0.5 { -1.0 } else { 1.0 },
        gate: (dice(4) * 5.0).floor() - 2.0,
    }
}

/// The ground the fort takes, without its blocks yet.
pub(crate) fn plan(seed: u32, middle: Vec2, yaw: f32) -> Great {
    let size = measures(seed);
    Great {
        kind: GreatKind::Fort,
        at: vec3(middle.x, 0.0, middle.y),
        yaw,
        half: vec2(size.w + 3.5, size.d + 15.0),
        core: vec2(size.w + 3.5, size.d + 4.0),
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

struct Builder<'a> {
    terrain: &'a Terrain,
    great: &'a mut Great,
    foot: f32,
}

impl Builder<'_> {
    fn ground(&self, q: Vec2) -> f32 {
        let p = self.great.world(q);
        self.terrain.surface(p.x, p.y)
    }

    /// What one stands on inside: the mesa, or the ground.
    fn floor(&self, q: Vec2) -> f32 {
        let court = self.great.blocks.iter().find(|block| block.stuff == Stuff::Court && block.holds(q));
        court.map_or(f32::MIN, |block| block.top).max(self.ground(q))
    }

    /// A box from the ground up to `top`.
    fn stands(&mut self, stuff: Stuff, min: (f32, f32), max: (f32, f32), top: f32) {
        self.block(stuff, min, max, self.foot, top);
    }

    fn block(&mut self, stuff: Stuff, a: (f32, f32), b: (f32, f32), bottom: f32, top: f32) {
        let (a, b) = (vec2(a.0, a.1), vec2(b.0, b.1));
        self.great.blocks.push(Block { min: a.min(b), max: a.max(b), bottom, top, round: false, stuff });
    }

    fn round(&mut self, stuff: Stuff, middle: Vec2, radius: f32, top: f32) {
        self.great.blocks.push(Block { min: middle - radius, max: middle + radius, bottom: self.foot, top, round: true, stuff });
    }
}

/// Snapped to the voxels it is drawn with.
fn snap(v: f32) -> f32 {
    (v * 4.0).round() / 4.0
}

/// Puts up the blocks, over ground that runs from `low` to `high`.
pub(crate) fn raise(terrain: &Terrain, great: &mut Great, low: f32, high: f32) {
    let Plan { w, d, s, gate } = measures(great.seed);
    // It stands on a mesa of its own, as high as the highest ground under it.
    let base = (high * 2.0).ceil() / 2.0;
    great.at.y = base;
    great.low = (low * 2.0).floor() / 2.0;
    let mut rng = Rng::new(great.seed + 17);
    let (walk, keep) = (base + WALK, base + KEEP);
    let mut it = Builder { terrain, foot: great.low - 1.5, great };
    // The slot of the hidden way, and the middle of its width.
    let slot = s * 4.5;
    let inner = w - WALL;

    it.stands(Stuff::Court, (-w, -d), (w, d), base);
    // Up to the gate, and up to the crack behind.
    for (middle, wide, out) in [(gate, 2.5, -1.0), (slot, 1.25, 1.0)] {
        for i in 0..24 {
            let (from, top) = (d + i as f32, base - 0.5 * (i + 1) as f32);
            let low = it.ground(vec2(middle - wide, out * (from + 0.5))).min(it.ground(vec2(middle + wide, out * (from + 0.5)))).min(it.ground(vec2(middle, out * (from + 0.5))));
            // One step under the ground, so that the foot of the stair never hangs.
            if top + 0.5 <= low {
                break;
            }
            it.stands(Stuff::Step, (middle - wide, out * from), (middle + wide, out * (from + 1.0)), top);
        }
    }

    // Rock that fell along the foot of the walls, outside.
    for i in 0..(2.0 * (w + d) / 2.6) as i32 {
        let along = -1.0 + 2.0 * (i as f32 + rng.unit() * 0.5) / (2.0 * (w + d) / 2.6).floor();
        let (side, at) = (rng.index(4), rng.range(-0.3, 0.6));
        let q = match side {
            0 => vec2(along * w, -d - at),
            1 => vec2(along * w, d + at),
            2 => vec2(-w - at, along * d),
            _ => vec2(w + at, along * d),
        };
        // Never before a way in.
        if side == 0 && (q.x - gate).abs() < 7.0 || side == 1 && (q.x - slot).abs() < 8.0 {
            continue;
        }
        let top = it.ground(q) + rng.range(0.75, 2.25);
        it.round(Stuff::Rock, q, snap(rng.range(1.0, 2.25)), snap(top));
    }

    // The walls. The front one is open at the gate, the back one at the crack.
    it.stands(Stuff::Wall, (-w, -d), (-inner, d), walk);
    it.stands(Stuff::Wall, (inner, -d), (w, d), walk);
    for (a, b) in [(-inner, gate - 2.5), (gate + 2.5, inner)] {
        it.stands(Stuff::Wall, (a, -d), (b, -d + WALL), walk);
    }
    for (a, b) in [(-inner, slot - 1.25), (slot + 1.25, inner)] {
        it.stands(Stuff::Wall, (a, d - WALL), (b, d), walk);
    }
    it.block(Stuff::Wall, (gate - 2.5, -d), (gate + 2.5, -d + WALL), base + 3.0, walk + 0.5);
    it.block(Stuff::Wood, (gate - 2.75, -d - 0.25), (gate + 2.75, -d + 0.25), base + 2.75, base + 3.25);
    it.block(Stuff::Wood, (gate - 2.75, -d + WALL - 0.25), (gate + 2.75, -d + WALL + 0.25), base + 2.75, base + 3.25);
    it.block(Stuff::Wall, (slot - 1.25, d - WALL), (slot + 1.25, d), base + 2.75, walk);

    // The keep, cut by the crack: stairs from the ground straight to its top.
    it.stands(Stuff::Wall, (-WIDE, d - WALL - DEEP), (slot - 1.25, d - WALL), keep);
    it.stands(Stuff::Wall, (slot + 1.25, d - WALL - DEEP), (WIDE, d - WALL), keep);
    let floor = it.floor(vec2(slot, d - WALL));
    let steps = ((keep - floor) * 2.0).ceil() as i32;
    for i in 0..steps {
        let v = d - WALL - 0.5 * i as f32;
        it.stands(Stuff::Step, (slot - 1.25, v - 0.5), (slot + 1.25, v), (floor + 0.5 * (i + 1) as f32).min(keep));
    }
    let top = d - WALL - 0.5 * steps as f32;
    it.stands(Stuff::Wall, (slot - 1.25, d - WALL - DEEP), (slot + 1.25, top), keep);

    // The stair of the court, up the inner face of one side wall.
    let start = -d + 6.0;
    let floor = it.floor(vec2(s * (inner - 1.0), start));
    let steps = ((walk - floor) * 2.0).ceil() as i32;
    for i in 0..steps {
        let v = start + i as f32;
        it.stands(Stuff::Step, (s * (inner - 2.25), v), (s * inner, v + 1.0), (floor + 0.5 * (i + 1) as f32).min(walk));
    }
    it.stands(Stuff::Step, (s * (inner - 2.25), start + steps as f32), (s * inner, start + steps as f32 + 2.0), walk);

    // And that of the keep: it leaves the far wall walk and flies across to it, over the court.
    let steps = ((keep - walk) * 2.0).ceil() as i32;
    let other = -s;
    for i in 0..steps {
        let u = WIDE + 0.5 * (steps - i - 1) as f32;
        it.block(Stuff::Step, (other * u, d - 7.0), (other * (u + 0.5), d - 5.0), walk - 0.75, walk + 0.5 * (i + 1) as f32);
    }
    // Where the walls stand further out, a level plank of stone reaches the first step.
    let first = WIDE + 0.5 * steps as f32;
    if inner > first {
        it.block(Stuff::Step, (other * first, d - 7.0), (other * inner, d - 5.0), walk - 0.75, walk);
    }

    // Teeth along the outer edges: cover, and what tells a fort from a rock.
    let teeth = |from: f32, to: f32| (0..((to - from) / 2.75) as i32).map(move |i| from + 0.75 + i as f32 * 2.75);
    for v in teeth(-d + 2.0, d - 1.5) {
        for side in [-1.0, 1.0] {
            it.block(Stuff::Tooth, (side * (w - 0.75), v), (side * w, v + 1.25), walk, walk + 1.25);
        }
    }
    for u in teeth(-w + 2.0, w - 1.5) {
        if (u + 0.6 - gate).abs() > 3.5 {
            it.block(Stuff::Tooth, (u, -d), (u + 1.25, -d + 0.75), walk, walk + 1.25);
        }
        // Broken away over the crack: the notch is what one sees from behind.
        if (u + 0.6 - slot).abs() > 2.75 {
            it.block(Stuff::Tooth, (u, d - 0.75), (u + 1.25, d), walk, walk + 1.25);
        }
    }
    let front = d - WALL - DEEP;
    for u in teeth(-WIDE, WIDE + 0.5) {
        it.block(Stuff::Tooth, (u, front), (u + 1.25, front + 0.75), keep, keep + 1.25);
    }
    for v in teeth(front + 1.0, d - WALL - 1.5) {
        for side in [-1.0, 1.0] {
            // Not where the stair arrives.
            if side != other || (v + 0.6 - (d - 6.0)).abs() > 2.25 {
                it.block(Stuff::Tooth, (side * (WIDE - 0.75), v), (side * WIDE, v + 1.25), keep, keep + 1.25);
            }
        }
    }

    // Towers at the corners, none quite like its neighbour.
    for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let middle = vec2(u * (w + 0.5), v * (d + 0.5));
        let top = snap(base + 8.0 + rng.range(0.0, 3.0));
        it.round(Stuff::Rock, middle, 3.25, base + 2.0);
        it.round(Stuff::Wall, middle, 2.5, top);
        it.round(Stuff::Wall, middle, 2.75, top);
        it.round(Stuff::Rock, middle + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)), 1.75, top + 1.25);
        for i in 0..6 {
            let at = middle + Vec2::from_angle(i as f32 * 1.047 + u) * 2.25;
            it.block(Stuff::Tooth, (snap(at.x - 0.5), snap(at.y - 0.5)), (snap(at.x + 0.5), snap(at.y + 0.5)), top, top + 1.0);
        }
    }
    // Two shoulders of rock at the gate.
    for side in [-1.0, 1.0] {
        let middle = vec2(gate + side * 4.25, -d - 0.25);
        it.round(Stuff::Rock, middle, 2.0, base + 2.5);
        it.round(Stuff::Wall, middle, 1.5, base + 5.5);
        it.round(Stuff::Rock, middle, 1.0, base + 6.25);
        // A light on each, by which the gate is found at night.
        let u = gate + side * 3.75;
        it.block(Stuff::Lamp, (u - 0.375, -d - 2.25), (u + 0.375, -d - 1.5), base + 2.5, base + 3.25);
    }

    // The beacon over the keep, seen from the road, and the banner that says it is kept.
    let beacon = vec2(-s * WIDE, d - WALL - DEEP + 0.5);
    it.round(Stuff::Wall, beacon, 1.75, keep + 6.5);
    it.round(Stuff::Rock, beacon, 2.25, keep + 4.5);
    it.round(Stuff::Wall, beacon, 1.25, keep + 8.0);
    // It burns, which is what is seen of the fort at night.
    it.block(Stuff::Lamp, (beacon.x - 0.75, beacon.y - 0.75), (beacon.x + 0.75, beacon.y + 0.75), keep + 8.0, keep + 9.0);
    it.block(Stuff::Pole, (beacon.x - 0.25, beacon.y - 0.25), (beacon.x + 0.25, beacon.y), keep + 8.0, keep + 12.5);
    it.block(Stuff::Banner, (beacon.x, beacon.y - 0.25), (beacon.x + s * 2.75, beacon.y), keep + 9.75, keep + 12.25);

    // Broken pillars on the keep, around whoever holds it.
    let middle = vec2(-s * 1.5, front + 5.0);
    for (u, v, high) in [(1.0, -3.5, 1.75), (-3.5, -2.5, 1.25), (3.5, 0.5, 2.5)] {
        it.round(Stuff::Tooth, middle + vec2(s * u, v), 0.75, keep + high);
    }
    // And fallen stones in the court, out of the way of the gate.
    for i in 0..5 {
        let at = vec2(rng.range(-inner + 1.5, inner - 3.5), rng.range(-d + 5.0, front - 1.5));
        if (at.x - gate).abs() < 3.0 || at.distance(vec2(-s * (w - 6.5), -d + 8.0)) < 2.0 || at.x * s > inner - 5.0 {
            continue;
        }
        let top = it.ground(at) + if i % 2 == 0 { 1.5 } else { 0.75 };
        it.round(Stuff::Rock, at, snap(rng.range(0.9, 1.5)), snap(top));
    }
    // What is left in the court, to fight around: a dry well, crates against the far wall and the
    // foot of a wall that fell. The way in to the stair stays open.
    let well = vec2(-s * (inner - 2.0), -d + 5.0);
    let ground = it.floor(well);
    it.round(Stuff::Wall, well, 1.25, snap(ground + 1.0));
    for side in [-1.0, 1.0] {
        let u = well.x + side * 1.0;
        it.stands(Stuff::Wood, (u - 0.25, well.y - 0.25), (u + 0.25, well.y + 0.25), snap(ground + 2.75));
    }
    it.block(Stuff::Wood, (well.x - 1.5, well.y - 0.25), (well.x + 1.5, well.y + 0.25), snap(ground + 2.75), snap(ground + 3.0));
    for (u, v, high) in [(1.0, 1.5, 1.25), (2.25, 1.25, 1.0), (1.0, 2.75, 2.25)] {
        let at = vec2(-s * (inner - u - 0.5), front - v);
        let top = snap(it.floor(at) + high);
        it.stands(Stuff::Wood, (at.x - 0.5, at.y - 0.5), (at.x + 0.5, at.y + 0.5), top);
    }
    for (u, high) in [(1.5, 2.0), (2.25, 1.25), (3.0, 1.25), (3.75, 0.75)] {
        let at = vec2(gate - s * u, -d + 5.75);
        let top = snap(it.floor(at) + high);
        it.stands(Stuff::Wall, (at.x - 0.375, at.y - 0.5), (at.x + 0.375, at.y + 0.25), top);
    }
    // At the crack: stones that fell out of it, and a light left burning inside.
    for (u, v, high) in [(-2.0, 0.75, 0.75), (-2.75, 2.25, 0.5), (-1.75, 4.0, 0.25)] {
        let at = vec2(slot + s * u, d + v);
        let top = snap(it.ground(at) + high);
        it.round(Stuff::Step, at, 0.6, top);
    }
    let mouth = it.floor(vec2(slot, d - 1.0));
    it.block(Stuff::Lamp, (slot - 1.25, d - 1.5), (slot - 0.75, d - 1.0), mouth + 1.75, mouth + 2.25);
    it.block(Stuff::Lamp, (slot + 0.75, d - 1.5), (slot + 1.25, d - 1.0), mouth + 1.75, mouth + 2.25);
    // What hides the crack from whoever walks by.
    let screen = vec2(slot + s * 3.25, d + 3.0);
    let ground = it.ground(screen);
    it.round(Stuff::Rock, screen, 2.0, snap(ground + 3.5));
    it.round(Stuff::Rock, screen + vec2(s * 2.0, -0.25), 1.25, snap(ground + 2.0));
    it.round(Stuff::Rock, screen + vec2(-s * 6.75, 0.5), 1.5, snap(ground + 2.0));

    ways(it);
}

/// The two ways from outside to the keeper, point by point.
fn ways(it: Builder) {
    let Plan { w, d, s, gate } = measures(it.great.seed);
    let base = it.great.at.y;
    let (walk, keep) = (base + WALK, base + KEEP);
    let (inner, slot, front) = (w - WALL, s * 4.5, d - WALL - DEEP);
    let ground = |q: Vec2| {
        let p = it.great.world(q);
        vec3(p.x, it.floor(q), p.y)
    };
    let at = |q: Vec2, y: f32| {
        let p = it.great.world(q);
        vec3(p.x, y, p.y)
    };
    let start = -d + 6.0;
    let stair = ground(vec2(s * (inner - 1.0), start - 0.75));
    let climbed = start + ((walk - stair.y) * 2.0).ceil() + 1.0;
    // Before the stair of the gate, wherever it starts.
    let out = it.great.blocks.iter().filter(|block| block.stuff == Stuff::Step && block.max.y <= -d).map(|block| block.min.y).fold(-d - 3.0, f32::min);
    let behind = it.great.blocks.iter().filter(|block| block.stuff == Stuff::Step && block.min.y >= d).map(|block| block.max.y).fold(d + 2.0, f32::max);
    let way = vec![
        ground(vec2(gate, out - 2.0)),
        ground(vec2(gate, -d + 0.5)),
        ground(vec2(gate, -d + 4.5)),
        ground(vec2(s * (inner - 4.0), start - 1.5)),
        stair,
        at(vec2(s * (inner - 1.0), climbed), walk),
        at(vec2(s * (w - 1.75), climbed), walk),
        at(vec2(s * (w - 2.25), d - 2.25), walk),
        at(vec2(-s * (w - 2.25), d - 2.25), walk),
        at(vec2(-s * (w - 1.5), d - 6.0), walk),
        at(vec2(-s * (WIDE - 1.25), d - 6.0), keep),
    ];
    let hidden = vec![
        ground(vec2(slot, behind + 1.5)),
        ground(vec2(slot, behind + 0.25)),
        ground(vec2(slot, d + 0.75)),
        ground(vec2(slot, d - WALL + 0.25)),
        at(vec2(slot, front + 1.25), keep),
        at(vec2(slot - s * 2.5, front + 2.0), keep),
    ];
    let lair = at(vec2(-s * 1.5, front + 5.0), keep);
    it.great.way = way;
    it.great.hidden = hidden;
    it.great.keep = lair;
    debug_assert!(it.great.way.iter().all(|p| p.xz().is_finite()));
}

/// Where its enemies stand, one list for each group: in the court, on the walls, on the keep.
pub(crate) fn garrison(great: &Great, rng: &mut Rng) -> [Vec<Vec2>; 3] {
    let Plan { w, d, s, gate } = measures(great.seed);
    let corner = vec2(-s * (w - 6.5), -d + 8.0);
    let jolt = |rng: &mut Rng| vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5));
    [
        vec![vec2(gate + s, -d + 7.5) + jolt(rng), corner + jolt(rng), vec2(gate - s * 3.0, -d + 10.0) + jolt(rng)],
        vec![vec2(s * (w - 1.75), d - 9.0), vec2(-s * (w - 1.75), -1.0)],
        vec![vec2(-s * 4.0, d - WALL - DEEP + 2.5), vec2(s * 1.0, d - WALL - 3.0)],
    ]
}
