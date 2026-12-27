//! Those of the red canyon: a scorpion of dark stone and roots, a lizard that goes under the
//! ground, a whirl of grit that carries a brazier, and the great mantis that guards their
//! heart-trees. `skyfolk.rs` dresses and moves them with its own.

use crate::{
    effects::{Chips, spark},
    hero::ramp,
    hollow::{joint, moved, one, piece},
    look::Ink,
    meshing::mesh_of,
    skyfolk::{Limb, Pose, burns, ember},
};
use bevy::prelude::*;
use std::f32::consts::TAU;
use sylva_sim::{Body, SimSystems, arms::Attack, canyon::Vent, fight::Fighter};
use sylva_worldgen::{Assembly, Mat, noise::hash};

pub struct CanyonfolkPlugin;

impl Plugin for CanyonfolkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (crack_shown, dig).after(SimSystems));
    }
}

/// How high the brazier of a whirl floats, in metres.
const FLOATS: f32 = 1.35;
/// Segments of the two tails.
const STING: usize = 5;
const WHIP: usize = 4;
/// How high the tail of a scorpion stands, in radians from pointing back: resting, drawn up and
/// all the way out.
const RESTS: [f32; STING] = [0.55, 1.2, 1.9, 2.5, 3.05];
const DRAWN: [f32; STING] = [1.05, 1.5, 1.75, 2.2, 2.6];
const OUT: [f32; STING] = [1.4, 2.45, 2.95, 3.3, 3.35];
/// Length of one of its segments, at rest and stretched.
const LINK: f32 = 0.34;
const STRETCH: f32 = 0.56;
/// Length of the upper arm of the mantis.
const UPPER: f32 = 0.85;

/// Stone and old root in the dark colours that stand out on pale sand.
fn husk(p: IVec3, salt: i32) -> Mat {
    match hash(p.x / 3 + salt, p.y / 2, p.z / 3) {
        v if v > 0.82 => Mat::RockDark,
        v if v > 0.45 => Mat::BarkDark,
        _ => Mat::Ink,
    }
}

/// A rod of voxels from `from` to `to`, in voxels, thinner towards its end.
fn rod(p: IVec3, from: Vec3, to: Vec3, thick: f32, thin: f32) -> bool {
    let q = p.as_vec3() + 0.5 - from;
    let way = to - from;
    let t = (q.dot(way) / way.length_squared()).clamp(0.0, 1.0);
    (q - way * t).length() < thick + (thin - thick) * t
}

/// A leg of three bones: out and up to the knee, down to the ground, and a point. `side` is -1 or 1,
/// `reach` how far out it goes and `high` how far the hip is from the ground, in voxels.
fn root_leg(side: f32, reach: f32, high: f32, thick: f32, salt: i32) -> Assembly {
    let wide = reach as i32 + 4;
    let tall = high as i32 + 10;
    let pivot = [if side < 0.0 { reach + 2.0 } else { 2.0 }, high + 1.0, 2.5];
    one(piece([wide, tall, 5], pivot, Quat::IDENTITY, move |p| {
        let hip = Vec3::from(pivot);
        let knee = hip + Vec3::new(side * reach * 0.55, 6.0, 0.0);
        let ankle = hip + Vec3::new(side * reach * 0.9, -high * 0.45, 0.0);
        let toe = hip + Vec3::new(side * reach, -high, 0.0);
        (rod(p, hip, knee, thick, thick * 0.8) || rod(p, knee, ankle, thick * 0.8, thick * 0.7) || rod(p, ankle, toe, thick * 0.7, 0.6)).then(|| husk(p, salt))
    }))
}

