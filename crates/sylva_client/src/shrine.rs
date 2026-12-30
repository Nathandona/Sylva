//! The cursed shrine to the eye: a ring of leaning stones, the tall figure that holds a chest in
//! its body, three bowls on short pillars, and what was left there by those who tried before. All
//! it does is read from the `Shrine` the rules keep. Awake, the shutters over the chest stand open
//! and pale motes rise around the figure; asleep, they are shut and nothing moves. Also the views
//! `shrine-*` of `--capture` and `--try shrine`.

use crate::{
    camera::Orbit,
    capture::{Capture, View},
    effects::{Chips, spark},
    look::Ink,
    magic::Shines,
    meshing::{Strokes, mesh_of, standing},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Intent, Place, Player, SimSystems,
    fight::Vitals,
    hours::Clock,
    loot::{Fallen, Gift},
    region::Regions,
    shrine::{Cursed, Rising, SHRINE_CHEST, Share, Shrine, Stage, WARNS, wave},
    wild::Lair,
};
use sylva_worldgen::{
    Assembly, Biome, Find, FindKind, Law, Mat, Part, RegionId, Site, Terrain, VoxelModel,
    detours::turned,
    noise::hash,
    shrine::{BOWLS, FIGURE, RING, STONES, lean, stone},
};

pub struct ShrinePlugin;

impl Plugin for ShrinePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, figure, bowls, warnings).chain().after(SimSystems));
    }
}

const VOXEL: f32 = 0.09;
const FINE: f32 = 0.055;
/// Height of the mouth of a bowl over its ground.
const BOWL_HIGH: f32 = 1.02;

/// Part of a shrine, which goes with its region.
#[derive(Component)]
struct Stands(RegionId);

/// A stone shutter before the chest, on the left (-1) or the right (1).
#[derive(Component)]
struct Shutter(RegionId, f32);

#[derive(Component)]
struct Lid(RegionId);

/// The light of a figure that is awake.
#[derive(Component)]
struct Awake(RegionId);

/// What the chest holds, seen when it stands open.
#[derive(Component)]
struct Hoard(RegionId);

/// One of the three marks over the chest, which burn as the chest grows richer.
#[derive(Component)]
struct Mark(RegionId, u8);

/// A shard that goes around the head of the figure.
#[derive(Component)]
struct Shard(RegionId, u8, Vec3);

/// The faint light the figure gives while it is awake.
#[derive(Component)]
struct Breath(RegionId);

#[derive(Component)]
struct Flame {
    region: RegionId,
    bowl: u8,
    law: Law,
    at: Vec3,
}

/// Where one is about to climb out.
#[derive(Component)]
struct Warning(Rising);

fn put(out: &mut Assembly, size: [i32; 3], pivot: [f32; 3], at: Vec3, turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) {
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), at, turn, voxel));
}

/// The grey of old stone, with moss where it is low and dark where it cracked.
fn old_stone(p: IVec3, low: i32, salt: i32) -> Mat {
    let v = hash(p.x / 3 + p.z * 7, p.y / 4, salt);
    match () {
        _ if p.y < low + (hash(p.x / 2, p.z / 2, salt + 1) * 7.0) as i32 => if v > 0.5 { Mat::Moss } else { Mat::MossDark },
        _ if v > 0.94 => Mat::MossDark,
        _ if v < 0.48 => Mat::RockDark,
        _ => Mat::Rock,
    }
}

/// One stone of the ring: a slab that narrows to a broken top, with a mark cut into the face that
/// looks into the ring (-z).
fn standing_stone(tall: f32, salt: i32) -> Assembly {
    let mut out = Assembly::default();
    let high = (tall / VOXEL) as i32;
    put(&mut out, [13, high + 4, 7], [6.5, 4.0, 3.5], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let t = (p.y - 4).max(0) as f32 / high as f32;
        let half = 6.3 - t * 2.6 - hash(p.y / 6, salt, 2) * 1.1;
        let deep = 3.4 - t * 1.3;
        let x = p.x as f32 - 6.0 - (hash(salt, p.y / 9, 3) - 0.5);
        let z = p.z as f32 - 3.0;
        // A slanted, broken top.
        let top = high as f32 + 3.0 - (x + 6.0) * if salt % 2 == 0 { 0.55 } else { 0.25 } - hash(p.x / 2, p.z / 2, salt) * 3.0;
        if x.abs() > half || z.abs() > deep || p.y as f32 > top || x.abs() + z.abs() > half + deep - 1.6 {
            return None;
        }
        // Three strokes of a mark nobody reads any more.
        let (mx, my) = (x.round() as i32, p.y - 4 - high * 5 / 9);
        let cut = z < -deep + 1.2 && ((my.abs() <= 4 && mx == 0) || (my == 3 && mx.abs() <= 2) || (my == -2 - mx.abs() / 2 && mx.abs() <= 3 && salt % 3 != 0));
        Some(if cut { Mat::Ink } else { old_stone(p, 5, salt) })
    });
    // Fallen splinters at its foot.
    for i in 0..3 {
        let dice = |n: i32| hash(salt + i, n, 4);
        let at = Vec3::new((dice(0) - 0.5) * 1.7, 0.02, (dice(1) - 0.5) * 1.2 - 0.3);
        put(&mut out, [4, 3, 4], [2.0, 1.0, 2.0], at, Quat::from_rotation_y(dice(2) * TAU) * Quat::from_rotation_z(dice(3) - 0.5), VOXEL, |p| {
            ((p.y < 2 || p.x > 1) && (p.x + p.z) % 6 != 0).then_some(old_stone(p, 1, salt + i))
        });
    }
    out
}

/// The heights of the chest and of the head of the figure.
const CHEST_UP: f32 = 1.05;
const HEAD_UP: f32 = 4.45;

