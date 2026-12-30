//! The fort of the red mesas: a walled court on the ground, a wall walk above it, and a keep at
//! the back that stands higher still, under a beacon. One goes in by the gate and climbs round,
//! or finds the crack behind the fort that leads straight up into the keep.
//!
//! In its frame `u` runs across and `v` from the gate to the back. Its side `s` says which of the
//! two sides has the stair of the court, and the other the stair of the keep.

use crate::character::Character;
use crate::kit::{Builder, snap};
use crate::noise::{Rng, hash};
use crate::places::{Design, Great, Post, Stuff};
use crate::site::Dweller;
use crate::terrain::Terrain;
use crate::voxel::Mat;
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};

pub(crate) const DESIGN: Design = Design {
    character: Character::Mesas,
    name: "Mesa fort",
    short: "fort",
    says: ["Something rare is kept at the top.", "Its keeper is gone."],
    sign: ["##.....##", "##.#.#.##", "#########", "#o#####o#", "#########", "####o####", "###ooo###", "###ooo###", "###ooo###"],
    inks: [Mat::Path, Mat::BarkDark],
    clearing: 1.5,
    room,
    quarters: false,
    raise,
    posts,
    keeper: Some(Dweller::Scorpion),
    levels: &[],
    sheer: None,
    drops: false,
    rugged: crate::places::RUGGED,
    crown: None,
    over: None,
    gaps: false,
    seen_from: 65.0,
    mouth: None,
    views: &[("fort-road", -0.08, 7.0), ("fort-gate", -0.02, 8.0), ("fort-court", -0.3, 7.0), ("fort-walk", -0.35, 8.0), ("fort-keep", -0.35, 9.0), ("fort-hidden", -0.1, 8.0), ("fort-high", -0.72, 58.0), ("fort-night", -0.1, 8.0)],
    spot,
};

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

/// The ground the fort takes: half its size, and without the stairs that lead up to it.
fn room(seed: u32) -> (Vec2, Vec2) {
    let size = measures(seed);
    (vec2(size.w + 3.5, size.d + 15.0), vec2(size.w + 3.5, size.d + 4.0))
}

