//! The boulder: a mossy rock like any other, until its cracks light up and it rolls.

use crate::{
    effects::{Chip, Chips},
    hero::ramp,
    hollow::{joint, one, piece},
    look::Ink,
    meshing::mesh_of,
    shatter::Crumbs,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    arms::Attack,
    Body, SimSystems,
    fight::{FLINCH, Fighter},
    foe::{Brain, Foe, Mood},
};
use sylva_worldgen::{Assembly, Dweller, Mat, noise::hash};

pub struct BoulderPlugin;

impl Plugin for BoulderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, animate).chain().after(SimSystems));
    }
}

const RADIUS: f32 = 0.62;
const SIDE: i32 = 27;

#[derive(Component, Clone, Copy)]
enum Limb {
    Rock,
    /// Fire inside, seen through the cracks once it swells.
    Core,
    Foot(i32),
}

#[derive(Component, Default)]
struct Drawn {
    height: f32,
    last: Vec3,
    /// How far it has turned over.
    turned: f32,
    stride: f32,
    pace: f32,
    awake: f32,
    /// How high above its usual stance, in metres.
    lifted: f32,
    heat: f32,
    /// Balled up to roll.
    balled: f32,
    dust: f32,
    count: i32,
}

#[derive(Resource)]
struct Shapes(Vec<(Limb, Handle<Mesh>, Crumbs)>);

/// The surface in voxels from the middle: a ball cut by a few flat faces.
fn surface(way: Vec3) -> f32 {
    let mut r = 13.2f32;
    for i in 0..11 {
        let up = 0.9 - 1.8 * i as f32 / 10.0;
        let around = i as f32 * 2.4;
        let face = Vec3::new(around.cos() * (1.0 - up * up).sqrt(), up, around.sin() * (1.0 - up * up).sqrt());
        r = r.min((10.6 + hash(i, 1, 6) * 1.6) / way.dot(face).max(0.01));
    }
    r
}

fn is_crack(q: Vec3) -> bool {
    // Two eyes that slant towards each other, and cracks running back from them.
    let eye = q.z < 0.0 && (1.6..5.6).contains(&q.x.abs()) && (q.y - 2.0 - q.x.abs() * 0.45).abs() < 1.2;
    let wander = (q.z * 0.55).sin() * 1.6 + (q.x * 0.4).cos();
    let belt = (q.y + 3.2 - wander).abs() < 0.6;
    let split = (q.x - 3.0 + (q.y * 0.6).sin() * 1.7).abs() < 0.6 && q.z > -3.0;
    eye || belt || split
}

fn rock() -> Assembly {
    one(piece([SIDE; 3], [SIDE as f32 / 2.0; 3], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - (SIDE / 2) as f32;
        let r = q.length();
        let edge = surface(q.normalize_or(Vec3::Y));
        let deep = edge - r;
        if deep < 0.0 || deep > 5.0 || (is_crack(q) && deep < 2.0) {
            return None;
        }
        Some(match hash(p.x / 3, p.y / 2, p.z / 3) {
            _ if is_crack(q) => Mat::Ink,
            v if q.y > 5.5 + v * 3.0 && deep < 1.6 => if v > 0.6 { Mat::Moss } else { Mat::MossDark },
            v if v > 0.62 || q.y < -7.0 => Mat::RockDark,
            _ => Mat::Rock,
        })
    }))
}

fn core() -> Assembly {
    one(piece([SIDE; 3], [SIDE as f32 / 2.0; 3], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - (SIDE / 2) as f32;
        let deep = surface(q.normalize_or(Vec3::Y)) - q.length();
        ((1.0..3.0).contains(&deep) && is_crack(q)).then_some(Mat::Ember)
    }))
}

fn foot() -> Assembly {
    one(piece([8, 6, 9], [4.0, 3.0, 4.5], Quat::IDENTITY, |p| {
        let q = (p.as_vec3() - Vec3::new(3.5, 2.5, 4.0)) / Vec3::new(4.0, 3.2, 4.6);
        (q.length() < 1.0).then(|| if hash(p.x / 2, p.y, p.z / 2) > 0.6 { Mat::RockDark } else { Mat::Rock })
    }))
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut shapes = vec![(Limb::Rock, rock()), (Limb::Core, core())];
    shapes.extend((0..4).map(|i| (Limb::Foot(i), foot())));
    let ready = shapes.into_iter().map(|(limb, shape)| (limb, meshes.add(mesh_of(&shape)), Crumbs::of(&shape)));
    commands.insert_resource(Shapes(ready.collect()));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, shapes: Res<Shapes>, ink: Res<Ink>) {
    for (entity, _, body) in new.iter().filter(|(_, foe, _)| foe.0 == Dweller::Boulder) {
        commands
            .entity(entity)
            .insert((
                Drawn { height: body.at.y, last: body.at, ..default() },
                Transform::from_translation(body.at),
                Visibility::default(),
            ))
            .with_children(|foe| {
                for (limb, mesh, crumbs) in &shapes.0 {
                    foe.spawn((*limb, crumbs.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::default()));
                }
            });
    }
}