/// The figure without a face: a robe of stone on a stepped foot, a niche in its body, two arms
/// that hold it from the sides, and a deep hood with nothing but dark in it. It looks towards -z.
fn colossus() -> Assembly {
    let mut out = Assembly::default();
    // Two steps.
    put(&mut out, [32, 3, 26], [16.0, 0.0, 13.0], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        (!((p.x < 2 || p.x > 29) && (p.z < 2 || p.z > 23)) && hash(p.x / 3, p.z / 3, 81) > 0.06).then_some(old_stone(p, 1, 82))
    });
    put(&mut out, [26, 3, 20], [13.0, 0.0, 10.0], Vec3::Y * 3.0 * VOXEL, Quat::IDENTITY, VOXEL, |p| Some(old_stone(p, 0, 83)));
    // The robe, wide below and narrow at the shoulders, hollow where the chest sits.
    put(&mut out, [24, 38, 16], [12.0, 0.0, 8.0], Vec3::Y * 6.0 * VOXEL, Quat::IDENTITY, VOXEL, |p| {
        let y = p.y as f32;
        let t = y / 38.0;
        let half = 11.6 - t * 4.6 + if y > 26.0 && y < 35.0 { 1.6 } else { 0.0 };
        let deep = 7.8 - t * 2.6;
        let (x, z) = (p.x as f32 - 11.5, p.z as f32 - 7.5);
        let fold = ((p.x as f32 * 1.1).sin() > 0.55 && y < 16.0) as i32 as f32;
        if (x / half).abs().powi(4) + (z / (deep - fold)).abs().powi(4) > 1.0 {
            return None;
        }
        // The niche.
        let arch = y - 6.0 < 15.0 - (x.abs() - 3.0).max(0.0) * 1.4;
        if x.abs() < 6.5 && y > 5.0 && arch && z < 1.0 {
            return None;
        }
        let rim = x.abs() < 7.8 && y > 3.5 && y - 6.0 < 16.5 - (x.abs() - 3.0).max(0.0) * 1.4 && z < -deep + 1.6;
        let back = x.abs() < 6.5 && y > 5.0 && arch && z < 2.0;
        // A cord of carved knots around the waist.
        let cord = (26..28).contains(&p.y) && z < -deep + 2.0;
        Some(match () {
            _ if back => Mat::Ink,
            _ if rim => Mat::RockDark,
            _ if cord => if p.x % 3 == 0 { Mat::Ink } else { Mat::RockDark },
            _ => old_stone(p, 3, 84),
        })
    });
    // Arms that come down from the shoulders and end in hands under the niche.
    for side in [-1.0f32, 1.0] {
        let shoulder = Vec3::new(side * 0.82, 3.2, -0.1);
        let elbow = Vec3::new(side * 0.95, 1.9, -0.5);
        let hand = Vec3::new(side * 0.3, 0.88, -0.78);
        for (from, to, wide) in [(shoulder, elbow, 5), (elbow, hand, 4)] {
            let long = (from.distance(to) / VOXEL) as i32 + 2;
            let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
            put(&mut out, [wide, long, wide], [wide as f32 / 2.0, 1.0, wide as f32 / 2.0], from, turn, VOXEL, |p| Some(old_stone(p + IVec3::Y * 9, 0, 85 + side as i32)));
        }
    }
    // The hood: round outside, a tall dark slot in front, and a point that falls back.
    put(&mut out, [18, 19, 16], [9.0, 0.0, 8.0], Vec3::new(0.0, 43.0 * VOXEL, 0.0), Quat::from_rotation_x(-0.12), VOXEL, |p| {
        let q = Vec3::new(p.x as f32 - 8.5, p.y as f32 - 8.0, p.z as f32 - 7.5);
        let taper = if q.y > 2.0 { 1.0 - (q.y - 2.0) * 0.045 } else { 1.0 };
        let round = (q.x / (8.6 * taper)).powi(2) + (q.y / 10.5).powi(2) + ((q.z - (q.y - 4.0).max(0.0) * 0.45) / (7.8 * taper)).powi(2);
        if round > 1.0 {
            return None;
        }
        let slot = q.x.abs() < 2.6 - (q.y - 2.0).max(0.0) * 0.4 && q.y < 5.5 && q.y > -7.0;
        if slot && q.z < -2.0 {
            return None;
        }
        let brim = q.x.abs() < 4.0 && q.y < 7.0 && q.y > -8.0 && q.z < -4.0;
        Some(if slot && q.z < 0.0 { Mat::Ink } else if brim { Mat::RockDark } else { old_stone(p + IVec3::Y * 30, 0, 87) })
    });
    out
}

/// What shows that the figure is awake: a seam of pale light around the niche, and something that
/// burns low at the back of the hood.
fn glow() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [17, 19, 1], [8.5, 0.0, 0.5], Vec3::new(0.0, 0.9, -0.74), Quat::IDENTITY, VOXEL, |p| {
        let x = (p.x - 8).abs() as f32;
        let arch = |x: f32| 17.6 - (x - 3.0).max(0.0) * 1.4;
        let inside = |x: f32, y: f32| x < 6.6 && y < arch(x) - 1.0 && y > 0.5;
        let y = p.y as f32;
        (!inside(x, y) && x < 8.0 && y < arch(x) && (inside(x - 1.2, y) || inside(x, y - 1.2)) && (p.x + p.y * 3) % 7 != 0).then_some(Mat::Gale)
    });
    put(&mut out, [3, 6, 1], [1.5, 0.0, 0.5], Vec3::new(0.0, 4.05, -0.42), Quat::from_rotation_x(-0.12), VOXEL, |p| ((p.x == 1 || p.y > 0 && p.y < 4)).then_some(Mat::Gale));
    out
}

/// A shutter of stone, half of the arch of the niche. Its pivot is at its outer edge.
fn shutter(side: f32) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [7, 15, 2], [if side < 0.0 { 0.0 } else { 7.0 }, 0.0, 1.0], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let from_middle = if side < 0.0 { 6 - p.x } else { p.x };
        let band = p.y == 3 || p.y == 10;
        ((p.y as f32) < 15.0 - (from_middle as f32 - 3.0).max(0.0) * 1.4).then_some(if band || from_middle == 0 { Mat::RockDark } else { old_stone(p + IVec3::Y * 20, 0, 88) })
    });
    out
}

/// The chest, gold in a dark niche. `lid` is its own part, hinged at the back.
fn chest_body() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [15, 8, 9], [7.5, 0.0, 4.5], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let band = p.x == 1 || p.x == 13 || p.y == 0;
        let lock = p.z == 0 && (p.x - 7).abs() < 2 && p.y > 4;
        Some(match () {
            _ if lock => Mat::Ink,
            _ if band => Mat::Ochre,
            _ if p.y % 3 == 2 => Mat::BarkDark,
            _ => Mat::Bark,
        })
    });
    out
}

fn chest_lid() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [15, 5, 9], [7.5, 0.0, 9.0], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let q = Vec2::new(p.y as f32, p.z as f32 - 4.0);
        let band = p.x == 1 || p.x == 13 || (p.x - 7).abs() < 1;
        (q.x < 5.2 - (q.y / 4.4).powi(2) * 2.2).then_some(if band { Mat::Ochre } else if p.y % 2 == 0 { Mat::Bark } else { Mat::BarkDark })
    });
    out
}

