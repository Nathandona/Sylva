//! Those of the mushroom hollow: a puffball on root legs, a walking cap, lights that turn out to
//! have a body, and the moth queen who guards their heart-trees. `skyfolk.rs` dresses and moves
//! them with its own. Also draws the clouds of spores they leave.

use crate::{
    effects::{Chips, spark},
    hollow::{joint, moved, one, piece},
    look::Ink,
    meshing::mesh_of,
    skyfolk::{Limb, Pose, burns, ember},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    SimSystems,
    arms::Attack,
    fight::{Fighter, Vitals},
    foe::Foe,
    fungal::{CLOUD, Cloud},
};
use sylva_worldgen::{Assembly, Dweller, Mat, noise::hash};

pub struct MushroomfolkPlugin;

impl Plugin for MushroomfolkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (cloud_shown, clouds_drift, dust).after(SimSystems));
    }
}

/// How high the moth queen hovers, in metres.
const HOVERS: f32 = 1.3;

/// Pale flesh with a few dark flecks, so that it stands out on the dim ground.
fn flesh(p: IVec3, salt: i32) -> Mat {
    match hash(p.x / 2 + salt, p.y / 2, p.z / 2) {
        v if v > 0.86 => Mat::RockDark,
        v if v > 0.62 => Mat::Path,
        _ => Mat::Flower,
    }
}

/// A short root leg that ends in a splayed foot.
fn stump(high: i32, thick: f32, salt: i32) -> Assembly {
    one(piece([9, high, 11], [4.5, high as f32, 5.0], Quat::IDENTITY, move |p| {
        let down = 1.0 - p.y as f32 / high as f32;
        let wide = thick * (1.0 + down * down * 0.7);
        let q = Vec2::new(p.x as f32 - 4.0, p.z as f32 - 5.0 + if p.y < 2 { 1.5 } else { 0.0 });
        (q.length() < wide).then_some(if hash(p.x, p.y / 3, salt) > 0.6 { Mat::Bark } else { Mat::BarkDark })
    }))
}

pub fn puffball() -> Vec<(Limb, Assembly)> {
    let sac = one(piece([27, 24, 27], [13.5, 8.0, 13.5], Quat::IDENTITY, |p| {
        let q = Vec3::new(p.x as f32 - 13.0, p.y as f32 - 11.0, p.z as f32 - 13.0);
        let lump = hash(p.x / 4, p.y / 4, p.z / 4) * 1.2;
        let r = (q / Vec3::new(12.0, 10.5, 12.0)).length() * 12.0;
        // A dark mouth on top, where the spores come out.
        let mouth = q.y > 7.0 && Vec2::new(q.x, q.z).length() < 4.0;
        let pore = hash(p.x / 3, p.y / 3 + 7, p.z / 3) > 0.9;
        (r < 11.0 + lump && !mouth).then_some(if pore && r > 9.5 { Mat::Sprout } else if q.y < -5.0 { Mat::RockDark } else { flesh(p, 3) })
    }));
    let mut face = Assembly::default();
    for side in [-1.0f32, 1.0] {
        face.push(moved(piece([3, 3, 2], [1.5, 1.5, 1.0], Quat::IDENTITY, |_| Some(Mat::Ink)), side * 0.19, 0.12, -0.55));
    }
    let mut limbs = vec![(Limb::Trunk, sac), (Limb::Head, face), (Limb::Fire, ember(3))];
    limbs.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(side, end)| (Limb::Leg(side, end), stump(8, 2.2, 5))));
    limbs
}

