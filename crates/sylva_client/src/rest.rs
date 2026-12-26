//! The root of the heart-tree that keeps the weapon left behind. It opens like a hand, and the
//! weapon floats above it.

use crate::{
    camera::Orbit,
    effects::{Chips, ring, shades, spark},
    hero::ramp,
    hollow::{one, piece},
    look::Ink,
    magic::Shines,
    meshing::mesh_of,
    wanderer::{dagger, staff},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::{Arms, Weapon},
    fight::REST_REACH,
};
use sylva_worldgen::{Mat, noise::hash};

pub struct RestPlugin;

impl Plugin for RestPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, grow).add_systems(Update, (show, swapped, hint).after(SimSystems));
    }
}

const PRONGS: usize = 5;

/// Five fingers of root around a bed of light. The one nearest the path is short, to let a hand in.
fn root() -> Mesh {
    let size = [46, 26, 46];
    let middle = Vec2::splat(22.5);
    mesh_of(&one(piece(size, [23.0, 3.0, 23.0], Quat::IDENTITY, |p| {
        let flat = Vec2::new(p.x as f32, p.z as f32) - middle;
        let y = p.y as f32 - 3.0;
        for k in 0..PRONGS {
            let tall = if k == 0 { 9.0 } else { 15.0 + hash(k as i32, 1, 3) * 7.0 };
            let t = (y / tall).max(0.0);
            if t > 1.0 {
                continue;
            }
            // Comes in from far along the ground, swells, then closes at the top.
            let along = 6.5 + (t * 2.6).sin() * 3.0 + (1.0 - t).powi(6) * 9.0 - t * t * 1.5;
            let turn = TAU * k as f32 / PRONGS as f32 + TAU / 4.0 + (t * 3.0 + k as f32).sin() * 0.16;
            let thick = 2.5 * (1.0 - t * 0.75) + 0.3;
            let off = flat - Vec2::from_angle(turn) * along;
            if off.length() < thick {
                return Some(match hash(p.x + p.z * 3, p.y / 4, k as i32) {
                    _ if t > 0.84 => Mat::Sprout,
                    v if off.dot(flat) > 0.0 && t < 0.5 && v > 0.45 => Mat::Moss,
                    v if v > 0.7 => Mat::Earth,
                    v if v < 0.2 => Mat::BarkDark,
                    _ => Mat::Bark,
                });
            }
            // The end of it that runs over the ground.
            let way = Vec2::from_angle(turn);
            let (far, across) = (flat.dot(way), flat.perp_dot(way) + (far_wave(flat, k)));
            if y < 2.0 && (9.0..22.0).contains(&far) && Vec2::new(across, y).length() < (23.0 - far) * 0.2 + 0.4 {
                return Some(if hash(p.x / 3, p.z / 3, 8) > 0.5 { Mat::Moss } else { Mat::Bark });
            }
        }
        let r = flat.length() + hash(p.x, p.z, 5) * 1.2;
        match () {
            _ if y < 1.0 && r < 4.0 => Some(Mat::Glow),
            _ if y < 1.0 && r < 8.5 => Some(Mat::MossDark),
            _ => None,
        }
    })))
}

fn far_wave(flat: Vec2, k: usize) -> f32 {
    (flat.length() * 0.45 + k as f32 * 2.0).sin() * 0.9
}

/// The key to press, cut in a slice of wood.
fn key() -> Mesh {
    const LETTER: [&str; 7] = ["#####", "#....", "#....", "####.", "#....", "#....", "#...."];
    let mut slice = piece([17, 17, 3], [8.5, 8.5, 1.5], Quat::IDENTITY, |p| {
        let r = (Vec2::new(p.x as f32, p.y as f32) - 8.0).length();
        let (x, y) = (p.x - 6, 11 - p.y);
        let drawn = (0..5).contains(&x) && (0..7).contains(&y) && LETTER[y as usize].as_bytes()[x as usize] == b'#';
        match () {
            _ if r > 8.4 => None,
            _ if r > 7.0 => Some(Mat::BarkDark),
            _ if p.z == 1 => Some(Mat::Path),
            // Nothing is written on the back, which nobody sees.
            _ if p.z == 2 && drawn => Some(Mat::Ink),
            _ => None,
        }
    });
    slice.transform = bevy::math::Affine3A::from_scale(Vec3::splat(0.4)) * slice.transform;
    mesh_of(&one(slice))
}

/// The weapon shown, and how much of it.
#[derive(Component)]
struct Kept(Weapon, f32);

#[derive(Component)]
struct Hint;

/// Height of the hand that would hold it.
const HELD: f32 = 1.35;

