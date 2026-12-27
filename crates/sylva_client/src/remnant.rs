//! The light where a hero fell, seen from across the land, and what shows that one rested or was
//! helped up.

use crate::{
    effects::{Chips, ring, spark},
    grown::heart_seed,
    look::Ink,
    magic::Shines,
    meshing::mesh_of,
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{
    Body, SimSystems,
    risk::{Remnants, Rested, Revived},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct RemnantPlugin;

impl Plugin for RemnantPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, shimmer, cheer).chain().after(SimSystems));
    }
}

/// How high the light goes, and the size of its voxels, in metres.
const HIGH: f32 = 16.0;
const VOXEL: f32 = 0.16;

#[derive(Component)]
struct Light(u8);

/// The heart-seed that waits in it.
#[derive(Component)]
struct Seedling;

/// Two threads of light that wind up from a small heap, thinner as they rise.
fn column() -> Mesh {
    let tall = (HIGH / VOXEL) as i32;
    let model = VoxelModel::from_fn(IVec3::new(11, tall, 11), |p| {
        let at = Vec2::new((p.x - 5) as f32, (p.z - 5) as f32);
        let up = p.y as f32 / tall as f32;
        let heap = p.y < 3 && at.length() < 4.5 - p.y as f32 * 1.3 && hash(p.x, p.z, 41 + p.y) > 0.3;
        let thread = (0..2).any(|strand| {
            let way = p.y as f32 * 0.16 + strand as f32 * std::f32::consts::PI;
            let middle = Vec2::from_angle(way) * 2.6 * (1.0 - up);
            at.distance(middle) < 1.2 - up * 0.55 && hash(p.y / 3, strand, 43) > up * 0.55
        });
        let core = at.length() < 0.8 && up < 0.7;
        match () {
            _ if core => Some(Mat::Flower),
            _ if thread => Some(Mat::Glow),
            _ if heap => Some(if at.length() < 2.0 { Mat::Glow } else { Mat::Sprout }),
            _ => None,
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(5.5, 0.0, 5.5), Vec3::ZERO, Quat::IDENTITY, VOXEL));
    mesh_of(&out)
}

fn stand(mut commands: Commands, remnants: Res<Remnants>, lights: Query<(Entity, &Light, &Transform, Option<&Children>)>, seeds: Query<(), With<Seedling>>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, mut shapes: Local<Option<[Handle<Mesh>; 2]>>) {
    let [tall, heart] = shapes.get_or_insert_with(|| [meshes.add(column()), meshes.add(mesh_of(&heart_seed(0.05)))]).clone();
    let ink = || MeshMaterial3d(ink.0.clone());
    for (entity, Light(player), place, children) in &lights {
        let now = remnants.0.get(player);
        let keeps = children.is_some_and(|children| children.iter().any(|child| seeds.contains(child)));
        // Gone, moved, or with or without its heart-seed now.
        if now.is_none_or(|now| now.at.distance(place.translation) > 0.1 || (now.hearts > 0) != keeps) {
            commands.entity(entity).despawn();
        }
    }
    for (&player, light) in &remnants.0 {
        if lights.iter().any(|(_, other, place, _)| other.0 == player && place.translation.distance(light.at) < 0.1) {
            continue;
        }
        let mut stands = commands.spawn((Light(player), Mesh3d(tall.clone()), ink(), Transform::from_translation(light.at), Landmark, NotShadowCaster, Shines(3.0)));
        if light.hearts > 0 {
            stands.with_child((Seedling, Mesh3d(heart.clone()), ink(), Transform::from_xyz(0.0, 0.9, 0.0), Landmark, NotShadowCaster));
        }
    }
}

fn shimmer(mut commands: Commands, time: Res<Time>, mut lights: Query<(&mut Transform, &mut Shines), With<Light>>, chips: Res<Chips>, ink: Res<Ink>, mut wait: Local<f32>, mut count: Local<i32>) {
    let t = time.elapsed_secs();
    *wait += time.delta_secs();
    let now = *wait > 0.12;
    if now {
        *wait = 0.0;
        *count = (*count + 1) % 100_000;
    }
    for (mut drawn, mut shines) in &mut lights {
        drawn.rotation = Quat::from_rotation_y(t * 0.8);
        shines.0 = 3.0 + (t * 2.4).sin() * 0.5;
        if now {
            let dice = |salt: i32| hash(*count, salt, 91);
            let around = Vec2::from_angle(dice(1) * std::f32::consts::TAU) * (0.2 + dice(2) * 0.6);
            let at = drawn.translation + Vec3::new(around.x, 0.2, around.y);
            spark(&mut commands, &chips, &ink, if *count % 3 == 0 { Mat::Flower } else { Mat::Glow }, at, Vec3::Y * (0.8 + dice(3)), 0.0, 1.6, 0.04 + dice(4) * 0.03);
        }
    }
}

/// Leaves close around whoever rested or was helped up.
fn cheer(mut commands: Commands, mut rested: MessageReader<Rested>, mut revived: MessageReader<Revived>, bodies: Query<&Body>, chips: Res<Chips>, ink: Res<Ink>) {
    let whom = rested.read().map(|rested| rested.who).chain(revived.read().map(|revived| revived.who));
    for body in whom.filter_map(|who| bodies.get(who).ok()) {
        ring(&mut commands, &chips, &ink, &[Mat::Sprout, Mat::Flower], body.at + Vec3::Y * 0.2, Vec3::Y, 20, 3.5, 0.4, 0.5);
        ring(&mut commands, &chips, &ink, &[Mat::Glow, Mat::Sprout], body.at + Vec3::Y * 1.3, Vec3::Y, 14, 2.2, 0.3, 0.6);
    }
}
