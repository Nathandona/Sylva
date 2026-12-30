//! The abandoned mine of the deep gorge: the ground is never dug, so the mine is a mass of striped
//! rock with halls inside, and one goes up in it. A timbered mouth leads to three levels and the
//! great hall last. An air shaft in the top of the rock drops into that hall.
//!
//! In its frame `u` runs across and `v` from the mouth to the back. A place or its mirror by the
//! seed. The rock is raised column by column, the halls left out of it (`mass`), so that walls,
//! floors and ceilings are the same blocks that are stood on and drawn.

use crate::character::Character;
use crate::kit::{Builder, snap};
use crate::noise::{Rng, hash, value};
use crate::places::{Design, Great, Post, Stuff};
use crate::site::Dweller;
use crate::terrain::Terrain;
use crate::voxel::Mat;
use glam::{Vec2, Vec3, vec2, vec3};

pub(crate) const DESIGN: Design = Design {
    character: Character::DeepGorge,
    name: "Abandoned mine",
    short: "mine",
    says: ["Something rare was left inside. The lizards keep to the dark.", "The great lizard is gone."],
    sign: ["..#####..", ".#######.", "##ooooo##", "##o...o##", "##o...o##", "##o.o.o##", "##o...o##", "##o...o##", "........."],
    inks: [Mat::RockDark, Mat::Bark],
    clearing: 4.0,
    room,
    quarters: false,
    raise,
    posts,
    keeper: Some(Dweller::Lizard),
    levels: &[0.0, LEVELS[1], LEVELS[2]],
    sheer: None,
    drops: true,
    // Its stairs make up for ground that falls away in front of it.
    rugged: 12.0,
    crown: Some(CROWN + 8.0),
    over: None,
    gaps: false,
    seen_from: 62.0,
    mouth: Some(8.25),
    views: &[("mine-road", 0.05, 8.0), ("mine-gate", -0.12, 11.0), ("mine-first", -0.22, 7.0), ("mine-second", -0.22, 7.0), ("mine-third", -0.22, 7.0), ("mine-hall", -0.3, 9.0), ("mine-lit", -0.3, 9.0), ("mine-hidden", 0.05, 14.0), ("mine-shaft", -1.0, 7.0), ("mine-high", -1.0, 48.0), ("mine-night", -0.05, 9.0)],
    spot,
};

/// Heights of the three floors over the highest ground under the mine.
pub const LEVELS: [f32; 3] = [0.0, 6.0, 12.0];
/// The great hall: its corners on the third level, and its ceiling.
pub const HALL: (Vec2, Vec2) = (Vec2::new(-1.0, -10.0), Vec2::new(15.0, 10.0));
const HALL_CEILING: f32 = 21.0;
/// The top of the mass, where the rock is thickest.
const CROWN: f32 = 27.0;
/// Where the rock begins and ends.
const EDGE: (Vec2, Vec2) = (Vec2::new(-18.0, -14.0), Vec2::new(18.0, 14.0));
/// The air shaft, from the top of the rock into the great hall.
const SHAFT: (Vec2, Vec2) = (Vec2::new(8.5, 3.5), Vec2::new(12.0, 7.0));
/// Side of a column of rock.
const CELL: f32 = 0.5;

/// A room left out of the rock: corners, floor and ceiling.
#[derive(Clone, Copy)]
struct Room {
    min: Vec2,
    max: Vec2,
    floor: f32,
    ceiling: f32,
}

fn room_of(u: (f32, f32), v: (f32, f32), floor: f32, ceiling: f32) -> Room {
    Room { min: vec2(u.0, v.0), max: vec2(u.1, v.1), floor, ceiling }
}

