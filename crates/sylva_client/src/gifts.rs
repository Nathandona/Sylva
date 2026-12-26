//! What enemies and chests leave: a seed, a weapon or a heart-fruit that floats, shines, and bursts when picked up.

use crate::{
    effects::{Chip, Chips, streak},
    look::Ink,
    magic::{Shines, shade},
    hollow::{one, piece},
    meshing::mesh_of,
    camera::Orbit,
    seeds::seed_shape,
    wanderer::shown,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, SimSystems,
    arms::{Rank, Seed},
    loot::{Fallen, Gift, Picked},
};
use sylva_worldgen::{Mat, noise::hash};

pub struct GiftPlugin;

impl Plugin for GiftPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, float, burst).after(SimSystems));
    }
}

#[derive(Resource)]
struct Shapes {
    seeds: Vec<Handle<Mesh>>,
    fruit: Handle<Mesh>,
}

/// A gourd full of light, with the leaf it hung from.
fn fruit() -> Mesh {
    mesh_of(&one(piece([11, 16, 11], [5.5, 7.0, 5.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 5.0, p.y as f32, p.z as f32 - 5.0);
        let r = x.hypot(z);
        let low = (r / 5.0).powi(2) + ((y - 4.5) / 4.8).powi(2) < 1.0;
        let high = (r / 3.0).powi(2) + ((y - 10.0) / 3.0).powi(2) < 1.0;
        let stem = r < 0.6 && y > 12.0;
        let leaf = (y - 13.0).abs() < 0.6 && x > 0.0 && z.abs() < 2.2 - (x - 2.5).abs() * 0.7;
        match () {
            _ if low || high => Some(if (7.0..8.5).contains(&y) { Mat::Cinnabar } else if y > 10.0 { Mat::Flower } else { Mat::Glow }),
            _ if leaf => Some(Mat::LeafLight),
            _ => stem.then_some(Mat::Bark),
        }
    })))
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Shapes { seeds: Seed::ALL.map(|kind| meshes.add(mesh_of(&seed_shape(kind, 0.032)))).into(), fruit: meshes.add(fruit()) });
}

fn shades(gift: Gift) -> [Mat; 2] {
    match gift {
        Gift::Seed(seed) => [shade(seed), Mat::Flower],
        Gift::HeartFruit => [Mat::Glow, Mat::Sprout],
        Gift::Gear(gear) if gear.rank == Rank::Rare => [Mat::Glow, Mat::Flower],
        Gift::Gear(_) => [Mat::Ochre, Mat::Glow],
    }
}

fn dress(mut commands: Commands, new: Query<(Entity, &Fallen), Added<Fallen>>, shapes: Res<Shapes>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    for (entity, fallen) in &new {
        let mesh = match fallen.gift {
            Gift::Seed(seed) => shapes.seeds[seed as usize].clone(),
            Gift::HeartFruit => shapes.fruit.clone(),
            Gift::Gear(gear) => meshes.add(mesh_of(&shown(&gear))),
        };
        commands.entity(entity).insert((
            Mesh3d(mesh),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(fallen.at).with_scale(Vec3::ZERO),
            Shines(if matches!(fallen.gift, Gift::Gear(gear) if gear.rank == Rank::Rare) { 3.8 } else { 2.6 }),
        ));
    }
}

fn mote(at: Vec3, speed: Vec3, life: f32, size: f32) -> (Chip, Transform, NotShadowCaster) {
    let size = Vec3::splat(size);
    (Chip { speed, weight: 0.4, life, size, floor: f32::MIN, ..default() }, Transform::from_translation(at).with_scale(size), NotShadowCaster)
}

fn float(
    mut commands: Commands,
    time: Res<Time>,
    orbit: Res<Orbit>,
    mut gifts: Query<(&Fallen, &mut Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut wait: Local<f32>,
    mut count: Local<i32>,
) {
    let t = time.elapsed_secs();
    *wait += time.delta_secs();
    let sparks = *wait > 0.09;
    if sparks {
        *wait = 0.0;
    }
    for (fallen, mut drawn) in &mut gifts {
        // It turns from side to side, but always shows its face.
        // Jumps out of the heap, past its size, then settles.
        let out = (fallen.age / 0.5).min(1.0);
        let size = out * (1.0 + (out * std::f32::consts::PI).sin() * 0.5);
        let up = 0.85 + (out * std::f32::consts::PI).sin() * 0.7 + (t * 2.4).sin() * 0.07;
        drawn.translation = fallen.at + Vec3::Y * up;
        drawn.rotation = Quat::from_rotation_y(orbit.yaw + (t * 1.5).sin() * 0.45) * Quat::from_rotation_x(0.15);
        drawn.scale = Vec3::splat(size.max(0.001));
        if let Gift::Gear(gear) = fallen.gift {
            // Leans like something lost, whole or nearly.
            drawn.translation.y += 0.15;
            drawn.rotation *= Quat::from_rotation_z(-0.45);
            drawn.scale *= if gear.kind == sylva_sim::arms::Weapon::Staff { 0.7 } else { 1.0 };
            // A rare one sends threads of light up, to be seen from afar.
            if gear.rank == Rank::Rare && sparks {
                *count = (*count + 1) % 100_000;
                let around = Vec2::from_angle(hash(*count, 7, 43) * TAU) * 0.35;
                let foot = fallen.at + Vec3::new(around.x, 0.1, around.y);
                streak(&mut commands, &chips, &ink, Mat::Glow, foot, foot + Vec3::Y * (1.6 + hash(*count, 8, 43) * 1.4), 0.035, 0.5);
            }
        }
        if sparks {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 43);
            let around = Vec2::from_angle(dice(1) * TAU) * (0.2 + dice(2) * 0.3);
            let at = fallen.at + Vec3::new(around.x, 0.1 + dice(3) * 0.6, around.y);
            let mat = shades(fallen.gift)[*count as usize % 2];
            commands.spawn((mote(at, Vec3::Y * (0.6 + dice(4)), 0.9, 0.05), chips.of(mat), MeshMaterial3d(ink.0.clone())));
        }
    }
}

/// Rises in a spiral around whoever took it. Larger for something new.
fn burst(mut commands: Commands, mut news: MessageReader<Picked>, bodies: Query<&Body>, chips: Res<Chips>, ink: Res<Ink>) {
    for picked in news.read() {
        let at = bodies.get(picked.by).map_or(picked.at, |body| body.at);
        let amount = if picked.new { 60 } else { 18 };
        for i in 0..amount {
            let dice = |salt: i32| hash(i, salt, (at.x * 40.0) as i32);
            let high = i as f32 / amount as f32;
            let out = Vec2::from_angle(high * TAU * 3.0);
            let from = at + Vec3::new(out.x * 0.55, high * 1.9, out.y * 0.55);
            let side = out.perp() * 1.4 + out * 0.5;
            let speed = Vec3::new(side.x, 1.0 + dice(1) * 1.4, side.y);
            let mat = shades(picked.gift)[i as usize % 2];
            commands.spawn((mote(from, speed, 0.6 + dice(2) * 0.7, 0.06 + dice(3) * 0.06), chips.of(mat), MeshMaterial3d(ink.0.clone())));
        }
    }
}
