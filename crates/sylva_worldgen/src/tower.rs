//! An old broken watchtower with its chest at the top. It is a list of blocks: what one stands on
//! (`columns`) and what is drawn (`assembly`) both come from it, so they cannot disagree.
//!
//! The way up, seen from the road: a stair outside, a door at 6 m into a room full of rubble, a
//! stair along its walls, out through a breach at 11 m, and ledges to the top at 15 m. A gallery
//! juts out at 9 m all around, under which hands find no way on: the walls cannot simply be
//! climbed to the top.

use crate::noise::hash;
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use glam::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::sync::LazyLock;

/// The voxel it is drawn with. Every block ends on a multiple of it.
pub const STEP: f32 = 0.25;
/// The room of rubble, and the top where one stands.
pub const FLOOR: f32 = 6.0;
pub const TOP: f32 = 15.0;
/// Nothing of it reaches further from its middle.
const REACH: f32 = 5.0;
/// How far its foot goes into the ground.
const SUNK: f32 = -1.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stuff {
    Wall,
    Stair,
    Ledge,
    Rubble,
    Wood,
}

/// A block, from corner to corner, in the own axes of the tower: `y` up from its foot.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub min: Vec3,
    pub max: Vec3,
    pub stuff: Stuff,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower {
    pub at: Vec3,
    pub yaw: f32,
}

static BLOCKS: LazyLock<Vec<Block>> = LazyLock::new(blocks);

/// Where one walks to get to the top: the own spots of the way, the height of the feet there, and
/// whether one jumps to get there.
pub const WAY: [(f32, f32, f32, bool); 17] = [
    (-6.0, 4.25, 0.0, false),
    (-0.25, 4.25, 2.75, false),
    (2.25, 4.25, 3.25, true),
    (4.25, 4.25, 4.0, false),
    (4.25, -0.25, 6.0, false),
    (4.25, -1.25, 6.0, false),
    (2.0, -1.25, 6.0, false),
    (2.0, 2.0, 6.5, false),
    (-2.0, 2.0, 8.25, false),
    (-2.0, 0.5, 8.75, false),
    (-2.0, -2.0, 9.5, true),
    (0.75, -2.0, 10.75, false),
    (0.75, -4.25, 10.75, false),
    (-0.75, -4.25, 11.25, false),
    (-4.25, -4.25, 12.5, true),
    (-4.25, 2.25, 15.0, false),
    (-1.0, 2.25, 15.0, false),
];