pub fn shellcap() -> Vec<(Limb, Assembly)> {
    // The cap: a thick dome of dark slate with a pale lip, hinged behind.
    let cap = one(piece([39, 17, 39], [19.5, 2.0, 30.0], Quat::IDENTITY, |p| {
        let q = Vec2::new(p.x as f32 - 19.0, p.z as f32 - 19.0);
        let r = q.length() / 19.0;
        let top = 15.0 * (1.0 - r * r).max(0.0).sqrt() + 1.0;
        let y = p.y as f32;
        (r < 1.0 && y <= top && y > top - 4.0).then(|| {
            if r > 0.93 {
                Mat::Flower
            } else if hash(p.x / 4, 2, p.z / 4) > 0.86 {
                Mat::Path
            } else if y > top - 1.5 {
                Mat::BarkDark
            } else {
                Mat::Ink
            }
        })
    }));
    // Gills under it, which shine when it opens.
    let gills = one(piece([31, 2, 31], [15.5, 0.0, 24.0], Quat::IDENTITY, |p| {
        let q = Vec2::new(p.x as f32 - 15.0, p.z as f32 - 15.0);
        let spoke = (q.to_angle() * 18.0 / TAU).rem_euclid(1.0) < 0.5;
        (q.length() < 15.0 && p.y == 0 && spoke).then_some(Mat::Sprout)
    }));
    let body = one(piece([19, 24, 17], [9.5, 0.0, 8.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 9.0, p.y as f32, p.z as f32 - 8.0);
        let wide = 8.5 - (y - 7.0).abs() * 0.2;
        let eye = (2..=4).contains(&(x.abs() as i32)) && (14..=17).contains(&(y as i32)) && z < -4.0;
        (Vec2::new(x, z * 1.15).length() < wide).then_some(if eye { Mat::Ember } else if y > 20.0 { Mat::RockDark } else { flesh(p, 11) })
    }));
    let mut limbs = vec![(Limb::Trunk, body), (Limb::Head, cap), (Limb::Jaw, gills)];
    limbs.extend([-1.0, 1.0].map(|side| (Limb::Leg(side, 0.0), stump(9, 3.0, 13))));
    limbs
}

pub fn glimmer() -> Vec<(Limb, Assembly)> {
    // Lights that look like any others until they are come to.
    let mut lights = Assembly::default();
    for (i, (x, y, z, size)) in [(0.0, 0.0, 0.0, 5), (0.52, 0.3, 0.1, 3), (-0.46, 0.2, -0.18, 3), (0.14, 0.6, -0.1, 2), (-0.24, -0.34, 0.2, 2), (0.4, -0.24, -0.24, 2)].into_iter().enumerate() {
        let side = size * 2 + 1;
        let mat = if i % 2 == 0 { Mat::Sprout } else { Mat::Ice };
        lights.push(moved(piece([side; 3], [side as f32 / 2.0; 3], Quat::from_rotation_y(i as f32), move |p| ((p - size).as_vec3().length() < size as f32 + 0.3).then_some(mat)), x, y, z));
    }
    // What holds them: a thin thing of dark strands, hunched under them.
    let body = one(piece([21, 30, 17], [10.5, 30.0, 8.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 10.0, p.y as f32, p.z as f32 - 8.0);
        let neck = x.hypot(z + (y - 30.0) * 0.12) < 2.0 + (30.0 - y) * 0.05;
        let chest = Vec3::new(x / 6.5, (y - 15.0) / 6.0, z / 5.0).length() < 1.0;
        let strand = (p.x + p.z * 2) % 5 == 0 && x.abs() < 8.0 - y * 0.15 && z.abs() < 4.0 && y < 18.0;
        (neck || chest || strand).then_some(if chest && hash(p.x, p.y, p.z) > 0.88 { Mat::Ice } else if strand { Mat::RockDark } else { Mat::Ink })
    }));
    let arm = |side: f32| {
        one(piece([5, 22, 5], [2.5, 21.0, 2.5], Quat::from_rotation_z(side * 0.35), move |p| {
            let q = Vec2::new(p.x as f32 - 2.0, p.z as f32 - 2.0);
            (q.length() < 0.9 + p.y as f32 * 0.05).then_some(if p.y < 3 { Mat::Flower } else { Mat::Ink })
        }))
    };
    let mut limbs = vec![(Limb::Trunk, body), (Limb::Fire, lights)];
    limbs.extend([-1.0, 1.0].map(|side| (Limb::Wing(side), arm(side))));
    limbs.extend([-1.0, 1.0].map(|side| (Limb::Leg(side, 0.0), stump(12, 1.4, 17))));
    limbs
}

