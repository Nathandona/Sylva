//! What the hour and the rain put in the air: drops and their splashes, snow where Frost grows,
//! and fireflies at night. Colours of the sky are in `hours.ron`, the rules in `hours.rs`.

use crate::{grown::Air, look::Ink, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Body, Place, Player, arms::Seed};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash, terrain::WATER_LEVEL};

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, hang).add_systems(Update, (fall, splash, hover).after(crate::grown::breathe));
    }
}

/// Rain comes in blocks of many drops, repeated around the camera: hundreds of drops for the cost
/// of a few objects. Each block stays in place in the world and falls.
const BLOCK: Vec3 = Vec3::new(11.0, 9.0, 11.0);
const AROUND: IVec3 = IVec3::new(3, 3, 3);
const DROPS: i32 = 90;
const RAIN: Vec3 = Vec3::new(1.6, -17.0, 0.7);
const SNOW: Vec3 = Vec3::new(0.7, -1.9, 0.3);
const SPLASHES: i32 = 34;
const SPLASH: f32 = 0.32;
const FIREFLIES: i32 = 26;

#[derive(Component)]
struct Block {
    cell: IVec3,
    snow: bool,
}

#[derive(Component)]
struct Splash {
    which: i32,
    age: f32,
}

#[derive(Component)]
struct Firefly {
    which: i32,
    ground: f32,
}

fn piece(size: IVec3, mat: Mat, at: Vec3, turn: Quat, voxel: f32) -> Part {
    let model = VoxelModel::from_fn(size, |_| Some(mat));
    Part::new(model, size.as_vec3() / 2.0, at, turn, voxel)
}

