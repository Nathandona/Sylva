//! The wanderer: how the simulated body looks and moves on screen.

use crate::{cloth, look::Ink, meshing::mesh_of, wanderer::{SHIN, THIGH, UNIT, arm, head, scarf, shin, staff, thigh, torso}};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::{Body, Player, SimSystems, movement::ROLL_TIME};

pub struct HeroPlugin;

impl Plugin for HeroPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (cloth::dress, animate, cloth::flow).chain().after(SimSystems));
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
    /// How curled up the body is, 0 to 1.
    pub tuck: f32,
    /// Where the cloak is sewn on, from the feet, in metres.
    pub shoulders: Transform,
}

#[derive(Component, Clone, Copy)]
enum Limb {
    Torso,
    LeftThigh,
    RightThigh,
    LeftShin,
    RightShin,
    LeftArm,
    RightArm,
    Scarf,
    Head,
    Staff,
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
        (Limb::LeftThigh, thigh()),
        (Limb::RightThigh, thigh()),
        (Limb::LeftShin, shin()),
        (Limb::RightShin, shin()),
        (Limb::LeftArm, arm(0.45)),
        (Limb::RightArm, arm(0.0)),
        (Limb::Scarf, scarf()),
        (Limb::Head, head()),
        (Limb::Staff, staff()),
    ];
    commands
        .spawn((
            Player(0),
            Body::new(at),
            Hero { feet: at, eye: at.y, stride: 0.0, pace: 0.0, yaw: 0.0, bank: 0.0, air: 0.0, rising: 0.0, fall: 0.0, crouch: 0.0, tuck: 0.0, shoulders: Transform::IDENTITY },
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

/// Where each limb is, in `UNIT`s from the feet.
struct Pose {
    torso: Transform,
    thighs: [Transform; 2],
    shins: [Transform; 2],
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

/// Heights when standing, in units.
const HIPS: f32 = 9.6;
const SHOULDERS: f32 = 19.4;
const NECK: f32 = 20.6;

fn pose(m: &Motion) -> Pose {
    let mix = |walk: f32, run: f32| walk + (run - walk) * m.running;
    let grounded = 1.0 - m.air;
    // Push off, gather at the top, then reach for the ground.
    let (up, down) = (m.rising.max(0.0), (-m.rising).max(0.0));
    let top = m.air * (1.0 - up - down);
    let (sin, cos) = m.stride.sin_cos();
    let step = m.moving * grounded * (1.0 - m.tuck);
    let breath = (m.time * 1.8).sin();

    // Angle of a thigh, forward, and how much its knee is bent.
    let leg = |side: f32| {
        let (sin, cos) = (sin * -side, cos * -side);
        let swing = sin * mix(0.5, 0.85) * step
            // The knee leads when the foot is lifted on its way forward.
            + cos.max(0.0) * mix(0.25, 0.6) * step
            // Running, a jump is a long stride. On the spot, both knees come up.
            + m.moving * side * (up * 0.6 + top * 0.85 + down * 0.35)
            + (1.0 - m.moving) * (up * -0.1 + top * 0.9 + down * 0.3)
            + m.crouch * 0.75
            + m.tuck * 2.1;
        let knee = 0.06
            + cos.max(0.0) * mix(0.75, 1.7) * step
            + top * (1.0 - side * 0.35 * m.moving)
            + down * 0.35
            + m.crouch * 1.4
            + m.tuck * 2.2;
        (swing, knee)
    };
    let legs = [leg(-1.0), leg(1.0)];
    // The hips are as high as the leg that carries them allows, so feet stay on the ground.
    let reach = legs.map(|(swing, knee)| THIGH * swing.cos() + SHIN * (swing - knee).cos());
    let carried_by = reach[0].max(reach[1]) * grounded + (THIGH + SHIN) * 0.96 * m.air;
    let hop = step * m.running * 1.5 * sin * sin;
    let hips = Vec3::new(0.0, HIPS - (THIGH + SHIN) + carried_by + hop, 0.0);

    // Everything above the hips leans and turns together.
    let lean = -mix(0.05, 0.24) * m.moving - m.crouch * 0.3 - m.tuck * 0.55 - top * 0.12 + down * 0.1;
    let twist = Quat::from_rotation_y(sin * mix(0.08, 0.16) * step);
    let tilt = Quat::from_rotation_z(m.bank + cos * 0.035 * step);
    // Curling up shortens the back.
    let curl = 1.0 - m.tuck * 0.35;
    let upper = joint(hips, tilt * Quat::from_rotation_x(lean) * twist);
    let above = |x: f32, y: f32, z: f32| upper.transform_point(Vec3::new(x, (y - HIPS) * curl, z));

    let thighs = [0, 1].map(|i| {
        let side = i as f32 * 2.0 - 1.0;
        joint(hips + Vec3::new(1.9 * side, 0.4, m.tuck * -2.6), Quat::from_rotation_x(legs[i].0))
    });
    let shins = [0, 1].map(|i| {
        joint(thighs[i].transform_point(Vec3::NEG_Y * THIGH), Quat::from_rotation_x(legs[i].0 - legs[i].1))
    });

    // Free arm: against the leg of its side. It lifts for balance in the air.
    let left_swing = sin * -mix(0.55, 1.0) * step + mix(0.0, 0.25) * step + m.tuck * 1.7;
    let left_out = -0.16 - breath * 0.015 - (up * 0.3 + top * 0.8 + down * 1.5) * (1.0 - m.tuck);
    let left = joint(
        above(-5.0, SHOULDERS, 0.0),
        upper.rotation * Quat::from_rotation_z(left_out) * Quat::from_rotation_x(left_swing),
    );

    // Staff arm: out to the side, so that the staff always passes clear of the hat.
    let reach = Vec3::new(0.62, -0.62, -0.48)
        .lerp(Vec3::new(0.42, -0.9, -0.1), m.running * m.moving)
        .lerp(Vec3::new(0.25, -0.5, -0.8), m.tuck)
        + Vec3::new(0.0, top * 0.25 + down * 0.55, sin * mix(0.16, 0.3) * step);
    let right = joint(above(5.0, SHOULDERS, 0.0), upper.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, reach.normalize()));
    let hand = right.transform_point(Vec3::new(0.0, -9.0, 0.0));
    let upright = Quat::from_rotation_z(-0.1) * Quat::from_rotation_x(-0.08 + sin * 0.14 * step) * Quat::from_rotation_y(-0.6);
    let carried = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-1.2 + sin * 0.12 * step);
    // Curled up, the staff lies along the axis of the roll, so it never hits the ground.
    let across = Quat::from_rotation_z(1.5);
    let held = upright.slerp(carried, (m.running * m.moving).max(m.air * 0.5)).slerp(across, m.tuck);

    // The head stays level while the body moves under it.
    let look = tilt.slerp(Quat::IDENTITY, 0.6) * Quat::from_rotation_x(lean * 0.25 - m.tuck * 0.75);
    Pose {
        torso: joint(above(0.0, HIPS, 0.0), upper.rotation).with_scale(Vec3::new(1.0, curl, 1.0 + m.tuck * 0.15)),
        thighs,
        shins,
        arms: [left, right],
        cloak: joint(above(0.0, SHOULDERS + 0.8, 0.0), upper.rotation)
            .with_scale(Vec3::new(1.0, 1.0 - m.tuck * 0.4, 1.0)),
        head: joint(above(0.0, NECK + breath * 0.1 - m.tuck * 1.5, -0.3 - m.tuck * 2.5), look).with_scale(Vec3::splat(1.0 - m.tuck * 0.2)),
        staff: joint(hand, held),
    }
}

/// Lowest point of the body once turned, so that a roll follows the ground.
fn lowest(pose: &Pose, turn: Quat) -> f32 {
    let feet = pose.shins.iter().flat_map(|shin| [-3.0, 1.5].map(|z| shin.transform_point(Vec3::new(0.0, -SHIN, z))));
    let back = [(0.0, -3.5), (0.0, 3.5), (11.0, -3.0), (11.0, 3.0)]
        .map(|(y, z)| pose.torso.transform_point(Vec3::new(0.0, y, z)));
    let hat = [(6.0, -9.0), (6.0, 9.0), (10.0, 0.0)].map(|(y, z)| pose.head.transform_point(Vec3::new(0.0, y, z)));
    feet.chain(back).chain(hat).map(|p| (turn * p).y).fold(f32::MAX, f32::min)
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Share of a roll's full turn done after `t` of its time: it leans into the turn, then keeps
/// an even pace, as fast as the ground passes under it.
fn turned_over(t: f32) -> f32 {
    let t = ((t - 0.04) / 0.8).clamp(0.0, 1.0);
    let even = t + (t * TAU).sin() * -0.05;
    even.clamp(0.0, 1.0)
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
        hero.stride = (hero.stride + (hero.pace * 0.43).min(0.95 + hero.pace * 0.21) * TAU * dt) % TAU;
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
        // Dive, roll over the back, then come up through a crouch.
        let tuck = ramp(0.02, 0.32, rolled) * (1.0 - ramp(0.6, 1.0, rolled));
        if rolled > 0.6 {
            hero.crouch = hero.crouch.max(ramp(0.6, 0.85, rolled) * 0.8);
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

        hero.tuck = tuck;
        hero.shoulders = pose.cloak;
        hero.shoulders.translation *= UNIT;
        root.translation = hero.feet;
        root.rotation = Quat::from_rotation_y(body.yaw);
        // Longer when fast in the air, flatter on impact.
        let stretch = hero.air * (body.velocity.y / 8.0).abs().min(1.0) * 0.1 - hero.crouch * 0.14;
        root.scale = Vec3::new(1.0 - stretch * 0.5, 1.0 + stretch, 1.0 - stretch * 0.5);
        if rolled > 0.0 {
            let turn = Quat::from_rotation_x(-TAU * turned_over(rolled));
            let middle = Vec3::Y * 10.0;
            let along = root.rotation * (middle - turn * middle).with_y(0.0);
            root.translation += (along - Vec3::Y * lowest(&pose, turn)) * UNIT;
            root.rotation *= turn;
        }

        for child in children.iter() {
            let Ok((limb, mut drawn)) = limbs.get_mut(child) else { continue };
            *drawn = match limb {
                Limb::Torso => pose.torso,
                Limb::LeftThigh => pose.thighs[0],
                Limb::RightThigh => pose.thighs[1],
                Limb::LeftShin => pose.shins[0],
                Limb::RightShin => pose.shins[1],
                Limb::LeftArm => pose.arms[0],
                Limb::RightArm => pose.arms[1],
                Limb::Scarf => pose.cloak,
                Limb::Head => pose.head,
                Limb::Staff => pose.staff,
            };
            drawn.translation *= UNIT;
        }
    }
}