/// The halls and galleries of the mine, the way up in steps of half a metre.
fn rooms() -> Vec<Room> {
    let [low, middle, top] = LEVELS;
    let mut rooms = vec![
        // The mouth and the first level.
        room_of((-3.0, 3.0), (-14.0, -11.0), low, 5.5),
        room_of((-13.0, 4.0), (-11.0, -1.5), low, 5.0),
        room_of((4.0, 11.0), (-11.0, -8.0), low, 5.0),
        // The second level.
        room_of((-10.0, 11.0), (3.0, 12.5), middle, middle + 5.0),
        room_of((-17.0, -10.0), (9.5, 12.5), middle, middle + 5.0),
        // The third, and the great hall.
        room_of((-16.5, -12.0), (-4.5, -2.0), top, top + 5.5),
        room_of((-12.0, -2.0), (-11.0, -1.5), top, top + 5.5),
        room_of((-2.0, -1.0), (-8.0, -3.0), top, top + 5.5),
        room_of((HALL.0.x, HALL.1.x), (HALL.0.y, HALL.1.y), top, HALL_CEILING),
        room_of((SHAFT.0.x, SHAFT.1.x), (SHAFT.0.y, SHAFT.1.y), HALL_CEILING - 0.5, 80.0),
    ];
    // The galleries that climb: one from the first level to the second, one from the second to
    // the third.
    for i in 0..12 {
        let rise = 0.5 * (i + 1) as f32;
        let v = -8.0 + i as f32 * 0.92;
        rooms.push(room_of((5.0, 11.0), (v, v + 0.92), low + rise, low + rise + 5.0));
        let v = 9.5 - i as f32 * 1.0;
        rooms.push(room_of((-16.5, -12.0), (v - 1.0, v), middle + rise, middle + rise + 5.0));
    }
    rooms
}

fn side(seed: u32) -> f32 {
    if hash(seed as i32, 7, 5) < 0.5 { -1.0 } else { 1.0 }
}

fn room(_: u32) -> (Vec2, Vec2) {
    (vec2(19.0, 19.0), vec2(18.0, 15.0))
}

/// How high the rock stands over a point, before the halls: in ledges towards its sides, and torn.
fn crest(p: Vec2, seed: i32) -> f32 {
    let torn = (value(p.x * 0.23, p.y * 0.23, seed + 5) - 0.5) * 3.0;
    let inside = (p - EDGE.0).min(EDGE.1 - p).min_element() + torn;
    let high = match () {
        _ if inside < 1.5 => 6.0,
        _ if inside < 3.5 => 13.0,
        _ if inside < 6.0 => 20.0,
        _ => CROWN,
    };
    snap(high + (value(p.x * 0.31, p.y * 0.31, seed + 6) - 0.5) * 2.5)
}

/// Raises the rock, the halls left out of it: each column of the grid gives what is solid in it,
/// and neighbours that agree are one block.
fn mass(it: &mut Builder, rooms: &[Room], seed: i32) {
    let side = ((EDGE.1 - EDGE.0) / CELL).round().as_ivec2();
    let columns: Vec<Vec<(i32, i32)>> = (0..side.x * side.y)
        .map(|i| {
            let p = EDGE.0 + (vec2((i % side.x) as f32, (i / side.x) as f32) + 0.5) * CELL;
            // The corners are rounded off.
            let q = (p - (EDGE.0 + EDGE.1) / 2.0) / ((EDGE.1 - EDGE.0) / 2.0);
            if p.x.abs() > 3.0 && q.x.powi(6) + q.y.powi(6) > 1.0 + (value(p.x * 0.4, p.y * 0.4, seed + 7) - 0.5) * 0.5 {
                return Vec::new();
            }
            let mut held: Vec<Room> = rooms.iter().copied().filter(|room| p.cmpge(room.min).all() && p.cmplt(room.max).all()).collect();
            held.sort_by(|a, b| a.floor.total_cmp(&b.floor));
            // Rock stands over every hall and around it, two metres of it at least, so that no
            // wall is left short. The shaft stays open.
            let walled = |room: &&Room| room.ceiling < 70.0 && p.cmpge(room.min - 1.5).all() && p.cmplt(room.max + 1.5).all();
            let roof = rooms.iter().filter(walled).map(|room| room.ceiling + 2.0).fold(0.0, f32::max);
            let top = crest(p, seed).max(roof);
            let quarters = |y: f32| (y * 4.0).round() as i32;
            let mut solid = Vec::new();
            let mut from = i32::MIN;
            for room in &held {
                let floor = quarters(room.floor);
                if floor > from {
                    solid.push((from, floor));
                }
                from = from.max(quarters(room.ceiling.min(99.0)));
            }
            if quarters(top) > from {
                solid.push((from, quarters(top)));
            }
            solid
        })
        .collect();
    let mut taken = vec![false; columns.len()];
    for z in 0..side.y {
        for x in 0..side.x {
            let at = (z * side.x + x) as usize;
            if taken[at] || columns[at].is_empty() {
                continue;
            }
            let alike = |x: i32, z: i32, taken: &[bool]| !taken[(z * side.x + x) as usize] && columns[(z * side.x + x) as usize] == columns[at];
            let mut wide = 1;
            while x + wide < side.x && alike(x + wide, z, &taken) {
                wide += 1;
            }
            let mut deep = 1;
            while z + deep < side.y && (0..wide).all(|i| alike(x + i, z + deep, &taken)) {
                deep += 1;
            }
            for dz in 0..deep {
                for dx in 0..wide {
                    taken[((z + dz) * side.x + x + dx) as usize] = true;
                }
            }
            let (a, b) = (EDGE.0 + vec2(x as f32, z as f32) * CELL, EDGE.0 + vec2((x + wide) as f32, (z + deep) as f32) * CELL);
            for &(bottom, top) in &columns[at] {
                if bottom == i32::MIN {
                    it.stands(Stuff::Lode, (a.x, b.x), (a.y, b.y), top as f32 / 4.0);
                } else {
                    it.block(Stuff::Lode, (a.x, b.x), (a.y, b.y), bottom as f32 / 4.0, top as f32 / 4.0);
                }
            }
        }
    }
}

