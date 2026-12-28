//! What enemies and chests leave: a seed, a weapon or a heart-fruit that floats over a ring of
//! light, and bursts when picked up. The colour of the light says how rare it is.

use crate::{
    clothes,
    grown::heart_seed,
    effects::{Chip, Chips, streak},
    look::Ink,
    magic::{Shines, shade},
    hollow::{one, piece},
    meshing::mesh_of,
    camera::Orbit,
    seeds::seed_shape,
    wanderer::shown,
    words::light,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::{Arms, Gear, Rank, Seed},
    finds::Lantern,
    loot::{Chest, Fallen, Gift, Near, Picked, in_reach},
    region::Regions,
    wear::Piece,
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct GiftPlugin;

impl Plugin for GiftPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, float, circle, burst).after(SimSystems));
    }
}

#[derive(Resource)]
struct Shapes {
    seeds: Vec<Handle<Mesh>>,
    fruit: Handle<Mesh>,
    heart: Handle<Mesh>,
    rings: Vec<(Mat, Handle<Mesh>)>,
}

/// Lies on the ground under something, and turns.
#[derive(Component)]
struct Ring(Entity);

/// Two broken circles of small stones of light.
fn ring(mat: Mat) -> Mesh {
    let mut out = Assembly::default();
    for i in 0..18 {
        let turn = Quat::from_rotation_y(i as f32 * TAU / 18.0);
        let long = if i % 3 == 0 { 4 } else { 2 };
        let stone = VoxelModel::from_fn(IVec3::new(long, 1, 1), |_| Some(mat));
        let far = if i % 3 == 0 { 0.62 } else { 0.5 };
        out.push(Part::new(stone, Vec3::new(long as f32 / 2.0, 0.5, 0.5), turn * Vec3::Z * far, turn, 0.045));
    }
    mesh_of(&out)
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
    let rings = [Mat::Flower, Mat::Ice, Mat::Sprout, Mat::Petal, Mat::Flame].map(|mat| (mat, meshes.add(ring(mat)))).into();
    commands.insert_resource(Shapes { seeds: Seed::ALL.map(|kind| meshes.add(mesh_of(&seed_shape(kind, 0.032)))).into(), fruit: meshes.add(fruit()), heart: meshes.add(mesh_of(&heart_seed(0.036))), rings });
}

fn shades(gift: Gift) -> [Mat; 2] {
    match gift {
        Gift::Seed(seed) => [shade(seed), Mat::Flower],
        _ => [light(gift), Mat::Flower],
    }
}

