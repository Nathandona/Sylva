//! The wanderer: how the simulated body looks and moves on screen.

use crate::{look::Ink, meshing::mesh_of};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::{Body, Player, SimSystems, movement::ROLL_TIME};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

const VOXEL: f32 = 0.06;

pub struct HeroPlugin;

impl Plugin for HeroPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, animate.after(SimSystems));
    }
}

/// Drawn body of a player, and what its animation remembers between frames.
#[derive(Component)]
pub struct Hero {
    /// Where the feet are, without the bounce of the animation. The camera follows this.
    pub feet: Vec3,
    /// Height the camera uses. It trails behind, so that a jump is seen to rise.
    pub eye: f32,
    stride: f32,
    pace: f32,
    yaw: f32,
    bank: f32,
    air: f32,
    /// 1 at full speed upwards, -1 downwards.
    rising: f32,
    /// Fastest fall since leaving the ground, to land harder from higher.
    fall: f32,
    /// How far the knees are bent, 0 to 1.
    crouch: f32,
}

#[derive(Component, Clone, Copy)]
enum Limb {
    Torso,
    LeftLeg,
    RightLeg,
    LeftArm,
    RightArm,
    Cloak,
    Head,
    Staff,
}

fn solid(size: IVec3, f: impl FnMut(IVec3) -> Option<Mat>) -> VoxelModel {
    VoxelModel::from_fn(size, f)
}

fn part(model: VoxelModel, pivot: Vec3, at: Vec3, rotation: Quat) -> Part {
    Part::new(model, pivot, at * VOXEL, rotation, VOXEL)
}

fn torso() -> Assembly {
    let mut body = Assembly::default();
    let mut coat = VoxelModel::new(9, 10, 7);
    coat.fill([0, 0, 0], [9, 10, 7], Mat::Cloth);
    coat.fill([0, 3, 0], [9, 4, 7], Mat::Ochre);
    coat.fill([4, 4, 0], [5, 10, 1], Mat::Flower);
    body.push(part(coat, Vec3::new(4.5, 0.0, 3.5), Vec3::ZERO, Quat::IDENTITY));
    let mut bag = VoxelModel::new(3, 4, 4);
    bag.fill([0, 0, 0], [3, 4, 4], Mat::Bark);
    bag.fill([0, 2, 0], [3, 4, 4], Mat::Ochre);
    body.push(part(bag, Vec3::ZERO, Vec3::new(4.3, 0.0, 0.0), Quat::from_rotation_z(-0.1)));
    body
}

fn leg() -> Assembly {
    let mut leg = VoxelModel::new(3, 6, 4);
    leg.fill([0, 2, 1], [3, 6, 4], Mat::Cloth);
    leg.fill([0, 0, 0], [3, 2, 4], Mat::Ink);
    let mut out = Assembly::default();
    out.push(part(leg, Vec3::new(1.5, 6.0, 2.5), Vec3::ZERO, Quat::IDENTITY));
    out
}

/// Hangs from the shoulders, open at the front, ragged at the hem.
fn cloak() -> Assembly {
    let size = IVec3::new(19, 14, 15);
    let model = solid(size, |p| {
        let down = (13 - p.y) as f32;
        let (x, z) = (p.x as f32 - 9.0, p.z as f32 - 6.0);
        let r = (x / (5.4 + down * 0.27)).hypot(z / (4.4 + down * 0.3));
        let hem = p.y as f32 >= hash(p.x / 2, 5, p.z / 2) * 3.0;
        let open = z < -2.0 && x.abs() < 4.0 + down * 0.1 && p.y < 11;
        let shell = r < 1.0 && (r > 0.76 || p.y >= 12);
        (shell && hem && !open).then_some(if p.y == 3 || (hash(p.x / 3, 2, p.z / 3) > 0.8 && p.y < 9) {
            Mat::CinnabarDark
        } else {
            Mat::Cinnabar
        })
    });
    let mut out = Assembly::default();
    out.push(part(model, Vec3::new(9.5, 13.0, 6.5), Vec3::ZERO, Quat::IDENTITY));
    out
}