fn hoard() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [13, 4, 7], [6.5, 0.0, 3.5], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let high = 3.6 - ((p.x as f32 - 6.0) / 5.0).powi(2) * 2.0 - ((p.z as f32 - 3.0) / 3.0).powi(2);
        ((p.y as f32) < high + hash(p.x, p.z, 90)).then_some(if hash(p.x + p.y * 13, p.z, 91) > 0.8 { Mat::Glow } else { Mat::Ochre })
    });
    out
}

/// A diamond set in the stone.
fn gem(mat: Mat) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [5, 5, 2], [2.5, 2.5, 1.0], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let d = (p.x - 2).abs() + (p.y - 2).abs();
        (d <= 2).then_some(if d < 2 { mat } else { Mat::Ink })
    });
    out
}

/// A splinter of stone with a pale heart, which hangs in the air.
fn shard() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [3, 9, 3], [1.5, 4.5, 1.5], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let wide = 2 - (p.y - 4).abs() / 2;
        ((p.x - 1).abs() + (p.z - 1).abs() <= wide).then_some(if (p.y - 4).abs() < 2 { Mat::Gale } else { Mat::RockDark })
    });
    out
}

/// A short pillar that carries a wide bowl full of old ash.
fn pillar() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [11, 16, 11], [5.5, 2.0, 5.5], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let q = Vec2::new(p.x as f32 - 5.0, p.z as f32 - 5.0);
        let wide = match p.y { 0..=3 => 5.2, 4 => 4.2, 13..=15 => 3.8, _ => 2.6 };
        (q.x.abs().max(q.y.abs()) < wide && q.length() < wide + 0.9).then_some(if p.y == 4 || p.y == 13 { Mat::RockDark } else { old_stone(p, 4, 92) })
    });
    put(&mut out, [17, 6, 17], [8.5, 0.0, 8.5], Vec3::Y * 14.0 * FINE, Quat::IDENTITY, FINE, |p| {
        let r = Vec2::new(p.x as f32 - 8.0, p.z as f32 - 8.0).length();
        let outer = 4.0 + p.y as f32 * 0.9;
        let inner = if p.y < 2 { -1.0 } else { outer - 2.0 };
        match () {
            _ if r > outer => None,
            _ if p.y == 3 && r <= inner => Some(if hash(p.x, p.z, 93) > 0.6 { Mat::RockDark } else { Mat::Ink }),
            _ if p.y > 3 && r <= inner => None,
            _ if p.y == 5 => Some(Mat::Ink),
            _ if p.y == 3 => Some(Mat::Rock),
            _ => Some(Mat::RockDark),
        }
    });
    out
}

/// The tongue of fire of a curse. Each has a shape of its own as well as a colour.
fn tongue(law: Law) -> Assembly {
    let mut out = Assembly::default();
    let mut blade = |at: Vec3, tall: i32, wide: f32, mat: Mat, core: Mat, bend: f32, salt: i32| {
        let across = (wide * 2.0).ceil() as i32 + 1;
        let mid = (across - 1) as f32 / 2.0;
        put(&mut out, [across + 4, tall, across], [mid + 0.5, 0.0, mid + 0.5], at, Quat::IDENTITY, FINE, |p| {
            let t = p.y as f32 / tall as f32;
            let x = p.x as f32 - mid - bend * t * t * 4.0;
            let r = Vec2::new(x, p.z as f32 - mid).length();
            let thick = wide * (1.0 - t).powf(0.7) * (0.75 + (t * PI).sin() * 0.5);
            let ragged = hash(p.x + salt, p.y, p.z) * t * 1.4;
            (r + ragged < thick + 0.35).then_some(if r < thick * 0.45 && t < 0.45 { core } else { mat })
        });
    };
    match law {
        // A low, broad heat that barely stands.
        Law::Thirst => {
            blade(Vec3::ZERO, 17, 3.4, Mat::Ochre, Mat::Flame, 0.3, 1);
            blade(Vec3::new(0.26, 0.0, 0.1), 10, 1.8, Mat::Ochre, Mat::Ochre, 0.9, 2);
            blade(Vec3::new(-0.24, 0.0, -0.06), 12, 1.6, Mat::Ochre, Mat::Glow, -0.8, 14);
        }
        // One tall tongue that does not move.
        Law::Still => blade(Vec3::ZERO, 20, 3.0, Mat::Cloud, Mat::Glow, 0.0, 3),
        // A ball of fire about to go.
        Law::Burst => {
            blade(Vec3::ZERO, 11, 4.6, Mat::Flame, Mat::Glow, 0.0, 4);
            for (x, z) in [(0.22, 0.0), (-0.18, 0.16), (-0.05, -0.22)] {
                blade(Vec3::new(x, 0.12, z), 7, 1.8, Mat::Flame, Mat::Ember, x * 3.0, 5);
            }
        }
        // Sharp crystals of cold fire.
        Law::Chill => {
            blade(Vec3::ZERO, 16, 2.6, Mat::Ice, Mat::Cloud, 0.0, 6);
            for (x, z) in [(0.2, 0.08), (-0.2, 0.05), (0.02, -0.2)] {
                blade(Vec3::new(x, 0.0, z), 9, 1.6, Mat::Ice, Mat::Ice, x * 2.0, 7);
            }
        }
        // Three thorns that curl.
        Law::Briar => {
            for (x, bend, tall) in [(0.0, 0.5, 17), (-0.18, -1.0, 13), (0.18, 1.1, 11)] {
                blade(Vec3::new(x, 0.0, 0.0), tall, 2.0, Mat::Sprout, Mat::LeafLight, bend, 8);
            }
        }
        // Pulled hard to one side.
        Law::Squall => {
            blade(Vec3::ZERO, 14, 3.4, Mat::Gale, Mat::Cloud, 2.2, 9);
            blade(Vec3::new(0.15, 0.05, 0.12), 9, 1.8, Mat::Gale, Mat::Gale, 2.6, 10);
        }
        // Two tongues that fight each other.
        Law::Restless => {
            blade(Vec3::new(-0.17, 0.0, 0.0), 15, 2.6, Mat::Petal, Mat::Glow, -0.9, 11);
            blade(Vec3::new(0.17, 0.0, 0.0), 12, 2.6, Mat::Petal, Mat::Glow, 0.9, 12);
        }
        // Little flames that climb one over another.
        _ => {
            for (i, x) in [0.0f32, 0.12, -0.1, 0.05].into_iter().enumerate() {
                blade(Vec3::new(x, i as f32 * 0.3, -x * 0.5), 9 - i as i32 * 2, 3.0 - i as f32 * 0.65, Mat::Sprout, Mat::Glow, x * 4.0, 13 + i as i32);
            }
        }
    }
    out
}