/// A post of timber on each side and a beam over them, across a hall.
fn set(it: &mut Builder, u: (f32, f32), v: f32, floor: f32, high: f32) {
    for at in [u.0, u.1 - 0.5] {
        it.block(Stuff::Wood, (at, at + 0.5), (v, v + 0.5), floor, floor + high);
    }
    it.block(Stuff::Beam, u, (v, v + 0.5), floor + high, floor + high + 0.5);
    // Braces in the corners.
    for (from, way) in [(u.0 + 0.5, 1.0), (u.1 - 0.5, -1.0)] {
        for k in 0..3 {
            let at = from + way * 0.25 * k as f32;
            it.block(Stuff::Beam, (at, at + way * 0.25), (v, v + 0.5), floor + high - 0.75 + 0.25 * k as f32, floor + high);
        }
    }
}

/// Two rails on their sleepers, along `v` or (`along_u`) across. Drawn only.
fn rails(it: &mut Builder, along_u: bool, at: f32, from: f32, to: f32, floor: f32) {
    let mut put = |run: (f32, f32), across: (f32, f32), stuff, low: f32, high: f32| {
        let (u, v) = if along_u { (run, across) } else { (across, run) };
        it.block(stuff, u, v, floor + low, floor + high);
    };
    let mut t = from;
    while t < to {
        put((t, t + 0.25), (at - 0.75, at + 0.75), Stuff::Track, -0.25, 0.25);
        t += 0.75;
    }
    for way in [-0.5, 0.25] {
        put((from, to), (at + way, at + way + 0.25), Stuff::Rail, 0.0, 0.25);
    }
}

/// A cart left standing on its rails, loaded with stone. It does not move.
fn cart(it: &mut Builder, (u, v): (f32, f32), floor: f32) {
    for (du, dv) in [(-0.75, -0.5), (0.5, -0.5), (-0.75, 0.5), (0.5, 0.5)] {
        it.block(Stuff::Iron, (u + du, u + du + 0.5), (v + dv - 0.25, v + dv + 0.25), floor, floor + 0.5);
    }
    it.block(Stuff::Wood, (u - 1.0, u + 1.0), (v - 0.75, v + 0.75), floor + 0.25, floor + 1.25);
    it.block(Stuff::Iron, (u - 1.0, u + 1.0), (v - 0.75, v + 0.75), floor + 1.0, floor + 1.25);
    it.round(Stuff::Ore, (u - 0.25, v), 0.6, floor + 1.25, floor + 1.75);
    it.round(Stuff::Ore, (u + 0.5, v - 0.2), 0.4, floor + 1.25, floor + 1.5);
}