pub fn scorpion() -> Vec<(Limb, Assembly)> {
    // Flat slabs that overlap, wide in front.
    let trunk = one(piece([23, 11, 30], [11.5, 5.5, 15.0], Quat::IDENTITY, |p| {
        let (x, y, z) = ((p.x as f32 - 11.0).abs(), p.y as f32 - 5.0, p.z as f32);
        let plate = (z / 6.0).floor();
        let lift = (z - plate * 6.0) * 0.28;
        let wide = 10.5 - (plate - 1.0).abs() * 1.3;
        let top = 3.6 - (x / wide).powi(2) * 3.0 + lift - plate * 0.15;
        if x > wide || y > top || y < -3.5 + x * 0.25 {
            return None;
        }
        // A row of broken points along each side, and moss on the back.
        let edge = x > wide - 1.6 && y > top - 1.5;
        Some(if y > top - 1.2 && edge { Mat::Rock } else if y > top - 1.0 && hash(p.x / 2, 3, p.z / 2) > 0.8 { Mat::MossDark } else { husk(p, 3) })
    }));
    let mut head = one(piece([13, 7, 9], [6.5, 3.5, 9.0], Quat::IDENTITY, |p| {
        let (x, y, z) = ((p.x as f32 - 6.0).abs(), p.y as f32 - 3.0, p.z as f32);
        if x > 2.6 + z * 0.45 || y.abs() > 1.6 + z * 0.2 {
            return None;
        }
        let eye = z < 2.0 && (1.0..3.2).contains(&x) && y >= 0.0;
        Some(if eye { Mat::Ember } else { husk(p, 7) })
    }));
    // Two hooked fangs under the face.
    for side in [-1.0, 1.0] {
        head.push(moved(piece([3, 6, 4], [1.5, 6.0, 4.0], Quat::from_rotation_x(0.35), |p| {
            ((p.x - 1).abs() + (3 - p.z).max(0) / 2 < 2 && p.y > p.z - 1).then_some(if p.y < 2 { Mat::Flower } else { Mat::RockDark })
        }), side * 0.11, -0.04, -0.34));
    }
    // An arm, then a claw as large as its head, with one finger longer than the other.
    let pincer = |side: f32| {
        let mut arm = one(piece([15, 8, 17], [if side < 0.0 { 12.0 } else { 3.0 }, 4.0, 15.0], Quat::IDENTITY, move |p| {
            let hip = Vec3::new(if side < 0.0 { 12.0 } else { 3.0 }, 4.0, 15.0);
            let elbow = hip + Vec3::new(side * 8.0, 1.0, -5.0);
            (rod(p, hip, elbow, 2.6, 2.2) || rod(p, elbow, elbow + Vec3::new(-side * 1.5, -1.0, -9.0), 2.4, 2.2)).then(|| husk(p, 11))
        }));
        arm.push(moved(piece([13, 8, 19], [6.5, 4.0, 19.0], Quat::from_rotation_y(side * 0.12), move |p| {
            let (x, y, z) = ((p.x as f32 - 6.0) * side, p.y as f32 - 3.5, p.z as f32);
            let palm = z >= 9.0 && (x / 5.6).powi(2) + (y / 3.8).powi(2) + ((z - 14.0) / 6.0).powi(2) < 1.0;
            let t = (9.0 - z) / 9.0;
            // The outer finger is long and hooks in, the inner one short.
            let long = z < 10.0 && (x - (3.2 - t * t * 4.0)).abs() < 2.0 - t * 1.2 && y.abs() < 2.4 - t * 1.6;
            let short = (3.0..10.0).contains(&z) && (x + 2.8 - t * 1.6).abs() < 1.4 - t * 0.5 && y.abs() < 1.8 - t;
            (palm || long || short).then(|| if (long || short) && (z < 3.0 || short && z < 5.0) { Mat::Flower } else if palm && y > 2.4 { Mat::RockDark } else { husk(p, 13) })
        }), side * 0.33, 0.02, -0.7));
        arm
    };
    let link = |i: usize| {
        let thick = 4.4 - i as f32 * 0.5;
        one(piece([11, 11, 13], [5.5, 5.5, 1.0], Quat::IDENTITY, move |p| {
            let (x, y, z) = (p.x as f32 - 5.0, p.y as f32 - 5.0, p.z as f32);
            // A bead of stone with a ridge, narrow where it meets the next.
            let r = thick * (0.62 + 0.38 * (z / 12.0 * std::f32::consts::PI).sin());
            (x.hypot(y) < r).then(|| if y > r - 1.3 && x.abs() < 1.0 { Mat::Rock } else { husk(p, 17 + i as i32) })
        }))
    };
    let mut limbs = vec![(Limb::Trunk, trunk), (Limb::Head, head), (Limb::Blade(-1.0), pincer(-1.0)), (Limb::Blade(1.0), pincer(1.0))];
    limbs.extend((0..STING).map(|i| (Limb::Seg(i as u8), link(i))));
    // The bulb and its hooked point.
    let sting = one(piece([9, 17, 9], [4.5, 13.0, 4.5], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - Vec3::new(4.0, 12.0, 4.0);
        let bulb = q.length() < 4.2;
        let t = -q.y / 12.0;
        let point = (0.2..1.0).contains(&t) && Vec2::new(q.x, q.z + t * t * 3.5).length() < 2.2 - t * 1.8;
        (bulb || point).then_some(if point { Mat::Cinnabar } else if q.y > 2.0 { Mat::Ink } else { Mat::CinnabarDark })
    }));
    limbs.push((Limb::Tail, sting));
    for end in [-1.0f32, 0.0, 1.0] {
        for side in [-1.0f32, 1.0] {
            limbs.push((Limb::Leg(side, end), root_leg(side, 15.0, 9.0, 1.7, 23 + end as i32)));
        }
    }
    limbs.push((Limb::Fire, ember(3)));
    limbs
}

