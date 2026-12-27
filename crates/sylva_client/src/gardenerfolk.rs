//! The Gardener as it is seen: a colossus made of a pruned tree, ten metres tall. A bent trunk
//! carries a mantle of cloud pads, a porcelain mask too small for it, two great bronze shears in
//! two long arms, a rake and a gourd lamp in two small ones behind, and it walks on a skirt of
//! roots. Everything that hangs from it moves a little late. The rules are in `gardener.rs` of the
//! simulation; what its work puts on the ground is drawn by `gardenermarks.rs`.

use crate::{
    effects::{Chips, spark},
    gardenermarks::{GardenerMarksPlugin, Footprints},
    hero::ramp,
    look::Ink,
    meshing::mesh_of,
};
use bevy::{math::Affine3A, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::Seed,
    fight::{Fighter, Vitals},
    foe::Foe,
    gardener::{Gardener, INTRO, Stroke, Work},
    region::Regions,
};
use sylva_worldgen::{
    Assembly, Dweller, Mat, Part, VoxelModel,
    first_tree::{ARENA_AT, ground_at},
    noise::hash,
};

pub struct GardenerfolkPlugin;

impl Plugin for GardenerfolkPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(GardenerMarksPlugin)
            .add_systems(Startup, carve)
            .add_systems(Update, (dress, left_standing, animate).chain().after(SimSystems));
    }
}

/// Metres of a voxel of its wood, of its leaves, and of its mask.
const WOOD: f32 = 0.13;
const LEAF: f32 = 0.17;
const PORCELAIN: f32 = 0.062;
/// Height of its hips, standing and once rooted.
const HIPS: f32 = 3.4;
const ROOTED: f32 = 1.5;
/// Length of each half of a great arm, and of a small one.
const ARM: f32 = 3.0;
const SMALL: f32 = 1.9;
/// Where its mask lies once its balance breaks, from its middle: `weak_points` of the rules puts
/// what can be struck there.
const FELL: Vec3 = Vec3::new(0.0, 1.0, -4.2);
/// From the grip of a shear blade to its tip.
pub const BLADE: f32 = 5.4;
/// How many roots it walks on.
const ROOTS: usize = 9;
/// Where its pads sit, from the hips, and how wide each is. The first is the one it cuts to bowl.
const PADS: [(Vec3, f32); 7] = [
    (Vec3::new(-3.2, 5.2, 0.3), 2.1),
    (Vec3::new(3.2, 5.0, 0.4), 2.15),
    (Vec3::new(0.5, 6.6, 1.3), 2.55),
    (Vec3::new(-1.7, 3.2, 2.4), 1.6),
    (Vec3::new(1.9, 2.6, 2.4), 1.4),
    (Vec3::new(-4.8, 3.5, 0.2), 1.2),
    (Vec3::new(4.7, 4.0, -0.1), 1.15),
];
/// The joint of each great arm and of each small one, and the neck the mask hangs from.
const SHOULDER: Vec3 = Vec3::new(2.45, 3.6, -0.3);
const HAUNCH: Vec3 = Vec3::new(1.0, 3.2, 1.2);
const NECK: Vec3 = Vec3::new(0.0, 4.05, -1.75);
/// Where its cords hang from.
const CORDS: [(Vec3, f32); 6] = [
    (Vec3::new(-2.6, 4.4, -0.5), 1.9),
    (Vec3::new(2.7, 4.2, -0.4), 2.4),
    (Vec3::new(-1.4, 3.4, -0.5), 1.2),
    (Vec3::new(1.2, 3.2, -0.6), 1.5),
    (Vec3::new(0.3, 5.3, -0.2), 1.1),
    (Vec3::new(-3.4, 3.3, -0.3), 1.3),
];
/// Seconds after it falls at which its mask drops, its first pad flowers, the next ones, and at
/// which it has become a tree.
const DROPS: f32 = 1.0;
const FLOWERS: f32 = 2.5;
const BETWEEN: f32 = 0.45;
pub const TREE: f32 = 6.5;

/// A body that never comes apart into voxels: it ends some other way.
#[derive(Component)]
pub struct Unbroken;

/// A part of the colossus.
#[derive(Component, Clone, Copy, PartialEq)]
enum Limb {
    Root(usize),
    Anchor(usize),
    Hips,
    Trunk,
    Pad(usize),
    Wild(usize),
    Cord(usize),
    /// Left and right half of the mask, as -1 and 1.
    Mask(f32),
    Light,
    Neck,
    /// The halves of the great arms and of the small ones: side, and which half.
    Arm(f32, u8),
    Back(f32, u8),
    Blade(f32),
    Rake,
    Lamp,
    Flame,
}

#[derive(Resource)]
struct Figure {
    parts: Vec<(Limb, Handle<Mesh>)>,
    masks: [[Handle<Mesh>; 2]; 2],
    /// The pads as they are, and in flower.
    pads: Vec<(Handle<Mesh>, Handle<Mesh>)>,
    /// What each seed makes grow on it in the second phase.
    wild: [(Seed, Handle<Mesh>); 5],
}

/// How the whole body holds itself, from its own middle, facing -z. Everything that moves eases
/// from one of these to the next.
#[derive(Clone, Copy)]
pub struct Pose {
    hips: Vec3,
    /// Bent forward, and turned from the hips up.
    bow: f32,
    twist: f32,
    /// Grip and way of each shear blade, left then right, and how much longer it is drawn.
    grips: [Vec3; 2],
    ways: [Vec3; 2],
    long: f32,
    /// Hands of the rake and of the lamp, and the way the rake points.
    rake: Vec3,
    drag: Vec3,
    lamp: Vec3,
    /// Roots spread flat on the ground.
    splay: f32,
    /// The mask broken open.
    apart: f32,
    /// How bright its lamp burns.
    burns: f32,
    /// How far the neck has craned the mask down to the gravel.
    crane: f32,
}

impl Pose {
    fn towards(&mut self, to: &Pose, body: f32, arms: f32) {
        self.hips = self.hips.lerp(to.hips, body);
        self.bow += (to.bow - self.bow) * body;
        self.twist += (to.twist - self.twist) * arms;
        for i in 0..2 {
            self.grips[i] = self.grips[i].lerp(to.grips[i], arms);
            self.ways[i] = self.ways[i].lerp(to.ways[i], arms).normalize_or(to.ways[i]);
        }
        self.long += (to.long - self.long) * arms;
        self.rake = self.rake.lerp(to.rake, arms);
        self.drag = self.drag.lerp(to.drag, arms).normalize_or(to.drag);
        self.lamp = self.lamp.lerp(to.lamp, arms);
        self.splay += (to.splay - self.splay) * body;
        self.apart += (to.apart - self.apart) * body;
        self.burns += (to.burns - self.burns) * arms;
        self.crane += (to.crane - self.crane) * body;
    }

    /// From the space of the trunk to that of the body.
    fn trunk(&self) -> Affine3A {
        Affine3A::from_rotation_translation(Quat::from_rotation_y(self.twist) * Quat::from_rotation_x(-self.bow), self.hips)
    }

    /// At rest: the shears held crossed before it, their tips just over the gravel.
    fn resting() -> Pose {
        let side = |s: f32| Vec3::new(-0.55 * s, -0.36, -0.75).normalize();
        Pose {
            hips: Vec3::Y * HIPS,
            bow: 0.1,
            twist: 0.0,
            grips: [Vec3::new(-2.55, 4.55, -2.1), Vec3::new(2.55, 4.3, -2.1)],
            ways: [side(-1.0), side(1.0)],
            long: 1.0,
            rake: Vec3::new(-2.5, 6.3, 1.2),
            drag: Vec3::new(-0.25, 0.9, 0.35).normalize(),
            lamp: Vec3::new(2.9, 7.0, -0.3),
            splay: 0.0,
            apart: 0.0,
            burns: 1.0,
            crane: 0.0,
        }
    }

