//! What crossing the world looks like: the leaf every hero flies under, how they hang from it and
//! climb, the air that rises, the strokes off the wing tips and the dust of a long stride. The
//! rules are in `glide.rs` of the simulation.

use crate::{
    camera::Orbit,
    effects::{Chips, spark, streak},
    hero::{Hero, Pose, ramp},
    look::Ink,
    meshing::mesh_of,
    settings::{Do, Settings},
    stream::Landmark,
    wanderer::{SHIN, THIGH},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Place, Player, SimSystems,
    glide::{STRIDE, TOP, stride_pace},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct GliderPlugin;

impl Plugin for GliderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (make, (spread, strokes, dust)).chain().after(crate::hero::animate).after(SimSystems))
            .add_systems(Update, (rising, carry_camera).after(SimSystems));
    }
}

/// Size of a voxel of the leaf.
const GRAIN: f32 = 0.05;
/// Where the hands hold the spar, from the feet, in metres. The body swings about this line.
pub const GRIP: Vec3 = Vec3::new(0.0, 1.68, -0.08);
/// The same, one hand, in units.
const HAND: Vec3 = Vec3::new(7.6, 28.0, -1.3);
/// Half the span of the leaf, and where its tip bends.
const SPAN: f32 = 1.75;
const HINGE: f32 = 1.05;
/// Seconds it takes to open or fold.
pub const UNFOLDS: f32 = 0.2;
/// How far the front edge is raised, in radians.
const INCIDENCE: f32 = 0.16;
/// Above this speed the wing tips draw strokes in the air.
const FAST: f32 = 13.5;

/// One part of the glider of a hero: the spar, or half a leaf.
#[derive(Component)]
struct Wing {
    of: Entity,
    /// -1 left, 1 right, 0 the spar.
    side: f32,
    tip: bool,
}

/// How high the leaf is above the grip, this far out and back.
fn camber(x: f32, z: f32) -> f32 {
    let out = x / SPAN;
    0.34 - 0.2 * (1.0 - out).powi(4) + 0.3 * out * out - 0.09 * (z - 0.25).abs().powf(1.5)
}

/// A broad ginkgo leaf that opens from the middle of the spar to one side, between two distances
/// from the middle.
fn leaf(side: f32, from: f32, to: f32) -> Assembly {
    // Where the stalk is: past the middle, so that the two leaves overlap.
    let stalk = Vec2::new(-0.26, -0.14);
    let wide = ((to - from) / GRAIN).ceil() as i32;
    let (deep, tall) = (30, 16);
    let low = -0.02;
    let model = VoxelModel::from_fn(IVec3::new(wide, tall, deep), |p| {
        let x = from + (p.x as f32 + 0.5) * GRAIN;
        let z = -0.3 + (p.z as f32 + 0.5) * GRAIN;
        let at = Vec2::new(x, z) - stalk;
        let (r, turn) = (at.length(), at.y.atan2(at.x));
        // The fan, from the leading edge round to the back.
        let (ahead, behind) = (-0.02, 0.92);
        let share = (turn - ahead) / (behind - ahead);
        // Scalloped, with the cleft that a ginkgo has.
        let cleft = (1.0 - ((share - 0.55) / 0.07).abs()).max(0.0) * 0.36;
        let scallop = (share * 9.0 * PI).sin().abs() * 0.09;
        let reach = (SPAN + 0.26) * (1.0 - share.clamp(0.0, 1.0).powi(2) * 0.34) - cleft - 0.09 + scallop;
        let front = -0.15 + 0.1 * (x / SPAN).powi(3);
        if r > reach || turn > behind || z < front {
            return None;
        }
        let vein = [0.04, 0.19, 0.35, 0.52, 0.7, 0.88].into_iter().any(|a: f32| (turn - a).abs() * r < GRAIN * 0.55);
        let level = ((camber(x, z) - low) / GRAIN) as i32;
        // Gold towards the edge, as a ginkgo turns, and the green of the living leaf by the stalk.
        let out = r / reach;
        let thick = if vein { p.y == level || p.y == level - 1 } else { p.y == level };
        thick.then_some(match () {
            _ if z < front + 0.06 => Mat::Bamboo,
            _ if r > reach - 0.08 => Mat::Flower,
            _ if vein => if out > 0.55 { Mat::Bark } else { Mat::LeafDark },
            _ if out > 0.66 => Mat::Ochre,
            // Where the two colours meet, one runs into the other.
            _ if out > 0.56 && hash(p.x, p.z, 41) > 0.5 => Mat::Ochre,
            _ => Mat::LeafLight,
        })
    });
    let model = if side < 0.0 {
        VoxelModel::from_fn(model.size, |p| {
            let mat = model.get(IVec3::new(model.size.x - 1 - p.x, p.y, p.z));
            Mat::ALL.into_iter().find(|other| *other as u8 == mat)
        })
    } else {
        model
    };
    // Pivots on the middle, or on the hinge of the tip.
    let hinge = if from > 0.0 { from } else { 0.0 };
    let pivot_x = if side < 0.0 { (to - hinge) / GRAIN } else { (hinge - from) / GRAIN };
    let pivot = Vec3::new(pivot_x, (camber(hinge, 0.1) - low) / GRAIN, 0.3 / GRAIN);
    let mut out = Assembly::default();
    out.push(Part::new(model, pivot, Vec3::ZERO, Quat::IDENTITY, GRAIN));
    out
}