/// Puts up the blocks, over ground that runs from `low` to `high`.
fn raise(terrain: &Terrain, great: &mut Great) {
    let Plan { w, d, s, gate } = measures(great.seed);
    let mut rng = Rng::new(great.seed + 17);
    let mut it = Builder::new(terrain, great, 1.0);
    // The slot of the hidden way, and the middle of its width.
    let slot = s * 4.5;
    let inner = w - WALL;

    it.stands(Stuff::Court, (-w, w), (-d, d), 0.0);
    // Up to the gate, and up to the crack behind.
    for (middle, wide, out) in [(gate, 2.5, -1.0), (slot, 1.25, 1.0)] {
        it.descent(0.0, out * d, (middle - wide, middle + wide), false, out);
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
        let top = it.ground(q.x, q.y) + rng.range(0.75, 2.25);
        it.rock(Stuff::Rock, (q.x, q.y), snap(rng.range(1.0, 2.25)), snap(top));
    }

    // The walls. The front one is open at the gate, the back one at the crack.
    it.stands(Stuff::Wall, (-w, -inner), (-d, d), WALK);
    it.stands(Stuff::Wall, (inner, w), (-d, d), WALK);
    it.wall(Stuff::Wall, true, (-d, -d + WALL), (-inner, inner), &[(gate - 2.5, gate + 2.5)], None, WALK);
    it.wall(Stuff::Wall, true, (d - WALL, d), (-inner, inner), &[(slot - 1.25, slot + 1.25)], None, WALK);
    it.block(Stuff::Wall, (gate - 2.5, gate + 2.5), (-d, -d + WALL), 3.0, WALK + 0.5);
    it.block(Stuff::Wood, (gate - 2.75, gate + 2.75), (-d - 0.25, -d + 0.25), 2.75, 3.25);
    it.block(Stuff::Wood, (gate - 2.75, gate + 2.75), (-d + WALL - 0.25, -d + WALL + 0.25), 2.75, 3.25);
    it.block(Stuff::Wall, (slot - 1.25, slot + 1.25), (d - WALL, d), 2.75, WALK);

    // The keep, cut by the crack: stairs from the ground straight to its top.
    it.wall(Stuff::Wall, true, (d - WALL - DEEP, d - WALL), (-WIDE, WIDE), &[(slot - 1.25, slot + 1.25)], None, KEEP);
    let floor = it.floor(slot, d - WALL);
    let steps = it.flight((slot - 1.25, slot + 1.25), d - WALL, -0.5, floor, KEEP);
    let top = d - WALL - 0.5 * steps as f32;
    it.stands(Stuff::Wall, (slot - 1.25, slot + 1.25), (d - WALL - DEEP, top), KEEP);

    // The stair of the court, up the inner face of one side wall.
    let start = -d + 6.0;
    let floor = it.floor(s * (inner - 1.0), start);
    let steps = it.flight((s * (inner - 2.25), s * inner), start, 1.0, floor, WALK);
    it.stands(Stuff::Step, (s * (inner - 2.25), s * inner), (start + steps as f32, start + steps as f32 + 2.0), WALK);

    // And that of the keep: it leaves the far wall walk and flies across to it, over the court.
    let steps = ((KEEP - WALK) * 2.0).ceil() as i32;
    let other = -s;
    for i in 0..steps {
        let u = WIDE + 0.5 * (steps - i - 1) as f32;
        it.block(Stuff::Step, (other * u, other * (u + 0.5)), (d - 7.0, d - 5.0), WALK - 0.75, WALK + 0.5 * (i + 1) as f32);
    }
    // Where the walls stand further out, a level plank of stone reaches the first step.
    let first = WIDE + 0.5 * steps as f32;
    if inner > first {
        it.block(Stuff::Step, (other * first, other * inner), (d - 7.0, d - 5.0), WALK - 0.75, WALK);
    }

    // Teeth along the outer edges: cover, and what tells a fort from a rock.
    let teeth = Builder::teeth;
    for v in teeth(-d + 2.0, d - 1.5) {
        for side in [-1.0, 1.0] {
            it.block(Stuff::Tooth, (side * (w - 0.75), side * w), (v, v + 1.25), WALK, WALK + 1.25);
        }
    }
    for u in teeth(-w + 2.0, w - 1.5) {
        if (u + 0.6 - gate).abs() > 3.5 {
            it.block(Stuff::Tooth, (u, u + 1.25), (-d, -d + 0.75), WALK, WALK + 1.25);
        }
        // Broken away over the crack: the notch is what one sees from behind.
        if (u + 0.6 - slot).abs() > 2.75 {
            it.block(Stuff::Tooth, (u, u + 1.25), (d - 0.75, d), WALK, WALK + 1.25);
        }
    }
    let front = d - WALL - DEEP;
    for u in teeth(-WIDE, WIDE + 0.5) {
        it.block(Stuff::Tooth, (u, u + 1.25), (front, front + 0.75), KEEP, KEEP + 1.25);
    }
    for v in teeth(front + 1.0, d - WALL - 1.5) {
        for side in [-1.0, 1.0] {
            // Not where the stair arrives.
            if side != other || (v + 0.6 - (d - 6.0)).abs() > 2.25 {
                it.block(Stuff::Tooth, (side * (WIDE - 0.75), side * WIDE), (v, v + 1.25), KEEP, KEEP + 1.25);
            }
        }
    }

    // Towers at the corners, none quite like its neighbour.
    for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let middle = vec2(u * (w + 0.5), v * (d + 0.5));
        let top = snap(8.0 + rng.range(0.0, 3.0));
        it.rock(Stuff::Rock, (middle.x, middle.y), 3.25, 2.0);
        it.rock(Stuff::Wall, (middle.x, middle.y), 2.5, top);
        it.rock(Stuff::Wall, (middle.x, middle.y), 2.75, top);
        let cap = middle + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5));
        it.rock(Stuff::Rock, (cap.x, cap.y), 1.75, top + 1.25);
        for i in 0..6 {
            let at = middle + Vec2::from_angle(i as f32 * 1.047 + u) * 2.25;
            it.block(Stuff::Tooth, (snap(at.x - 0.5), snap(at.x + 0.5)), (snap(at.y - 0.5), snap(at.y + 0.5)), top, top + 1.0);
        }
    }
    // Two shoulders of rock at the gate.
    for side in [-1.0, 1.0] {
        let middle = (gate + side * 4.25, -d - 0.25);
        it.rock(Stuff::Rock, middle, 2.0, 2.5);
        it.rock(Stuff::Wall, middle, 1.5, 5.5);
        it.rock(Stuff::Rock, middle, 1.0, 6.25);
        // A light on each, by which the gate is found at night.
        let u = gate + side * 3.75;
        it.block(Stuff::Lamp, (u - 0.375, u + 0.375), (-d - 2.25, -d - 1.5), 2.5, 3.25);
    }

    // The beacon over the keep, seen from the road, and the banner that says it is kept.
    let beacon = (-s * WIDE, d - WALL - DEEP + 0.5);
    it.rock(Stuff::Wall, beacon, 1.75, KEEP + 6.5);
    it.rock(Stuff::Rock, beacon, 2.25, KEEP + 4.5);
    it.rock(Stuff::Wall, beacon, 1.25, KEEP + 8.0);
    // It burns, which is what is seen of the fort at night.
    let (u, v) = beacon;
    it.block(Stuff::Lamp, (u - 0.75, u + 0.75), (v - 0.75, v + 0.75), KEEP + 8.0, KEEP + 9.0);
    it.block(Stuff::Pole, (u - 0.25, u + 0.25), (v - 0.25, v), KEEP + 8.0, KEEP + 12.5);
    it.block(Stuff::Banner, (u, u + s * 2.75), (v - 0.25, v), KEEP + 9.75, KEEP + 12.25);

    // Broken pillars on the keep, around whoever holds it.
    let (middle_u, middle_v) = (-s * 1.5, front + 5.0);
    for (u, v, high) in [(1.0, -3.5, 1.75), (-3.5, -2.5, 1.25), (3.5, 0.5, 2.5)] {
        it.rock(Stuff::Tooth, (middle_u + s * u, middle_v + v), 0.75, KEEP + high);
    }
    // And fallen stones in the court, out of the way of the gate.
    for i in 0..5 {
        let at = vec2(rng.range(-inner + 1.5, inner - 3.5), rng.range(-d + 5.0, front - 1.5));
        if (at.x - gate).abs() < 3.0 || at.distance(vec2(-s * (w - 6.5), -d + 8.0)) < 2.0 || at.x * s > inner - 5.0 {
            continue;
        }
        let top = it.ground(at.x, at.y) + if i % 2 == 0 { 1.5 } else { 0.75 };
        it.rock(Stuff::Rock, (at.x, at.y), snap(rng.range(0.9, 1.5)), snap(top));
    }
    // What is left in the court, to fight around: a dry well, crates against the far wall and the
    // foot of a wall that fell. The way in to the stair stays open.
    let well = (-s * (inner - 2.0), -d + 5.0);
    let ground = it.floor(well.0, well.1);
    it.rock(Stuff::Wall, well, 1.25, snap(ground + 1.0));
    for side in [-1.0, 1.0] {
        let u = well.0 + side * 1.0;
        it.stands(Stuff::Wood, (u - 0.25, u + 0.25), (well.1 - 0.25, well.1 + 0.25), snap(ground + 2.75));
    }
    it.block(Stuff::Wood, (well.0 - 1.5, well.0 + 1.5), (well.1 - 0.25, well.1 + 0.25), snap(ground + 2.75), snap(ground + 3.0));
    for (u, v, high) in [(1.0, 1.5, 1.25), (2.25, 1.25, 1.0), (1.0, 2.75, 2.25)] {
        let (u, v) = (-s * (inner - u - 0.5), front - v);
        let top = snap(it.floor(u, v) + high);
        it.stands(Stuff::Wood, (u - 0.5, u + 0.5), (v - 0.5, v + 0.5), top);
    }
    for (u, high) in [(1.5, 2.0), (2.25, 1.25), (3.0, 1.25), (3.75, 0.75)] {
        let (u, v) = (gate - s * u, -d + 5.75);
        let top = snap(it.floor(u, v) + high);
        it.stands(Stuff::Wall, (u - 0.375, u + 0.375), (v - 0.5, v + 0.25), top);
    }
    // At the crack: stones that fell out of it, and a light left burning inside.
    for (u, v, high) in [(-2.0, 0.75, 0.75), (-2.75, 2.25, 0.5), (-1.75, 4.0, 0.25)] {
        let (u, v) = (slot + s * u, d + v);
        let top = snap(it.ground(u, v) + high);
        it.rock(Stuff::Step, (u, v), 0.6, top);
    }
    let mouth = it.floor(slot, d - 1.0);
    it.block(Stuff::Lamp, (slot - 1.25, slot - 0.75), (d - 1.5, d - 1.0), mouth + 1.75, mouth + 2.25);
    it.block(Stuff::Lamp, (slot + 0.75, slot + 1.25), (d - 1.5, d - 1.0), mouth + 1.75, mouth + 2.25);
    // What hides the crack from whoever walks by.
    let screen = (slot + s * 3.25, d + 3.0);
    let ground = it.ground(screen.0, screen.1);
    it.rock(Stuff::Rock, screen, 2.0, snap(ground + 3.5));
    it.rock(Stuff::Rock, (screen.0 + s * 2.0, screen.1 - 0.25), 1.25, snap(ground + 2.0));
    it.rock(Stuff::Rock, (screen.0 - s * 6.75, screen.1 + 0.5), 1.5, snap(ground + 2.0));

    ways(it);
}