/// What tells the mouth from afar: a gantry of timber out in front of it with two lanterns, and a
/// trestle that carries the rails out over the heaps of spoil, a cart left at its end.
fn mouth(it: &mut Builder) {
    let low = LEVELS[0];
    for u in [-4.75, 3.75] {
        let ground = it.ground(u + 0.5, -16.5);
        it.block(Stuff::Wood, (u, u + 1.0), (-17.0, -16.0), ground - 0.5, 7.5);
        // Back to the rock.
        it.block(Stuff::Beam, (u + 0.25, u + 0.75), (-16.0, -14.0), 6.75, 7.25);
    }
    it.block(Stuff::Beam, (-5.75, 5.75), (-17.0, -16.0), 7.5, 8.25);
    for u in [-3.25f32, 2.0] {
        it.block(Stuff::Iron, (u + 0.5, u + 0.75), (-16.75, -16.5), 7.0, 7.5);
        it.block(Stuff::Iron, (u - 0.25, u + 1.5), (-17.25, -16.0), 6.75, 7.0);
        it.block(Stuff::Lamp, (u, u + 1.25), (-17.0, -16.25), 5.25, 6.75);
        it.block(Stuff::Iron, (u - 0.25, u + 1.5), (-17.25, -16.0), 5.0, 5.25);
    }
    // The trestle, its posts down to the ground, braced.
    for v in [-16.5f32, -19.0, -21.5] {
        for u in [5.25f32, 7.25] {
            let ground = it.ground(u + 0.25, v + 0.25);
            it.block(Stuff::Wood, (u, u + 0.5), (v, v + 0.5), ground - 0.5, low - 0.25);
        }
        it.block(Stuff::Beam, (5.25, 7.75), (v, v + 0.5), low - 1.75, low - 1.25);
    }
    it.block(Stuff::Wood, (5.0, 8.0), (-22.0, -14.0), low - 0.5, low);
    rails(it, false, 6.5, -22.0, -14.0, low);
    cart(it, (6.5, -20.75), low);
    // What has been tipped over the end and the side.
    for (u, v, wide) in [(6.5f32, -23.0f32, 3.2f32), (9.0, -20.5, 2.4), (-8.0, -16.5, 2.8)] {
        let ground = it.floor(u, v);
        for (share, from, to) in [(1.0, -0.5, 0.75), (0.72, 0.75, 1.5), (0.45, 1.5, 2.25), (0.2, 2.25, 2.75)] {
            it.round(Stuff::Spoil, (u, v), wide * share, ground + from, ground + to);
        }
    }
    it.great.half.y = it.great.half.y.max(26.0);
}

/// A heap of broken stone against a wall.
fn heap(it: &mut Builder, rng: &mut Rng, (u, v): (f32, f32), floor: f32) {
    for _ in 0..6 {
        let at = (u + rng.range(-0.9, 0.9), v + rng.range(-0.7, 0.7));
        it.round(Stuff::Ore, at, rng.range(0.25, 0.6), floor, floor + snap(rng.range(0.25, 0.5)));
    }
}