fn hang(mut commands: Commands, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let place = |i: i32, salt: i32| Vec3::new(hash(i, 1, salt), hash(i, 2, salt), hash(i, 3, salt)) * BLOCK;
    let lean = Quat::from_rotation_arc(Vec3::NEG_Y, RAIN.normalize());
    for cell in (0..AROUND.x).flat_map(|x| (0..AROUND.y).flat_map(move |y| (0..AROUND.z).map(move |z| IVec3::new(x, y, z)))) {
        for snow in [false, true] {
            // A few different ones, so that the repetition does not show.
            let salt = (cell.x + cell.y * 2 + cell.z) % 3;
            let mut all = Assembly::default();
            for i in 0..DROPS {
                all.push(if snow {
                    piece(IVec3::ONE, Mat::Flower, place(i, salt), Quat::from_rotation_y(i as f32), 0.045 + hash(i, 4, salt) * 0.03)
                } else {
                    piece(IVec3::new(1, 52, 1), Mat::Flower, place(i, salt), lean, 0.008 + hash(i, 4, salt) * 0.004)
                });
            }
            commands.spawn((Block { cell, snow }, Mesh3d(meshes.add(mesh_of(&all))), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
        }
    }
    let mut crown = Assembly::default();
    for i in 0..5 {
        let way = Quat::from_rotation_y(i as f32 * 1.2566);
        crown.push(piece(IVec3::new(1, 2, 1), Mat::Flower, way * Vec3::new(0.0, 0.03, 0.09), way, 0.022));
    }
    let crown = meshes.add(mesh_of(&crown));
    for which in 0..SPLASHES {
        let age = hash(which, 0, 11) * SPLASH;
        commands.spawn((Splash { which, age }, Mesh3d(crown.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Hidden, NotShadowCaster));
    }
    let mut light = Assembly::default();
    light.push(piece(IVec3::ONE, Mat::Glow, Vec3::ZERO, Quat::IDENTITY, 0.055));
    let light = meshes.add(mesh_of(&light));
    for which in 0..FIREFLIES {
        commands.spawn((Firefly { which, ground: f32::NAN }, Mesh3d(light.clone()), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
}

fn show(seen: &mut Visibility, shown: bool) {
    let wanted = if shown { Visibility::Inherited } else { Visibility::Hidden };
    if *seen != wanted {
        *seen = wanted;
    }
}

/// `v` moved by whole sizes until it is around `middle`.
fn wrap(v: f32, middle: f32, size: f32) -> f32 {
    middle + (v - middle).rem_euclid(size) - size / 2.0
}

fn fall(time: Res<Time>, air: Res<Air>, camera: Single<&Transform, (With<Camera3d>, Without<Block>)>, mut blocks: Query<(&Block, &mut Transform, &mut Visibility)>) {
    let snows = air.falls() == Some(Seed::Frost);
    let whole = BLOCK * AROUND.as_vec3();
    let around = camera.translation;
    for (block, mut drawn, mut seen) in &mut blocks {
        // A light rain is fewer blocks.
        let share = hash(block.cell.x, block.cell.y, block.cell.z) * 0.75 + 0.05;
        let shown = air.rain > share && snows == block.snow && !air.above() && !crate::roots::below(around);
        show(&mut seen, shown);
        if !shown {
            continue;
        }
        let speed = if block.snow { SNOW } else { RAIN };
        // Wraps by itself: kept small, so that it stays smooth after hours of play.
        let gone = |speed: f32, size: f32| (time.elapsed_secs_f64() * speed as f64).rem_euclid(size as f64) as f32;
        let at = block.cell.as_vec3() * BLOCK + Vec3::new(gone(speed.x, whole.x), gone(speed.y, whole.y), gone(speed.z, whole.z));
        // From its corner.
        let middle = around - BLOCK / 2.0 + Vec3::Y * 3.0;
        drawn.translation = Vec3::new(wrap(at.x, middle.x, whole.x), wrap(at.y, middle.y, whole.y), wrap(at.z, middle.z, whole.z));
    }
}

fn splash(time: Res<Time>, air: Res<Air>, place: Res<Place>, camera: Single<&Transform, (With<Camera3d>, Without<Splash>)>, mut splashes: Query<(&mut Splash, &mut Transform, &mut Visibility)>, mut count: Local<i32>) {
    let falls = !air.above() && air.falls() != Some(Seed::Frost) && !crate::roots::below(camera.translation);
    // In front of the camera, where they are seen.
    let ahead = camera.forward().xz().normalize_or_zero() * 8.0;
    for (mut splash, mut drawn, mut seen) in &mut splashes {
        let shown = falls && air.rain * SPLASHES as f32 > splash.which as f32;
        show(&mut seen, shown);
        if !shown {
            continue;
        }
        splash.age += time.delta_secs();
        if splash.age > SPLASH {
            splash.age %= SPLASH;
            *count = (*count + 1) % 1_000_000;
            let at = camera.translation.xz() + ahead + (Vec2::new(hash(*count, 1, 5), hash(*count, 2, 5)) - 0.5) * 17.0;
            let ground = place.0.terrain.surface(at.x, at.y).max(WATER_LEVEL);
            drawn.translation = Vec3::new(at.x, ground, at.y);
        }
        let t = splash.age / SPLASH;
        drawn.scale = Vec3::new(0.4 + t * 1.3, (t * std::f32::consts::PI).sin() * 1.6, 0.4 + t * 1.3);
    }
}

/// Fireflies wander close to the ground and light up one after the other.
fn hover(me: Res<crate::Me>, time: Res<Time>, air: Res<Air>, place: Res<Place>, heroes: Query<(&Player, &Body)>, mut flies: Query<(&mut Firefly, &mut Transform, &mut Visibility)>, mut turn: Local<i32>) {
    let Some((_, hero)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let out = ((air.dark - 1.2) / 0.5).clamp(0.0, 1.0) * (1.0 - air.rain * 3.0).max(0.0);
    let shown = out > 0.0 && !air.above() && air.falls() != Some(Seed::Frost) && !crate::roots::below(hero.at);
    *turn = (*turn + 1) % FIREFLIES;
    for (mut fly, mut drawn, mut seen) in &mut flies {
        show(&mut seen, shown);
        if !shown {
            continue;
        }
        let i = fly.which as f32;
        let t = time.elapsed_secs_wrapped() * 0.5 + i * 19.0;
        let x = wrap(i * 7.31 + t.sin() * 1.6 + (t * 0.43).cos() * 2.0, hero.at.x, 26.0);
        let z = wrap(i * 11.17 + (t * 0.8).cos() * 1.6 + (t * 0.31).sin() * 2.0, hero.at.z, 26.0);
        // Asking for the ground is slow: one of them each frame, and those that jumped.
        if fly.ground.is_nan() || fly.which == *turn || drawn.translation.xz().distance(Vec2::new(x, z)) > 2.0 {
            fly.ground = place.0.terrain.surface(x, z).max(WATER_LEVEL);
        }
        let y = fly.ground + 0.9 + (t * 1.3 + i).sin() * 0.5;
        let eased = if drawn.translation.y.abs() < 1e-6 { y } else { drawn.translation.y + (y - drawn.translation.y) * 0.1 };
        drawn.translation = Vec3::new(x, eased, z);
        let shines = ((time.elapsed_secs_wrapped() * 1.1 + i * 2.4).sin() * 1.6 + 0.5).clamp(0.0, 1.0);
        drawn.scale = Vec3::splat(out * shines);
    }
}