fn animate(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut foes: Query<(&Body, &Fighter, Option<&Brain>, &mut Drawn, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Drawn>>,
) {
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (body, fighter, brain, mut drawn, mut root, children) in &mut foes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let gap = at.y - drawn.height;
        drawn.height += gap * if gap.abs() < 1.0 { ease(16.0) } else { 1.0 };
        let gone = (at - drawn.last).xz();
        drawn.last = at;
        let speed = gone.length() / dt.max(0.001);

        let dazed = fighter.flinch > FLINCH;
        let awake = fighter.swing.is_some() || fighter.flinch > 0.0 || brain.is_some_and(|brain| brain.mood != Mood::Rest);
        drawn.awake += (awake as i32 as f32 - drawn.awake) * ease(5.0);

        let (mut heat, mut balled, mut back) = (0.0, 0.0, 0.0);
        // The stamp: up on its feet, as high as they reach, then flat into the ground.
        let mut lifted = 0.0;
        if fighter.swing == Some(Attack::Stomp) {
            let blow = Attack::Stomp.blow();
            let t = fighter.since / blow.windup;
            heat = if t < 1.0 { t } else { 0.0 };
            lifted = if t < 1.0 {
                0.75 * ramp(0.0, 0.75, t)
            } else {
                -0.22 * (1.0 - ramp(0.3, 0.8, (fighter.since - blow.windup) / blow.recover))
            };
        } else if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            let t = fighter.since / blow.windup;
            if t < 1.0 {
                (heat, balled, back) = (t, ramp(0.0, 0.5, t), ramp(0.0, 0.8, t));
            } else if fighter.striking() {
                (heat, balled) = (1.0, 1.0);
            }
        }
        drawn.heat += (heat - drawn.heat) * ease(if heat > drawn.heat { 20.0 } else { 5.0 });
        drawn.balled += (balled - drawn.balled) * ease(12.0);

        drawn.lifted += (lifted - drawn.lifted) * ease(if lifted < drawn.lifted { 30.0 } else { 9.0 });
        let rolling = fighter.striking() && fighter.swing == Some(Attack::Tumble);
        if rolling && speed < 30.0 {
            drawn.turned += gone.dot(body.forward()) / RADIUS;
        } else {
            // Comes to rest on its feet, the short way round.
            let rest = (drawn.turned / TAU).round() * TAU;
            drawn.turned += (rest - drawn.turned) * ease(5.0);
        }
        let walking = if rolling || speed > 30.0 { 0.0 } else { speed };
        drawn.pace += (walking - drawn.pace) * ease(8.0);
        let moving = ramp(0.0, 1.0, drawn.pace);
        drawn.stride = (drawn.stride + dt * moving * (3.0 + drawn.pace * 2.6)).rem_euclid(TAU);
        let (sin, cos) = drawn.stride.sin_cos();

        let t = time.elapsed_secs() + root.translation.x.fract() * 7.0;
        let flinch = ramp(0.0, FLINCH * 0.8, fighter.flinch);
        let shiver = (t * 52.0).sin() * 0.035 * drawn.heat * (1.0 - rolling as i32 as f32);
        let reel = if dazed { Vec2::new((t * 6.0).sin(), (t * 6.0).cos()) * 0.24 } else { Vec2::ZERO };
        let up = RADIUS * 0.86 + (1.0 - drawn.balled) * drawn.awake * 0.1 + sin.abs() * 0.05 * moving + drawn.lifted;
        let turn = Quat::from_rotation_z(cos * 0.13 * moving + shiver + reel.x)
            * Quat::from_rotation_x(back * 0.5 + flinch * 0.25 + reel.y - drawn.turned);

        root.translation = at.with_y(drawn.height);
        root.rotation = Quat::from_rotation_y(body.yaw);
        let middle = Vec3::new(0.0, up, back * 0.18);
        for child in children.iter() {
            let Ok((limb, mut place)) = limbs.get_mut(child) else { continue };
            *place = match limb {
                Limb::Rock => joint(middle, turn),
                Limb::Core => {
                    let beat = (t * 3.0).sin() * 0.012;
                    joint(middle, turn).with_scale(Vec3::splat(0.8 + drawn.awake * (0.17 + beat) + drawn.heat * 0.1))
                }
                Limb::Foot(i) => {
                    let (side, end) = ((i % 2 * 2 - 1) as f32, (i / 2 * 2 - 1) as f32);
                    let phase = drawn.stride + if side == end { 0.0 } else { PI };
                    let lift = phase.sin().max(0.0) * 0.12 * moving;
                    let out = drawn.awake * (1.0 - drawn.balled);
                    let wide = 1.0 - drawn.lifted.min(0.0) * 2.0;
                    let stands = Vec3::new(side * 0.4 * wide, 0.13 + lift + drawn.lifted.max(0.0) * 0.25, end * 0.34 * wide - phase.cos() * 0.13 * moving);
                    joint(middle.lerp(stands, out), Quat::from_rotation_y(side * end * 0.5)).with_scale(Vec3::splat(0.3 + out * 0.7))
                }
            };
        }

        // Tears up the ground as it goes.
        drawn.dust += if rolling { gone.length() } else { 0.0 };
        while drawn.dust > 0.12 {
            drawn.dust -= 0.12;
            drawn.count = (drawn.count + 1) % 100_000;
            let dice = |salt: i32| hash(drawn.count, salt, 19);
            let back = -body.forward();
            let speed = Vec3::new(back.x * 2.0 + (dice(1) - 0.5) * 3.0, 1.2 + dice(2) * 2.4, back.y * 2.0 + (dice(3) - 0.5) * 3.0);
            let size = Vec3::splat(0.05 + dice(4) * 0.08);
            commands.spawn((
                Chip { speed, weight: 11.0, life: 0.5 + dice(5) * 0.3, size, floor: at.y, ..default() },
                chips.of([Mat::Earth, Mat::Moss, Mat::MossDark, Mat::Ember][drawn.count as usize % 4]),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(at + Vec3::new(dice(6) - 0.5, 0.1, dice(7) - 0.5)).with_scale(size),
                NotShadowCaster,
            ));
        }
    }
}