    /// A tree, once it is over: still, rooted, its shears laid down.
    fn tree() -> Pose {
        Pose {
            hips: Vec3::Y * (ROOTED + 0.3),
            bow: -0.08,
            grips: [Vec3::new(-3.2, 0.25, -1.0), Vec3::new(3.0, 0.3, -0.4)],
            ways: [Vec3::new(-0.3, 0.0, -0.95).normalize(), Vec3::new(0.45, 0.0, -0.9).normalize()],
            rake: Vec3::new(-2.8, 3.4, 1.6),
            drag: Vec3::new(-0.6, -0.3, 0.7).normalize(),
            lamp: Vec3::new(3.0, 5.4, -0.2),
            splay: 1.0,
            apart: 0.0,
            burns: 0.7,
            ..Pose::resting()
        }
    }
}

/// What the eye remembers of one Gardener.
#[derive(Component)]
pub struct Puppet {
    pose: Pose,
    /// Seconds since it fell.
    fallen: f32,
    stride: f32,
    /// Where the head looks, behind which the body follows.
    look: f32,
    /// The trunk a moment ago, for what hangs from it and lags behind.
    late: Affine3A,
    /// The pad it cut away, growing back from 0 to 1.
    pad: f32,
    /// How far what the seed makes grow has come.
    wild: f32,
    /// Pads already in flower.
    flowered: usize,
}

impl Puppet {
    fn new(pose: Pose, fallen: f32) -> Self {
        Self { late: pose.trunk(), pose, fallen, stride: 0.0, look: 0.0, pad: 1.0, wild: 0.0, flowered: 0 }
    }
}

// Shapes.

fn block(size: [i32; 3], pivot: [f32; 3], at: Vec3, turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) -> Part {
    Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), at, turn, voxel)
}

fn of(parts: Vec<Part>) -> Assembly {
    let mut out = Assembly::default();
    parts.into_iter().for_each(|part| out.push(part));
    out
}