fn raise(terrain: &Terrain, great: &mut Great) {
    let s = side(great.seed);
    let mut rng = Rng::new(great.seed + 31);
    let seed = great.seed as i32;
    let rooms = rooms();
    // What the paint tells the inside of the rock by.
    great.hollow = rooms.iter().take(rooms.len()).map(|room| (room.min, room.max, great.at.y + room.floor, great.at.y + room.ceiling.min(99.0))).collect();
    if s < 0.0 {
        for hollow in &mut great.hollow {
            (hollow.0.x, hollow.1.x) = (-hollow.1.x, -hollow.0.x);
        }
    }
    let mut it = Builder::new(terrain, great, s);
    mass(&mut it, &rooms, seed);
    let [low, middle, top] = LEVELS;

    // Up to the mouth from the ground, and its timber frame.
    let stairs = it.descent(low, -14.0, (-3.0, 3.0), false, -1.0);
    it.great.half.y = it.great.half.y.max(1.0 - stairs);
    for u in [-3.75, 3.0] {
        it.block(Stuff::Wood, (u, u + 0.75), (-14.75, -14.0), low - 3.0, 5.25);
    }
    it.block(Stuff::Beam, (-4.5, 4.5), (-15.0, -14.0), 5.25, 6.0);
    it.block(Stuff::Beam, (-4.0, 4.0), (-14.5, -14.0), 6.0, 6.5);
    for v in [-12.5, -11.0] {
        set(&mut it, (-3.0, 3.0), v, low, 4.75);
    }
    // A board that says nobody comes here any more, and spoil thrown out at the foot.
    it.block(Stuff::Wood, (-5.0, -4.75), (-15.0, -14.75), low - 1.0, 2.0);
    it.block(Stuff::Beam, (-6.0, -3.75), (-15.25, -15.0), 1.25, 2.0);
    for (u, v) in [(9.5, -15.0), (-6.5, -17.5), (10.5, -18.0)] {
        let ground = it.floor(u, v);
        heap(&mut it, &mut rng, (u, v), ground);
    }
    mouth(&mut it);

    // The timber of the halls and galleries.
    for u in [-12.0f32, -6.5, -1.0] {
        set_along(&mut it, u, (-11.0, -1.5), low, 4.25);
    }
    for v in [-6.5f32, -3.0] {
        set(&mut it, (5.0, 11.0), v, low + ((v + 8.0) / 0.92).floor() * 0.5 + 0.5, 4.0);
    }
    for u in [-8.0f32, -1.0, 6.0] {
        set_along(&mut it, u, (3.0, 12.5), middle, 4.25);
    }
    for v in [7.0f32, 2.0] {
        set(&mut it, (-16.5, -12.0), v, middle + (9.5 - v).floor() * 0.5 + 0.5, 4.0);
    }
    for u in [-10.0f32, -5.0] {
        set_along(&mut it, u, (-11.0, -1.5), top, 4.5);
    }
    // The great hall: tall posts along its walls, and two beams from side to side.
    for u in [2.0f32, 7.0, 12.0] {
        for v in [HALL.0.y, HALL.1.y - 0.5] {
            it.block(Stuff::Wood, (u, u + 0.75), (v, v + 0.5), top, HALL_CEILING);
        }
        it.block(Stuff::Beam, (u, u + 0.75), (HALL.0.y, HALL.1.y), HALL_CEILING - 1.0, HALL_CEILING - 0.25);
    }

    // Rails along the way, carts left on them, and heaps of what they carried.
    rails(&mut it, false, 0.0, -15.0, -7.0, low);
    rails(&mut it, true, -6.0, -11.0, 0.5, low);
    rails(&mut it, true, 8.0, -9.0, 9.0, middle);
    rails(&mut it, true, -6.0, -11.0, -3.0, top);
    rails(&mut it, true, 0.0, 1.0, 13.0, top);
    cart(&mut it, (-8.0, -6.0), low);
    cart(&mut it, (7.5, 8.0), middle);
    cart(&mut it, (12.5, 0.0), top);
    for (at, floor) in [((-11.5, -9.5), low), ((2.5, -2.5), low), ((9.5, 4.0), middle), ((-8.0, 11.0), middle), ((-10.5, -10.0), top), ((13.5, -8.5), top)] {
        heap(&mut it, &mut rng, at, floor);
    }
    // Seams of ore that catch what light there is, set in the face of a wall.
    for _ in 0..70 {
        let room = rooms[rng.index(9)];
        let along = rng.range(0.1, 0.9);
        let far = rng.index(2) == 0;
        let (u, v) = if rng.index(2) == 0 {
            let u = snap(room.min.x + (room.max.x - room.min.x) * along);
            let v = if far { room.max.y } else { room.min.y - 0.25 };
            (u, v)
        } else {
            let u = if far { room.max.x } else { room.min.x - 0.25 };
            (u, snap(room.min.y + (room.max.y - room.min.y) * along))
        };
        let high = snap(room.floor + rng.range(0.75, 3.5));
        let middle = vec2(u + 0.125, v + 0.125);
        let open = rooms.iter().any(|other| middle.cmpge(other.min).all() && middle.cmplt(other.max).all() && high >= other.floor - 0.5 && high < other.ceiling);
        if !open {
            it.block(Stuff::Glint, (u, u + 0.25), (v, v + 0.25), high, high + 0.25);
        }
    }

    // Crags on the crown, and a ring of stones round the shaft, which tell it from afar.
    for _ in 0..14 {
        let p = vec2(rng.range(-12.0, 12.0), rng.range(-7.0, 8.0));
        if p.x > SHAFT.0.x - 3.0 && p.x < SHAFT.1.x + 3.0 && p.y > SHAFT.0.y - 3.0 && p.y < SHAFT.1.y + 3.0 {
            continue;
        }
        let wide = rng.range(1.0, 2.8);
        let base = crest(p, seed);
        it.round(Stuff::Lode, (p.x, p.y), wide, base - 1.0, base + snap(rng.range(0.75, 3.5)));
        it.round(Stuff::Lode, (p.x + 0.3, p.y), wide * 0.55, base, base + snap(rng.range(2.0, 4.5)));
    }
    let shaft = (SHAFT.0 + SHAFT.1) / 2.0;
    for i in 0..12 {
        let p = shaft + Vec2::from_angle(i as f32 / 12.0 * std::f32::consts::TAU) * 2.9;
        if i % 4 != 0 {
            it.block(Stuff::Tooth, (snap(p.x - 0.5), snap(p.x + 0.5)), (snap(p.y - 0.5), snap(p.y + 0.5)), CROWN - 1.0, CROWN + 1.25);
        }
    }
    // The headframe over it, which stands against the sky: four legs, two decks of beams and
    // the great wheel the rope ran over.
    let head = CROWN + 8.0;
    for u in [SHAFT.0.x - 1.25, SHAFT.1.x + 0.5] {
        for v in [SHAFT.0.y - 1.25, SHAFT.1.y + 0.5] {
            it.block(Stuff::Wood, (u, u + 0.75), (v, v + 0.75), CROWN - 3.0, head);
        }
    }
    let (u, v) = ((SHAFT.0.x - 1.5, SHAFT.1.x + 1.5), (SHAFT.0.y - 1.5, SHAFT.1.y + 1.5));
    for high in [CROWN + 4.0, head] {
        for at in [v.0, v.1 - 0.75] {
            it.block(Stuff::Beam, u, (at, at + 0.75), high, high + 0.75);
        }
        for at in [u.0, u.1 - 0.75] {
            it.block(Stuff::Beam, (at, at + 0.75), v, high, high + 0.75);
        }
    }
    // The wheel, standing in the plane that faces the mouth.
    let half_way = (shaft.y - 0.25, shaft.y + 0.25);
    it.block(Stuff::Beam, u, half_way, head, head + 0.75);
    for i in 0..24 {
        let turn = Vec2::from_angle(i as f32 / 24.0 * std::f32::consts::TAU) * 2.25;
        let (u, y) = (snap(shaft.x + turn.x), snap(head + 2.75 + turn.y));
        it.block(Stuff::Iron, (u - 0.25, u + 0.25), half_way, y - 0.25, y + 0.25);
    }
    it.block(Stuff::Iron, (shaft.x - 0.25, shaft.x + 0.25), half_way, head + 0.75, head + 4.75);
    it.block(Stuff::Iron, (shaft.x - 2.0, shaft.x + 2.0), half_way, head + 2.5, head + 3.0);

    // Where the lamps hang: along the way, and four in the great hall. The first at the mouth.
    let lamps = [
        (1.25, -12.0, low),
        (-4.0, -2.25, low),
        (10.25, -9.0, low),
        (-6.0, 3.75, middle),
        (3.0, 11.75, middle),
        (-12.75, 11.75, middle),
        (-15.75, -3.5, top),
        (-7.0, -10.25, top),
        (1.5, -7.5, top),
        (13.0, -7.5, top),
        (1.5, 7.5, top),
        (13.0, 8.5, top),
    ];
    for (u, v, floor) in lamps {
        // A crooked stake, the lamp hangs from its arm.
        it.block(Stuff::Beam, (u - 0.25, u), (v - 0.25, v), floor, floor + 2.5);
        it.block(Stuff::Beam, (u - 0.25, u + 0.5), (v - 0.25, v), floor + 2.25, floor + 2.5);
    }
    let lamps: Vec<Vec3> = lamps.iter().map(|(u, v, floor)| it.point(*u + 0.25, *v - 0.125, *floor + 1.6)).collect();

    // The way in, point by point, and the air shaft.
    let at = |u: f32, v: f32, y: f32| (u, v, y);
    let way = [
        at(0.0, -13.0, low),
        at(0.0, -9.5, low),
        at(7.5, -9.5, low),
        at(8.0, -8.2, low),
        at(8.0, 3.5, middle),
        at(8.0, 5.0, middle),
        at(2.0, 6.0, middle),
        at(-4.0, 9.0, middle),
        at(-11.0, 11.0, middle),
        at(-14.25, 10.75, middle),
        at(-14.25, -3.5, top),
        at(-12.5, -3.5, top),
        at(-8.0, -5.0, top),
        at(-2.0, -5.5, top),
        at(0.5, -5.5, top),
    ];
    let mut points = vec![it.outside(0.0, stairs - 0.5)];
    points.extend(way.iter().map(|(u, v, y)| it.point(*u, *v, *y)));
    let hidden = vec![it.outside(0.0, EDGE.1.y + 4.0), it.point(shaft.x, SHAFT.1.y + 1.5, CROWN), it.point(shaft.x, shaft.y, CROWN), it.point(shaft.x, shaft.y, top)];
    let keep = it.point(7.0, 0.0, top);
    (it.great.way, it.great.hidden, it.great.keep, it.great.lamps) = (points, hidden, keep, lamps);
}