pub fn lizard() -> Vec<(Limb, Assembly)> {
    // Long and low, teal-black on the back, with plates of ochre stone that stand up.
    let hide = |p: IVec3, belly: bool| if belly { Mat::RockDark } else { match hash(p.x / 2, p.y / 2, p.z / 2) {
        v if v > 0.8 => Mat::Ink,
        v if v > 0.35 => Mat::LeafDark,
        _ => Mat::Ink,
    } };
    let mut trunk = one(piece([15, 11, 27], [7.5, 5.5, 13.5], Quat::IDENTITY, move |p| {
        let (x, y, z) = (p.x as f32 - 7.0, p.y as f32 - 5.0, p.z as f32 - 13.0);
        let r = 6.6 - (z / 13.0).powi(2) * 2.4;
        (Vec2::new(x, y * 1.35).length() < r).then(|| hide(p, y < -2.0))
    }));
    for i in 0..6 {
        let high = 9.0 - (i as f32 - 2.0).abs() * 1.1;
        trunk.push(moved(piece([3, 9, 5], [1.5, 0.0, 2.5], Quat::from_rotation_x(0.45), move |p| {
            let y = p.y as f32;
            (y < high && (p.z as f32 - 2.0).abs() < 2.6 - y * 0.26 && (p.x == 1 || y < 2.0)).then_some(if y > high - 2.5 { Mat::Ochre } else { Mat::RockDark })
        }), 0.0, 0.17, -0.48 + i as f32 * 0.2));
    }
    // A wide flat head with a crest, and ember eyes set high.
    let mut head = one(piece([15, 9, 17], [7.5, 3.0, 15.0], Quat::IDENTITY, move |p| {
        let (x, y, z) = ((p.x as f32 - 7.0).abs(), p.y as f32 - 3.0, p.z as f32);
        let wide = 2.4 + z * 0.34;
        if x > wide || y < 0.0 || y > 1.8 + z * 0.2 {
            return None;
        }
        let eye = (7.0..10.0).contains(&z) && x > wide - 1.6 && (1.0..3.2).contains(&y);
        let tooth = y < 1.0 && x > wide - 1.0 && p.z % 2 == 0 && z < 11.0;
        Some(if eye { Mat::Ember } else if tooth { Mat::Flower } else if x < 1.0 && y > z * 0.2 { Mat::Ochre } else { hide(p, false) })
    }));
    for side in [-1.0, 1.0] {
        head.push(moved(piece([3, 3, 10], [1.5, 1.5, 0.0], Quat::from_euler(EulerRot::YXZ, side * 0.5, -0.45, 0.0), |p| {
            ((p.x - 1).abs() + (p.y - 1).abs() < 2 - (p.z > 6) as i32).then_some(if p.z > 6 { Mat::Flower } else { Mat::Ochre })
        }), side * 0.24, 0.14, -0.14));
    }
    let jaw = one(piece([13, 5, 15], [6.5, 3.0, 14.0], Quat::IDENTITY, |p| {
        let (x, y, z) = ((p.x as f32 - 6.0).abs(), p.y as f32 - 3.0, p.z as f32);
        let wide = 2.0 + z * 0.34;
        if x > wide || y > 1.0 || y < -0.8 - z * 0.14 {
            return None;
        }
        let tooth = y > 0.0 && x > wide - 1.0 && p.z % 2 == 1 && z < 9.0;
        (tooth || y <= 0.0).then_some(if tooth { Mat::Flower } else if y > -1.0 { Mat::CinnabarDark } else { Mat::RockDark })
    }));
    let link = move |i: usize| {
        let thick = 3.9 - i as f32 * 0.85;
        one(piece([9, 9, 11], [4.5, 4.5, 0.5], Quat::IDENTITY, move |p| {
            let (x, y, z) = (p.x as f32 - 4.0, p.y as f32 - 4.0, p.z as f32);
            let spine = x.abs() < 1.0 && y > 0.0 && y < thick + 2.0 - (z % 4.0);
            (Vec2::new(x, y).length() < thick - z * 0.07 || spine).then(|| if spine && y > thick - 0.5 { Mat::Ochre } else { hide(p, y < -1.5) })
        }))
    };
    let mut limbs = vec![(Limb::Trunk, trunk), (Limb::Head, head), (Limb::Jaw, jaw), (Limb::Fire, ember(2))];
    limbs.extend((0..WHIP).map(|i| (Limb::Seg(i as u8), link(i))));
    for end in [-1.0f32, 1.0] {
        for side in [-1.0f32, 1.0] {
            limbs.push((Limb::Leg(side, end), root_leg(side, 10.0, 7.0, 2.0, 31)));
        }
    }
    limbs
}

