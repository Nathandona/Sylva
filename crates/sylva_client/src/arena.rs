//! What a guardian does to its ground below half its health: the walls of roots of the elder, and
//! the clouds that close in on the lion. The rules are in `forest.rs` and `clouds.rs` of the sim.

use crate::{
    effects::{Chips, spark, streak},
    hollow::one,
    look::Ink,
    meshing::mesh_of,
    notice::{Notice, Notices},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Player, SimSystems,
    clouds::{Tide, WAITS},
    forest::{HIGH, RISES, SPOKE, Spoke, Turned},
};
use sylva_worldgen::{Mat, Part, VoxelModel, noise::hash};

pub struct ArenaPlugin;

impl Plugin for ArenaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (tell, raise, gather).after(SimSystems));
    }
}

/// How far a hero is still told of a guardian that changes, in metres.
const HEARD: f32 = 30.0;
/// Size of a voxel of the walls.
const GRAIN: f32 = 0.1;
/// Puffs of cloud around the closing ring.
const PUFFS: usize = 84;

#[derive(Resource)]
struct Shapes {
    wall: Handle<Mesh>,
    puff: Handle<Mesh>,
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let long = ((SPOKE.1 - SPOKE.0) / GRAIN) as i32;
    let tall = (HIGH / GRAIN) as i32 + 3;
    // Thick roots that twist over one another, with pale thorns along the top.
    let wall = VoxelModel::from_fn(IVec3::new(9, tall, long), move |p| {
        let (x, y, z) = (p.x as f32 - 4.0, p.y as f32, p.z as f32);
        let strand = |phase: f32, high: f32| {
            let sway = (z * 0.21 + phase).sin() * 2.2;
            let rise = high + (z * 0.33 + phase * 2.0).sin() * 1.6;
            (x - sway).hypot(y - rise) < 2.1
        };
        let root = strand(0.0, 1.5) || strand(2.1, 4.0) || strand(4.2, 6.5);
        let thorn = y > 6.0 && hash(p.x, p.z, 23) > 0.93 && x.abs() < 3.0;
        (root || thorn).then(|| match hash(p.x, p.y / 2, p.z / 4) {
            _ if thorn && !root => Mat::Rock,
            v if v > 0.75 => Mat::MossDark,
            v if v > 0.4 => Mat::Bark,
            _ => Mat::BarkDark,
        })
    });
    let wall = one(Part::new(wall, Vec3::new(4.5, 0.0, 0.0), Vec3::Z * SPOKE.0, Quat::IDENTITY, GRAIN));
    let puff = VoxelModel::from_fn(IVec3::new(17, 13, 17), |p| {
        let q = p.as_vec3() - Vec3::new(8.0, 5.0, 8.0);
        let lobe = |at: Vec3, r: f32| q.distance(at) < r;
        (lobe(Vec3::ZERO, 6.0) || lobe(Vec3::new(5.0, -1.5, 1.0), 4.2) || lobe(Vec3::new(-4.5, -1.0, -2.0), 4.6) || lobe(Vec3::new(0.0, 4.0, 2.0), 3.6)).then_some(if q.y < -2.0 { Mat::ClothLight } else { Mat::Cloud })
    });
    let puff = one(Part::new(puff, Vec3::new(8.5, 2.0, 8.5), Vec3::ZERO, Quat::IDENTITY, GRAIN * 1.4));
    commands.insert_resource(Shapes { wall: meshes.add(mesh_of(&wall)), puff: meshes.add(mesh_of(&puff)) });
}

/// Says what has just happened, to those close enough to see it.
fn tell(me: Res<crate::Me>, mut turned: MessageReader<Turned>, heroes: Query<(&Player, &Body)>, mut notices: ResMut<Notices>) {
    for turned in turned.read() {
        if heroes.iter().any(|(player, body)| *player == me.0 && body.at.distance(turned.at) < HEARD) {
            notices.waiting.push_front(Notice::Turned(turned.kind));
        }
    }
}

fn raise(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    shapes: Res<Shapes>,
    mut walls: Query<(Entity, &Spoke, Option<&mut Transform>)>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (entity, spoke, place) in &mut walls {
        let way = spoke.way();
        let out = Vec3::new(way.x, 0.0, way.y);
        // Comes out of the ground over the last third of its wait.
        let risen = ((spoke.age / RISES - 0.65) / 0.35).clamp(0.0, 1.0);
        let at = spoke.home - Vec3::Y * (1.0 - risen) * (HIGH + 0.45);
        let turn = Quat::from_rotation_y(way.x.atan2(way.y));
        match place {
            Some(mut place) => *place = Transform::from_translation(at).with_rotation(turn),
            None => {
                commands.entity(entity).insert((
                    Mesh3d(shapes.wall.clone()),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_translation(at).with_rotation(turn),
                    Visibility::default(),
                    NotShadowCaster,
                ));
            }
        }
        // The ground glows where one is about to come out.
        if !spoke.stands() && (t * 12.0) as i32 != ((t - dt) * 12.0) as i32 {
            for i in 0..12 {
                let from = spoke.home + out * (SPOKE.0 + i as f32 / 12.0 * (SPOKE.1 - SPOKE.0)) + Vec3::Y * 0.15;
                streak(&mut commands, &chips, &ink, Mat::Ember, from, from + out * 0.3, 0.07, 0.1);
            }
        }
    }
}

#[derive(Component)]
struct Puff(usize);

fn gather(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    shapes: Res<Shapes>,
    new: Query<(Entity, &Tide), Added<Tide>>,
    tides: Query<(&Tide, &Children)>,
    mut puffs: Query<(&Puff, &mut Transform)>,
    mut count: Local<i32>,
) {
    for (entity, tide) in &new {
        commands
            .entity(entity)
            .insert((Transform::from_translation(tide.home), Visibility::default()))
            .with_children(|ring| {
                for i in 0..PUFFS {
                    ring.spawn((Puff(i), Mesh3d(shapes.puff.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
                }
            });
    }
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (tide, children) in &tides {
        let radius = tide.radius();
        let grown = (tide.age / WAITS).min(1.0);
        for child in children.iter() {
            let Ok((Puff(i), mut place)) = puffs.get_mut(child) else { continue };
            let dice = |salt: i32| hash(*i as i32, salt, 91);
            // Two rows that drift past each other, outside the line.
            let row = (*i % 2) as f32;
            let around = (*i as f32 / PUFFS as f32 + t * 0.008 * (row * 2.0 - 1.0)) * TAU;
            let far = radius + 0.5 + row * 0.9 + dice(1) * 0.3;
            let bob = (t * 1.3 + dice(2) * TAU).sin() * 0.12;
            *place = Transform::from_translation(Vec3::new(around.cos() * far, bob + 0.1, around.sin() * far))
                .with_rotation(Quat::from_rotation_y(dice(3) * TAU))
                .with_scale(Vec3::splat((0.9 + dice(4) * 0.6) * grown));
        }
        // Wisps that lick inwards show the line that must not be crossed.
        if (t * 20.0) as i32 != ((t - dt) * 20.0) as i32 {
            for _ in 0..3 {
                *count = (*count + 1) % 100_000;
                let dice = |salt: i32| hash(*count, salt, 92);
                let out = Vec3::new((dice(1) * TAU).cos(), 0.0, (dice(1) * TAU).sin());
                let speed = -out * (0.4 + dice(2)) + Vec3::Y * (0.5 + dice(3));
                spark(&mut commands, &chips, &ink, Mat::Cloud, tide.home + out * radius + Vec3::Y * 0.2, speed, 0.0, 0.9, 0.09 + dice(4) * 0.09);
            }
        }
    }
}