fn blocks() -> Vec<Block> {
    use Stuff::*;
    let mut all = Vec::new();
    let mut add = |x: (f32, f32), z: (f32, f32), y: (f32, f32), stuff| all.push(Block { min: vec3(x.0, y.0, z.0), max: vec3(x.1, y.1, z.1), stuff });
    // The stump, full of what fell into it.
    add((-2.75, 2.75), (-2.75, 2.75), (SUNK, FLOOR), Rubble);
    // Walls, with slits to the front, a door to the right and a breach at the back.
    add((-3.5, -0.25), (2.75, 3.5), (SUNK, TOP - 0.5), Wall);
    add((0.25, 3.5), (2.75, 3.5), (SUNK, TOP - 0.5), Wall);
    for (low, high) in [(SUNK, 7.0), (8.25, 11.25), (12.5, TOP - 0.5)] {
        add((-0.25, 0.25), (2.75, 3.5), (low, high), Wall);
    }
    add((-3.5, -2.75), (-2.75, 2.75), (SUNK, TOP - 0.5), Wall);
    add((2.75, 3.5), (-2.75, -2.0), (SUNK, TOP - 0.5), Wall);
    add((2.75, 3.5), (-0.5, 2.75), (SUNK, TOP - 0.5), Wall);
    add((2.75, 3.5), (-2.0, -0.5), (SUNK, FLOOR), Wall);
    add((2.75, 3.5), (-2.0, -0.5), (8.75, TOP - 0.5), Wall);
    add((-3.5, 0.0), (-3.5, -2.75), (SUNK, TOP - 0.5), Wall);
    add((0.0, 1.5), (-3.5, -2.75), (SUNK, 10.75), Wall);
    add((1.5, 2.5), (-3.5, -2.75), (SUNK, 12.0), Wall);
    add((2.5, 3.5), (-3.5, -2.75), (SUNK, 13.25), Wall);
    // The first stair, along the front, with a piece gone.
    for i in 0..17 {
        if (11..=13).contains(&i) {
            continue;
        }
        let top = if i <= 10 { 0.25 * (i + 1) as f32 } else { 0.25 * (i - 1) as f32 };
        let x = -5.0 + 0.5 * i as f32;
        add((x, x + 0.5), (3.5, 5.0), (SUNK, top), Stair);
    }
    add((3.5, 5.0), (3.5, 5.0), (SUNK, 4.0), Stair);
    for i in 0..8 {
        let z = 3.5 - 0.5 * i as f32;
        add((3.5, 5.0), (z - 0.5, z), (SUNK, 4.25 + 0.25 * i as f32), Stair);
    }
    add((3.5, 5.0), (-2.0, -0.5), (SUNK, FLOOR), Stair);
    // Inside, along the front, the left and the back.
    for i in 0..8 {
        let x = 2.75 - 0.5 * i as f32;
        add((x - 0.5, x), (1.25, 2.75), (FLOOR - 0.5, 6.25 + 0.25 * i as f32), Stair);
    }
    add((-2.75, -1.25), (1.25, 2.75), (FLOOR - 0.5, 8.25), Stair);
    add((-2.75, -1.25), (0.75, 1.25), (FLOOR - 0.5, 8.5), Stair);
    add((-2.75, -1.25), (0.25, 0.75), (FLOOR - 0.5, 8.75), Stair);
    add((-2.75, -1.25), (-1.25, -0.75), (FLOOR - 0.5, 9.25), Stair);
    add((-2.75, -1.25), (-2.75, -1.25), (FLOOR - 0.5, 9.5), Stair);
    for i in 0..5 {
        let x = -1.25 + 0.25 * i as f32;
        add((x, x + 0.25), (-2.75, -1.25), (FLOOR - 0.5, 9.75 + 0.25 * i as f32), Stair);
    }
    add((0.0, 1.5), (-2.75, -1.25), (FLOOR - 0.5, 10.75), Stair);
    // The gallery that juts out all around, and the corbels that carry it.
    for (x, z) in [((-4.75, 4.75), (3.5, 4.75)), ((-4.75, 4.75), (-4.75, -3.5)), ((3.5, 4.75), (-3.5, 3.5)), ((-4.75, -3.5), (-3.5, 3.5))] {
        add(x, z, (9.0, 9.5), Ledge);
    }
    for k in [-3.25, -1.75, -0.25, 1.25, 2.75] {
        for side in [-1.0, 1.0] {
            let out = |a: f32, b: f32| if side < 0.0 { (-b, -a) } else { (a, b) };
            add((k, k + 0.5), out(3.5, 4.25), (8.5, 9.0), Wood);
            add(out(3.5, 4.25), (k, k + 0.5), (8.5, 9.0), Wood);
        }
    }
    // Out through the breach, and the ledges to the top.
    let ledge = |x: (f32, f32), z: (f32, f32), top: f32| Block { min: vec3(x.0, top - 0.75, z.0), max: vec3(x.1, top, z.1), stuff: Stuff::Ledge };
    let mut ledges = vec![ledge((0.0, 1.5), (-5.0, -3.5), 10.75), ledge((-0.5, 0.0), (-5.0, -3.5), 11.0), ledge((-1.0, -0.5), (-5.0, -3.5), 11.25)];
    for (i, top) in [11.75, 12.0, 12.25].into_iter().enumerate() {
        let x = -2.0 - 0.5 * i as f32;
        ledges.push(ledge((x - 0.5, x), (-5.0, -3.5), top));
    }
    ledges.push(ledge((-5.0, -3.5), (-5.0, -3.5), 12.5));
    for i in 0..10 {
        let z = -3.5 + 0.5 * i as f32;
        ledges.push(ledge((-5.0, -3.5), (z, z + 0.5), 12.75 + 0.25 * i as f32));
    }
    ledges.push(ledge((-5.0, -3.5), (1.5, 3.0), TOP));
    all.extend(ledges);
    let mut add = |x: (f32, f32), z: (f32, f32), y: (f32, f32), stuff| all.push(Block { min: vec3(x.0, y.0, z.0), max: vec3(x.1, y.1, z.1), stuff });
    // Timbers under the ledges.
    for (x, z, top) in [(0.5, -4.0, 10.0), (-2.75, -4.0, 11.0), (-4.0, -4.25, 11.75), (-4.0, -1.5, 12.0), (-4.0, 1.0, 13.25)] {
        if z == -4.0 || x == -4.0 && z == -4.25 {
            add((x, x + 0.5), (-4.0, -3.5), (top - 0.5, top), Wood);
        } else {
            add((-4.0, -3.5), (z, z + 0.5), (top - 0.5, top), Wood);
        }
    }
    // The top, out over the front and the right.
    add((-3.5, 4.25), (-3.5, 4.25), (TOP - 0.5, TOP), Ledge);
    // What is left of its parapet. The left side stays open where one comes up.
    for (x, z, high) in [
        ((-3.5, -2.5), (-3.5, -3.0), 1.0), ((-1.25, -0.25), (-3.5, -3.0), 1.0), ((1.0, 2.0), (-3.5, -3.0), 0.5),
        ((3.0, 3.5), (-3.5, -2.5), 1.25), ((3.75, 4.25), (-1.0, 0.0), 1.0), ((3.75, 4.25), (1.25, 2.25), 0.5),
        ((-3.5, -2.5), (3.75, 4.25), 1.0), ((-1.0, 0.25), (3.75, 4.25), 1.0), ((1.5, 2.25), (3.75, 4.25), 0.75),
    ] {
        add(x, z, (TOP, TOP + high), Wall);
    }
    // One corner still stands higher, and carries the lamp.
    add((3.0, 4.25), (3.0, 4.25), (TOP, TOP + 1.75), Wall);
    add((3.25, 4.25), (3.25, 4.25), (TOP + 1.75, TOP + 2.5), Wall);
    add((3.75, 4.25), (3.5, 4.25), (TOP + 2.5, TOP + 3.0), Wall);
    // Fallen stones in the room and at its foot.
    for (x, z, wide, high) in [(0.25, 0.0, 0.75, 0.25), (-0.5, 0.5, 0.5, 0.5), (1.75, 0.75, 0.5, 0.25)] {
        add((x, x + wide), (z, z + wide), (FLOOR, FLOOR + high), Rubble);
    }
    all
}