/// Posts and beam across a hall that runs across: the beam goes towards its back.
fn set_along(it: &mut Builder, u: f32, v: (f32, f32), floor: f32, high: f32) {
    for at in [v.0, v.1 - 0.5] {
        it.block(Stuff::Wood, (u, u + 0.5), (at, at + 0.5), floor, floor + high);
    }
    it.block(Stuff::Beam, (u, u + 0.5), v, floor + high, floor + high + 0.5);
}

/// One list for each level: lizards in the ground, and what walks over it.
fn posts(great: &Great, rng: &mut Rng) -> Vec<Vec<Post>> {
    let s = side(great.seed);
    let mut at = |u: f32, v: f32, who: Dweller| (vec2(u * s + rng.range(-0.3, 0.3), v + rng.range(-0.3, 0.3)), Some(who));
    use Dweller::{Lizard, Scorpion, Whirl};
    vec![
        // The first, beside the lamp of the mouth.
        vec![at(0.0, -9.25, Lizard), at(-9.0, -4.0, Scorpion)],
        vec![at(-4.0, 7.5, Lizard), at(4.0, 6.5, Scorpion), at(1.0, 10.0, Whirl)],
        vec![at(-8.0, -7.5, Lizard), at(-5.0, -3.5, Lizard)],
    ]
}