/// Wood along the points of a line, each with its thickness.
fn wood(line: &[(Vec3, f32)], voxel: f32, skin: impl Fn(Vec3) -> Mat) -> Part {
    let low = line.iter().fold(Vec3::MAX, |low, (p, r)| low.min(*p - *r));
    let high = line.iter().fold(Vec3::MIN, |high, (p, r)| high.max(*p + *r));
    let size = ((high - low) / voxel).ceil().as_ivec3() + 1;
    let model = VoxelModel::from_fn(size, |v| {
        let p = low + (v.as_vec3() + 0.5) * voxel;
        line.windows(2)
            .any(|pair| {
                let ((a, thick), (b, thin)) = (pair[0], pair[1]);
                let along = b - a;
                let t = ((p - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                p.distance(a + along * t) < thick + (thin - thick) * t
            })
            .then(|| skin(p))
    });
    Part::new(model, Vec3::ZERO, low, Quat::IDENTITY, voxel)
}

/// Old bark that twists, with a streak of pale dead wood as on a very old pine.
fn bark(p: Vec3) -> Mat {
    let twist = (p.x.atan2(p.z) * 2.0 + p.y * 2.2 + p.z * 0.7).sin();
    let grain = hash((p.x * 4.0) as i32, (p.y * 2.0) as i32, (p.z * 4.0) as i32 + 3);
    match () {
        _ if twist > 0.95 => Mat::Rock,
        _ if twist > -0.45 => Mat::BarkDark,
        _ if grain > 0.86 => Mat::Ink,
        _ => Mat::Bark,
    }
}

/// The trunk from the hips up, with the branches its pads sit on, the cords that bent them, and
/// the knot its mask hangs from.
fn trunk() -> Assembly {
    let bound = |p: Vec3| {
        // Where branches were bent into shape, the cord still cuts into the bark.
        let tied = [(1.0, 0.12), (1.22, -0.1), (2.85, 0.3)].iter().any(|(y, slope): &(f32, f32)| (p.y - y - p.x * slope).abs() < 0.085);
        if tied { Mat::CinnabarDark } else { bark(p) }
    };
    let mut parts = vec![
        wood(&[(Vec3::new(0.0, -0.3, 0.0), 1.15), (Vec3::new(0.45, 1.0, 0.65), 0.92), (Vec3::new(-0.3, 2.3, 0.9), 0.86), (Vec3::new(0.0, 3.3, 0.35), 1.05), (Vec3::new(0.0, 3.85, -0.6), 0.66), (Vec3::new(0.0, 4.05, -1.3), 0.34)], WOOD, bound),
        // The yoke of its shoulders.
        wood(&[(Vec3::new(-2.5, 3.6, -0.3), 0.55), (Vec3::new(-0.8, 3.75, 0.45), 0.62), (Vec3::new(0.9, 3.65, 0.5), 0.6), (Vec3::new(2.5, 3.6, -0.3), 0.55)], WOOD, bark),
        // The head behind the mask.
        wood(&[(Vec3::new(0.0, 4.05, -1.3), 0.42), (Vec3::new(0.0, 4.2, -1.5), 0.3)], WOOD, bark),
    ];
    for (i, (pad, _)) in PADS.iter().enumerate() {
        let from = Vec3::new(pad.x * 0.2, (pad.y * 0.72).min(3.5), 0.45);
        let bend = from.lerp(*pad, 0.55) + Vec3::new(0.0, if i % 2 == 0 { -0.45 } else { 0.35 }, 0.25);
        parts.push(wood(&[(from, 0.36), (bend, 0.24), (*pad - Vec3::Y * 0.2, 0.14)], WOOD, bark));
    }
    // Bare dead tips, pale as old bone, and two great ones that rise like horns.
    let dead = |_: Vec3| Mat::Rock;
    let pale = |p: Vec3| if (p.y * 5.0 + p.x * 3.0).sin() > 0.7 { Mat::RockDark } else { Mat::Cloud };
    for side in [-1.0, 1.0] {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
        parts.push(wood(&[(p(0.6, 3.9, -0.3), 0.36), (p(1.6, 5.1, -0.9), 0.26), (p(1.85, 6.4, -0.8), 0.18), (p(1.3, 7.7, -1.0), 0.06)], WOOD * 0.8, pale));
        parts.push(wood(&[(p(1.62, 5.2, -0.9), 0.17), (p(2.7, 5.7, -1.1), 0.1), (p(3.2, 6.7, -1.1), 0.05)], WOOD * 0.8, pale));
        parts.push(wood(&[(p(1.85, 6.4, -0.8), 0.11), (p(2.4, 7.1, -0.9), 0.05)], WOOD * 0.8, pale));
    }
    parts.push(wood(&[(Vec3::new(-0.3, 4.2, -1.1), 0.16), (Vec3::new(-0.85, 5.0, -1.0), 0.09), (Vec3::new(-0.75, 5.6, -0.8), 0.05)], WOOD * 0.7, dead));
    parts.push(wood(&[(Vec3::new(0.35, 4.2, -1.1), 0.14), (Vec3::new(0.95, 4.7, -1.25), 0.08), (Vec3::new(1.5, 4.65, -1.3), 0.05)], WOOD * 0.7, dead));
    parts.push(wood(&[(Vec3::new(0.3, 3.4, 1.2), 0.3), (Vec3::new(1.0, 4.1, 2.3), 0.12), (Vec3::new(0.9, 5.0, 2.8), 0.05)], WOOD * 0.8, dead));
    of(parts)
}

/// The knot of its hips, where the roots begin.
fn hips() -> Assembly {
    let tied = |p: Vec3| if (p.y - 0.15 - p.z * 0.18).abs() < 0.11 { Mat::CinnabarDark } else { bark(p) };
    of(vec![wood(&[(Vec3::new(0.0, -0.45, 0.0), 0.8), (Vec3::new(0.0, 0.1, 0.0), 1.3), (Vec3::new(0.15, 0.7, 0.2), 0.9)], WOOD, tied)])
}

/// One root it walks on, from the hips out along -z and down to the ground.
fn root(salt: i32) -> Assembly {
    let bend = |k: i32| (hash(salt, k, 77) - 0.5) * 0.6;
    let line = [
        (Vec3::ZERO, 0.5),
        (Vec3::new(bend(1), -0.45, -1.15), 0.36),
        (Vec3::new(bend(2), -1.9, -1.75), 0.23),
        (Vec3::new(bend(3), -2.82, -2.25), 0.2),
        (Vec3::new(bend(4) * 1.4, -2.95, -2.95), 0.08),
    ];
    let toe = [(line[2].0, 0.17), (line[2].0 + Vec3::new(if salt % 2 == 0 { 0.65 } else { -0.65 }, -0.95, -0.45), 0.06)];
    of(vec![wood(&line, WOOD, bark), wood(&toe, WOOD, bark)])
}

/// A long root that creeps out over the gravel once it stays.
fn anchor(salt: i32) -> Assembly {
    let bend = |k: i32| (hash(salt, k, 78) - 0.5) * 1.6;
    of(vec![wood(&[(Vec3::new(0.0, 0.9, -0.6), 0.5), (Vec3::new(bend(1), 0.2, -2.6), 0.32), (Vec3::new(bend(2), 0.05, -4.4), 0.2), (Vec3::new(bend(3), 0.0, -6.0), 0.07)], WOOD, bark)])
}

/// A cloud of needles, flat under and round above, made of one dome and five small ones.
fn pad(wide: f32, salt: i32, top: Mat, mid: Mat, under: Mat) -> Assembly {
    let domes: Vec<(Vec3, f32, f32)> = std::iter::once((Vec3::ZERO, wide * 0.82, wide * 0.55))
        .chain((0..5).map(|k| {
            let angle = k as f32 / 5.0 * TAU + hash(salt, k, 79);
            let far = wide * (0.62 + hash(salt, k, 80) * 0.14);
            (Vec3::new(angle.cos() * far, -wide * 0.04, angle.sin() * far), wide * 0.42, wide * (0.26 + hash(salt, k, 81) * 0.12))
        }))
        .collect();
    let half = (wide * 1.25 / LEAF).ceil() as i32;
    let (under_at, high) = ((wide * 0.14 / LEAF).ceil() as i32, (wide * 0.6 / LEAF).ceil() as i32);
    let size = [half * 2, under_at + high + 1, half * 2];
    of(vec![block(size, [half as f32, under_at as f32, half as f32], Vec3::ZERO, Quat::IDENTITY, LEAF, |v| {
        let p = (v.as_vec3() + 0.5 - Vec3::new(half as f32, under_at as f32, half as f32)) * LEAF;
        let inside = domes.iter().map(|(middle, r, h)| {
            let gap = p - *middle;
            let flat = Vec2::new(gap.x, gap.z).length() / r;
            let up = if gap.y > 0.0 { gap.y / h } else { gap.y / (wide * 0.12) };
            (1.0 - flat * flat - up * up, gap.y / h)
        });
        let (depth, height) = inside.fold((-1.0f32, -1.0f32), |(depth, height), (d, h)| if d > 0.0 { (depth.max(d), height.max(h)) } else { (depth, height) });
        let grain = hash(v.x, v.y * 31 + salt, v.z);
        // A ragged edge of needles.
        (depth > grain * 0.14).then(|| if p.y < LEAF * 0.4 { under } else if height > 0.66 || grain > 0.93 { top } else { mid })
    })])
}

/// Half a porcelain face, long and calm, with its eyes half closed. `side` is -1 or 1; a cracked
/// one has the lines that open in the last phase.
fn mask(side: f32, cracked: bool) -> Assembly {
    const W: i32 = 16;
    const H: i32 = 22;
    // Jagged where it will break.
    let split = |y: i32| 8 + [0, 0, 1, 1, 0, -1, -1, 0, 1, 0, -1][(y as usize) % 11];
    let cracks: [&[(f32, f32)]; 3] = [
        &[(8.0, 21.0), (9.0, 17.0), (8.0, 14.0), (9.5, 10.0), (7.5, 6.0), (8.5, 1.0)],
        &[(9.0, 17.0), (12.0, 15.5), (13.5, 17.0)],
        &[(9.5, 10.0), (12.5, 8.0), (13.0, 5.0)],
    ];
    let line = move |p: Vec2| {
        cracks.iter().any(|path| {
            path.windows(2).any(|pair| {
                let (a, b) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                p.distance(a.lerp(b, t)) < 0.62
            })
        })
    };
    of(vec![block([W, H, 7], [8.0, 11.0, 3.0], Vec3::ZERO, Quat::IDENTITY, PORCELAIN, |v| {
        if (v.x < split(v.y)) != (side < 0.0) {
            return None;
        }
        let (x, y) = (v.x as f32 + 0.5, v.y as f32 + 0.5);
        // Fuller at the brow than at the chin.
        let wide = 7.9 - (1.0 - y / 11.0).max(0.0) * 2.8;
        if ((x - 8.0) / wide).powi(2) + ((y - 11.0) / 11.2).powi(2) > 1.0 {
            return None;
        }
        let front = 1 + (((x - 8.0) / 8.0).powi(2) * 3.2 + ((y - 11.0) / 11.0).powi(2) * 1.2) as i32;
        let nose = (v.x == 7 || v.x == 8) && (8..14).contains(&v.y);
        let lead = if nose { front - 1 } else { front };
        if v.z < lead || v.z > front + 1 {
            return None;
        }
        if v.z > front {
            return Some(Mat::Rock);
        }
        let off = (x - 8.0).abs();
        Some(match v.y {
            // Lowered lids, curved, with a shadow of an eye under them.
            13 if (2.0..6.0).contains(&off) && !nose => Mat::Ink,
            12 if (1.5..2.0).contains(&off) || (6.0..6.6).contains(&off) => Mat::Ink,
            12 if (2.0..5.0).contains(&off) => Mat::RockDark,
            16 if (2.0..5.5).contains(&off) => Mat::Rock,
            7 if nose => Mat::Rock,
            4 if off < 2.0 => Mat::Ink,
            5 if (1.9..2.6).contains(&off) => Mat::Rock,
            18 if off < 1.0 => Mat::Ochre,
            _ if cracked && line(Vec2::new(x, y)) => Mat::Ink,
            _ if hash(v.x, v.y, 13) > 0.9 => Mat::Cloud,
            _ => Mat::Flower,
        })
    })])
}

/// The light behind the mask.
fn glow(wide: f32) -> Assembly {
    let n = (wide / 0.08) as i32 * 2 + 1;
    let middle = n as f32 / 2.0;
    of(vec![block([n, n, n], [middle; 3], Vec3::ZERO, Quat::from_rotation_y(PI / 4.0), 0.08, |v| {
        let p = v.as_vec3() + 0.5 - Vec3::splat(middle);
        let far = p.length() / middle;
        (far < 1.0 && (far > 0.6 || n < 6)).then_some(Mat::Glow)
    })])
}

/// What shines out once the mask is in two: the light and its beams, wide enough to pass the
/// halves and be seen from across the garden.
fn blaze() -> Assembly {
    let beams = (0..12).map(|i| {
        let way = Vec2::from_angle(i as f32 * TAU / 12.0).extend(0.0);
        let far = if i % 2 == 0 { 1.7 } else { 1.05 };
        wood(&[(way * 0.3, 0.09), (way * far, 0.02)], 0.07, |_| Mat::Glow)
    });
    let mut out = of(beams.collect());
    out.parts.extend(glow(0.42).parts);
    out
}

/// Half of an arm, a branch from its joint down along -y, knotted at the end.
fn limb(long: f32, thick: f32, thin: f32, salt: i32, tied: bool) -> Assembly {
    let skin = move |p: Vec3| if tied && (p.y + long * 0.82 + p.x * 0.4).abs() < 0.08 { Mat::CinnabarDark } else { bark(p) };
    let bend = (hash(salt, 1, 82) - 0.5) * thick;
    of(vec![
        wood(&[(Vec3::ZERO, thick), (Vec3::new(bend, -long * 0.5, bend * 0.6), (thick + thin) * 0.44), (Vec3::NEG_Y * long, thin)], WOOD * 0.9, skin),
        wood(&[(Vec3::NEG_Y * (long - 0.05), thin * 1.45), (Vec3::new(0.0, -long - 0.12, 0.0), thin * 1.2)], WOOD * 0.9, bark),
    ])
}

/// One blade of the shears, from its grip along -z: a ring for the hand, a long neck, then old
/// bronze with a bright edge on the side it closes.
fn blade(side: f32) -> Assembly {
    const GRAIN: f32 = 0.075;
    let (wide, long) = (16, (BLADE / GRAIN) as i32);
    let middle = wide as f32 / 2.0;
    let mut parts = vec![block([wide, 2, long], [middle, 1.0, long as f32], Vec3::ZERO, Quat::IDENTITY, GRAIN, move |v| {
        let t = (long - 1 - v.z) as f32 * GRAIN;
        // Towards the other blade is positive.
        let x = (v.x as f32 + 0.5 - middle) * GRAIN * -side;
        if t < 1.5 {
            return (x.abs() < 0.14).then_some(if (t * 7.0) as i32 % 3 == 0 { Mat::Ink } else { Mat::BarkDark });
        }
        let share = (t - 1.5) / (BLADE - 1.5);
        let edge = 0.6 * (1.0 - share.powf(1.8)) + 0.02;
        let back = -0.24 * (1.0 - share) - 0.02;
        (x > back && x < edge).then(|| match () {
            _ if share > 0.94 => Mat::Ink,
            _ if x > edge - 0.1 => Mat::Cloud,
            _ if x < back + 0.1 => Mat::Earth,
            _ if hash(v.x / 2, v.z / 3, side as i32 + 9) > 0.86 => Mat::MossDark,
            _ => Mat::Ochre,
        })
    })];
    // The ring of the handle.
    parts.push(block([14, 3, 14], [7.0, 1.5, 7.0], Vec3::new(-side * 0.05, 0.0, 0.32), Quat::IDENTITY, GRAIN, |v| {
        let r = Vec2::new(v.x as f32 - 6.5, v.z as f32 - 6.5).length();
        (4.2..6.4).contains(&r).then_some(Mat::Ochre)
    }));
    // The rivet the two turn on.
    if side > 0.0 {
        parts.push(block([5, 4, 5], [2.5, 2.0, 2.5], Vec3::new(0.0, 0.0, -3.0), Quat::from_rotation_y(PI / 4.0), GRAIN * 1.2, |v| {
            Some(if v.y == 3 { Mat::Ink } else { Mat::Earth })
        }));
    }
    of(parts)
}

/// A rake from the hand along -z: a long bamboo and a head of dark teeth.
fn rake() -> Assembly {
    let mut parts = vec![wood(&[(Vec3::Z * 1.0, 0.09), (Vec3::Z * -3.6, 0.09)], 0.07, |p| {
        if (p.z * 1.4).rem_euclid(1.0) < 0.12 { Mat::Ochre } else { Mat::Bamboo }
    })];
    parts.push(wood(&[(Vec3::new(-1.3, 0.0, -3.6), 0.13), (Vec3::new(1.3, 0.0, -3.6), 0.13)], 0.08, |_| Mat::BarkDark));
    for i in 0..8 {
        let x = -1.2 + i as f32 * 0.343;
        parts.push(wood(&[(Vec3::new(x, 0.0, -3.6), 0.09), (Vec3::new(x, -0.55, -3.7), 0.045)], 0.07, |_| Mat::RockDark));
    }
    of(parts)
}

/// A gourd that lights the garden, hanging on its cord from the hand.
fn lamp() -> Assembly {
    let shell = |p: Vec3| {
        let lit = p.y < -1.0 && p.y > -1.55 && (p.x.atan2(p.z) * 5.0).sin() > -0.2;
        if lit { Mat::Glow } else { Mat::Ochre }
    };
    of(vec![
        block([1, 8, 1], [0.5, 8.0, 0.5], Vec3::ZERO, Quat::IDENTITY, 0.08, |_| Some(Mat::CinnabarDark)),
        wood(&[(Vec3::new(0.0, -0.72, 0.0), 0.2), (Vec3::new(0.0, -0.82, 0.0), 0.27)], 0.07, shell),
        wood(&[(Vec3::new(0.0, -1.22, 0.0), 0.42), (Vec3::new(0.0, -1.36, 0.0), 0.44)], 0.08, shell),
        block([2, 3, 2], [1.0, 0.0, 1.0], Vec3::Y * -0.62, Quat::IDENTITY, 0.08, |_| Some(Mat::BarkDark)),
    ])
}

/// A red cord that hangs, with a tassel.
fn cord(long: f32) -> Assembly {
    const GRAIN: f32 = 0.085;
    let n = (long / GRAIN) as i32;
    of(vec![
        block([1, n, 1], [0.5, n as f32, 0.5], Vec3::ZERO, Quat::IDENTITY, GRAIN, |_| Some(Mat::CinnabarDark)),
        block([3, 4, 3], [1.5, 4.0, 1.5], Vec3::Y * -long, Quat::from_rotation_y(PI / 4.0), GRAIN, |v| {
            (v.y == 3 || (v.x + v.z) % 2 == 0).then_some(if v.y == 3 { Mat::Ochre } else { Mat::Cinnabar })
        }),
    ])
}

/// What a seed makes of the garden's keeper: growth it would never have allowed.
fn wild(seed: Seed) -> Assembly {
    let (mat, tip, up) = match seed {
        Seed::Frost => (Mat::Ice, Mat::Cloud, 1.0),
        Seed::Thorn => (Mat::LeafDark, Mat::Sprout, 0.7),
        Seed::Bloom => (Mat::Petal, Mat::Flower, 0.55),
        Seed::Ember => (Mat::Flame, Mat::Ochre, 0.9),
        Seed::Gale => (Mat::Gale, Mat::Cloud, 0.8),
    };
    let parts = (0..9).map(|i| {
        let angle = i as f32 * 2.4;
        let far = 0.25 + (i % 3) as f32 * 0.32;
        let from = Vec3::new(angle.cos() * far, 0.1, angle.sin() * far);
        let tall = (0.5 + hash(i, 3, seed as i32 + 40) * 0.65) * up;
        let to = from + Vec3::new(angle.cos() * 0.5, tall, angle.sin() * 0.5);
        let knee = from.lerp(to, 0.5) + Vec3::Y * 0.2;
        wood(&[(from, 0.17), (knee, 0.14), (to, 0.05)], 0.11, move |p| if p.y > knee.y { tip } else { mat })
    });
    of(parts.collect())
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut put = |shape: &Assembly| meshes.add(mesh_of(shape));
    let mut parts = vec![(Limb::Hips, put(&hips())), (Limb::Trunk, put(&trunk()))];
    parts.extend((0..ROOTS).map(|i| (Limb::Root(i), put(&root(i as i32)))));
    parts.extend((0..6).map(|i| (Limb::Anchor(i), put(&anchor(i as i32)))));
    parts.extend(CORDS.iter().enumerate().map(|(i, (_, long))| (Limb::Cord(i), put(&cord(*long)))));
    for side in [-1.0, 1.0] {
        let s = side as i32;
        parts.push((Limb::Arm(side, 0), put(&limb(ARM, 0.46, 0.3, s, false))));
        parts.push((Limb::Arm(side, 1), put(&limb(ARM, 0.33, 0.22, s + 3, true))));
        parts.push((Limb::Back(side, 0), put(&limb(SMALL, 0.24, 0.16, s + 7, false))));
        parts.push((Limb::Back(side, 1), put(&limb(SMALL, 0.17, 0.12, s + 9, false))));
        parts.push((Limb::Blade(side), put(&blade(side))));
    }
    parts.push((Limb::Neck, put(&limb(1.5, 0.4, 0.3, 21, false))));
    parts.extend([(Limb::Rake, put(&rake())), (Limb::Lamp, put(&lamp())), (Limb::Light, put(&blaze())), (Limb::Flame, put(&glow(0.24)))]);
    let masks = [false, true].map(|cracked| [-1.0, 1.0].map(|side| put(&mask(side, cracked))));
    let pads: Vec<(Handle<Mesh>, Handle<Mesh>)> = PADS
        .iter()
        .enumerate()
        .map(|(i, (_, wide))| (put(&pad(*wide, i as i32, Mat::LeafMid, Mat::LeafDark, Mat::Ink)), put(&pad(*wide * 1.06, i as i32, Mat::Flower, Mat::Petal, Mat::LeafMid))))
        .collect();
    let wild = Seed::ALL.map(|seed| (seed, put(&wild(seed))));
    parts.extend([-1.0, 1.0].iter().enumerate().map(|(i, side)| (Limb::Mask(*side), masks[0][i].clone())));
    parts.extend((0..PADS.len()).map(|i| (Limb::Pad(i), pads[i].0.clone())));
    parts.extend((0..PADS.len()).map(|i| (Limb::Wild(i), wild[0].1.clone())));
    commands.insert_resource(Figure { parts, masks, pads, wild });
}

fn assemble(commands: &mut Commands, entity: Entity, figure: &Figure, ink: &Ink) {
    commands.entity(entity).with_children(|own| {
        for (limb, mesh) in &figure.parts {
            own.spawn((*limb, Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO)));
        }
    });
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, figure: Res<Figure>, ink: Res<Ink>) {
    for (entity, Foe(kind), body) in &new {
        if *kind != Dweller::Gardener {
            continue;
        }
        // It wakes bowed over its shears.
        let asleep = Pose { bow: 0.75, hips: Vec3::Y * 2.3, lamp: Vec3::new(2.9, 5.2, -0.6), burns: 0.0, ..Pose::resting() };
        commands.entity(entity).insert((Puppet::new(asleep, 0.0), Unbroken, Transform::from_translation(body.at), Visibility::default()));
        assemble(&mut commands, entity, &figure, &ink);
    }
}

/// The tree it left, in a world where the last seed is planted and no keeper stands.
#[derive(Component)]
struct Remains;

fn left_standing(
    mut commands: Commands,
    place: Res<Place>,
    regions: Res<Regions>,
    keepers: Query<(), With<Gardener>>,
    remains: Query<Entity, With<Remains>>,
    figure: Res<Figure>,
    ink: Res<Ink>,
) {
    let land = place.0.terrain;
    let wanted = regions.tamed.contains(&land.first_tree()) && keepers.is_empty();
    match (remains.iter().next(), wanted) {
        (None, true) => {
            let last = land.last();
            let at = ground_at(&land, last.at(ARENA_AT - 4.0, 0.0));
            let yaw = (-last.axis.x).atan2(-last.axis.y);
            let entity = commands.spawn((Remains, Puppet::new(Pose::tree(), 60.0), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default())).id();
            assemble(&mut commands, entity, &figure, &ink);
        }
        (Some(entity), false) => commands.entity(entity).despawn(),
        _ => {}
    }
}

/// The stroke that moves the body now: what lands soonest, else what it is still recovering from.
fn leading<'a>(strokes: impl Iterator<Item = &'a Stroke>) -> Option<&'a Stroke> {
    let rank = |stroke: &Stroke| {
        let (warns, lasts, _) = stroke.work.times();
        // A bowled pad rolls on its own once thrown.
        let lasts = if stroke.work == Work::Topiary { 0.3 } else { lasts };
        let left = warns + lasts - stroke.age;
        if left >= 0.0 { (0, left) } else { (1, -left) }
    };
    strokes.min_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal))
}