/// The bent bamboo the leaves grow on, with red cord where it is held and tied.
fn spar() -> Assembly {
    let (wide, tall, deep) = (64, 18, 7);
    // How high it runs: straight through the hands, then up in an arch to carry the leaves.
    let line = |x: f32| {
        let out = x.abs();
        let arch = if out < 0.46 { 0.16 * (1.0 - (out / 0.46).powi(2)) } else { 0.0 };
        arch + ((out - 0.55).max(0.0) * 0.36).min(0.34)
    };
    let model = VoxelModel::from_fn(IVec3::new(wide, tall, deep), |p| {
        let x = (p.x as f32 + 0.5 - wide as f32 / 2.0) * GRAIN;
        let y = (p.y as f32 - 3.0) * GRAIN;
        let z = (p.z as f32 - 3.0) * GRAIN;
        let thick = if x.abs() < 1.0 { 0.055 } else { 0.038 };
        let rod = (y - line(x)).hypot(z) < thick;
        let grip = (x.abs() - 0.46).abs() < 0.11;
        let cord = (y - line(x)).hypot(z) < thick + 0.03 && (grip || x.abs() < 0.06);
        // A stay from the arch to the leaves.
        let stay = x.abs() < 0.04 && z.abs() < 0.04 && y > 0.16 && y < camber(0.0, 0.0);
        // The ends of the cord hang from the grips.
        let loose = (x.abs() - 0.55).abs() < 0.03 && z.abs() < 0.03 && y < line(x) && y > line(x) - 0.14;
        match () {
            _ if cord || loose => Some(if p.x % 2 == 0 { Mat::Cinnabar } else { Mat::CinnabarDark }),
            _ if rod || stay => Some(if p.x % 9 == 0 { Mat::BarkDark } else { Mat::Bamboo }),
            _ => None,
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0, 3.0, 3.5), Vec3::ZERO, Quat::IDENTITY, GRAIN));
    out
}

fn make(mut commands: Commands, heroes: Query<Entity, Added<Hero>>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    for hero in &heroes {
        let parts = [(0.0, false, spar()), (-1.0, false, leaf(-1.0, 0.0, HINGE)), (1.0, false, leaf(1.0, 0.0, HINGE)), (-1.0, true, leaf(-1.0, HINGE, SPAN)), (1.0, true, leaf(1.0, HINGE, SPAN))];
        for (side, tip, shape) in parts {
            commands.spawn((Wing { of: hero, side, tip }, Mesh3d(meshes.add(mesh_of(&shape))), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::Hidden, ChildOf(hero)));
        }
    }
}