fn head() -> Assembly {
    let mut out = Assembly::default();
    let mut face = VoxelModel::new(9, 8, 8);
    face.fill([0, 0, 0], [9, 8, 8], Mat::Skin);
    face.fill([0, 0, 2], [9, 8, 8], Mat::Ink);
    face.fill([0, 6, 0], [9, 8, 8], Mat::Ink);
    face.fill([2, 2, 0], [3, 5, 1], Mat::Ink);
    face.fill([6, 2, 0], [7, 5, 1], Mat::Ink);
    out.push(part(face, Vec3::new(4.5, 0.0, 4.0), Vec3::ZERO, Quat::IDENTITY));

    // Overlapping bark plates in the middle, a rim of living leaves.
    let hat = solid(IVec3::new(23, 7, 23), |p| {
        let (x, z) = (p.x as f32 - 11.0, p.z as f32 - 11.0);
        let r = x.hypot(z);
        let petal = 1.0 + 0.09 * (z.atan2(x) * 8.0).cos();
        let top = 5.4 - r * 0.44;
        let y = p.y as f32;
        if r > 11.0 * petal || y > top + 0.6 || y < top - 1.6 {
            return None;
        }
        Some(match r {
            r if r > 7.4 => if hash(p.x / 2, 1, p.z / 2) > 0.5 { Mat::LeafLight } else { Mat::LeafMid },
            r if (r as i32) % 3 == 0 => Mat::BarkDark,
            _ => Mat::Bark,
        })
    });
    let tilt = Quat::from_rotation_x(0.1) * Quat::from_rotation_z(-0.06);
    out.push(part(hat, Vec3::new(11.5, 1.6, 11.5), Vec3::Y * 6.6, tilt));

    let mut stem = VoxelModel::new(5, 7, 3);
    stem.fill([2, 0, 1], [3, 4, 2], Mat::Bark);
    stem.fill([3, 3, 1], [4, 7, 2], Mat::Bark);
    stem.fill([1, 3, 1], [2, 6, 2], Mat::Bark);
    out.push(part(stem, Vec3::new(2.5, 0.0, 1.5), Vec3::new(0.0, 10.4, 0.0), tilt));
    for (at, size) in [(Vec3::new(2.0, 18.0, 0.3), 3), (Vec3::new(-2.2, 16.6, -0.6), 2), (Vec3::new(0.4, 16.0, 2.2), 2)] {
        let n = size * 2 + 1;
        let pad = solid(IVec3::new(n, 3, n), |p| {
            let r = Vec2::new((p.x - size) as f32, (p.z - size) as f32).length();
            (r + p.y as f32 * 0.8 < size as f32 + 0.6 && hash(p.x, p.y + size, p.z) > 0.12)
                .then_some(if p.y > 0 { Mat::LeafLight } else { Mat::LeafMid })
        });
        let pivot = Vec3::new(n as f32 / 2.0, 1.0, n as f32 / 2.0);
        out.push(part(pad, pivot, at, Quat::IDENTITY).swaying(0.012));
    }
    out
}

/// Hangs straight down from the shoulder.
fn arm() -> Assembly {
    let mut arm = VoxelModel::new(3, 8, 3);
    arm.fill([0, 2, 0], [3, 8, 3], Mat::Cloth);
    arm.fill([0, 0, 0], [3, 2, 3], Mat::Skin);
    let mut out = Assembly::default();
    out.push(part(arm, Vec3::new(1.5, 7.5, 1.5), Vec3::ZERO, Quat::IDENTITY));
    out
}

/// Held at its origin, a third of the way up.
fn staff() -> Assembly {
    let mut rod = VoxelModel::new(6, 28, 1);
    for y in 0..26 {
        let x = 1 + (y > 9) as i32 - (y > 19) as i32;
        rod.fill([x, y, 0], [x + 1, y + 1, 1], if y % 7 == 3 { Mat::BarkDark } else { Mat::Bark });
    }
    rod.fill([1, 26, 0], [5, 27, 1], Mat::Bark);
    rod.fill([4, 24, 0], [5, 26, 1], Mat::Bark);
    let mut out = Assembly::default();
    out.push(part(rod, Vec3::new(2.5, 10.0, 0.5), Vec3::ZERO, Quat::IDENTITY));
    out
}