/// What a stroke asks of the body. `target` and `way` are in its own space. Gives the pose and how
/// fast the body and the arms go to it.
fn acting(stroke: &Stroke, target: Vec3, way: Vec3, rest: Pose) -> (Pose, f32, f32) {
    let (warns, lasts, recovers) = stroke.work.times();
    let ready = ramp(0.0, 0.75, stroke.warned());
    let since = stroke.age - warns;
    let through = ramp(0.0, lasts.min(0.3), since);
    // Slow and heavy to draw back, then all at once.
    let (body, arms) = if since < 0.0 { (5.0, 6.0) } else if since < lasts.min(0.35) { (18.0, 30.0) } else { (3.5, 4.0) };
    if since > lasts + recovers * 0.65 && stroke.work != Work::Topiary {
        return (rest, 2.5, 2.5);
    }
    let across = Vec3::new(way.z, 0.0, -way.x);
    let level = |p: Vec3, y: f32| Vec3::new(p.x, p.y + y, p.z);
    let mut pose = rest;
    let both = |pose: &mut Pose, grip: &dyn Fn(f32) -> Vec3, to: &dyn Fn(f32) -> Vec3| {
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            pose.grips[i] = grip(side);
            pose.ways[i] = to(side).normalize();
        }
    };
    match stroke.work {
        Work::Shear => {
            // From far round on one side to far round on the other. 0 is ahead, positive right.
            let angle = if since < 0.0 { 1.95 * ready } else { 1.95 - 3.9 * ramp(0.0, lasts, since) };
            let ahead = |a: f32| Vec3::new(a.sin(), 0.0, -a.cos());
            both(&mut pose, &|side| ahead(angle + side * 0.2) * 2.9 + Vec3::Y * (1.5 + side * 0.15), &|side| ahead(angle + side * 0.12) - Vec3::Y * 0.07);
            (pose.hips.y, pose.bow, pose.twist, pose.long) = (2.1, 0.45, -angle * 0.42, 1.3);
        }
        Work::Snap => {
            let open = if since < 0.0 { 2.6 + 1.8 * ready } else { 4.4 - 4.2 * through };
            let from = target - way * 3.9;
            both(&mut pose, &|side| level(from + across * side * open, 0.7), &|side| way * 7.0 - across * side * 0.3 - Vec3::Y * 0.25);
            (pose.hips.y, pose.bow, pose.long) = (2.3, 0.55, 1.35);
        }
        Work::Stab => {
            let down = (way * 0.42 - Vec3::Y).normalize();
            let grip = if since < 0.0 {
                // High over everything, waiting.
                (target * 0.55 + Vec3::Y * 10.0).lerp(target * 0.85 + Vec3::Y * 9.0, ramp(0.6, 1.0, stroke.warned()))
            } else {
                target - down * 4.5
            };
            // Stuck: it tugs before it comes free.
            let tug = if since > recovers - 0.6 && since > 0.3 { (since * 23.0).sin() * 0.12 } else { 0.0 };
            both(&mut pose, &|side| grip + across * side * 0.16 + Vec3::Y * tug, &|side| if since < 0.0 { target - grip - across * side * 0.1 } else { down - across * side * 0.02 });
            (pose.hips.y, pose.bow, pose.long) = if since < 0.0 { (3.4, -0.1, 1.15) } else { (1.9, 0.75, 1.15) };
        }
        Work::Flare => {
            both(&mut pose, &|side| Vec3::new(side * 3.6, if since < 0.0 { 6.0 + ready * 1.6 } else { 3.2 }, -0.4), &|side| Vec3::new(side * 0.8, if since < 0.0 { 0.6 } else { -0.55 }, -0.25));
            pose.hips.y = if since < 0.0 { HIPS + ready * 0.9 } else { 2.0 };
            pose.splay = if since < 0.0 { 0.0 } else { 0.45 };
        }
        Work::Stamp => {
            both(&mut pose, &|side| Vec3::new(side * 1.7, if since < 0.0 { 6.4 + ready } else { 3.0 }, -1.2), &|side| Vec3::new(side * 0.25, if since < 0.0 { 1.0 } else { -0.7 }, -0.45));
            (pose.hips.y, pose.bow) = if since < 0.0 { (HIPS + ready * 1.4, -0.12) } else { (2.0, 0.35) };
        }
        Work::Rake => {
            pose.rake = if since < 0.0 { Vec3::new(-1.3, 9.6, 1.0) } else { Vec3::new(-0.9, 3.4, -3.2) };
            pose.drag = if since < 0.0 { Vec3::new(-0.1, 0.55, -0.83) } else { Vec3::new(0.05, -0.62, -0.78) }.normalize();
            both(&mut pose, &|side| Vec3::new(side * 3.2, 3.6, -0.6), &|side| Vec3::new(side * 0.6, -0.5, -0.6));
            (pose.hips.y, pose.bow) = if since < 0.0 { (3.2, -0.1) } else { (2.2, 0.6) };
        }
        Work::Grab => {
            let reach = if since < 0.0 { 0.0 } else { through * (1.0 - ramp(0.45, recovers * 0.65, since)) };
            let far = target - way * 3.6;
            let near = Vec3::new(0.0, 4.2, 0.4);
            let open = 0.45 * (1.0 - through);
            both(&mut pose, &|side| near.lerp(level(far, 0.9), reach) + across * side * 0.3, &|side| way - across * side * open - Vec3::Y * 0.12);
            (pose.bow, pose.long) = (if since < 0.0 { -0.05 } else { 0.55 }, 1.2);
        }
        Work::Topiary => {
            if since < 0.0 {
                // Round to the pad on its left shoulder.
                let pad = rest.trunk().transform_point3(PADS[0].0);
                both(&mut pose, &|side| pad + Vec3::new(1.9 + side * 0.4, -0.9 + side * 0.5 * (1.0 - ready), -2.2), &|side| Vec3::new(-0.65, 0.3 + side * 0.3 * (1.0 - ready), 0.6));
                pose.twist = 0.35 * ready;
            } else if since < 0.45 {
                both(&mut pose, &|side| way * 2.6 + Vec3::new(side * 0.8, 3.0, 0.0), &|side| way - across * side * 0.2 - Vec3::Y * 0.5);
                (pose.twist, pose.bow) = (-0.3, 0.45);
            }
        }
        Work::Lamp => {
            pose.lamp = if since < 0.0 { Vec3::new(0.9, 10.8, -1.2) } else { Vec3::new(0.9, 9.6, -2.0) };
            pose.burns = if since < 0.0 { 1.0 + ready * 1.6 } else { 3.2 };
            both(&mut pose, &|side| Vec3::new(side * 2.6, 3.6, -1.0), &|side| Vec3::new(side * 0.25, -0.6, -0.7));
            pose.bow = -0.14;
        }
    }
    (pose, body, arms)
}