/// What was left by those who did not come back for it: a blade in the ground, a shield split in
/// two, a hat, a spilled purse.
fn remains(which: usize) -> Assembly {
    let mut out = Assembly::default();
    match which {
        0 => put(&mut out, [9, 20, 3], [4.5, 5.0, 1.5], Vec3::ZERO, Quat::from_rotation_z(0.3) * Quat::from_rotation_x(-0.15), FINE, |p| {
            let blade = (p.x - 4).abs() < 2 && p.y < 13 && p.z == 1;
            let guard = p.y == 13 && (p.x - 4).abs() < 4;
            let grip = p.x == 4 && p.y > 13 && p.z == 1;
            (blade || guard || grip).then_some(if grip { Mat::BarkDark } else if guard { Mat::Ochre } else if hash(p.x, p.y, 94) > 0.75 { Mat::Earth } else { Mat::RockDark })
        }),
        1 => {
            for (side, lean) in [(-1.0f32, 0.0f32), (1.0, 0.5)] {
                put(&mut out, [6, 2, 12], [if side < 0.0 { 6.0 } else { 0.0 }, 0.0, 6.0], Vec3::new(side * 0.06, 0.02, 0.0), Quat::from_rotation_z(side * lean * 0.4) * Quat::from_rotation_y(lean * 0.3), FINE, |p| {
                    let x = if side < 0.0 { 5 - p.x } else { p.x } as f32;
                    let r = Vec2::new(x, p.z as f32 - 5.5).length();
                    (r < 6.0).then_some(if r > 4.6 { Mat::BarkDark } else if r < 1.6 { Mat::Ochre } else { Mat::Cloth })
                });
            }
        }
        2 => put(&mut out, [15, 6, 15], [7.5, 0.0, 7.5], Vec3::ZERO, Quat::from_rotation_z(0.2), FINE, |p| {
            let r = Vec2::new(p.x as f32 - 7.0, p.z as f32 - 7.0).length();
            let wide = if p.y == 0 { 7.4 } else { 4.4 - p.y as f32 * 0.7 };
            (r < wide && !(p.x > 10 && p.z < 5)).then_some(if p.y == 1 { Mat::BarkDark } else { Mat::Path })
        }),
        _ => {
            put(&mut out, [8, 6, 7], [4.0, 0.0, 3.5], Vec3::ZERO, Quat::from_rotation_z(1.3), FINE, |p| {
                let q = (p.as_vec3() - Vec3::new(3.5, 2.5, 3.0)) / Vec3::new(4.2, 3.2, 3.6);
                (q.length() < 1.0).then_some(if p.x == 6 { Mat::BarkDark } else { Mat::Earth })
            });
            for i in 0..9 {
                let dice = |n: i32| hash(i, n, 95);
                put(&mut out, [2, 1, 2], [1.0, 0.0, 1.0], Vec3::new(-0.3 - dice(0) * 0.45, 0.02, dice(1) * 0.5 - 0.25), Quat::from_rotation_y(dice(2) * TAU), FINE, |_| Some(Mat::Ochre));
            }
        }
    }
    out
}

/// Flat stones set in the ground: a path from the way in, a circle around the middle and the
/// cracks that run from the figure.
fn floor(place: &Place, find: &Find) -> Assembly {
    let mut out = Assembly::default();
    let at = |local: Vec2| {
        let p = find.at.xz() + turned(find.yaw, local);
        Vec3::new(p.x, place.0.terrain.surface(p.x, p.y), p.y) - find.at
    };
    let flag = |out: &mut Assembly, local: Vec2, wide: i32, salt: i32| {
        let turn = Quat::from_rotation_y(hash(salt, 1, 96) * TAU);
        put(out, [wide, 2, wide - 1], [wide as f32 / 2.0, 1.2, (wide - 1) as f32 / 2.0], at(local), turn, VOXEL, |p| {
            let corner = (p.x == 0 || p.x == wide - 1) && (p.z == 0 || p.z == wide - 2);
            let v = hash(p.x / 2 + salt, p.z / 2, 97);
            (!corner && v > 0.08).then_some(if p.y == 1 && v > 0.8 { Mat::MossDark } else if v < 0.45 { Mat::RockDark } else { Mat::Rock })
        });
    };
    // Around the bowls and before the figure.
    for i in 0..22 {
        let turn = i as f32 / 22.0 * TAU;
        flag(&mut out, Vec2::new(turn.sin() * 3.7, turn.cos() * 3.0 + 1.0) + Vec2::new(hash(i, 2, 96) - 0.5, hash(i, 3, 96) - 0.5) * 0.25, 7 + i % 3, i);
    }
    // The way in.
    for i in 0..9 {
        flag(&mut out, Vec2::new((hash(i, 4, 96) - 0.5) * 0.8, -RING - 1.6 + i as f32 * 0.72), 6 + i % 2 * 2, 30 + i);
    }
    // Dark cracks that run out from the figure's foot.
    for arm in 0..7 {
        let mut p = FIGURE - Vec2::Y * 0.9;
        let mut way = Vec2::from_angle(PI + arm as f32 / 6.0 * PI);
        for step in 0..9 + arm % 3 * 3 {
            way = Vec2::from_angle((hash(arm, step, 98) - 0.5) * 1.3).rotate(way);
            p += way * 0.28;
            if p.length() > RING - 0.5 {
                break;
            }
            let along = turned(find.yaw, way);
            put(&mut out, [6, 1, 2], [3.0, 0.4, 1.0], at(p), Quat::from_rotation_y((-along.y).atan2(along.x)), 0.06, |q| Some(if q.x < 2 && step > 6 { Mat::Earth } else { Mat::Ink }));
        }
    }
    out
}

/// How the figure stands: its front to the way in.
fn frame(shrine_at: Vec3, yaw: f32, local: Vec2, land: &Terrain) -> Vec3 {
    let p = shrine_at.xz() + turned(yaw, local);
    Vec3::new(p.x, land.surface(p.x, p.y), p.y)
}