pub fn whirl() -> Vec<(Limb, Assembly)> {
    // A bowl of old bronze with a face that glares, and horns that hold the coals in.
    let mut bowl = one(piece([21, 13, 21], [10.5, 8.0, 10.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 10.0, p.y as f32, p.z as f32 - 10.0);
        let r = x.hypot(z);
        let wide = 3.5 + y.min(9.0).sqrt() * 2.2 + (y >= 10.0) as i32 as f32 * 0.9;
        if r > wide || r < wide - 2.0 && y > 2.0 {
            return None;
        }
        let eye = z < -5.0 && (1.5..5.5).contains(&x.abs()) && (y - 5.0 - x.abs() * 0.45).abs() < 1.1;
        let mouth = z < -5.0 && x.abs() < 4.0 && (1.5..3.5).contains(&y) && (p.x % 2 == 0 || y < 2.5);
        Some(if eye || mouth { Mat::Ember } else if y >= 10.0 { Mat::Ochre } else if r < wide - 1.0 { Mat::Ink } else if hash(p.x / 3, p.y / 2, p.z / 3) > 0.6 { Mat::MossDark } else { Mat::BarkDark })
    }));
    for i in 0..4 {
        let around = i as f32 * TAU / 4.0 + TAU / 8.0;
        bowl.push(moved(piece([4, 13, 4], [2.0, 0.0, 2.0], Quat::from_rotation_y(around) * Quat::from_rotation_x(0.55), |p| {
            let y = p.y as f32;
            let bend = (y / 6.0).powi(2);
            (Vec2::new(p.x as f32 - 1.5, p.z as f32 - 1.5 + bend * 0.4).length() < 2.0 - y * 0.12).then_some(if y > 8.0 { Mat::Flower } else { Mat::Ink })
        }), around.sin() * 0.4, 0.05, around.cos() * 0.4));
    }
    let coals = one(piece([13, 7, 13], [6.5, 0.0, 6.5], Quat::IDENTITY, |p| {
        let q = Vec3::new(p.x as f32 - 6.0, p.y as f32 * 1.6, p.z as f32 - 6.0);
        let lump = hash(p.x / 2, p.y / 2, p.z / 2);
        (q.length() < 4.5 + lump * 2.5).then_some(if lump > 0.45 { Mat::Ember } else { Mat::CinnabarDark })
    }));
    // Rings of grit, wider the higher they turn.
    let ring = |i: i32| {
        let r = 5.0 + i as f32 * 3.6;
        one(piece([31, 7, 31], [15.5, 3.5, 15.5], Quat::IDENTITY, move |p| {
            let (x, y, z) = (p.x as f32 - 15.0, p.y as f32 - 3.0, p.z as f32 - 15.0);
            let turn = z.atan2(x);
            let wave = (turn * 2.0 + i as f32 * 2.0).sin() * 1.6;
            // Three tails of it, thick at the head and thinning away.
            let tail = (turn * 3.0 / TAU + i as f32 * 0.37).rem_euclid(1.0);
            let near = Vec2::new(x.hypot(z) - r - tail * 1.6, y - wave).length();
            (near < 0.5 + tail * 1.7 && hash(p.x, p.y + i * 7, p.z) < 0.35 + tail * 0.5).then_some(match hash(p.x / 2, i, p.z / 2) {
                v if v > 0.7 => Mat::Path,
                v if v > 0.35 => Mat::Earth,
                _ => Mat::BarkDark,
            })
        }))
    };
    let mut limbs = vec![(Limb::Trunk, bowl), (Limb::Head, coals), (Limb::Fire, ember(4))];
    limbs.extend((0..3).map(|i| (Limb::Seg(i as u8), ring(i))));
    limbs
}