fn grow(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let at = place.0.rest;
    let ink = || MeshMaterial3d(ink.0.clone());
    commands.spawn((Mesh3d(meshes.add(root())), ink(), Transform::from_translation(at)));
    commands.spawn((Kept(Weapon::Staff, 0.0), Transform::from_translation(at + Vec3::Y * HELD), Visibility::default(), Shines(2.4))).with_children(|kept| {
        kept.spawn((Mesh3d(meshes.add(mesh_of(&staff()))), ink(), Transform::from_xyz(0.0, -0.1, 0.0)));
    });
    let blade = meshes.add(mesh_of(&dagger()));
    commands.spawn((Kept(Weapon::Daggers, 0.0), Transform::from_translation(at + Vec3::Y * HELD), Visibility::default(), Shines(2.4))).with_children(|kept| {
        for side in [-1.0, 1.0] {
            // Crossed, points down.
            let turn = Quat::from_rotation_z(std::f32::consts::PI + side * 0.5) * Quat::from_rotation_y(TAU / 4.0);
            kept.spawn((Mesh3d(blade.clone()), ink(), Transform::from_xyz(side * 0.2, 0.18, side * 0.06).with_rotation(turn).with_scale(Vec3::splat(1.25))));
        }
    });
    commands.spawn((Hint, Mesh3d(meshes.add(key())), ink(), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
}

fn own<'a>(heroes: &'a Query<(&Player, &Body, &Arms)>) -> Option<(&'a Body, &'a Arms)> {
    heroes.iter().find(|(player, ..)| **player == Player(0)).map(|(_, body, arms)| (body, arms))
}

fn show(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<(&Player, &Body, &Arms)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut kept: Query<(&mut Kept, &mut Transform, &mut Shines)>,
    mut wait: Local<f32>,
    mut count: Local<i32>,
) {
    let Some((body, arms)) = own(&heroes) else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let near = 1.0 - ramp(REST_REACH, REST_REACH + 2.5, body.at.distance(place.0.rest));
    for (mut kept, mut drawn, mut shines) in &mut kept {
        let wanted = (arms.other == Some(kept.0)) as i32 as f32;
        kept.1 += (wanted - kept.1) * (1.0 - (-9.0 * dt).exp());
        drawn.translation = place.0.rest + Vec3::Y * (HELD + (t * 1.6).sin() * 0.05 + near * 0.08);
        drawn.rotation = Quat::from_rotation_y(t * 0.6);
        drawn.scale = Vec3::splat(kept.1.max(0.001));
        shines.0 = kept.1 * (2.2 + near * 1.4 + (t * 2.3).sin() * 0.2);
    }
    *wait += dt;
    if *wait > 0.16 && body.at.distance(place.0.rest) < 25.0 {
        *wait = 0.0;
        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 87);
        let around = Vec2::from_angle(dice(1) * TAU) * (0.1 + dice(2) * 0.3);
        let at = place.0.rest + Vec3::new(around.x, 0.15, around.y);
        let mat = if *count % 2 == 0 { Mat::Glow } else { Mat::Sprout };
        spark(&mut commands, &chips, &ink, mat, at, Vec3::Y * (0.5 + dice(3) * 0.6), 0.0, 1.4, 0.035 + dice(4) * 0.02);
    }
}

/// One weapon goes, the other comes: light leaves the root and closes on the hero.
fn swapped(
    mut commands: Commands,
    place: Res<Place>,
    heroes: Query<(&Player, &Body, &Arms)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut last: Local<Option<Weapon>>,
) {
    let Some((body, arms)) = own(&heroes) else { return };
    let changed = last.replace(arms.weapon).is_some_and(|last| last != arms.weapon);
    if !changed || body.at.distance(place.0.rest) > REST_REACH + 1.0 {
        return;
    }
    let shades = shades(arms.seeds);
    let above = place.0.rest + Vec3::Y * HELD;
    ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], above, Vec3::Y, 18, 4.0, 0.4, 0.34);
    ring(&mut commands, &chips, &ink, &[shades[0], Mat::Flower], body.at + Vec3::Y * 0.2, Vec3::Y, 22, 4.5, 0.45, 0.3);
    for i in 0..46 {
        let dice = |salt: i32| hash(i, salt, 61);
        let high = i as f32 / 46.0;
        let out = Vec2::from_angle(high * TAU * 2.5);
        let from = body.at + Vec3::new(out.x * 0.6, 0.1 + high * 1.7, out.y * 0.6);
        let speed = Vec3::new(-out.y, 0.5 + dice(1), out.x) * 1.5;
        spark(&mut commands, &chips, &ink, [shades[0], Mat::Flower, shades[shades.len() - 1]][i as usize % 3], from, speed, 0.3, 0.45 + dice(2) * 0.5, 0.05 + dice(3) * 0.05);
    }
    orbit.shake = orbit.shake.max(0.25);
}

fn hint(
    time: Res<Time>,
    place: Res<Place>,
    orbit: Res<Orbit>,
    heroes: Query<(&Player, &Body, &Arms)>,
    mut hint: Single<&mut Transform, With<Hint>>,
) {
    let Some((body, arms)) = own(&heroes) else { return };
    let near = arms.other.is_some() && body.at.distance(place.0.rest) < REST_REACH;
    let t = time.elapsed_secs();
    let size = hint.scale.x + (near as i32 as f32 - hint.scale.x) * (1.0 - (-12.0 * time.delta_secs()).exp());
    // On the right of the weapon, as seen from the camera.
    let facing = Quat::from_rotation_y(orbit.yaw);
    hint.translation = place.0.rest + Vec3::Y * (1.5 + (t * 2.0).sin() * 0.03) + facing * Vec3::new(0.75, 0.0, 0.2);
    hint.rotation = facing;
    hint.scale = Vec3::splat(size.max(0.001));
}