#[allow(clippy::too_many_arguments)]
fn stand(mut commands: Commands, place: Res<Place>, old: Query<(Entity, &Stands)>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    if !place.is_changed() {
        return;
    }
    for (entity, _) in old.iter().filter(|(_, stands)| place.0.site(stands.0).is_none()) {
        commands.entity(entity).despawn();
    }
    for site in place.0.sites().filter(|site| !old.iter().any(|(_, stands)| stands.0 == site.id)) {
        for find in site.finds.iter().filter(|find| find.kind == FindKind::Shrine) {
            raise(&mut commands, &place, site.id, find, &ink, &mut meshes);
        }
    }
}

fn raise(commands: &mut Commands, place: &Place, region: RegionId, find: &Find, ink: &Ink, meshes: &mut Assets<Mesh>) {
    let Some(curses) = place.0.terrain.curses(region) else { return };
    let ink = || MeshMaterial3d(ink.0.clone());
    let turn = Quat::from_rotation_y(find.yaw);
    let ground = |local: Vec2| frame(find.at, find.yaw, local, &place.0.terrain);
    // All that never moves is one shape, so that the shrine costs little to draw.
    let mut still = Assembly::default();
    let mut add = |what: Assembly, at: Transform| {
        let place = Transform::from_translation(at.translation - find.at).with_rotation(at.rotation).with_scale(at.scale).compute_affine();
        for mut part in what.parts {
            part.transform = place * part.transform;
            still.push(part);
        }
    };
    for (i, spot) in STONES.iter().enumerate() {
        let (tall, side, back) = lean(find.at, i);
        let salt = i as i32 + (find.at.x * 3.0) as i32;
        // Its face to the middle of the ring.
        let tilt = Quat::from_rotation_y(find.yaw + spot) * Quat::from_rotation_z(side) * Quat::from_rotation_x(back);
        add(standing_stone(tall, salt), Transform::from_translation(ground(stone(*spot))).with_rotation(tilt));
    }
    add(floor(place, find), Transform::from_translation(find.at));
    let base = ground(FIGURE);
    let place_at = |up: f32, x: f32, z: f32| Transform::from_translation(base + turn * Vec3::new(x, up, z)).with_rotation(turn);
    add(colossus(), place_at(0.0, 0.0, 0.0));
    add(chest_body(), place_at(CHEST_UP, 0.0, -0.44).with_scale(Vec3::splat(1.25)));
    for k in 0..3 {
        let (x, y) = mark_at(k);
        add(gem(Mat::Ink), place_at(y, x, -0.64));
    }
    for bowl in BOWLS {
        add(pillar(), Transform::from_translation(ground(bowl)).with_rotation(turn));
    }
    for (which, local, yaw) in [(0, Vec2::new(-3.9, -1.6), 0.4), (1, Vec2::new(3.6, -2.4), 2.1), (2, Vec2::new(1.3, 2.6), 0.9), (3, Vec2::new(-1.7, 3.1), -0.6)] {
        add(remains(which), Transform::from_translation(ground(local)).with_rotation(Quat::from_rotation_y(find.yaw + yaw)));
    }
    commands.spawn((Stands(region), Mesh3d(meshes.add(standing(&still, Strokes::Short).build())), ink(), Transform::from_translation(find.at)));
    commands.spawn((Stands(region), Awake(region), Mesh3d(meshes.add(mesh_of(&glow()))), ink(), place_at(0.0, 0.0, 0.0), NotShadowCaster));
    commands.spawn((Stands(region), Lid(region), Mesh3d(meshes.add(mesh_of(&chest_lid()))), ink(), place_at(CHEST_UP + 10.0 * FINE, 0.0, -0.44 + 5.6 * FINE).with_scale(Vec3::splat(1.25))));
    commands.spawn((Stands(region), Hoard(region), Mesh3d(meshes.add(mesh_of(&hoard()))), ink(), place_at(CHEST_UP + 9.0 * FINE, 0.0, -0.44), Visibility::Hidden));
    for side in [-1.0, 1.0] {
        commands.spawn((Stands(region), Shutter(region, side), Mesh3d(meshes.add(mesh_of(&shutter(side)))), ink(), place_at(0.99, side * 0.6, -0.68)));
    }
    for k in 0..3u8 {
        let (x, y) = mark_at(k);
        commands.spawn((Stands(region), Mark(region, k), Mesh3d(meshes.add(mesh_of(&gem(Mat::Gale)))), ink(), place_at(y, x, -0.66), Visibility::Hidden));
    }
    let splinter = meshes.add(mesh_of(&shard()));
    for k in 0..5u8 {
        commands.spawn((Stands(region), Shard(region, k, base + Vec3::Y * (HEAD_UP + 0.5)), Mesh3d(splinter.clone()), ink(), Transform::from_translation(base), Visibility::Hidden, NotShadowCaster));
    }
    commands.spawn((Stands(region), Breath(region), Shines(0.0), Transform::from_translation(base + turn * Vec3::new(0.0, 1.5, -1.1)), Visibility::default()));
    for (i, bowl) in BOWLS.iter().enumerate() {
        let mouth = ground(*bowl) + Vec3::Y * BOWL_HIGH;
        let flame = Flame { region, bowl: i as u8, law: curses[i], at: mouth };
        commands.spawn((Stands(region), flame, Shines(0.0), Mesh3d(meshes.add(mesh_of(&tongue(curses[i])))), ink(), Transform::from_translation(mouth).with_scale(Vec3::ZERO), Visibility::Hidden, NotShadowCaster));
    }
}

/// Where the marks over the chest are, to its side and up.
fn mark_at(which: u8) -> (f32, f32) {
    ((which as f32 - 1.0) * 0.36, 2.68 + if which == 1 { 0.1 } else { 0.0 })
}

/// How much the chest holds by now: the rounds that were won.
fn won(shrine: &Shrine) -> u8 {
    match shrine.stage {
        Stage::Calm => shrine.lit,
        Stage::Fighting => shrine.lit.saturating_sub(1),
        _ => 0,
    }
}

fn awake(shrine: &Shrine) -> bool {
    matches!(shrine.stage, Stage::Ready | Stage::Calm | Stage::Fighting)
}