/// The two ways from outside to the keeper, point by point.
fn ways(it: Builder) {
    let Plan { w, d, s, gate } = measures(it.great.seed);
    let (inner, slot, front) = (w - WALL, s * 4.5, d - WALL - DEEP);
    let ground = |u: f32, v: f32| it.stand(u, v);
    let at = |u: f32, v: f32, y: f32| it.point(u, v, y);
    let start = -d + 6.0;
    let stair = ground(s * (inner - 1.0), start - 0.75);
    let climbed = start + ((WALK - it.floor(s * (inner - 1.0), start - 0.75)) * 2.0).ceil() + 1.0;
    // Before the stair of the gate, wherever it starts.
    let out = it.great.blocks.iter().filter(|block| block.stuff == Stuff::Step && block.max.y <= -d).map(|block| block.min.y).fold(-d - 3.0, f32::min);
    let behind = it.great.blocks.iter().filter(|block| block.stuff == Stuff::Step && block.min.y >= d).map(|block| block.max.y).fold(d + 2.0, f32::max);
    let way = vec![
        ground(gate, out - 2.0),
        ground(gate, -d + 0.5),
        ground(gate, -d + 4.5),
        ground(s * (inner - 4.0), start - 1.5),
        stair,
        at(s * (inner - 1.0), climbed, WALK),
        at(s * (w - 1.75), climbed, WALK),
        at(s * (w - 2.25), d - 2.25, WALK),
        at(-s * (w - 2.25), d - 2.25, WALK),
        at(-s * (w - 1.5), d - 6.0, WALK),
        at(-s * (WIDE - 1.25), d - 6.0, KEEP),
    ];
    let hidden = vec![
        ground(slot, behind + 1.5),
        ground(slot, behind + 0.25),
        ground(slot, d + 0.75),
        ground(slot, d - WALL + 0.25),
        at(slot, front + 1.25, KEEP),
        at(slot - s * 2.5, front + 2.0, KEEP),
    ];
    let lair = at(-s * 1.5, front + 5.0, KEEP);
    it.great.way = way;
    it.great.hidden = hidden;
    it.great.keep = lair;
    debug_assert!(it.great.way.iter().all(|p| p.xz().is_finite()));
}