pub fn moth() -> Vec<(Limb, Assembly)> {
    let fur = |p: IVec3, salt: i32| match hash(p.x + salt, p.y, p.z) {
        v if v > 0.8 => Mat::Flower,
        v if v > 0.35 => Mat::Path,
        _ => Mat::RockDark,
    };
    let body = one(piece([21, 37, 21], [10.5, 24.0, 10.5], Quat::IDENTITY, move |p| {
        let (x, y, z) = (p.x as f32 - 10.0, p.y as f32, p.z as f32 - 10.0);
        // A ruff at the shoulders, then rings that taper.
        let ruff = Vec3::new(x / 10.0, (y - 27.0) / 6.0, z / 9.0).length() < 1.0 - hash(p.x, p.y, p.z) * 0.18;
        let tail = y < 26.0 && x.hypot(z) < 2.0 + y * 0.24;
        (ruff || tail).then_some(if !ruff && (p.y / 4) % 2 == 0 { Mat::BarkDark } else { fur(p, 1) })
    }));
    let mut head = one(piece([15, 13, 13], [7.5, 2.0, 6.5], Quat::IDENTITY, move |p| {
        let q = Vec3::new(p.x as f32 - 7.0, p.y as f32 - 6.0, p.z as f32 - 6.0);
        let eye = q.x.abs() > 2.5 && q.z < -2.0 && q.y.abs() < 2.5;
        (q.length() < 6.3).then_some(if eye { Mat::Ember } else { fur(p, 2) })
    }));
    for side in [-1.0f32, 1.0] {
        // Feathered antennae.
        head.push(moved(piece([9, 22, 3], [4.5, 0.0, 1.5], Quat::from_rotation_z(-side * 0.6), move |p| {
            let (x, y) = (p.x - 4, p.y);
            (p.z == 1 && (x == 0 || y > 6 && y % 3 == 0 && x.abs() < 5 - (y - 14).abs() / 3)).then_some(Mat::Flower)
        }), side * 0.16, 0.42, 0.0));
    }
    // Wings as wide as a door: a long one above, a round one below.
    let wing = |side: f32| {
        one(piece([46, 48, 2], [if side < 0.0 { 46.0 } else { 0.0 }, 26.0, 1.0], Quat::IDENTITY, move |p| {
            let out = if side < 0.0 { 45 - p.x } else { p.x } as f32;
            let y = p.y as f32 - 26.0;
            let upper = Vec2::new((out - 22.0) / 24.0, (y - 6.0 - out * 0.22) / 11.0).length();
            let lower = Vec2::new((out - 14.0) / 15.0, (y + 12.0) / 11.5).length();
            let r = upper.min(lower);
            let eye = Vec2::new(out - 28.0, y - 12.0).length().min(Vec2::new(out - 16.0, y + 13.0).length() * 1.3);
            let vein = ((y / out.max(1.0)).atan() * 9.0).rem_euclid(1.0) < 0.16;
            (r < 1.0).then_some(if r > 0.86 {
                Mat::Flower
            } else if eye < 3.0 {
                Mat::Ink
            } else if eye < 5.5 {
                Mat::Sprout
            } else if vein {
                Mat::Ink
            } else if hash(p.x / 2, p.y / 2, 4) > 0.55 {
                Mat::RockDark
            } else {
                Mat::BarkDark
            })
        }))
    };
    // Spots that still shine once the lantern is out.
    let mut spots = Assembly::default();
    for (x, y, z) in [(-0.26, 0.06, -0.44), (0.26, 0.06, -0.44), (-0.5, 0.35, -0.1), (0.5, 0.35, -0.1), (0.0, -0.45, -0.36)] {
        spots.push(moved(piece([3, 3, 3], [1.5, 1.5, 1.5], Quat::from_rotation_y(x), |p| ((p - 1).as_vec3().length() < 1.5).then_some(Mat::Sprout)), x, y, z));
    }
    let mut limbs = vec![(Limb::Trunk, body), (Limb::Head, head), (Limb::Fire, ember(7)), (Limb::Jaw, spots)];
    limbs.extend([-1.0, 1.0].map(|side| (Limb::Wing(side), wing(side))));
    limbs
}