/// Unfolds the leaf, holds it level over the swinging body, and lets its tips tremble.
fn spread(time: Res<Time>, heroes: Query<(&Body, &Hero)>, mut wings: Query<(&Wing, &mut Transform, &mut Visibility), Without<Hero>>) {
    let t = time.elapsed_secs();
    for (wing, mut drawn, mut seen) in &mut wings {
        let Ok((body, hero)) = heroes.get(wing.of) else { continue };
        *seen = if hero.open > 0.01 { Visibility::Inherited } else { Visibility::Hidden };
        if hero.open <= 0.01 {
            continue;
        }
        let open = ramp(0.0, 1.0, hero.open);
        let share = ramp(5.0, TOP, body.velocity.xz().length());
            // It stays level while the body trails back under it, its front edge a little raised.
        let level = Quat::from_rotation_x(hero.pitch * 0.85 + INCIDENCE);
        let fold = Quat::from_rotation_y(-wing.side * (1.0 - open) * 1.4);
        let droop = wing.side * (t * (8.0 + 16.0 * share) + wing.side * 1.3).sin() * (0.015 + 0.02 * share);
        let placed = level * fold * Quat::from_rotation_z(droop);
        let grow = Vec3::new(0.25 + 0.75 * open, 1.0, 0.45 + 0.55 * open);
        // The tip hangs on its hinge and trembles, more the faster it goes.
        let at = if wing.tip { Vec3::new(wing.side * HINGE, camber(HINGE, 0.1), 0.0) } else { Vec3::ZERO };
        let beat = (t * (13.0 + 22.0 * share) + wing.side * 2.0).sin() * (0.03 + 0.13 * share) + 0.05 * share;
        let flutter = if wing.tip { Quat::from_rotation_z(wing.side * beat) } else { Quat::IDENTITY };
        // One leaf lies a little over the other.
        *drawn = Transform::from_translation(GRIP + Vec3::Y * 0.02 * wing.side + placed * (at * grow)).with_rotation(placed * flutter).with_scale(grow);
    }
}

/// Pale strokes off the wing tips when fast.
#[allow(clippy::too_many_arguments)]
fn strokes(mut commands: Commands, time: Res<Time>, heroes: Query<(&Body, &Hero, &Transform)>, chips: Res<Chips>, ink: Res<Ink>, mut wait: Local<f32>) {
    *wait += time.delta_secs();
    if *wait < 0.03 {
        return;
    }
    *wait = 0.0;
    for (body, hero, root) in &heroes {
        let speed = body.velocity.length();
        if !body.gliding || speed < FAST || hero.open < 1.0 {
            continue;
        }
        let back = -body.velocity.normalize_or_zero();
        for side in [-1.0, 1.0] {
            let tip = root.transform_point(GRIP + Vec3::new(side * (SPAN - 0.12), camber(SPAN - 0.12, 0.3), 0.3));
            let long = 0.35 + (speed - FAST) * 0.09;
            streak(&mut commands, &chips, &ink, Mat::Cloud, tip, tip + back * long, 0.022, 0.16);
        }
    }
}

/// Small dust behind a stride.
fn dust(mut commands: Commands, heroes: Query<(Entity, &Body, &Hero)>, chips: Res<Chips>, ink: Res<Ink>, mut last: Local<bevy::platform::collections::HashMap<Entity, i32>>, mut count: Local<i32>) {
    for (who, body, hero) in &heroes {
        let step = ((hero.gait().0 - PI / 2.0) / PI).floor() as i32;
        let new = last.insert(who, step) != Some(step);
        if !new || !body.grounded || stride_pace(body) < 1.0 + (STRIDE - 1.0) * 0.4 {
            continue;
        }
        let back = -body.velocity.with_y(0.0).normalize_or_zero();
        for i in 0..8 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 29) - 0.5;
            let at = body.at + Vec3::new(dice(1) * 0.3, 0.06, dice(2) * 0.3);
            let speed = back * (1.0 + dice(3)) + Vec3::new(dice(4), 0.9 + dice(5), dice(6));
            spark(&mut commands, &chips, &ink, if i % 2 == 0 { Mat::Cloud } else { Mat::Flower }, at, speed, 2.6, 0.55 + dice(7) * 0.25, 0.11 + dice(8) * 0.05);
        }
    }
}

/// How far a draft is drawn from.
const SEEN: f32 = 260.0;
/// Metres that a ribbon of a draft climbs in one turn, and in one second.
const TURN: f32 = 15.0;
const RISING: f32 = 4.2;
/// How much of a turn one ribbon is long, and how many of them turn abreast.
const LONG: f32 = 3.6;
const ABREAST: i32 = 2;
/// Metres at both ends of a draft in which what it carries comes and goes.
const ENDS: f32 = 7.0;

/// Something the air takes up around a draft, over and over.
#[derive(Component)]
struct Carried {
    /// How high it starts, in metres, and how high the draft goes.
    from: f32,
    tall: f32,
    out: f32,
    angle: f32,
    pace: f32,
    turn: f32,
    age: f32,
}