pub fn mantis() -> Vec<(Limb, Assembly)> {
    let wood = |p: IVec3, salt: i32| match hash(p.x / 2 + salt, p.y / 5, p.z / 2) {
        v if v > 0.78 => Mat::Bark,
        v if v > 0.3 => Mat::BarkDark,
        _ => Mat::Ink,
    };
    // A long belly of petrified wood behind, in rings, and a chest that stands up in front.
    let mut trunk = one(piece([17, 15, 31], [8.5, 7.5, 3.0], Quat::from_rotation_x(0.22), move |p| {
        let (x, y, z) = (p.x as f32 - 8.0, p.y as f32 - 7.0, p.z as f32);
        let t = z / 30.0;
        let ring = (z / 5.0).fract();
        let r = (7.2 * (t * 2.6 + 0.35).sin().max(0.2)) + ring;
        (Vec2::new(x, y * 1.15).length() < r).then(|| if ring < 0.2 { Mat::Ochre } else if y > r * 0.6 { Mat::MossDark } else { wood(p, 41) })
    }));
    trunk.push(piece([11, 27, 11], [5.5, 3.0, 5.5], Quat::from_rotation_x(-0.5), move |p| {
        let (x, y, z) = (p.x as f32 - 5.0, p.y as f32, p.z as f32 - 5.0);
        let r = 4.6 - (y / 27.0 - 0.5).abs() * 1.6 + (y > 18.0) as i32 as f32 * 0.8;
        (Vec2::new(x, z).length() < r).then(|| if z < -r + 1.5 && x.abs() < 1.0 { Mat::Cinnabar } else if z < -r + 2.0 && p.y % 4 == 0 { Mat::Rock } else { wood(p, 43) })
    }));
    // A head like an axe blade, wide at the top, with two great eyes.
    let mut head = one(piece([23, 15, 9], [11.5, 6.0, 5.0], Quat::IDENTITY, move |p| {
        let (x, y, z) = ((p.x as f32 - 11.0).abs(), p.y as f32, p.z as f32);
        let wide = 2.0 + y * 0.72;
        if x > wide || y > 11.0 + x * 0.25 || z < 3.0 - y * 0.22 {
            return None;
        }
        let eye = (6.0..11.0).contains(&y) && x > wide - 4.2 && z < 4.0;
        let jaws = y < 3.0 && z < 4.0;
        Some(if eye { Mat::Ember } else if jaws { if x < 1.0 { Mat::Ink } else { Mat::Flower } } else if x < 1.0 && z < 3.0 { Mat::Cinnabar } else { stoneish(p) })
    }));
    for side in [-1.0f32, 1.0] {
        // Feelers like bare twigs.
        head.push(moved(piece([3, 18, 3], [1.5, 0.0, 1.5], Quat::from_rotation_z(-side * 0.5) * Quat::from_rotation_x(0.3), |p| {
            (p.x == 1 && p.z == 1 || p.y % 6 == 5 && p.z == 1).then_some(Mat::Ink)
        }), side * 0.2, 0.3, 0.0));
    }
    let upper = |side: f32| one(piece([9, 9, 20], [4.5, 4.5, 18.0], Quat::IDENTITY, move |p| {
        let q = p.as_vec3() - Vec3::new(4.0, 4.0, 0.0);
        let knob = (Vec3::new(q.x, q.y, q.z - 2.0)).length() < 4.0;
        (knob || Vec2::new(q.x, q.y).length() < 2.4 && p.z < 19).then(|| if knob { stoneish(p) } else { wood(p, 47 + side as i32) })
    }));
    // The scythe: a long hooked blade with a pale edge and barbs behind it.
    let blade = one(piece([5, 17, 34], [2.5, 11.0, 33.0], Quat::IDENTITY, |p| {
        let (x, y, z) = ((p.x - 2).abs(), p.y as f32 - 11.0, p.z as f32);
        let t = (33.0 - z) / 33.0;
        let drop = -t * t * 8.0;
        let tall = 6.0 * (1.0 - t * 0.85) + 0.6;
        let under = y - (drop - tall * 0.5);
        let barb = (0.1..0.65).contains(&t) && p.z % 6 < 2 && under > tall && under < tall + 2.5 && x == 0;
        let body = under >= 0.0 && under < tall && x <= (under > 1.5) as i32;
        (body || barb).then_some(if barb { Mat::RockDark } else if under < 1.2 { Mat::Flower } else if under < 2.2 { Mat::CinnabarDark } else if t > 0.8 { Mat::Flower } else { Mat::Ink })
    }));
    // Wings like two long dry leaves, veined.
    let wing = |side: f32| one(piece([15, 2, 34], [if side < 0.0 { 14.0 } else { 1.0 }, 1.0, 0.0], Quat::IDENTITY, move |p| {
        let x = if side < 0.0 { 14 - p.x } else { p.x } as f32;
        let t = p.z as f32 / 33.0;
        let wide = 12.0 * (t * 2.9 + 0.2).sin().max(0.0);
        let ragged = hash(p.x, 9, p.z / 2) * 2.0 * t;
        (x < wide - ragged && p.y == (x < 2.0) as i32).then_some(if x < 1.5 || (p.z + p.x * 2) % 9 == 0 { Mat::Ochre } else if x > wide - 3.0 { Mat::LeafLight } else { Mat::LeafMid })
    }));
    let mut limbs = vec![(Limb::Trunk, trunk), (Limb::Head, head), (Limb::Fire, ember(3))];
    for side in [-1.0f32, 1.0] {
        limbs.extend([(Limb::Blade(side), upper(side)), (Limb::Claw(side), blade.clone()), (Limb::Wing(side), wing(side))]);
        limbs.extend([-1.0, 1.0].map(|end| (Limb::Leg(side, end), root_leg(side, 19.0, 21.0, 1.9, 53))));
    }
    limbs
}

fn stoneish(p: IVec3) -> Mat {
    match hash(p.x / 3, p.y / 3, p.z / 2) {
        v if v > 0.85 => Mat::MossDark,
        v if v > 0.5 => Mat::Rock,
        _ => Mat::RockDark,
    }
}

/// How far a gait lifts a leg: they step in turns.
fn step(pose: &Pose, side: f32, end: f32) -> (f32, f32) {
    let phase = if (side > 0.0) == (end == 0.0) { 1.0 } else { -1.0 };
    (pose.sin * phase * pose.moving, (pose.cos * phase).max(0.0) * pose.moving)
}