/// A step: how far a leg swings and how high it lifts.
fn step(pose: &Pose, phase: f32) -> (f32, f32) {
    (pose.sin * phase * pose.moving, (pose.cos * phase).max(0.0) * pose.moving)
}

pub fn puffball_pose(limb: Limb, pose: &Pose) -> Transform {
    // Swells for as long as it warns, shaking, then sags once empty.
    let shake = (pose.t * 38.0).sin() * 0.04 * pose.ready * pose.back;
    let swell = 1.0 + pose.back * 0.45 - pose.through * 0.25 + shake;
    let hop = (pose.sin * pose.moving).abs() * 0.16;
    let breathe = (pose.t * 2.0).sin() * 0.025;
    let middle = Vec3::new(0.0, 0.34 + hop, 0.0);
    let turn = Quat::from_rotation_x(pose.flinch * 0.4 - pose.through * if pose.attack == Some(Attack::Lob) { 0.5 } else { 0.0 }) * Quat::from_rotation_z(pose.sin * pose.moving * 0.1 + shake);
    let wide = Vec3::new(swell + breathe, swell - breathe, swell + breathe);
    match limb {
        Limb::Trunk => joint(middle, turn).with_scale(wide),
        Limb::Head => joint(middle + Vec3::Y * 0.18, turn).with_scale(Vec3::new(swell, 1.0, swell)),
        Limb::Leg(side, end) => {
            let (swing, lift) = step(pose, side * end);
            joint(Vec3::new(side * 0.32, 0.38 + lift * 0.12, end * 0.26), Quat::from_rotation_x(swing * 0.5) * Quat::from_rotation_z(side * 0.25))
        }
        _ => joint(middle + turn * Vec3::Y * 0.62 * swell, turn).with_scale(burns(pose, 0.05) * pose.heat.min(1.0)),
    }
}

pub fn shellcap_pose(limb: Limb, pose: &Pose) -> Transform {
    let stamps = pose.attack == Some(Attack::Stamp);
    // Shut, the cap hangs before it like a shield. It only lifts to attack.
    let opens = if pose.attack.is_some() { (pose.ready * 1.5).min(1.0) * (1.0 - (pose.after * 1.4 - 0.4).clamp(0.0, 1.0)) } else { 0.0 };
    let rise = if stamps { pose.back * 0.55 - pose.through * 0.25 } else { 0.0 };
    let bob = pose.sin.abs() * pose.moving * 0.07;
    let lean = Quat::from_rotation_x(pose.flinch * 0.35 - pose.through * if stamps { 0.0 } else { 0.35 });
    let shut = -0.16 - bob;
    let tilt = shut + opens * 1.05 + if stamps { 0.0 } else { -pose.through * 0.9 };
    let hinge = Vec3::new(0.0, 1.22 + bob + rise, 0.34);
    match limb {
        Limb::Trunk => joint(Vec3::new(0.0, 0.22 + bob + rise, 0.05), lean),
        Limb::Head => joint(hinge, lean * Quat::from_rotation_x(tilt)),
        Limb::Jaw => joint(hinge - Vec3::Y * 0.04, lean * Quat::from_rotation_x(tilt)),
        Limb::Leg(side, _) => {
            let (swing, lift) = step(pose, side);
            joint(Vec3::new(side * 0.26, 0.42 + lift * 0.14 + rise, 0.05), Quat::from_rotation_x(swing * 0.55 - rise * side.abs() * 0.5))
        }
        _ => Transform::default(),
    }
}