impl Tower {
    /// The own spot of a point of the world.
    pub fn own(&self, p: Vec2) -> Vec2 {
        let gap = p - vec2(self.at.x, self.at.z);
        let (sin, cos) = self.yaw.sin_cos();
        vec2(cos * gap.x - sin * gap.y, sin * gap.x + cos * gap.y)
    }

    /// A point of the world from an own spot and a height over the foot.
    pub fn out(&self, x: f32, y: f32, z: f32) -> Vec3 {
        let p = crate::detours::turned(self.yaw, vec2(x, z));
        self.at + vec3(p.x, y, p.y)
    }

    /// The chest on its top, and where it faces: whoever comes up from the left.
    pub fn chest(&self) -> (Vec3, f32) {
        let ahead = crate::detours::turned(self.yaw, vec2(-1.0, 0.0));
        (self.out(1.25, TOP, 0.5), (-ahead.x).atan2(-ahead.y))
    }

    /// Bottom and top of all its blocks over a point.
    pub fn columns(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, f32)> {
        let p = self.own(vec2(x, z));
        // As drawn: by whole voxels.
        let snap = |v: f32| ((v / STEP).floor() + 0.5) * STEP;
        let (p, foot) = (vec2(snap(p.x), snap(p.y)), self.at.y);
        let blocks: &[Block] = if p.abs().max_element() > REACH { &[] } else { &BLOCKS };
        blocks.iter().filter(move |b| p.x > b.min.x && p.x < b.max.x && p.y > b.min.z && p.y < b.max.z).map(move |b| (foot + b.min.y, foot + b.max.y))
    }