impl Carried {
    fn at(&self, time: f32) -> Transform {
        let high = (self.from + time * self.pace).rem_euclid(self.tall);
        // It winds out of the ground, opens as it climbs and closes at the top.
        let ends = ramp(0.0, ENDS, high) * ramp(0.0, ENDS, self.tall - high);
        let out = self.out * (0.45 + 0.75 * high / self.tall) * ends * ramp(0.0, 0.8, self.age);
        Transform::from_xyz(0.0, high, 0.0).with_rotation(Quat::from_rotation_y(-self.angle - high / self.turn * TAU)).with_scale(Vec3::splat(out.max(0.001)))
    }
}

/// One ribbon of wind around an axis one metre away: thin at both ends, and climbing.
fn ribbon(mat: Mat) -> Assembly {
    const PARTS: i32 = 22;
    let mut out = Assembly::default();
    let climb = TURN / TAU / 6.0;
    let on = |i: f32| {
        let angle = (i / PARTS as f32 - 0.5) * LONG;
        Vec3::new(angle.cos(), angle * climb, angle.sin())
    };
    for i in 0..PARTS {
        let (from, to) = (on(i as f32), on(i as f32 + 1.0));
        // Thickest near its head, as a brush lays it.
        let t = (i as f32 + 0.5) / PARTS as f32;
        let high = 1 + (8.0 * (t.powf(0.8) * PI).sin()).round() as i32;
        let grain = 0.036;
        let long = (from.distance(to) / grain).ceil() as i32 + 1;
        let model = VoxelModel::from_fn(IVec3::new(2, high, long), |_| Some(mat));
        out.push(Part::new(model, Vec3::new(1.0, high as f32 / 2.0, long as f32 / 2.0), (from + to) / 2.0, towards(from, to).rotation, grain));
    }
    out
}

/// Ribbons and leaves that wind up wherever the air rises. They are hung once, when one comes near
/// enough to see it, and only turn and climb after that.
#[allow(clippy::too_many_arguments)]
fn rising(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    camera: Single<&Transform, (With<Camera3d>, Without<Carried>)>,
    (chips, ink, mut meshes): (Res<Chips>, Res<Ink>, ResMut<Assets<Mesh>>),
    mut carried: Query<(&mut Carried, &mut Transform)>,
    mut hung: Local<bevy::platform::collections::HashMap<IVec3, Entity>>,
    mut shapes: Local<Option<[Handle<Mesh>; 2]>>,
) {
    let shapes = shapes.get_or_insert_with(|| [Mat::Flower, Mat::LeafLight].map(|mat| meshes.add(mesh_of(&ribbon(mat)))));
    let eye = camera.translation.xz();
    let near: Vec<_> = place.0.sites().flat_map(|site| &site.drafts).chain(place.0.room().into_iter().flat_map(|room| &room.drafts)).filter(|draft| draft.at.xz().distance(eye) < SEEN).map(|draft| (draft.at.round().as_ivec3(), *draft)).collect();
    hung.retain(|key, root| {
        let stays = near.iter().any(|(other, _)| other == key);
        if !stays {
            commands.entity(*root).try_despawn();
        }
        stays
    });
    for (key, draft) in near {
        hung.entry(key).or_insert_with(|| {
            let tall = draft.top - draft.at.y;
            let dice = |i: i32, salt: i32| hash(key.x + i * 7, salt, key.z);
            let root = commands.spawn((Transform::from_translation(draft.at), Visibility::default())).id();
            // As many ribbons one over another as leave a gap between them.
            let rows = (tall / (TURN * LONG / TAU * 1.35)).round().max(2.0) as i32;
            for i in 0..rows * ABREAST {
                let (row, side) = (i / ABREAST, i % ABREAST);
                let wind = Carried {
                    from: (row as f32 + side as f32 / ABREAST as f32 + dice(i, 1) * 0.3) * tall / rows as f32,
                    tall,
                    out: draft.radius * (0.7 + 0.35 * dice(i, 2)),
                    angle: (side as f32 / ABREAST as f32 + dice(i, 11) * 0.3) * TAU,
                    pace: RISING,
                    turn: TURN,
                    age: 0.0,
                };
                let shape = shapes[(dice(i, 3) > 0.7) as usize].clone();
                commands.spawn((wind, Mesh3d(shape), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::splat(0.001)), NotShadowCaster, Landmark, ChildOf(root)));
            }
            for i in 0..(tall / 3.0) as i32 {
                let leaf = Carried {
                    from: dice(i, 4) * tall,
                    tall,
                    out: 1.0,
                    angle: dice(i, 5) * TAU,
                    pace: RISING * (0.7 + 0.8 * dice(i, 6)),
                    turn: TURN * 0.8,
                    age: 0.0,
                };
                let holder = commands.spawn((leaf, Transform::from_scale(Vec3::splat(0.001)), Visibility::default(), ChildOf(root))).id();
                let mat = [Mat::LeafMid, Mat::LeafLight, Mat::Ochre][(dice(i, 7) * 2.99) as usize];
                let place = Transform::from_xyz(draft.radius * (0.3 + 0.6 * dice(i, 8)), 0.0, 0.0).with_rotation(Quat::from_euler(EulerRot::XYZ, dice(i, 9) * TAU, dice(i, 10) * TAU, 0.0)).with_scale(Vec3::new(0.34, 0.09, 0.22));
                commands.spawn((chips.of(mat), MeshMaterial3d(ink.0.clone()), place, NotShadowCaster, Landmark, ChildOf(holder)));
            }
            root
        });
    }
    let (now, step) = (time.elapsed_secs(), time.delta_secs());
    for (mut wind, mut at) in &mut carried {
        wind.age += step;
        *at = wind.at(now);
    }
}