/// `lurks` is how much it still passes for a handful of lights: 1 before it is found out.
pub fn glimmer_pose(limb: Limb, pose: &Pose) -> Transform {
    let shown = 1.0 - pose.lurks;
    let lashes = pose.attack == Some(Attack::Tendril);
    let drift = Vec3::new((pose.t * 0.9).sin() * 0.14, (pose.t * 1.6).sin() * 0.12, (pose.t * 0.7).cos() * 0.14);
    let lean = Quat::from_rotation_x(pose.back * 0.35 - pose.through * if lashes { 0.6 } else { 0.1 } + pose.flinch * 0.5);
    let high = 0.6 + shown * 1.15;
    match limb {
        // The lights draw together before they flash.
        Limb::Fire => {
            let gathered = 1.0 - if lashes { 0.0 } else { pose.back * 0.45 } + pose.through * if lashes { 0.0 } else { 1.4 } + pose.heat * 0.25;
            joint(Vec3::new(0.0, high + 0.22, -0.12) + drift * (1.0 - shown * 0.7), Quat::from_rotation_y(pose.t * (0.6 + pose.heat * 5.0))).with_scale(Vec3::splat(gathered))
        }
        Limb::Trunk => joint(Vec3::new(0.0, high, 0.0), lean).with_scale(Vec3::splat(shown)),
        Limb::Wing(side) => {
            let raise = if lashes && side > 0.0 { pose.back * 2.2 - pose.through * 1.9 } else if !lashes { pose.back * 1.4 - pose.through * 0.6 } else { 0.0 };
            let reach = if lashes && side > 0.0 { 1.0 + pose.through * 2.4 } else { 1.0 };
            joint(Vec3::new(side * 0.26, high - 0.6, 0.0), Quat::from_rotation_x(raise + (pose.t * 1.3 + side).sin() * 0.1) * Quat::from_rotation_z(side * pose.back * 0.3)).with_scale(Vec3::new(shown, shown * reach, shown))
        }
        Limb::Leg(side, _) => {
            let (swing, lift) = step(pose, side);
            joint(Vec3::new(side * 0.17, 0.6 * shown + lift * 0.1, 0.0), Quat::from_rotation_x(swing * 0.6)).with_scale(Vec3::splat(shown))
        }
        _ => Transform::default(),
    }
}

pub fn moth_pose(limb: Limb, pose: &Pose) -> Transform {
    let swoops = pose.attack == Some(Attack::Swoop);
    let pours = pose.attack == Some(Attack::Downpour);
    let buffets = matches!(pose.attack, Some(Attack::Buffet | Attack::Backswing | Attack::Scales));
    let float = HOVERS + (pose.t * 2.2).sin() * 0.09 - if swoops { pose.through * 0.75 } else { 0.0 } + if pours { pose.back * 0.5 } else { 0.0 };
    let tip = if swoops { pose.back * 0.45 - pose.through * 1.0 } else { pose.back * 0.3 - pose.through * 0.35 };
    let turn = Quat::from_rotation_x(tip - pose.moving * 0.2 + pose.flinch * 0.45);
    let middle = Vec3::new(0.0, float, 0.0);
    let on = |p: Vec3| middle + turn * p;
    // The lantern goes out for good once it has lost half its health.
    let dark = pose.angry;
    match limb {
        Limb::Trunk => joint(middle, turn),
        Limb::Head => joint(on(Vec3::new(0.0, 0.5, -0.12)), turn),
        Limb::Wing(side) => {
            let beat = (pose.t * (3.2 + pose.moving * 2.0 + dark * 2.0)).sin() * 0.3 * (1.0 - pose.back);
            // Both swept far back, then clapped forward.
            let sweep = if buffets { pose.back * 0.95 - pose.through * 1.25 } else { 0.0 };
            let lift = if swoops { pose.back * 0.7 + pose.through * 0.4 } else if pours { pose.back * 0.9 - pose.through * 0.7 } else { 0.0 };
            joint(on(Vec3::new(side * 0.2, 0.2, 0.18)), turn * Quat::from_rotation_y(-side * (0.2 + sweep + beat)) * Quat::from_rotation_z(side * (0.1 + lift + beat * 0.5)))
        }
        Limb::Fire => joint(on(Vec3::new(0.0, -0.98, 0.0)), turn).with_scale(burns(pose, 0.65) * (1.0 - dark)),
        Limb::Jaw => joint(middle, turn).with_scale(Vec3::splat(dark)),
        _ => Transform::default(),
    }
}