pub fn scorpion_pose(limb: Limb, pose: &Pose) -> Transform {
    let stings = pose.attack == Some(Attack::Sting);
    let pinches = pose.attack == Some(Attack::Pincer);
    let (back, through) = (pose.back, pose.through);
    let bounce = (pose.sin * 2.0).abs() * 0.02 * pose.moving + (pose.t * 1.4).sin() * 0.012;
    // It crouches and leans away before the tail falls, then throws all of itself after it.
    let lean = if stings { back * 0.14 - through * 0.22 } else { back * -0.06 };
    let turn = Quat::from_rotation_x(lean + pose.flinch * 0.2) * Quat::from_rotation_z(pose.cos * 0.03 * pose.moving);
    let middle = Vec3::new(0.0, 0.46 + bounce - if stings { back * 0.08 } else { 0.0 }, if stings { back * 0.25 - through * 0.65 } else { back * 0.12 - through * 0.3 });
    let on = |p: Vec3| middle + turn * p;
    // The tail, link after link.
    let angle = |i: usize| {
        let rest = RESTS[i] + (pose.t * 1.8 - i as f32 * 0.5).sin() * 0.05;
        if stings { rest + (DRAWN[i] - rest) * back + (OUT[i] - rest) * through } else { rest }
    };
    let long = if stings { LINK + (STRETCH - LINK) * through } else { LINK };
    let shiver = if stings { (pose.t * 55.0).sin() * 0.025 * pose.heat * back } else { 0.0 };
    let along = |i: usize| Vec3::new(shiver * i as f32, angle(i).sin(), angle(i).cos()) * long;
    let from = |i: usize| on(Vec3::new(0.0, 0.08, 0.68)) + (0..i).map(along).sum::<Vec3>();
    match limb {
        Limb::Trunk => joint(middle, turn),
        Limb::Head => joint(on(Vec3::new(0.0, -0.02, -0.72)), turn),
        Limb::Blade(side) => {
            // Open wide and draws back, then they slam shut in front.
            let (open, raise) = if pinches { (back * 0.7 - through * 0.55, back * 0.35) } else { (back * 0.25, if stings { -back * 0.1 } else { 0.0 }) };
            let breath = (pose.t * 2.1 + side).sin() * 0.06;
            let at = on(Vec3::new(side * 0.34, -0.02, -0.55 + if pinches { back * 0.22 - through * 0.45 } else { 0.0 }));
            joint(at, turn * Quat::from_rotation_y(-side * (open + breath)) * Quat::from_rotation_x(raise))
        }
        Limb::Seg(i) => joint(from(i as usize), Quat::from_rotation_x(-angle(i as usize))).with_scale(Vec3::new(1.0, 1.0, long / LINK)),
        Limb::Tail => joint(from(STING), Quat::from_rotation_x(2.6 - angle(STING - 1))).with_scale(Vec3::splat(1.0 + pose.heat * if stings { 0.35 } else { 0.0 })),
        Limb::Leg(side, end) => {
            let (swing, lift) = step(pose, side, end);
            let turn = Quat::from_rotation_y(end * -side * 0.55 + swing * 0.3) * Quat::from_rotation_z(side * lift * 0.35);
            joint(Vec3::new(side * 0.36, 0.47 + bounce, middle.z + end * 0.38 + 0.05), turn)
        }
        _ => joint(from(STING) + Vec3::Y * 0.05, Quat::IDENTITY).with_scale(burns(pose, 0.1) * if stings { 1.0 } else { 0.15 }),
    }
}

pub fn lizard_pose(limb: Limb, pose: &Pose) -> Transform {
    let burrows = pose.attack == Some(Attack::Burrow);
    let (back, through) = (pose.back, pose.through);
    let bounce = pose.sin.abs() * 0.04 * pose.moving + (pose.t * 2.0).sin() * 0.01;
    // Head down and dug in before it goes under, drawn back like a spring before it bites.
    let dive = if burrows { back } else { 0.0 };
    let lean = if burrows { -dive * 0.6 + through * 0.35 } else { back * 0.22 - through * 0.1 };
    let wriggle = pose.cos * 0.16 * pose.moving + if burrows { (pose.t * 26.0).sin() * 0.14 * dive } else { 0.0 };
    let turn = Quat::from_rotation_y(wriggle) * Quat::from_rotation_x(lean + pose.flinch * 0.2);
    let middle = Vec3::new(0.0, 0.42 + bounce, if burrows { 0.0 } else { back * 0.3 - through * 0.35 });
    let on = |p: Vec3| middle + turn * p;
    let gape = if burrows { through * 0.7 } else { back * 0.75 - through * 0.05 } + (pose.t * 1.3).sin().max(0.0) * 0.06;
    let head_turn = turn * Quat::from_rotation_y(-wriggle * 0.8) * Quat::from_rotation_x(if burrows { 0.0 } else { back * 0.12 });
    let head = on(Vec3::new(0.0, 0.08, -0.6));
    let sway = |i: u8| Quat::from_rotation_y((pose.t * 2.2 - i as f32 * 0.9).sin() * (0.14 + 0.2 * pose.moving) * i as f32 - wriggle);
    match limb {
        Limb::Trunk => joint(middle, turn),
        Limb::Head => joint(head, head_turn),
        Limb::Jaw => joint(head + head_turn * Vec3::new(0.0, -0.03, 0.02), head_turn * Quat::from_rotation_x(-gape)),
        Limb::Seg(i) => {
            let at = (0..i).fold(on(Vec3::new(0.0, 0.0, 0.6)), |at, k| at + turn * sway(k) * Vec3::Z * 0.44);
            joint(at, turn * sway(i))
        }
        Limb::Leg(side, end) => {
            let (swing, lift) = step(pose, side, end * side);
            let digs = if burrows { (pose.t * 30.0 + side * end).sin() * 0.7 * dive } else { 0.0 };
            joint(on(Vec3::new(side * 0.22, -0.06, end * 0.4)), Quat::from_rotation_y(end * -side * 0.45 + swing * 0.5 + digs) * Quat::from_rotation_z(side * lift * 0.4))
        }
        _ => joint(head + head_turn * Vec3::new(0.0, -0.01, -0.45), head_turn).with_scale(burns(pose, 0.05)),
    }
}