    /// Its stones, turned as it stands, around its foot.
    pub fn assembly(&self) -> Assembly {
        let low = vec3(-REACH, SUNK, -REACH);
        let cells = |v: f32| (v / STEP).round() as i32;
        let size = IVec3::new(cells(REACH * 2.0), cells(TOP + 3.0 - SUNK), cells(REACH * 2.0));
        let mut stuff = vec![None; (size.x * size.y * size.z) as usize];
        let index = |p: IVec3| ((p.z * size.y + p.y) * size.x + p.x) as usize;
        for block in BLOCKS.iter() {
            let at = |v: Vec3| IVec3::new(cells(v.x - low.x), cells(v.y - low.y), cells(v.z - low.z));
            let (from, to) = (at(block.min), at(block.max).min(size));
            for z in from.z..to.z {
                for y in from.y..to.y {
                    for x in from.x..to.x {
                        stuff[index(IVec3::new(x, y, z))] = Some(block.stuff);
                    }
                }
            }
        }
        let salt = (self.at.x * 3.0) as i32;
        let filled = |p: IVec3| p.cmpge(IVec3::ZERO).all() && p.cmplt(size).all() && stuff[index(p)].is_some();
        let model = VoxelModel::from_fn(size, |p| {
            let kind = stuff[index(p)]?;
            let y = SUNK + (p.y as f32 + 0.5) * STEP;
            let open = |way: IVec3| !filled(p + way);
            // Courses of stone two voxels high, each stone five long, set off row by row. A stone
            // is of one tone, so that the courses can be read from the road.
            let course = p.y / 2;
            let along = p.x + p.z + course % 2 * 2 + (hash(course, salt, 3) * 2.0) as i32;
            let stone = hash(along.div_euclid(5), course, salt);
            let joint = along.rem_euclid(5) == 0;
            let (x, z) = (low.x + (p.x as f32 + 0.5) * STEP, low.z + (p.z as f32 + 0.5) * STEP);
            // Long and short blocks up each corner, a band of dark stone here and there, and
            // blind windows.
            let corner = x.abs().min(z.abs()) > if course / 2 % 2 == 0 { 2.5 } else { 3.0 } && x.abs().max(z.abs()) < 3.5;
            let band = (3.0..3.25).contains(&y) || (12.5..12.75).contains(&y);
            let across = if x.abs() > z.abs() { z } else { x };
            let blind = |low: f32, at: f32| (across - at).abs() < 0.25 && (low..low + 1.25).contains(&y) && x.abs().max(z.abs()) > 3.25;
            let window = blind(2.5, -1.5) || blind(2.5, 1.5) || blind(7.0, -1.25) || blind(12.5, 1.25) || blind(11.0, -1.0);
            let sill = |low: f32, at: f32| (across - at).abs() < 0.5 && (low - 0.25..low).contains(&y) && x.abs().max(z.abs()) > 3.25;
            let ledge_of = sill(2.5, -1.5) || sill(2.5, 1.5) || sill(7.0, -1.25) || sill(12.5, 1.25) || sill(11.0, -1.0);
            let moss = hash(p.x / 3, p.y / 2, p.z / 3 + salt);
            let damp = 1.0 - (y / 5.0).clamp(0.0, 1.0);
            let lies = open(IVec3::Y);
            Some(match kind {
                Stuff::Wood => if hash(p.x, p.y, p.z) > 0.7 { Mat::Bark } else { Mat::BarkDark },
                Stuff::Rubble if lies && y > 0.0 => match stone {
                    v if v > 0.75 => Mat::Rock,
                    v if v > 0.35 => Mat::Earth,
                    _ => Mat::RockDark,
                },
                // Treads catch the light, and show the way.
                Stuff::Stair | Stuff::Ledge if lies && y > 0.0 => if moss > 0.9 { Mat::Moss } else if stone > 0.7 { Mat::Rock } else { Mat::Path },
                Stuff::Ledge => if open(IVec3::NEG_Y) || joint && p.y % 2 == 0 { Mat::RockDark } else { Mat::Path },
                _ if lies && moss > 0.45 => if moss > 0.7 { Mat::Moss } else { Mat::MossDark },
                _ if window => Mat::Ink,
                _ if ledge_of => Mat::Path,
                _ if moss + damp * 0.6 > 1.12 => if p.y % 2 == 0 { Mat::Moss } else { Mat::MossDark },
                _ if corner => if joint || p.y % 4 == 0 { Mat::Rock } else { Mat::Path },
                _ if band => Mat::RockDark,
                _ if joint && p.y % 2 == 0 => Mat::RockDark,
                _ if stone > 0.72 => Mat::RockDark,
                _ => Mat::Rock,
            })
        });
        let mut out = Assembly::default();
        let turn = Quat::from_rotation_y(self.yaw);
        out.push(Part::new(model, -low / STEP, Vec3::ZERO, turn, STEP));
        // Ivy that hangs from the gallery and the top, never where one walks.
        for i in 0..22 {
            let dice = |n: i32| hash(i, n + salt, 71);
            let side = i % 4;
            let (high, out_to) = if i < 14 { (9.0, 4.75) } else { (TOP - 0.5, 3.5) };
            let along = dice(1) * 7.0 - 3.5;
            let spot = match side {
                0 => vec2(along, out_to),
                1 => vec2(out_to, along),
                2 => vec2(along, -out_to),
                _ => vec2(-out_to, along),
            };
            let long = 4 + (dice(2) * if i < 14 { 9.0 } else { 6.0 }) as i32;
            let vine = VoxelModel::from_fn(IVec3::new(3, long, 2), |p| {
                let keep = hash(p.x + i * 3, p.y, p.z) > 0.35 + (long - p.y) as f32 / long as f32 * 0.4;
                (p.x == 1 && p.z == 0 || keep).then_some(if hash(p.x, p.y / 2, i) > 0.5 { Mat::LeafDark } else { Mat::LeafMid })
            });
            let at = turn * vec3(spot.x, high, spot.y);
            out.push(Part::new(vine, vec3(1.5, long as f32, 1.0), at, turn * Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2), 0.16));
        }
        // Stones that came down around its foot.
        for i in 0..14 {
            let dice = |n: i32| hash(i, n + salt, 72);
            let spot = Vec2::from_angle(i as f32 * 0.45 + dice(1) * 0.3) * (5.6 + dice(2) * 1.4);
            // The way to the first stair stays clear.
            if spot.x < -3.0 && spot.y > 2.0 {
                continue;
            }
            let wide = 3 + (dice(3) * 4.0) as i32;
            let rock = VoxelModel::from_fn(IVec3::new(wide, wide / 2 + 2, wide), |p| {
                let q = (p.as_vec3() + 0.5) / vec3(wide as f32, (wide / 2 + 2) as f32, wide as f32) * 2.0 - 1.0;
                (q.length() < 1.15).then_some(if p.y > wide / 2 && dice(4) > 0.4 { Mat::Moss } else if hash(p.x / 2, p.y, p.z / 2) > 0.6 { Mat::RockDark } else { Mat::Rock })
            });
            let at = turn * vec3(spot.x, -0.15, spot.y);
            out.push(Part::new(rock, vec3(wide as f32 / 2.0, 0.0, wide as f32 / 2.0), at, Quat::from_euler(glam::EulerRot::YXZ, dice(5) * 6.0, dice(6) * 0.4, dice(7) * 0.4), 0.18));
        }
        out
    }

    /// Where its lamp hangs, over the corner that stands highest.
    pub fn lamp(&self) -> Vec3 {
        self.out(4.0, TOP + 3.0, 3.9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every block ends on a voxel, so that what is drawn is what is stood on.
    #[test]
    fn blocks_are_whole_voxels() {
        for block in BLOCKS.iter() {
            for v in [block.min, block.max].into_iter().flat_map(|v| v.to_array()) {
                assert!((v / STEP - (v / STEP).round()).abs() < 1e-4, "{block:?}");
            }
            assert!(block.min.cmplt(block.max).all(), "{block:?}");
            assert!(block.min.x >= -REACH && block.max.x <= REACH && block.min.z >= -REACH && block.max.z <= REACH, "{block:?}");
        }
    }

    #[test]
    fn it_is_tall_and_stands_where_it_is_turned() {
        let tower = Tower { at: vec3(10.0, 2.0, -5.0), yaw: 0.7 };
        let p = tower.out(4.25, 0.0, 4.25);
        assert!(tower.own(vec2(p.x, p.z)).distance(vec2(4.25, 4.25)) < 1e-4);
        let high = BLOCKS.iter().map(|b| b.max.y).fold(0.0, f32::max);
        assert!((14.0..=18.0).contains(&high));
        assert!(tower.columns(p.x, p.z).any(|(_, top)| (top - 6.0).abs() < 1e-4));
    }

    /// Whoever falls anywhere on it or in it can walk and drop out again: no spot shuts one in.
    #[test]
    fn nobody_is_shut_in() {
        let tower = Tower { at: Vec3::ZERO, yaw: 0.0 };
        const SIDE: i32 = 56;
        let middle = |i: i32| (i - SIDE / 2) as f32 * STEP + STEP / 2.0;
        let cell: Vec<Vec<(f32, f32)>> = (0..SIDE * SIDE).map(|i| tower.columns(middle(i % SIDE), middle(i / SIDE)).collect()).collect();
        // The ground, as the rules have it: the highest thing under one's head.
        let floor = |i: i32, feet: f32| cell[i as usize].iter().filter(|(bottom, _)| feet + 1.8 > *bottom).map(|(_, top)| *top).fold(0.0, f32::max);
        let key = |i: i32, h: f32| (i, (h / STEP).round() as i32);
        // Where one can be: the ground and every top with room to stand, then all that leads there.
        let mut spots: Vec<(i32, f32)> = Vec::new();
        for i in 0..SIDE * SIDE {
            for h in cell[i as usize].iter().map(|(_, top)| *top).chain([0.0]) {
                if cell[i as usize].iter().all(|(bottom, top)| *bottom >= h + 1.8 || *top <= h + 1e-3) {
                    spots.push((i, h));
                }
            }
        }
        let steps = |(i, h): (i32, f32)| {
            let (x, z) = (i % SIDE, i / SIDE);
            [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)].into_iter().filter(|(x, z)| (0..SIDE).contains(x) && (0..SIDE).contains(z)).filter_map(move |(x, z)| {
                let to = z * SIDE + x;
                let next = floor(to, h);
                (next - h <= 0.55).then_some((to, next))
            })
        };
        let mut before: std::collections::HashMap<_, Vec<_>> = Default::default();
        for &spot in &spots {
            for (to, next) in steps(spot) {
                before.entry(key(to, next)).or_default().push(key(spot.0, spot.1));
            }
        }
        let outside = |i: i32| vec2(middle(i % SIDE), middle(i / SIDE)).abs().max_element() > 6.0;
        let mut out: std::collections::HashSet<_> = spots.iter().filter(|(i, h)| *h == 0.0 && outside(*i)).map(|(i, h)| key(*i, *h)).collect();
        let mut next: Vec<_> = out.iter().copied().collect();
        while let Some(here) = next.pop() {
            for &from in before.get(&here).into_iter().flatten() {
                if out.insert(from) {
                    next.push(from);
                }
            }
        }
        let shut: Vec<_> = spots.iter().filter(|(i, h)| !out.contains(&key(*i, *h))).map(|(i, h)| (middle(i % SIDE), middle(i / SIDE), *h)).collect();
        assert!(shut.is_empty(), "{} spots: {:?}", shut.len(), &shut[..shut.len().min(12)]);
    }
}