fn spawn(
    mut commands: Commands,
    place: Res<sylva_sim::Place>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let at = place.0.spawn;
    let limbs = [
        (Limb::Torso, torso()),
        (Limb::LeftLeg, leg()),
        (Limb::RightLeg, leg()),
        (Limb::LeftArm, arm()),
        (Limb::RightArm, arm()),
        (Limb::Cloak, cloak()),
        (Limb::Head, head()),
        (Limb::Staff, staff()),
    ];
    commands
        .spawn((
            Player(0),
            Body::new(at),
            Hero { feet: at, eye: at.y, stride: 0.0, pace: 0.0, yaw: 0.0, bank: 0.0, air: 0.0, rising: 0.0, fall: 0.0, crouch: 0.0 },
            Transform::from_translation(at),
            Visibility::default(),
        ))
        .with_children(|hero| {
            for (limb, shape) in limbs {
                hero.spawn((
                    limb,
                    Mesh3d(meshes.add(mesh_of(&shape))),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::default(),
                ));
            }
        });
}

/// Where each limb is, in voxels from the feet.
struct Pose {
    torso: Transform,
    legs: [Transform; 2],
    arms: [Transform; 2],
    cloak: Transform,
    head: Transform,
    staff: Transform,
}

/// What the pose depends on, all worked out from the simulated body.
struct Motion {
    time: f32,
    stride: f32,
    /// 0 standing, 1 walking or faster.
    moving: f32,
    /// 0 walking, 1 running.
    running: f32,
    bank: f32,
    air: f32,
    rising: f32,
    crouch: f32,
    /// 1 when curled into a ball.
    tuck: f32,
}

fn joint(at: Vec3, rotation: Quat) -> Transform {
    Transform::from_translation(at).with_rotation(rotation)
}