pub fn whirl_pose(limb: Limb, pose: &Pose) -> Transform {
    let scours = pose.attack == Some(Attack::Scour);
    let (back, through) = (pose.back, pose.through);
    let float = FLOATS + (pose.t * 1.8).sin() * 0.07;
    // Tips back to draw breath, then throws what it holds. Sinks into its own grit before the ring.
    let tip = if scours { 0.0 } else { back * 0.5 - through * 0.75 };
    let turn = Quat::from_rotation_x(tip - pose.moving * 0.2 + pose.flinch * 0.6) * Quat::from_rotation_z((pose.t * 1.3).sin() * 0.08);
    let middle = Vec3::new(0.0, float - if scours { back * 0.55 } else { 0.0 }, 0.0);
    let on = |p: Vec3| middle + turn * p;
    let swell = 1.0 + pose.heat * 0.25;
    match limb {
        Limb::Trunk => joint(middle, turn),
        Limb::Head => joint(on(Vec3::new(0.0, 0.1, 0.0)), turn).with_scale(Vec3::splat(swell)),
        Limb::Seg(i) => {
            let k = i as f32;
            // Drawn tight before it scours, then flung out as far as the blow reaches.
            let wide = if scours { 1.0 - back * 0.35 + through * 1.45 } else { 1.0 + back * 0.15 };
            let spin = pose.t * (6.0 - k * 1.2 + pose.heat * 9.0);
            let height = 0.16 + k * 0.34 + if scours { through * (0.5 - k * 0.25) } else { 0.0 };
            joint(Vec3::new((pose.t * 2.0 + k).sin() * 0.07, height, (pose.t * 2.0 + k).cos() * 0.07), Quat::from_rotation_y(spin)).with_scale(Vec3::new(wide, 1.0, wide))
        }
        _ => joint(on(Vec3::new(0.0, 0.42, 0.0)), turn).with_scale(burns(pose, 0.3)),
    }
}

pub fn mantis_pose(limb: Limb, pose: &Pose) -> Transform {
    use Attack::{Backswing, Scythe, Shards, Stoop, Upheaval};
    let attack = pose.attack;
    let (back, through) = (pose.back, pose.through);
    let bounce = (pose.sin * 2.0).abs() * 0.035 * pose.moving + (pose.t * 1.1).sin() * 0.02;
    // Which scythe sweeps, if one does.
    let sweeps = match attack {
        Some(Scythe) => 1.0,
        Some(Backswing) => -1.0,
        _ => 0.0,
    };
    let (rears, crouch) = match attack {
        Some(Upheaval) => (back * 0.55 - through * 0.3, 0.0),
        Some(Stoop) => (back * -0.2 + through * -0.15, back * 0.55),
        Some(Shards) => (back * 0.2 - through * 0.15, back * 0.15),
        _ => (back * 0.08 - through * 0.12, 0.0),
    };
    let twist = sweeps * (-back * 0.45 + through * 0.5);
    let turn = Quat::from_rotation_y(twist) * Quat::from_rotation_x(rears + pose.flinch * 0.15) * Quat::from_rotation_z(pose.cos * 0.04 * pose.moving);
    let middle = Vec3::new(0.0, 1.12 + bounce - crouch * 0.6, 0.15);
    let on = |p: Vec3| middle + turn * p;
    let shoulder = |side: f32| on(Vec3::new(side * 0.3, 0.78, -0.48));
    // How the two arms stand: around, up, and how far the blade is folded back.
    let arm = |side: f32| {
        let breath = (pose.t * 1.3 + side).sin() * 0.05;
        let (mut around, mut up, mut fold) = (-side * 0.35, -0.55 + breath, 2.25);
        let lead = sweeps == side;
        let to = |now: (f32, f32, f32), far: (f32, f32, f32), share: f32| (now.0 + (far.0 - now.0) * share, now.1 + (far.1 - now.1) * share, now.2 + (far.2 - now.2) * share);
        let (drawn, struck) = match attack {
            Some(Scythe | Backswing) if lead => ((-side * 1.9, 0.5, 0.5), (side * 1.2, -0.25, 0.25)),
            Some(Scythe | Backswing) => ((side * 0.1, -0.7, 2.3), (-side * 0.9, -0.6, 2.0)),
            Some(Stoop) => ((-side * 0.7, 1.35, 0.7), (-side * 0.12, -0.45, 0.15)),
            Some(Upheaval) => ((-side * 0.35, 1.45, 0.45), (-side * 0.25, -0.75, -0.2)),
            // Crossed in front of the face, then flung open.
            Some(Shards) => ((side * 0.55, 0.35, 1.5), (-side * 1.45, 0.15, 0.35)),
            _ => ((around, up, fold), (around, up, fold)),
        };
        (around, up, fold) = to((around, up, fold), drawn, back);
        (around, up, fold) = to((around, up, fold), struck, through);
        (Quat::from_rotation_y(twist + around) * Quat::from_rotation_x(up), fold)
    };
    let angry = ramp(0.3, 0.45, pose.angry);
    let nod = -back * 0.2 + if attack == Some(Upheaval) { back * 0.35 - through * 0.4 } else { 0.0 };
    match limb {
        Limb::Trunk => joint(middle, turn),
        Limb::Head => joint(on(Vec3::new(0.0, 1.2, -0.72)), turn * Quat::from_rotation_x(nod) * Quat::from_rotation_y((pose.t * 0.7).sin() * 0.18 * (1.0 - pose.heat)) * Quat::from_rotation_z((pose.t * 0.43).sin() * 0.14 * (1.0 - pose.heat))),
        Limb::Blade(side) => joint(shoulder(side), arm(side).0),
        Limb::Claw(side) => {
            let (turned, fold) = arm(side);
            joint(shoulder(side) + turned * Vec3::new(0.0, 0.0, -UPPER), turned * Quat::from_rotation_x(fold))
        }
        Limb::Wing(side) => {
            // Folded on its back until it is angry or throws its shards.
            let open = f32::max(angry * 0.75, if attack == Some(Shards) { back * 0.6 + through } else if attack == Some(Stoop) { through } else { 0.0 }).min(1.0);
            let shiver = (pose.t * 34.0).sin() * 0.06 * open;
            let spread = Quat::from_rotation_y(side * (0.08 + open * 1.15)) * Quat::from_rotation_x(-open * 0.35) * Quat::from_rotation_z(side * (open * 0.55 + shiver) - side * 0.35 * (1.0 - open));
            joint(on(Vec3::new(side * 0.12, 0.42, 0.02)), turn * spread)
        }
        Limb::Leg(side, end) => {
            let (swing, lift) = step(pose, side, end * side);
            let turn = Quat::from_rotation_y(end * -side * 0.7 + swing * 0.35) * Quat::from_rotation_z(side * (lift * 0.25 + crouch * 0.35));
            joint(Vec3::new(side * 0.22, 1.08 + bounce - crouch * 0.6, 0.15 + end * 0.22), turn)
        }
        _ => joint(on(Vec3::new(0.0, 0.62, -0.62)), turn).with_scale(burns(pose, 0.25)),
    }
}