/// The ground under a cloud: a broken ring of dots as wide as it bites.
fn ring() -> Assembly {
    let half = (CLOUD / crate::hollow::VOXEL) as i32;
    let side = half * 2 + 1;
    one(piece([side, 1, side], [side as f32 / 2.0, 0.0, side as f32 / 2.0], Quat::IDENTITY, move |p| {
        let q = Vec2::new((p.x - half) as f32, (p.z - half) as f32);
        let r = q.length();
        let edge = r > half as f32 - 2.5 && r <= half as f32 && (q.to_angle() * 22.0 / PI).rem_euclid(1.0) < 0.65;
        let speck = r < half as f32 - 5.0 && hash(p.x / 2, 5, p.z / 2) > 0.95;
        (edge || speck).then_some(if edge { Mat::Sprout } else { Mat::Flower })
    }))
}

fn cloud_shown(mut commands: Commands, new: Query<(Entity, &Cloud), Added<Cloud>>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, mut shape: Local<Option<Handle<Mesh>>>) {
    for (entity, cloud) in &new {
        let mesh = shape.get_or_insert_with(|| meshes.add(mesh_of(&ring()))).clone();
        commands.entity(entity).insert((Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::from_translation(cloud.at + Vec3::Y * 0.08)));
    }
}

/// The ring follows its cloud, and the spores hang over it.
fn clouds_drift(mut commands: Commands, time: Res<Time>, chips: Res<Chips>, ink: Res<Ink>, mut clouds: Query<(Entity, &Cloud, &mut Transform)>, mut count: Local<i32>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let often = (t * 30.0) as i32 != ((t - dt) * 30.0) as i32;
    for (entity, cloud, mut place) in &mut clouds {
        place.translation = cloud.at + Vec3::Y * 0.08;
        // Beats while it warns.
        place.scale = Vec3::splat(if cloud.warns > 0.0 { 1.0 - (t * 9.0 + entity.index_u32() as f32).sin().abs() * 0.07 } else { 1.0 });
        if !often || cloud.warns > 0.0 {
            continue;
        }
        for _ in 0..4 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 57);
            let out = Quat::from_rotation_y(dice(1) * TAU) * Vec3::Z * dice(2).sqrt() * CLOUD;
            let mat = [Mat::Sprout, Mat::Flower, Mat::Path][(dice(3) * 3.0) as usize % 3];
            spark(&mut commands, &chips, &ink, mat, cloud.at + out + Vec3::Y * (0.2 + dice(4) * 1.3), Vec3::Y * (0.1 + dice(5) * 0.35), -0.1, 0.6 + dice(6) * 0.5, 0.05 + dice(7) * 0.07);
        }
    }
}

/// Once the moth's light is out, the dust that falls from it is what there is to follow.
fn dust(mut commands: Commands, time: Res<Time>, chips: Res<Chips>, ink: Res<Ink>, moths: Query<(&Foe, &Transform, &Fighter, &Vitals)>, mut count: Local<i32>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    if (t * 20.0) as i32 == ((t - dt) * 20.0) as i32 {
        return;
    }
    for (Foe(kind), place, fighter, vitals) in &moths {
        if *kind != Dweller::Moth || vitals.is_down() || !fighter.is_angry(vitals) {
            continue;
        }
        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 83);
        let off = Vec3::new(dice(1) - 0.5, 0.0, dice(2) - 0.5) * 1.4;
        spark(&mut commands, &chips, &ink, Mat::Sprout, place.translation + off + Vec3::Y * (1.0 + dice(3)), Vec3::Y * -0.1, 0.5, 1.6, 0.06 + dice(4) * 0.05);
    }
}