fn spot(great: &Great, what: &str) -> Option<(Vec3, Vec3)> {
    let way = &great.way;
    let lamp = |i: usize| great.lamps[i];
    let local = |u: f32, v: f32, y: f32| {
        let p = great.world(vec2(u * side(great.seed), v));
        vec3(p.x, great.at.y + y, p.y)
    };
    Some(match what {
        "gate" => (way[0].lerp(way[1], 0.6) + Vec3::Y * 0.5, way[1]),
        "night" => (way[0] + (way[0] - way[1]).with_y(0.0).normalize_or_zero() * 4.0, way[1]),
        "first" => (way[3], lamp(1)),
        "second" => (way[8], lamp(4)),
        "third" => (local(-13.0, -3.0, LEVELS[2]), local(-3.0, -9.0, LEVELS[2])),
        "hall" | "lit" => (local(1.0, -6.0, LEVELS[2]), local(12.0, 5.0, LEVELS[2])),
        "hidden" => (local(14.0, 30.0, 0.0), local(10.0, 5.0, CROWN)),
        "shaft" => (great.hidden[1], great.hidden[3]),
        _ => return None,
    })
}

/// The floor of the great hall of a mine: two corners, in the frame of the place.
pub fn hall(great: &Great) -> (Vec2, Vec2) {
    let s = side(great.seed);
    let (a, b) = (vec2(HALL.0.x * s, HALL.0.y), vec2(HALL.1.x * s, HALL.1.y));
    (a.min(b), a.max(b))
}