/// Where its enemies stand, one list for each group: in the court, on the walls, on the keep.
fn posts(great: &Great, rng: &mut Rng) -> Vec<Vec<Post>> {
    let Plan { w, d, s, gate } = measures(great.seed);
    let corner = vec2(-s * (w - 6.5), -d + 8.0);
    let jolt = |rng: &mut Rng| vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5));
    let any = |at: Vec2| (at, None);
    vec![
        vec![any(vec2(gate + s, -d + 7.5) + jolt(rng)), any(corner + jolt(rng)), any(vec2(gate - s * 3.0, -d + 10.0) + jolt(rng))],
        // Coal throwers hold the walls.
        vec![(vec2(s * (w - 1.75), d - 9.0), Some(Dweller::Whirl)), any(vec2(-s * (w - 1.75), -1.0))],
        vec![any(vec2(-s * 4.0, d - WALL - DEEP + 2.5)), any(vec2(s * 1.0, d - WALL - 3.0))],
    ]
}

/// What one sees of it from where one stands on the way through, for `--capture`.
fn spot(great: &Great, what: &str) -> Option<(Vec3, Vec3)> {
    let (way, keep) = (&great.way, great.keep);
    Some(match what {
        // In the middle of the court, far enough from the wall behind for the camera.
        "court" => {
            let p = Vec3::new((way[2].x + keep.x) * 0.5, way[2].y, (way[2].z + keep.z) * 0.5);
            (way[2].lerp(p, 0.55), keep)
        }
        "walk" => (way[6], great.at),
        "keep" => (way[10], way[1]),
        _ => return None,
    })
}