/// Bends an arm of two halves from its joint to the hand, stretching if it has to: a branch can.
fn bend(from: Vec3, to: Vec3, half: f32, out: Vec3) -> [Transform; 2] {
    let gap = to - from;
    let far = gap.length().max(0.2);
    let long = half.max(far / 1.96);
    let along = gap / far;
    let side = (out - along * out.dot(along)).normalize_or(along.any_orthonormal_vector());
    let near = far / 2.0;
    let elbow = from + along * near + side * (long * long - near * near).max(0.0).sqrt();
    let branch = |a: Vec3, b: Vec3| {
        let way = b - a;
        Transform::from_translation(a)
            .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, way.normalize_or(Vec3::NEG_Y)))
            .with_scale(Vec3::new(1.0, way.length() / half, 1.0))
    };
    [branch(from, elbow), branch(elbow, elbow + (to - elbow).clamp_length_max(long))]
}

type Keepers<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<(&'static Body, &'static Fighter, &'static Vitals, &'static Gardener)>, &'static mut Puppet, &'static mut Transform, &'static Children),
    Without<Limb>,
>;

#[allow(clippy::too_many_arguments)]
fn animate(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    place: Res<Place>,
    heroes: Query<&Body, With<Player>>,
    strokes: Query<&Stroke>,
    mut keepers: Keepers,
    mut limbs: Query<(&Limb, &mut Transform, &mut Mesh3d), Without<Puppet>>,
    figure: Res<Figure>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut prints: ResMut<Footprints>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    let tick = (now * 60.0) as i32;
    for (me, living, mut puppet, mut root, children) in &mut keepers {
        let (mut phase, mut seed, mut pace, mut waking, mut changing, mut down, mut kneeling, mut caught) = (2, None, 0.0, INTRO, false, puppet.fallen > 0.0, false, false);
        if let Some((body, fighter, vitals, keeper)) = living {
            root.translation = body.before.lerp(body.at, fixed.overstep_fraction());
            root.rotation = Quat::from_rotation_y(body.yaw);
            (phase, seed, pace) = (keeper.phase, Some(keeper.seed()), body.velocity.xz().length());
            (waking, changing, down) = (keeper.awake, keeper.pause > 0.0, vitals.is_down());
            (kneeling, caught) = (fighter.balance.down > 0.0, keeper.caught > 0.0);
        }
        let place_of = *root;
        let turned = place_of.rotation.inverse();
        let local = |p: Vec3| turned * (p - place_of.translation);
        let world = |p: Vec3| place_of.transform_point(p);
        puppet.fallen = if down { puppet.fallen + dt } else { 0.0 };
        let fallen = puppet.fallen;

        // What it wants to look like now.
        let rooted = phase == 2;
        let mut rest = Pose::resting();
        if rooted {
            (rest.hips.y, rest.splay, rest.apart) = (ROOTED, 1.0, 1.0);
            rest.grips = [Vec3::new(-3.0, 4.4, -1.2), Vec3::new(3.0, 4.4, -1.2)];
            rest.ways = [Vec3::new(-0.25, -0.5, -0.83).normalize(), Vec3::new(0.25, -0.5, -0.83).normalize()];
        }
        rest.hips.y += (now * 0.9).sin() * 0.06;
        rest.bow += (now * 0.9 + 1.0).sin() * 0.015;
        let lead = leading(strokes.iter().filter(|stroke| stroke.by == me));
        let (mut wanted, mut body_rate, mut arm_rate) = (rest, 3.0, 4.0);
        if let Some(stroke) = lead {
            (wanted, body_rate, arm_rate) = acting(stroke, local(stroke.at), turned * Vec3::new(stroke.way.x, 0.0, stroke.way.y), rest);
        }
        if waking < INTRO {
            // It straightens, and only then lifts its lamp and its shears.
            let up = ramp(0.6, INTRO - 0.4, waking);
            (wanted, body_rate, arm_rate) = (rest, 1.6, 1.8);
            (wanted.bow, wanted.hips.y) = (0.75 + (rest.bow - 0.75) * up, 2.3 + (rest.hips.y - 2.3) * up);
            wanted.burns = ramp(1.0, 1.5, waking) * 1.6;
        }
        if changing {
            // Arms wide, the mask to the sky.
            wanted = rest;
            wanted.bow = -0.3;
            wanted.grips = [Vec3::new(-4.4, 7.6, 0.0), Vec3::new(4.4, 7.6, 0.0)];
            wanted.ways = [Vec3::new(-0.6, 0.8, 0.0), Vec3::new(0.6, 0.8, 0.0)];
            (body_rate, arm_rate) = (2.5, 3.0);
        }
        if caught && !kneeling {
            wanted.bow = 0.5;
            wanted.hips.y -= 0.6;
        }
        if kneeling {
            // The mask comes down to the gravel, where it can be struck.
            wanted = rest;
            (wanted.hips, wanted.bow, wanted.splay, wanted.crane) = (Vec3::new(0.0, 2.0, 0.5), 0.55, rest.splay.max(0.5), 1.0);
            wanted.grips = [Vec3::new(-3.4, 0.7, -1.4), Vec3::new(3.4, 0.7, -1.4)];
            wanted.ways = [Vec3::new(-0.45, -0.08, -0.9).normalize(), Vec3::new(0.45, -0.08, -0.9).normalize()];
            wanted.rake = Vec3::new(-2.6, 3.0, 0.4);
            wanted.lamp = Vec3::new(2.8, 2.8, -0.6);
            (body_rate, arm_rate) = (9.0, 9.0);
        }
        if down {
            // All stops, and then, slowly, it becomes a tree.
            let slow = ramp(FLOWERS, TREE, fallen);
            (wanted, body_rate, arm_rate) = (Pose::tree(), slow * 1.6, slow * 1.6);
        }
        puppet.pose.towards(&wanted, ease(body_rate), ease(arm_rate));
        let pose = puppet.pose;
        let trunk = pose.trunk();
        // What hangs follows the trunk a little late.
        let lag = ease(5.0);
        let late = puppet.late;
        puppet.late = Affine3A { matrix3: late.matrix3 + (trunk.matrix3 - late.matrix3) * lag, translation: late.translation.lerp(trunk.translation, lag) };
        let behind = puppet.late;
        let trail = move |p: Vec3| (behind.transform_point3(p) - trunk.transform_point3(p)).clamp_length_max(0.6);

        // The head goes to its prey before the body does.
        let prey = heroes
            .iter()
            .map(|hero| local(hero.at))
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        let look = prey.filter(|_| !down && waking > 2.0 && !kneeling).map_or(0.0, |p| (-p.x).atan2(-p.z).clamp(-0.9, 0.9));
        puppet.look += (look - puppet.look) * ease(5.0);

        puppet.stride += dt * pace * 2.6;
        let walking = (pace / 1.5).min(1.0);
        let cut = lead.is_some_and(|stroke| stroke.work == Work::Topiary && !stroke.warning());
        puppet.pad = if cut { 0.0 } else { (puppet.pad + dt * 0.25).min(1.0) };
        puppet.wild += (if phase >= 1 && !down { 1.0 } else { 0.0 } - puppet.wild) * ease(0.9);
        let flowered = if down { ((fallen - FLOWERS) / BETWEEN + 1.0).clamp(0.0, PADS.len() as f32) as usize } else { 0 };
        // Each pad bursts into flower in its turn.
        for i in puppet.flowered..flowered.min(PADS.len()) {
            if fallen < TREE + 2.0 {
                let at = world(trunk.transform_point3(PADS[i].0));
                for k in 0..40 {
                    let dice = |salt: i32| hash(i as i32 * 100 + k, salt, 83) - 0.5;
                    let speed = Vec3::new(dice(1), dice(2) + 0.35, dice(3)) * 7.0;
                    spark(&mut commands, &chips, &ink, if k % 3 == 0 { Mat::Flower } else { Mat::Petal }, at + speed * 0.1, speed, 2.5, 1.8 + dice(4), 0.11);
                }
            }
        }
        puppet.flowered = flowered;
        let dropped = if down { (fallen - DROPS).max(0.0) } else { 0.0 };

        let shoulders = [-1.0, 1.0].map(|side| trunk.transform_point3(SHOULDER * Vec3::new(side, 1.0, 1.0)));
        let haunches = [-1.0, 1.0].map(|side| trunk.transform_point3(HAUNCH * Vec3::new(side, 1.0, 1.0)));
        let neck = trunk.transform_point3(NECK);
        let head = neck.lerp(FELL, pose.crane.clamp(0.0, 1.0));
        // The mask stays upright when the body bows, but turns to what it looks at.
        let face = Quat::from_rotation_y(pose.twist + puppet.look) * Quat::from_rotation_x(-pose.bow * 0.35);
        let spin = Quat::from_rotation_y(pose.twist) * Quat::from_rotation_x(-pose.bow);
        for child in children.iter() {
            let Ok((limb, mut at, mut mesh)) = limbs.get_mut(child) else { continue };
            *at = match *limb {
                Limb::Hips => Transform::from_translation(pose.hips),
                Limb::Trunk => Transform::from_translation(pose.hips).with_rotation(spin),
                Limb::Root(i) => {
                    let around = i as f32 / ROOTS as f32 * TAU + 0.3;
                    let step = puppet.stride + i as f32 * 2.4;
                    let lift = step.sin().max(0.0) * walking;
                    // As long as it takes for the tip to stay on the gravel.
                    let spread = 0.55 * pose.splay + lift * 0.3;
                    let drop = 2.95 * spread.cos() - 2.9 * spread.sin();
                    let tall = ((pose.hips.y - lift * 0.1) / drop.max(0.3)).clamp(0.5, 1.45);
                    let turn = Quat::from_rotation_y(around + step.cos() * walking * 0.16);
                    let grown = 1.0 + (i % 3) as f32 * 0.09;
                    Transform::from_translation(pose.hips + turn * Vec3::new(0.0, 0.0, -0.55))
                        .with_rotation(turn * Quat::from_rotation_x(spread))
                        .with_scale(Vec3::new(grown, tall, grown))
                }
                Limb::Anchor(i) => {
                    let around = i as f32 / 6.0 * TAU + 0.8;
                    let grow = ((pose.splay - 0.5) * 2.0).clamp(0.0, 1.0);
                    Transform::from_rotation(Quat::from_rotation_y(around)).with_scale(Vec3::splat(grow))
                }
                Limb::Pad(i) => {
                    let handles = &figure.pads[i];
                    let wanted = if i < flowered { &handles.1 } else { &handles.0 };
                    if mesh.0 != *wanted {
                        mesh.0 = wanted.clone();
                    }
                    let (middle, _) = PADS[i];
                    let sway = trail(middle) + Vec3::Y * (now * 1.3 + i as f32 * 2.0).sin() * 0.04;
                    let pop = if i < flowered { 1.0 + 0.25 * (1.0 - ramp(0.0, 0.5, fallen - FLOWERS - i as f32 * BETWEEN)) } else { 1.0 };
                    let size = if i == 0 { ramp(0.0, 1.0, puppet.pad) } else { pop };
                    Transform::from_translation(trunk.transform_point3(middle) + sway).with_rotation(spin.slerp(Quat::IDENTITY, 0.6)).with_scale(Vec3::splat(size))
                }
                Limb::Wild(i) => {
                    if let Some((_, handle)) = seed.and_then(|seed| figure.wild.iter().find(|(kind, _)| *kind == seed))
                        && mesh.0 != *handle
                    {
                        mesh.0 = handle.clone();
                    }
                    let (middle, wide) = PADS[i];
                    let top = trunk.transform_point3(middle) + trail(middle) + Vec3::Y * wide * 0.32;
                    let grow = puppet.wild * if i == 0 { puppet.pad } else { 1.0 };
                    Transform::from_translation(top).with_rotation(Quat::from_rotation_y(i as f32 * 1.7)).with_scale(Vec3::splat(grow * wide * 0.8))
                }
                Limb::Cord(i) => {
                    let (from, _) = CORDS[i];
                    let sway = trail(from) * 0.5;
                    let swing = Vec3::new((now * 1.7 + i as f32).sin() * 0.06 + sway.x, -1.0, (now * 1.3 + i as f32 * 2.0).sin() * 0.05 + sway.z);
                    Transform::from_translation(trunk.transform_point3(from)).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, swing.normalize()))
                }
                Limb::Mask(side) => {
                    let handle = &figure.masks[usize::from(phase >= 1)][usize::from(side > 0.0)];
                    if mesh.0 != *handle {
                        mesh.0 = handle.clone();
                    }
                    let open = pose.apart.clamp(0.0, 1.0);
                    let mut middle = head + face * Vec3::new(side * open * 0.5, side * open * 0.1, -0.3 - open * 0.16);
                    let mut turn = face * Quat::from_rotation_y(-side * open * 0.34) * Quat::from_rotation_z(-side * open * 0.12);
                    if dropped > 0.0 {
                        // Falls, turns once, and lies on its back.
                        let y = (middle.y - 7.0 * dropped * dropped).max(0.12);
                        let landed = ramp(0.0, 1.0, (middle.y - y) / (middle.y - 0.12).max(0.1));
                        middle = Vec3::new(middle.x + side * landed * 0.4, y, middle.z - landed * 1.4);
                        turn = turn.slerp(Quat::from_rotation_y(side * 0.4) * Quat::from_rotation_x(PI / 2.0), landed);
                    }
                    Transform::from_translation(middle).with_rotation(turn).with_scale(Vec3::splat(1.4 + pose.crane * 0.5))
                }
                Limb::Light => {
                    let size = (pose.apart * (1.0 + (now * 7.0).sin() * 0.08)).clamp(0.0, 1.2);
                    Transform::from_translation(head + face * Vec3::new(0.0, 0.0, -0.12)).with_rotation(face * Quat::from_rotation_z(now * 0.8)).with_scale(Vec3::new(size, size * 1.25, size * 0.5))
                }
                Limb::Neck => {
                    // A branch from its shoulders to wherever the mask has gone.
                    let from = trunk.transform_point3(NECK + Vec3::new(0.0, -0.1, 0.7));
                    let way = head - from;
                    Transform::from_translation(from)
                        .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, way.normalize_or(Vec3::NEG_Y)))
                        .with_scale(Vec3::new(1.0, way.length() / 1.5, 1.0))
                }
                Limb::Arm(side, half) => {
                    let i = usize::from(side > 0.0);
                    let out = Vec3::new(side * 1.6, -0.25, 0.3);
                    bend(shoulders[i], pose.grips[i], ARM, out)[usize::from(half)]
                }
                Limb::Back(side, half) => {
                    let i = usize::from(side > 0.0);
                    let to = if side < 0.0 { pose.rake } else { pose.lamp };
                    bend(haunches[i], to, SMALL, Vec3::new(side, 0.3, 0.4))[usize::from(half)]
                }
                Limb::Blade(side) => {
                    let i = usize::from(side > 0.0);
                    Transform::from_translation(pose.grips[i]).looking_to(pose.ways[i], Vec3::Y).with_scale(Vec3::new(1.0 + (pose.long - 1.0) * 0.6, 1.0, pose.long))
                }
                Limb::Rake => {
                    let far = bend(haunches[0], pose.rake, SMALL, Vec3::new(-1.0, 0.3, 0.4))[1];
                    let hand = far.transform_point(Vec3::NEG_Y * SMALL);
                    Transform::from_translation(hand).looking_to(pose.drag, Vec3::Y)
                }
                Limb::Lamp => {
                    let far = bend(haunches[1], pose.lamp, SMALL, Vec3::new(1.0, 0.3, 0.4))[1];
                    let hand = far.transform_point(Vec3::NEG_Y * SMALL);
                    let swing = Quat::from_rotation_z((now * 1.4).sin() * 0.1 + trail(HAUNCH).x * 0.6) * Quat::from_rotation_x((now * 1.1).sin() * 0.07);
                    Transform::from_translation(hand).with_rotation(swing)
                }
                Limb::Flame => {
                    let far = bend(haunches[1], pose.lamp, SMALL, Vec3::new(1.0, 0.3, 0.4))[1];
                    let hand = far.transform_point(Vec3::NEG_Y * SMALL);
                    let size = pose.burns * (1.0 + (now * 11.0).sin() * 0.06);
                    // Only its halo shows until it flares.
                    Transform::from_translation(hand + Vec3::Y * -1.29).with_rotation(Quat::from_rotation_y(now)).with_scale(Vec3::splat((size - 1.1).max(0.0) * 1.4))
                }
            };
        }
        if living.is_none() {
            continue;
        }
        // Gravel, dust and needles.
        let loud = !down && !kneeling;
        if walking > 0.3 && loud {
            for i in 0..ROOTS {
                let step = puppet.stride + i as f32 * 2.4;
                let before = step - dt * pace * 2.6;
                if step.sin() <= 0.0 && before.sin() > 0.0 {
                    let around = Quat::from_rotation_y(i as f32 / ROOTS as f32 * TAU + 0.3);
                    let foot = world(around * Vec3::new(0.0, 0.0, -3.4));
                    prints.press(&mut commands, &chips, &ink, &place.0, foot, place_of.rotation * around * Vec3::NEG_Z, Vec2::new(0.45, 0.9));
                    for k in 0..3 {
                        let dice = |salt: i32| hash(tick + i as i32 * 7 + k, salt, 84) - 0.5;
                        spark(&mut commands, &chips, &ink, Mat::Rock, foot, Vec3::new(dice(1) * 2.0, 1.0 + dice(2), dice(3) * 2.0), 5.0, 0.5, 0.11);
                    }
                }
            }
        }
        let shaken = trail(PADS[2].0).length();
        if loud && tick % 7 == 0 && (pace > 0.3 || shaken > 0.12 || phase > 0) {
            let i = (tick / 7) as usize % PADS.len();
            let dice = |salt: i32| hash(tick, salt, 85) - 0.5;
            let at = world(trunk.transform_point3(PADS[i].0 + Vec3::new(dice(1), -0.1, dice(2)) * PADS[i].1 * 1.6));
            let mat = if phase > 0 && seed == Some(Seed::Bloom) { Mat::Petal } else if tick % 2 == 0 { Mat::LeafDark } else { Mat::LeafMid };
            spark(&mut commands, &chips, &ink, mat, at, Vec3::new(dice(3), -0.5, dice(4)), 0.7, 3.0, 0.09);
        }
    }
}