fn pose(m: &Motion) -> Pose {
    let mix = |walk: f32, run: f32| walk + (run - walk) * m.running;
    let grounded = 1.0 - m.air;
    // Push off, gather at the top, then reach for the ground.
    let (up, down) = (m.rising.max(0.0), (-m.rising).max(0.0));
    let top = m.air * (1.0 - up - down);
    let (sin, cos) = m.stride.sin_cos();
    let step = m.moving * grounded * (1.0 - m.tuck);
    let breath = (m.time * 1.8).sin();

    // A walk rises when the legs pass each other. A run leaves the ground when they are apart.
    let hop = step * m.running * 1.7 * sin * sin;
    let rise = step * (1.0 - m.running) * 0.6 * cos * cos;
    let drop = m.crouch * 2.4;
    let hips = Vec3::new(0.0, 5.5 + hop - drop, 0.0);

    // Everything above the hips leans and turns together.
    let lean = -mix(0.05, 0.24) * m.moving - m.crouch * 0.3 - m.tuck * 0.55 - top * 0.12 + down * 0.1;
    let twist = Quat::from_rotation_y(sin * mix(0.1, 0.2) * step);
    let tilt = Quat::from_rotation_z(m.bank + cos * 0.035 * step);
    let upper = joint(hips + Vec3::Y * rise, tilt * Quat::from_rotation_x(lean) * twist);
    let above = |x: f32, y: f32, z: f32| upper.transform_point(Vec3::new(x, y - 5.5, z));

    // A foot swings back along the ground and is lifted on its way forward.
    let leg = |side: f32| {
        let (sin, cos) = (sin * -side, cos * -side);
        let swing = sin * mix(0.62, 1.0) * step + m.tuck * 1.9
            // Running, a jump is a long stride. On the spot, both knees come up.
            + m.moving * side * (up * 0.7 + top * 0.95 + down * 0.35)
            + (1.0 - m.moving) * (up * -0.15 + top * 0.8 + down * 0.25);
        let lift = cos.max(0.0) * mix(1.1, 2.0) * step + top * 2.4 + down * 0.4 + m.tuck * 1.5;
        let hip = Vec3::new(2.2 * side, 6.0 + hop - drop + lift * 0.6, -0.4 * lift);
        joint(hip, Quat::from_rotation_x(swing)).with_scale(Vec3::new(1.0, 1.0 - drop / 6.0, 1.0))
    };

    // Free arm: against the leg of its side. It lifts for balance in the air.
    let left_swing = sin * -mix(0.55, 1.0) * step + mix(0.0, 0.25) * step + m.tuck * 1.7;
    let left_out = -0.16 - breath * 0.015 - (up * 0.3 + top * 0.8 + down * 1.5) * (1.0 - m.tuck);
    let left = joint(
        above(-5.6, 14.2, 0.0),
        upper.rotation * Quat::from_rotation_z(left_out) * Quat::from_rotation_x(left_swing),
    );

    // Staff arm: out to the side, so that the staff always passes clear of the hat.
    let reach = Vec3::new(0.78, -0.42, -0.5)
        .lerp(Vec3::new(0.72, -0.66, -0.12), m.running * m.moving)
        .lerp(Vec3::new(0.25, -0.5, -0.8), m.tuck)
        + Vec3::new(0.0, top * 0.25 + down * 0.55, sin * mix(0.16, 0.3) * step);
    let right = joint(above(5.6, 14.2, 0.0), upper.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, reach.normalize()));
    let hand = right.transform_point(Vec3::new(0.0, -6.5, 0.0));
    let upright = Quat::from_rotation_z(-0.1) * Quat::from_rotation_x(-0.08 + sin * 0.14 * step) * Quat::from_rotation_y(-0.6);
    let carried = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-1.2 + sin * 0.12 * step);
    // Curled up, the staff lies along the axis of the roll, so it never hits the ground.
    let across = Quat::from_rotation_z(1.5);
    let held = upright.slerp(carried, (m.running * m.moving).max(m.air * 0.5)).slerp(across, m.tuck);

    let flap = (m.time * mix(6.0, 11.0)).sin() * 0.05 * m.moving + (m.time * 1.3).sin() * 0.015;
    let stream = -mix(0.2, 0.62) * m.moving + up * 0.12 - top * 0.25 - down * 0.75 + flap;
    // The head stays level while the body moves under it.
    let look = tilt.slerp(Quat::IDENTITY, 0.6) * Quat::from_rotation_x(lean * 0.25 - m.tuck * 0.75);
    Pose {
        torso: joint(above(0.0, 5.5, 0.0), upper.rotation),
        legs: [leg(-1.0), leg(1.0)],
        arms: [left, right],
        cloak: joint(above(0.0, 14.6, 0.0), upper.rotation * Quat::from_rotation_x(stream * (1.0 - m.tuck) - lean * 0.6))
            .with_scale(Vec3::splat(1.0 - m.tuck * 0.2)),
        head: joint(above(0.0, 15.6 + breath * 0.1 - m.tuck * 4.5, -0.3), look).with_scale(Vec3::splat(1.0 - m.tuck * 0.3)),
        staff: joint(hand, held),
    }
}