/// The shutters, the lid, the marks, the shards and the motes of the figure.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn figure(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<&Body, With<Player>>,
    shrines: Query<&Shrine>,
    mut shutters: Query<(&Shutter, &mut Transform)>,
    mut lids: Query<(&Lid, &mut Transform), Without<Shutter>>,
    mut shown: Query<(Option<&Hoard>, Option<&Mark>, Option<&Awake>, &mut Visibility), Without<Shard>>,
    mut shards: Query<(&Shard, &mut Transform, &mut Visibility), (Without<Shutter>, Without<Lid>)>,
    mut breaths: Query<(&Breath, &mut Shines)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let of = |region: RegionId| shrines.iter().find(|shrine| shrine.region == region);
    let step = 1.0 - (-3.0 * dt).exp();
    for (shutter, mut drawn) in &mut shutters {
        let Some(shrine) = of(shutter.0) else { continue };
        // Swung out against the sides of the niche, or shut.
        let turn = Quat::from_rotation_y(shrine.yaw) * Quat::from_rotation_y(if awake(shrine) || shrine.stage == Stage::Spent { -shutter.1 * 2.3 } else { 0.0 });
        drawn.rotation = drawn.rotation.slerp(turn, step);
    }
    for (lid, mut drawn) in &mut lids {
        let Some(shrine) = of(lid.0) else { continue };
        let open = if shrine.stage == Stage::Spent { 1.25 } else { 0.0 };
        drawn.rotation = drawn.rotation.slerp(Quat::from_rotation_y(shrine.yaw) * Quat::from_rotation_x(open), step);
    }
    for (hoard, mark, light, mut seen) in &mut shown {
        let wanted = match (hoard, mark, light) {
            // A pile that is there only for a moment: once opened, its pieces lie on the ground.
            (Some(hoard), ..) => of(hoard.0).map(|shrine| won(shrine) >= 3),
            (_, Some(mark), _) => of(mark.0).map(|shrine| won(shrine) > mark.1),
            (.., Some(light)) => of(light.0).map(awake),
            _ => continue,
        };
        let wanted = if wanted == Some(true) { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != wanted {
            *seen = wanted;
        }
    }
    for (shard, mut drawn, mut seen) in &mut shards {
        let Some(shrine) = of(shard.0) else { continue };
        // None, then three, then five: how good the chest has become.
        let many = [0, 1, 3, 5][won(shrine).min(3) as usize];
        let wanted = if shard.1 < many { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != wanted {
            *seen = wanted;
        }
        let turn = t * 0.5 + shard.1 as f32 / many.max(1) as f32 * TAU;
        drawn.translation = shard.2 + Vec3::new(turn.cos() * 1.15, (t * 1.7 + shard.1 as f32).sin() * 0.12, turn.sin() * 1.15);
        drawn.rotation = Quat::from_rotation_y(-turn) * Quat::from_rotation_z(0.25);
    }
    for (breath, mut shines) in &mut breaths {
        let Some(shrine) = of(breath.0) else { continue };
        shines.0 = if awake(shrine) { 2.2 + won(shrine) as f32 * 0.9 + (t * 1.3).sin() * 0.35 } else { 0.0 };
    }
    // Motes that rise around the figure while it is awake.
    if (t * 10.0) as i32 == ((t - dt) * 10.0) as i32 {
        return;
    }
    for shrine in &shrines {
        if !awake(shrine) || !heroes.iter().any(|hero| hero.at.distance(shrine.at) < 70.0) {
            continue;
        }
        *count = (*count + 1) % 100_000;
        let dice = |n: i32| hash(*count, n, 99);
        let out = Vec2::from_angle(dice(1) * TAU) * (0.9 + dice(2) * 0.9);
        let base = frame(shrine.at, shrine.yaw, FIGURE, &place.0.terrain);
        let at = base + Vec3::new(out.x, 0.2 + dice(3) * 2.0, out.y);
        spark(&mut commands, &chips, &ink, Mat::Gale, at, Vec3::new(-out.y * 0.15, 0.7 + dice(4) * 0.5, out.x * 0.15), -0.1, 2.4, 0.11);
    }
}

/// The flames of the lit bowls, and a faint glint in the next one.
#[allow(clippy::too_many_arguments)]
fn bowls(
    mut commands: Commands,
    time: Res<Time>,
    heroes: Query<&Body, With<Player>>,
    shrines: Query<&Shrine>,
    mut flames: Query<(&Flame, &mut Transform, &mut Shines, &mut Visibility)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let puffs = (t * 9.0) as i32 != ((t - dt) * 9.0) as i32;
    for (flame, mut drawn, mut shines, mut seen) in &mut flames {
        let Some(shrine) = shrines.iter().find(|shrine| shrine.region == flame.region) else { continue };
        let lit = flame.bowl < shrine.lit && matches!(shrine.stage, Stage::Fighting | Stage::Calm);
        let next = flame.bowl == shrine.lit && matches!(shrine.stage, Stage::Ready | Stage::Calm);
        let size = if lit { 1.0 } else { 0.0 };
        let grown = drawn.scale.x + (size - drawn.scale.x) * (1.0 - (-7.0 * dt).exp());
        let phase = t * 9.0 + flame.bowl as f32 * 2.1;
        let flicker = if flame.law == Law::Still { 0.0 } else { phase.sin() * 0.08 + (phase * 2.3).sin() * 0.05 };
        drawn.scale = Vec3::new(grown * (1.0 - flicker * 0.5), grown * (1.0 + flicker), grown * (1.0 - flicker * 0.5));
        drawn.rotation = match flame.law {
            Law::Still => Quat::IDENTITY,
            // The wind holds one way.
            Law::Squall => Quat::from_rotation_y(shrine.yaw) * Quat::from_rotation_z(flicker),
            Law::Restless => Quat::from_rotation_y(t * 3.0),
            _ => Quat::from_rotation_y((t * 1.4 + flame.bowl as f32).sin() * 0.8),
        };
        shines.0 = grown * 3.0;
        // One that is out is not drawn at all.
        let wanted = if grown > 0.02 { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != wanted {
            *seen = wanted;
        }
        if !puffs || !(lit || next) || !heroes.iter().any(|hero| hero.at.distance(flame.at) < 55.0) {
            continue;
        }
        *count = (*count + 1) % 100_000;
        let dice = |n: i32| hash(*count, n + flame.bowl as i32 * 7, 100);
        let round = Vec2::from_angle(dice(1) * TAU) * dice(2) * 0.22;
        let at = flame.at + Vec3::new(round.x, 0.12, round.y);
        if next {
            // The next one breathes, to ask for a hand.
            if dice(3) < 0.3 {
                spark(&mut commands, &chips, &ink, Mat::Gale, at, Vec3::Y * 0.35, 0.0, 1.0, 0.04);
            }
            continue;
        }
        let (mat, speed, weight, life) = match flame.law {
            Law::Thirst => (Mat::Ochre, Vec3::new(round.x * 4.0, 0.6, round.y * 4.0), 3.0, 0.9),
            Law::Still => continue,
            Law::Burst => (Mat::Flame, Vec3::new(round.x * 9.0, 2.0 + dice(4), round.y * 9.0), 4.0, 0.6),
            Law::Chill => (Mat::Ice, Vec3::new(round.x * 3.0, 0.7, round.y * 3.0), 1.4, 1.1),
            Law::Briar => (Mat::LeafLight, Vec3::new(round.x, 0.9, round.y), 0.0, 1.0),
            Law::Squall => {
                let way = turned(shrine.yaw, Vec2::X);
                (Mat::Gale, Vec3::new(way.x * 2.4, 0.4 + round.x, way.y * 2.4), 0.0, 0.7)
            }
            Law::Restless => (Mat::Petal, Vec3::new(round.x * 7.0, 0.5 + dice(4) * 1.5, round.y * 7.0), 2.0, 0.7),
            _ => (Mat::Sprout, Vec3::Y * 1.1, -0.3, 1.3),
        };
        spark(&mut commands, &chips, &ink, mat, at + Vec3::Y * 0.2, speed, weight, life, 0.05);
    }
}

/// A ring of broken ground where one is about to climb out.
fn crack(elite: bool) -> Assembly {
    let mut out = Assembly::default();
    let wide = if elite { 25 } else { 19 };
    let mid = wide / 2;
    put(&mut out, [wide, 2, wide], [wide as f32 / 2.0, 0.0, wide as f32 / 2.0], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let q = Vec2::new((p.x - mid) as f32, (p.z - mid) as f32);
        let r = q.length() / mid as f32;
        let turn = q.y.atan2(q.x);
        let spoke = (turn * 5.0 / TAU).fract().abs();
        let rim = (0.78..1.0).contains(&r) && hash(p.x, p.z, 101) > 0.18;
        let inside = r < 0.75 && (spoke < 0.09 + (0.6 - r).max(0.0) * 0.1 || r < 0.28);
        match () {
            _ if p.y == 0 && rim => Some(Mat::Cinnabar),
            _ if p.y == 0 && inside => Some(if r < 0.2 { Mat::Ember } else { Mat::Ink }),
            _ if p.y == 1 && (0.6..0.78).contains(&r) && hash(p.x, p.z, 102) > 0.78 => Some(Mat::Earth),
            _ => None,
        }
    });
    out
}

#[allow(clippy::too_many_arguments)]
fn warnings(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<Clock>,
    shrines: Query<&Shrine>,
    mut marks: Query<(Entity, &Warning, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shapes: Local<Option<[Handle<Mesh>; 2]>>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let all = || shrines.iter().flat_map(|shrine| &shrine.rising);
    for one in all() {
        if marks.iter().any(|(_, mark, _)| mark.0 == *one) {
            continue;
        }
        let shapes = shapes.get_or_insert_with(|| [meshes.add(mesh_of(&crack(false))), meshes.add(mesh_of(&crack(true)))]);
        commands.spawn((Warning(*one), Mesh3d(shapes[one.elite as usize].clone()), MeshMaterial3d(ink.0.clone()), Transform::from_translation(one.at).with_scale(Vec3::ZERO), NotShadowCaster));
    }
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let spits = (t * 16.0) as i32 != ((t - dt) * 16.0) as i32;
    for (entity, mark, mut drawn) in &mut marks {
        let one = mark.0;
        if !all().any(|other| *other == one) {
            // It bursts open.
            for i in 0..16 {
                let dice = |n: i32| hash(i, n, 103);
                let out = Vec2::from_angle(dice(1) * TAU) * (1.0 + dice(2) * 2.0);
                spark(&mut commands, &chips, &ink, if i % 3 == 0 { Mat::RockDark } else { Mat::Earth }, one.at + Vec3::Y * 0.1, Vec3::new(out.x, 2.5 + dice(3) * 2.5, out.y), 11.0, 0.8, 0.09);
            }
            commands.entity(entity).despawn();
            continue;
        }
        let left = (one.when - clock.played) as f32;
        let near = 1.0 - (left / WARNS as f32).clamp(0.0, 1.0);
        // Grows, and beats faster as the time runs out. One that is still far off stays unseen.
        let shown = if left > WARNS as f32 { 0.0 } else { 0.55 + near * 0.45 + (near * near * 40.0).sin() * 0.05 };
        drawn.translation = one.at + Vec3::Y * 0.02;
        drawn.scale = Vec3::new(shown, shown.min(1.0), shown);
        if spits && shown > 0.0 {
            *count = (*count + 1) % 100_000;
            let dice = |n: i32| hash(*count, n, 104);
            let out = Vec2::from_angle(dice(1) * TAU) * dice(2) * 0.45;
            spark(&mut commands, &chips, &ink, if dice(3) > 0.7 { Mat::Cinnabar } else { Mat::Earth }, one.at + Vec3::new(out.x, 0.08, out.y), Vec3::Y * (1.0 + near * 2.5), 8.0, 0.45, 0.06);
        }
    }
}

macro_rules! views {
    ($(($name:literal, $pitch:literal, $back:literal)),*) => {
        pub const VIEWS: &[View] = &[$(
            View { name: $name, at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
            View { name: concat!($name, "-clouds"), at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
            View { name: concat!($name, "-canyon"), at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
            View { name: concat!($name, "-hollow"), at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
        )*];
    };
}

views!(
    ("shrine-road", -0.1, 7.0), ("shrine-near", -0.2, 7.0), ("shrine-one", -0.45, 8.5), ("shrine-three", -0.45, 9.5),
    ("shrine-open", -0.28, 6.0), ("shrine-asleep", -0.2, 7.0), ("shrine-night", -0.1, 7.0)
);

/// The closest region of a land that has a shrine, and the shrine itself.
pub fn closest(land: &Terrain, biome: Biome) -> Option<(Site, Find)> {
    let mut near: Vec<RegionId> = (-9..=9).flat_map(|x| (-9..=9).map(move |y| RegionId::new(x, y))).filter(|id| land.biome(*id) == biome && land.shrine(*id)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    near.into_iter().find_map(|id| {
        let site = Site::new(*land, id);
        let find = site.finds.iter().find(|find| find.kind == FindKind::Shrine)?.clone();
        Some((site, find))
    })
}

fn parted(name: &str) -> (&str, Biome) {
    match () {
        _ if name.ends_with("-clouds") => (name.trim_end_matches("-clouds"), Biome::CloudSea),
        _ if name.ends_with("-canyon") => (name.trim_end_matches("-canyon"), Biome::RedCanyon),
        _ if name.ends_with("-hollow") => (name.trim_end_matches("-hollow"), Biome::Hollow),
        _ => (name, Biome::OldForest),
    }
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    let (rest, biome) = parted(name);
    let what = rest.strip_prefix("shrine-")?;
    let (_, find) = closest(land, biome)?;
    let middle = find.at.xz();
    let beside = |x: f32, y: f32| middle + turned(find.yaw, Vec2::new(x, y));
    let (from, to, back) = match what {
        "road" | "night" => (beside(4.0, -19.0), beside(0.0, 2.0), 7.0),
        "near" | "asleep" => (beside(1.4, -7.4), beside(-0.2, 2.5), 7.0),
        "one" => (beside(1.8, -4.6), beside(-0.3, 1.0), 8.5),
        "three" => (beside(-2.0, -4.8), beside(0.3, 1.0), 9.5),
        "open" => (beside(0.9, -3.0), beside(-0.2, 3.6), 6.0),
        _ => return None,
    };
    let from = if matches!(what, "road" | "night") { crate::detourviews::clear(land, from, to, back) } else { from };
    let way = to - from;
    Some((Vec3::new(from.x, land.surface(from.x, from.y), from.y), (-way.x).atan2(-way.y)))
}

/// Sets the shrine of a view as it is named: lit and fought, opened, or asleep.
#[allow(clippy::too_many_arguments)]
pub fn stage(
    mut staged: Local<Option<&'static str>>,
    mut commands: Commands,
    capture: Res<Capture>,
    place: Res<Place>,
    clock: Res<Clock>,
    mut regions: ResMut<Regions>,
    mut shrines: Query<&mut Shrine>,
    mut heroes: Query<&mut Vitals, With<Player>>,
    left: Query<Entity, Or<(With<Fallen>, With<Cursed>)>>,
) {
    let Some((view, _)) = capture.current() else { return };
    let (rest, biome) = parted(view.name);
    let Some(what) = rest.strip_prefix("shrine-") else { return };
    // Nobody falls while the picture is taken.
    for mut vitals in &mut heroes {
        vitals.health = vitals.health_most;
    }
    if *staged == Some(view.name) {
        return;
    }
    let Some((site, find)) = closest(&place.0.terrain, biome) else { return };
    let Some(mut shrine) = shrines.iter_mut().find(|shrine| shrine.region == site.id) else { return };
    *staged = Some(view.name);
    for entity in &left {
        commands.entity(entity).try_despawn();
    }
    let key = (site.id.x, site.id.y);
    let chest = Lair { region: site.id, which: SHRINE_CHEST };
    regions.shrines.remove(&key);
    regions.opened.remove(&chest);
    (shrine.stage, shrine.lit, shrine.rising, shrine.shares) = (Stage::Ready, 0, Vec::new(), Vec::new());
    match what {
        "one" | "three" => {
            let bowl = if what == "one" { 1 } else { 3 };
            (shrine.stage, shrine.lit) = (Stage::Fighting, bowl);
            shrine.shares.push(Share { player: 0, rounds: bowl - 1, now: true });
            let folk = place.0.terrain.character_at(find.at.xz()).folk();
            for (i, (kind, elite)) in wave(folk, bowl, 1, 1).into_iter().enumerate() {
                let p = shrine.spot(Vec2::new([-1.9, 2.0, -1.2, 3.1, -3.2][i % 5], [-0.6, -0.4, 2.4, 1.6, 0.9][i % 5]));
                let at = Vec3::new(p.x, place.0.terrain.surface(p.x, p.y), p.y);
                // Some are out, the others still show where they come.
                let when = clock.played + if i < bowl as usize { 0.0 } else { WARNS * 0.7 + (i - bowl as usize) as f64 * 0.15 };
                shrine.rising.push(Rising { at, kind, elite, when });
            }
            let p = shrine.spot(Vec2::new(0.2, -3.0));
            let at = Vec3::new(p.x, place.0.terrain.surface(p.x, p.y), p.y);
            shrine.rising.push(Rising { at, kind: folk[0], elite: false, when: clock.played + WARNS * 1.4 });
        }
        "open" => {
            regions.opened.insert(chest);
            shrine.stage = Stage::Spent;
            for (i, rare) in [(0u32, 1.0f32), (1, 0.75), (2, 0.5)] {
                let p = shrine.spot(Vec2::new(i as f32 * 1.1 - 1.1, 2.0));
                let at = Vec3::new(p.x, place.0.terrain.surface(p.x, p.y), p.y);
                let mut luck = sylva_sim::loot::Luck::default();
                commands.spawn(Fallen::new(Gift::Gear(luck.find(rare, i + 1)), at));
            }
        }
        "asleep" => {
            regions.shrines.insert(key, clock.day());
            shrine.stage = Stage::Asleep;
        }
        _ => {}
    }
}

/// `--try shrine`: on the way to the closest one, looking at it.
pub fn try_out(mut place: ResMut<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Intent, &mut Vitals), With<Player>>) {
    let Some((at, yaw)) = spot(&place.0.terrain, "shrine-road") else { return };
    place.0.follow(&[at.xz()]);
    for (mut body, _, mut vitals) in &mut heroes {
        *body = Body { yaw, ..Body::new(at) };
        vitals.return_to(at);
        orbit.yaw = yaw;
    }
}

/// A world with only the ground of a shrine, for the look of its floor in tests.
#[cfg(test)]
fn around(land: &Terrain, find: &Find) -> Place {
    let mut world = sylva_worldgen::World::new(land.seed);
    world.follow(&[find.at.xz()]);
    Place(world)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every curse has a flame of its own, and all of it can be built in every land.
    #[test]
    fn every_curse_has_a_flame_of_its_own() {
        let shapes: Vec<usize> = sylva_worldgen::shrine::CURSES.into_iter().map(|law| mesh_of(&tongue(law)).count_vertices()).collect();
        assert!(shapes.iter().all(|vertices| *vertices > 0));
        for (i, one) in sylva_worldgen::shrine::CURSES.into_iter().enumerate() {
            for other in &sylva_worldgen::shrine::CURSES[i + 1..] {
                assert_ne!(tongue(one).parts.iter().map(|part| part.model.size).collect::<Vec<_>>(), tongue(*other).parts.iter().map(|part| part.model.size).collect::<Vec<_>>(), "{one:?} and {other:?}");
            }
        }
        let land = Terrain { seed: 7 };
        let (_, find) = closest(&land, Biome::OldForest).expect("a shrine in the forest");
        assert!(!floor(&around(&land, &find), &find).parts.is_empty());
    }
}