/// A or D bank the glider, and the camera goes round with it, so that it stays behind.
fn carry_camera(me: Res<crate::Me>, time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, settings: Res<Settings>, heroes: Query<(&Player, &Body)>, mut orbit: ResMut<Orbit>, mut was: Local<Option<f32>>) {
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let banks = body.gliding && (settings.pressed(&keys, Do::Left) || settings.pressed(&keys, Do::Right));
    let wrap = |a: f32| (a + PI).rem_euclid(TAU) - PI;
    if banks && let Some(was) = *was {
        let behind = wrap(body.yaw - orbit.yaw) * (1.0 - (-2.5 * time.delta_secs()).exp());
        orbit.yaw += wrap(body.yaw - was) + behind;
    }
    *was = Some(body.yaw);
}

fn blend(into: &mut Transform, to: Transform, t: f32) {
    into.translation = into.translation.lerp(to.translation, t);
    into.rotation = into.rotation.slerp(to.rotation, t);
    into.scale = into.scale.lerp(to.scale, t);
}

/// A limb of a length hanging from `from` that reaches towards `to`.
fn towards(from: Vec3, to: Vec3) -> Transform {
    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, (to - from).normalize_or(Vec3::NEG_Y)))
}

/// Legs from the hips, each with the angle of its thigh and the bend of its knee.
fn legs(pose: &mut Pose, t: f32, of: [(f32, f32, f32); 2], hips: Vec3) {
    for (i, (swing, knee, out)) in of.into_iter().enumerate() {
        let side = i as f32 * 2.0 - 1.0;
        let thigh = Transform::from_translation(hips + Vec3::new(1.9 * side, 0.4, 0.0)).with_rotation(Quat::from_rotation_z(out * side) * Quat::from_rotation_x(swing));
        let shin = Transform::from_translation(thigh.transform_point(Vec3::NEG_Y * THIGH)).with_rotation(Quat::from_rotation_z(out * side) * Quat::from_rotation_x(swing - knee));
        blend(&mut pose.thighs[i], thigh, t);
        blend(&mut pose.shins[i], shin, t);
    }
}

const HIPS: f32 = THIGH + SHIN - 0.4;

/// The staff goes on the back while the hands are busy.
fn stow(pose: &mut Pose, t: f32) {
    let across = Transform::from_translation(Vec3::new(-2.6, 12.0, 4.6)).with_rotation(Quat::from_rotation_z(-0.55));
    let staff = pose.staff.scale;
    blend(&mut pose.staff, across.with_scale(staff), t);
    for blade in &mut pose.blades {
        blade.scale *= 1.0 - t;
    }
    pose.gourd.scale *= 1.0 - t;
}

/// Hanging from the spar with both hands. `speed` is 0 slow to 1 at full dive.
pub fn hang(pose: &mut Pose, t: f32, speed: f32, time: f32) {
    let sway = (time * 2.3).sin();
    let upper = Transform::from_translation(Vec3::new(0.0, HIPS, 0.0)).with_rotation(Quat::from_rotation_x(-0.06));
    blend(&mut pose.torso, upper, t);
    let shoulders = [-1.0, 1.0].map(|side| Vec3::new(4.8 * side, 19.0, 0.0));
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        blend(&mut pose.arms[i], towards(shoulders[i], HAND * Vec3::new(side, 1.0, 1.0)), t);
    }
    blend(&mut pose.cloak, Transform::from_translation(Vec3::new(0.0, 20.2, 0.0)), t);
    blend(&mut pose.head, Transform::from_translation(Vec3::new(0.0, 20.6, -0.6)).with_rotation(Quat::from_rotation_x(0.12 + speed * 0.3)), t);
    // Legs loose, one knee up, both trailing straighter in a dive.
    let loose = 1.0 - speed * 0.7;
    legs(pose, t, [(0.45 * loose + sway * 0.07 - 0.1, 1.0 * loose + 0.15, 0.05), (0.1 * loose - sway * 0.06 - 0.15, 0.5 * loose + 0.1, 0.08)], Vec3::new(0.0, HIPS, 0.0));
    stow(pose, t);
}