fn dress(me: Res<crate::Me>, mut commands: Commands, new: Query<(Entity, &Fallen), Added<Fallen>>, shapes: Res<Shapes>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    for (entity, fallen) in &new {
        if !fallen.for_player(me.0) { continue; }
        let mesh = match fallen.gift {
            Gift::Seed(seed) => shapes.seeds[seed as usize].clone(),
            Gift::HeartFruit => shapes.fruit.clone(),
            Gift::HeartSeed => shapes.heart.clone(),
            Gift::Gear(gear) => meshes.add(mesh_of(&shown(&gear))),
            Gift::Wear(piece) => meshes.add(mesh_of(&clothes::shown(piece))),
        };
        if let Some((_, ring)) = shapes.rings.iter().find(|(mat, _)| *mat == light(fallen.gift)) {
            commands.spawn((Ring(entity), Mesh3d(ring.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
        }
        commands.entity(entity).insert((
            Mesh3d(mesh),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(fallen.at).with_scale(Vec3::ZERO),
            Shines(if matches!(fallen.gift, Gift::Gear(Gear { rank: Rank::Rare, .. }) | Gift::Wear(Piece { charm: Some(_), .. })) { 3.8 } else { 2.6 }),
        ));
    }
}

/// The ring grows under what the hero would take.
#[allow(clippy::too_many_arguments)]
fn circle(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    heroes: Query<(&Player, &Body, &Arms)>,
    chests: Query<(Entity, &Chest)>,
    (gifts, lanterns): (Query<(Entity, &Fallen)>, Query<(Entity, &Lantern)>),
    mut rings: Query<(Entity, &Ring, &mut Transform)>,
) {
    let near = heroes.iter().find(|(player, ..)| **player == me.0).and_then(|(_, body, arms)| in_reach(body.at, place.0.around(body.at).rest, regions.awaits(arms, place.0.around(body.at)), chests.iter(), gifts.iter().filter(|(_, gift)| gift.for_player(me.0)), lanterns.iter()));
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (entity, ring, mut drawn) in &mut rings {
        let Ok((gift, fallen)) = gifts.get(ring.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let wanted = if near == Some(Near::Gift(gift)) { 1.3 + (t * 5.0).sin() * 0.06 } else { 0.9 };
        let size = drawn.scale.x + (wanted - drawn.scale.x) * (1.0 - (-10.0 * dt).exp());
        drawn.scale = Vec3::splat(size.max(0.001));
        drawn.translation = fallen.at + Vec3::Y * 0.07;
        drawn.rotation = Quat::from_rotation_y(t * 0.8);
    }
}

/// How often threads of light rise from it, one tick out of so many, and how high.
fn beam(gift: Gift) -> Option<(i32, f32)> {
    match gift {
        Gift::Gear(Gear { rank: Rank::Worn, .. }) => None,
        Gift::Gear(Gear { rank: Rank::Fine, .. }) | Gift::Wear(Piece { charm: None, .. }) => Some((3, 0.7)),
        Gift::Gear(_) | Gift::Wear(_) => Some((1, 1.9)),
        Gift::HeartFruit => Some((1, 1.9)),
        Gift::HeartSeed => Some((1, 3.2)),
        Gift::Seed(_) => Some((3, 0.9)),
    }
}

/// Where its sparks start, how they move, and how heavy they are: snow falls, thorns circle,
/// petals drift down, fire rises.
fn sparkle(gift: Gift, around: Vec2, dice: [f32; 2]) -> (Vec3, Vec3, f32) {
    let out = Vec3::new(around.x, 0.0, around.y);
    let side = Vec3::new(-around.y, 0.0, around.x);
    match gift {
        Gift::Seed(Seed::Frost) => (out * 1.3 + Vec3::Y * (1.3 + dice[0] * 0.4), side * 0.3 - Vec3::Y * (0.7 + dice[1] * 0.4), 0.0),
        Gift::Seed(Seed::Thorn) => (out * 1.3 + Vec3::Y * (0.4 + dice[0] * 0.7), side * 4.0 + Vec3::Y * 0.2, 0.0),
        Gift::Seed(Seed::Gale) => (out * 0.9 + Vec3::Y * (0.3 + dice[0] * 0.9), side * 5.0 + Vec3::Y * 0.5 - out * 1.0, 0.0),
        Gift::Seed(Seed::Bloom) => (out + Vec3::Y * (1.2 + dice[0] * 0.4), out * 1.2 + side * 1.6 - Vec3::Y * 0.4, 0.3),
        Gift::Seed(Seed::Ember) => (out * 0.7 + Vec3::Y * (0.5 + dice[0] * 0.4), side * 0.6 + Vec3::Y * (1.3 + dice[1] * 1.2), -0.8),
        _ => (out + Vec3::Y * (0.1 + dice[0] * 0.6), Vec3::Y * (0.6 + dice[1]), 0.4),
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
        }
        if let Gift::Wear(_) = fallen.gift {
            drawn.scale *= 0.75;
        }
        if sparks {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 43);
            let around = Vec2::from_angle(dice(1) * TAU) * (0.2 + dice(2) * 0.3);
            let (from, speed, weight) = sparkle(fallen.gift, around, [dice(3), dice(4)]);
            let mat = shades(fallen.gift)[*count as usize % 2];
            let (mut chip, place, no_shadow) = mote(fallen.at + from, speed, 0.9, 0.055);
            chip.weight = weight;
            commands.spawn((chip, place, no_shadow, chips.of(mat), MeshMaterial3d(ink.0.clone())));
            // Seen from afar.
            if let Some((every, high)) = beam(fallen.gift)
                && (t * 11.0) as i32 % every == 0
            {
                let around = Vec2::from_angle(dice(5) * TAU) * 0.4;
                let foot = fallen.at + Vec3::new(around.x, 0.1, around.y);
                let mat = if dice(6) > 0.35 { light(fallen.gift) } else { Mat::Flower };
                streak(&mut commands, &chips, &ink, mat, foot, foot + Vec3::Y * high * (0.7 + dice(7) * 0.7), 0.035, 0.6);
            }
        }
    }
}

/// Rises in a spiral around whoever took it. Larger for something new.
fn burst(me: Res<crate::Me>, mut commands: Commands, mut news: MessageReader<Picked>, bodies: Query<(&Body, &Player)>, chips: Res<Chips>, ink: Res<Ink>) {
    for picked in news.read() {
        let Ok((body, player)) = bodies.get(picked.by) else { continue };
        if *player != me.0 { continue; }
        let at = body.at;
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