/// A crack in the ground with fire at the bottom, where the mantis opened a vent.
fn crack() -> Assembly {
    let mut out = one(piece([33, 2, 33], [16.5, 0.5, 16.5], Quat::IDENTITY, |p| {
        let q = Vec2::new(p.x as f32 - 16.0, p.z as f32 - 16.0);
        let r = q.length();
        // Five jagged arms and a hole in the middle.
        let arm = (q.to_angle() + (r * 0.55).sin() * 0.3).rem_euclid(TAU / 5.0);
        let jag = arm.min(TAU / 5.0 - arm) * r < 2.3 - r * 0.12;
        let hole = r < 6.0 + hash(p.x / 2, 1, p.z / 2) * 2.0;
        (p.y == 0 && (jag && r < 16.0 || hole)).then_some(if r < 3.5 { Mat::Ember } else { Mat::Ink })
    }));
    for i in 0..9 {
        let at = Vec2::from_angle(i as f32 * TAU / 9.0) * 0.42;
        out.push(moved(piece([5, 4, 5], [2.5, 0.0, 2.5], Quat::from_rotation_y(i as f32), move |p| {
            ((p.x - 2).abs() + (p.z - 2).abs() + p.y < 4).then_some(if i % 3 == 0 { Mat::Ochre } else { Mat::RockDark })
        }), at.x, 0.0, at.y));
    }
    out
}

fn crack_shown(
    mut commands: Commands,
    new: Query<(Entity, &Vent), Added<Vent>>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shape: Local<Option<Handle<Mesh>>>,
) {
    for (entity, vent) in &new {
        let mesh = shape.get_or_insert_with(|| meshes.add(mesh_of(&crack()))).clone();
        commands.entity(entity).insert((Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::from_translation(vent.at + Vec3::Y * 0.06).with_rotation(Quat::from_rotation_y(vent.at.x * 3.0))));
    }
}

/// Earth thrown up above a lizard that moves under it.
fn dig(mut commands: Commands, time: Res<Time>, chips: Res<Chips>, ink: Res<Ink>, under: Query<(&Body, &Fighter)>, mut count: Local<i32>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    if (t * 30.0) as i32 == ((t - dt) * 30.0) as i32 {
        return;
    }
    for (body, _) in under.iter().filter(|(_, fighter)| fighter.under()) {
        for i in 0..5 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 91);
            let out = Quat::from_rotation_y(dice(1) * TAU) * Vec3::Z;
            let mat = [Mat::Path, Mat::Ochre, Mat::Earth, Mat::RockDark, Mat::Ink][i % 5];
            spark(&mut commands, &chips, &ink, mat, body.at + out * dice(2) * 0.6 + Vec3::Y * 0.1, out * (0.5 + dice(3)) + Vec3::Y * (1.2 + dice(4) * 2.2), 9.0, 0.35 + dice(5) * 0.3, 0.07 + dice(6) * 0.11);
        }
    }
}