/// Lowest point of the body once turned, so that a roll follows the ground.
fn lowest(pose: &Pose, turn: Quat) -> f32 {
    let feet = pose.legs.iter().flat_map(|leg| [-1.5, 1.5].map(|z| leg.transform_point(Vec3::new(0.0, -6.0, z))));
    let back = [(0.0, -3.5), (0.0, 3.5), (10.0, -3.5), (10.0, 3.5)]
        .map(|(y, z)| pose.torso.transform_point(Vec3::new(0.0, y, z)));
    let hat = [(6.0, -9.0), (6.0, 9.0), (10.0, 0.0)].map(|(y, z)| pose.head.transform_point(Vec3::new(0.0, y, z)));
    feet.chain(back).chain(hat).map(|p| (turn * p).y).fold(f32::MAX, f32::min)
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut heroes: Query<(&Body, &mut Hero, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Hero>>,
) {
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (body, mut hero, mut root, children) in &mut heroes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let gap = at.y - hero.feet.y;
        // Voxel steps are smoothed, so they shake neither the hero nor the camera.
        let height = hero.feet.y + gap * if body.grounded && gap.abs() < 1.0 { ease(18.0) } else { 1.0 };
        hero.feet = at.with_y(height);

        hero.eye += (height - hero.eye) * ease(if body.grounded { 12.0 } else { 6.0 });

        let speed = body.velocity.xz().length();
        hero.pace += (speed - hero.pace) * ease(12.0);
        // Steps per second grow less than speed does: running also takes longer steps.
        hero.stride = (hero.stride + (hero.pace * 0.5).min(1.05 + hero.pace * 0.25) * TAU * dt) % TAU;
        if hero.air > 0.8 {
            // Land on the leg that is in front.
            hero.stride = 0.75 * TAU;
        }
        let turned = (body.yaw - hero.yaw + PI).rem_euclid(TAU) - PI;
        hero.yaw = body.yaw;
        let bank = (turned / dt.max(0.001) * hero.pace * 0.006).clamp(-0.22, 0.22);
        hero.bank += (bank - hero.bank) * ease(8.0);
        hero.air += (if body.grounded { 0.0 } else { 1.0 } - hero.air) * ease(24.0);
        hero.rising += ((body.velocity.y / 7.0).clamp(-1.0, 1.0) - hero.rising) * ease(20.0);
        if body.grounded {
            hero.crouch = hero.crouch.max((-hero.fall - 3.0).max(0.0) / 7.0).min(1.0);
            hero.fall = 0.0;
        } else {
            hero.fall = hero.fall.min(body.velocity.y);
        }
        hero.crouch *= (-9.0 * dt).exp();

        let rolled = if body.roll > 0.0 { 1.0 - body.roll / ROLL_TIME } else { 0.0 };
        let tuck = ramp(0.0, 0.22, rolled) * (1.0 - ramp(0.7, 1.0, rolled));
        if rolled > 0.8 {
            hero.crouch = hero.crouch.max(ramp(0.8, 1.0, rolled) * 0.7);
        }
        let pose = pose(&Motion {
            time: time.elapsed_secs(),
            stride: hero.stride,
            moving: ramp(0.0, 3.0, hero.pace),
            running: ramp(4.4, 7.2, hero.pace),
            bank: hero.bank,
            air: hero.air,
            rising: hero.rising,
            crouch: hero.crouch,
            tuck,
        });

        root.translation = hero.feet;
        root.rotation = Quat::from_rotation_y(body.yaw);
        // Longer when fast in the air, flatter on impact.
        let stretch = hero.air * (body.velocity.y / 8.0).abs().min(1.0) * 0.1 - hero.crouch * 0.14;
        root.scale = Vec3::new(1.0 - stretch * 0.5, 1.0 + stretch, 1.0 - stretch * 0.5);
        if rolled > 0.0 {
            let turn = Quat::from_rotation_x(-TAU * ramp(0.02, 0.9, rolled));
            let middle = Vec3::Y * 9.0;
            let along = root.rotation * (middle - turn * middle).with_y(0.0);
            root.translation += (along - Vec3::Y * lowest(&pose, turn)) * VOXEL;
            root.rotation *= turn;
        }

        for child in children.iter() {
            let Ok((limb, mut drawn)) = limbs.get_mut(child) else { continue };
            *drawn = match limb {
                Limb::Torso => pose.torso,
                Limb::LeftLeg => pose.legs[0],
                Limb::RightLeg => pose.legs[1],
                Limb::LeftArm => pose.arms[0],
                Limb::RightArm => pose.arms[1],
                Limb::Cloak => pose.cloak,
                Limb::Head => pose.head,
                Limb::Staff => pose.staff,
            };
            drawn.translation *= VOXEL;
        }
    }
}