/// Hands and feet on the face of a wall, one after the other. `at` turns as the climb goes on.
pub fn cling(pose: &mut Pose, t: f32, at: f32) {
    let step = at.sin();
    let upper = Transform::from_translation(Vec3::new(step * 0.5, HIPS - 0.6, -0.6)).with_rotation(Quat::from_rotation_z(step * 0.09) * Quat::from_rotation_x(-0.14));
    blend(&mut pose.torso, upper, t);
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let shoulder = Vec3::new(4.8 * side, 18.4, -1.6);
        let reach = step * side;
        let hand = shoulder + Vec3::new(side * (7.5 - reach * 1.0), 3.4 + reach * 5.0, -3.6 - reach * 0.5);
        blend(&mut pose.arms[i], towards(shoulder, hand), t);
    }
    blend(&mut pose.cloak, Transform::from_translation(Vec3::new(step * 0.3, 19.6, -1.6)).with_rotation(Quat::from_rotation_x(-0.14)), t);
    blend(&mut pose.head, Transform::from_translation(Vec3::new(step * 0.3, 20.0, -2.4)).with_rotation(Quat::from_rotation_x(0.35) * Quat::from_rotation_y(-step * 0.2)), t);
    let leg = |reach: f32| (0.75 + reach * 0.65, 1.5 + reach * 0.75, 0.42);
    legs(pose, t, [leg(step), leg(-step)], Vec3::new(step * 0.5, HIPS - 0.6, -0.4));
    stow(pose, t);
}

/// How far the body trails behind the hands, in radians, at this speed.
pub fn trail(speed: f32) -> f32 {
    0.1 + 0.62 * ramp(6.0, TOP, speed)
}

/// Where the root of the hero goes so that the body swings and banks about its hands.
pub fn swing(yaw: f32, pitch: f32, bank: f32) -> (Vec3, Quat) {
    let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(bank) * Quat::from_rotation_x(-pitch);
    (Quat::from_rotation_y(yaw) * GRIP - turn * GRIP, turn)
}

/// `--try glide`: on the brink of the void beside the heart-tree of the clouds, looking out.
pub fn try_out(place: Res<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut sylva_sim::fight::Vitals), With<Player>>) {
    let (at, way) = brink(&place.0.terrain);
    for (mut body, mut vitals) in &mut heroes {
        let yaw = (-way.x).atan2(-way.y);
        *body = Body::new(at);
        body.yaw = yaw;
        vitals.return_to(at);
        orbit.yaw = yaw;
    }
}

/// The last ground before the void that holds the draft, and the way out over it.
pub fn brink(land: &sylva_worldgen::Terrain) -> (Vec3, Vec2) {
    let id = sylva_worldgen::RegionId::new(0, -1);
    let (heart, way) = (land.heart(id), land.void_way(id).normalize());
    let out = (6..60).map(|i| i as f32).find(|far| {
        let p = heart + way * (far + 1.5);
        land.surface(p.x, p.y) < sylva_worldgen::terrain::CLOUD_LEVEL
    });
    let p = heart + way * out.unwrap_or(20.0);
    (Vec3::new(p.x, land.surface(p.x, p.y), p.y), way)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_worldgen::{Terrain, terrain::CLOUD_LEVEL};

    #[test]
    fn the_brink_has_ground_behind_and_the_void_ahead() {
        for seed in 0..20 {
            let land = Terrain { seed };
            let (at, way) = brink(&land);
            let ahead = at.xz() + way * 4.0;
            assert!(at.y > CLOUD_LEVEL, "seed {seed}: in the clouds at {at}");
            assert!(land.surface(ahead.x, ahead.y) < CLOUD_LEVEL, "seed {seed}: no void ahead of {at}");
        }
    }
}
