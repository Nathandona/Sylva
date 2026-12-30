//! Chests: a hollow log bound with bamboo, moss on its lid, and light inside. What is in a closed
//! one wants to get out.

use crate::{
    effects::{Chips, ring, spark, streak},
    hero::ramp,
    hollow::{moved, piece},
    look::Ink,
    magic::Shines,
    meshing::mesh_of,
};
use bevy::prelude::*;
use sylva_sim::{Body, Player, SimSystems, finds::Seal, loot::Chest};
use sylva_worldgen::{Assembly, Mat, noise::hash};

pub struct ChestPlugin;

impl Plugin for ChestPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (dress, unseal, lure, open).chain().after(SimSystems));
    }
}

/// Where it is drawn, when that is not where it is taken from: on the back of a beast.
#[derive(Component)]
pub struct Raised(pub Vec3);

/// How far it is open, 0 to 1.
#[derive(Component)]
struct Lid(f32);

/// Half of the width, height of the hinge, half of the depth, in voxels of 5 cm.
const SIZE: Vec3 = Vec3::new(11.0, 8.0, 7.0);

fn wood(p: IVec3, band: bool) -> Mat {
    match hash(p.x / 5, p.y + p.z * 7, 4) {
        _ if band => if (p.y + p.z) % 4 == 0 { Mat::Earth } else { Mat::Bamboo },
        v if v > 0.72 => Mat::Earth,
        v if v < 0.2 => Mat::BarkDark,
        _ => Mat::Bark,
    }
}

fn band(x: f32) -> bool {
    (x.abs() - 7.0).abs() < 1.1
}

fn body() -> Assembly {
    let mut out = Assembly::default();
    out.push(piece([25, 9, 17], [12.5, 0.0, 8.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 12.0, p.y as f32, p.z as f32 - 8.0);
        let band = band(x);
        let out = if band { 0.9 } else { 0.0 };
        // Rounder towards the ground, like a log.
        let half = SIZE.z - (1.0 - (y / SIZE.y).min(1.0)).powi(2) * 2.5;
        if y >= SIZE.y || x.abs() > SIZE.x + if y < 2.0 { 1.0 } else { 0.0 } || z.abs() > half + out {
            return None;
        }
        let inside = x.abs() < SIZE.x - 1.5 && z.abs() < half - 1.5 && y > 1.0;
        if inside {
            return (y < 7.0).then_some(if hash(p.x, p.z, 9) > 0.35 { Mat::Glow } else { Mat::Flower });
        }
        Some(wood(p, band))
    }));
    // A knob of ochre that holds it shut.
    out.push(moved(piece([5, 5, 3], [2.5, 2.5, 1.5], Quat::IDENTITY, |p| {
        let r = Vec2::new(p.x as f32 - 2.0, p.y as f32 - 2.0).length();
        (r < 2.5).then_some(if r < 1.2 { Mat::Ink } else { Mat::Ochre })
    }), 0.0, 0.31, -0.39));
    out
}

/// Its origin is the hinge, at the back.
fn lid() -> Assembly {
    let mut out = Assembly::default();
    out.push(piece([25, 9, 17], [12.5, 0.0, 15.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 12.0, p.y as f32, p.z as f32 - 8.0);
        let band = band(x);
        let half = SIZE.z + if band { 0.9 } else { 0.0 };
        let r = (z / half).hypot(y / (half * 0.82));
        if r > 1.0 || x.abs() > SIZE.x {
            return None;
        }
        let hollow = r < 0.74 && x.abs() < SIZE.x - 1.5;
        let moss = !band && r > 0.86 && y > 3.0 && hash(p.x / 3, p.z / 3, 12) > 0.5;
        (!hollow).then_some(if moss { Mat::Moss } else { wood(p, band) })
    }));
    out
}

/// Rope around a chest that somebody keeps, and a strip of paper with a word on it.
#[derive(Component)]
struct Bound;

fn bonds() -> Assembly {
    let mut out = Assembly::default();
    for (turn, wide, x) in [(0.32f32, 27, 0.0), (-0.32, 27, 0.02)] {
        out.push(moved(piece([3, 21, wide], [1.5, 0.0, wide as f32 / 2.0], Quat::from_rotation_y(turn), |p| {
            // Follows the chest: up its side, over the lid, and down again.
            let (y, z) = (p.y as f32, p.z as f32 - (wide - 1) as f32 / 2.0);
            let r = if y < 8.0 { z.abs() / 8.6 } else { (z / 8.6).hypot((y - 8.0) / 8.0) };
            let thick = 1.3 - (p.x - 1).abs() as f32 * 0.35;
            ((r - 1.05).abs() * 8.6 < thick).then_some(if (p.y + p.z + p.x) % 4 == 0 { Mat::Cinnabar } else { Mat::CinnabarDark })
        }), x, 0.0, 0.0));
    }
    out.push(moved(piece([9, 15, 1], [4.5, 0.0, 0.5], Quat::from_rotation_z(0.06), |p| {
        const WORD: [&str; 13] = ["....#....", ".#######.", ".#..#..#.", "....#....", "..#####..", "....#....", "....#....", ".#..#..#.", ".#..#..#.", ".#######.", "....#....", "...###...", "....#...."];
        let ink = WORD.get((13 - p.y) as usize).is_some_and(|row| row.as_bytes()[p.x as usize] == b'#');
        Some(if ink && p.y > 0 { Mat::Cinnabar } else { Mat::ClothLight })
    }), 0.0, 0.06, -0.56));
    out
}

/// The bonds burst once nothing keeps it shut any more.
fn unseal(mut commands: Commands, chests: Query<(&Chest, &Children)>, bonds: Query<Entity, With<Bound>>, chips: Res<Chips>, ink: Res<Ink>) {
    for (chest, children) in chests.iter().filter(|(chest, _)| chest.seal.is_none()) {
        for bound in children.iter().filter_map(|child| bonds.get(child).ok()) {
            commands.entity(bound).despawn();
            for i in 0..26 {
                let dice = |salt: i32| hash(i, salt, 31);
                let speed = Vec3::new(dice(1) - 0.5, 0.5 + dice(2) * 0.6, dice(3) - 0.5) * 5.0;
                let at = chest.at + Vec3::new(dice(4) - 0.5, 0.3 + dice(5) * 0.5, dice(6) - 0.5);
                spark(&mut commands, &chips, &ink, [Mat::CinnabarDark, Mat::Cinnabar, Mat::ClothLight][i as usize % 3], at, speed, 9.0, 0.6 + dice(7) * 0.5, 0.05 + dice(8) * 0.04);
            }
        }
    }
}

fn dress(mut commands: Commands, new: Query<(Entity, &Chest), Added<Chest>>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    if new.is_empty() {
        return;
    }
    let [body, lid, bonds] = [body(), lid(), bonds()].map(|shape| meshes.add(mesh_of(&shape)));
    for (entity, chest) in &new {
        // Opened in an earlier game: no light comes out of it again.
        // Nobody keeps one that rides on a beast: it is only out of reach.
        let sealed = chest.seal.is_some_and(|seal| seal != Seal::Beast) && !chest.open;
        let ajar = if chest.open { 0.99 } else { 0.0 };
        commands
            .entity(entity)
            .insert((
                Mesh3d(body.clone()),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(chest.at - Vec3::Y * 0.03).with_rotation(Quat::from_rotation_y(chest.yaw)),
                Shines(0.0),
            ))
            .with_children(|chest| {
                if sealed {
                    chest.spawn((Bound, Mesh3d(bonds.clone()), MeshMaterial3d(ink.0.clone()), Transform::default()));
                }
                chest.spawn((Lid(ajar), Mesh3d(lid.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_xyz(0.0, 0.4, 0.35)));
            });
    }
}

/// How close somebody has to be for the lid to rattle, in metres.
const NOTICED: f32 = 7.0;
/// Seconds between two rattles, and how long one lasts.
const RATTLES: (f32, f32) = (2.4, 0.55);

/// A closed one shows that it holds something: light swells in the gap under the lid, sparks slip
/// out of it, and the lid jumps when somebody comes near.
#[allow(clippy::too_many_arguments)]
fn lure(
    mut commands: Commands,
    time: Res<Time>,
    mut chests: Query<(&Chest, &mut Shines, &Children, Option<&Raised>)>,
    mut lids: Query<&mut Transform, With<Lid>>,
    heroes: Query<&Body, With<Player>>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    if dt == 0.0 {
        return;
    }
    for (chest, mut shines, children, raised) in chests.iter_mut().filter(|(chest, ..)| !chest.open && chest.seal.is_none()) {
        let stands = raised.map_or(chest.at, |raised| raised.0);
        // Each at its own time.
        let t = t + chest.at.x * 0.7;
        let near = heroes.iter().map(|body| body.at.distance(chest.at)).fold(f32::MAX, f32::min);
        let close = 1.0 - ramp(NOTICED * 0.6, NOTICED, near);
        let swell = (t * 2.2).sin() * 0.5 + 0.5;
        let beat = (t % RATTLES.0) / RATTLES.1;
        let jump = if beat < 1.0 { (beat * std::f32::consts::PI).sin() * close } else { 0.0 };
        // Two quick knocks, then it falls shut.
        let knock = (beat * std::f32::consts::TAU).sin().abs() * jump;
        for child in children.iter() {
            if let Ok(mut lid) = lids.get_mut(child) {
                lid.rotation = Quat::from_rotation_x(0.11 + swell * 0.03 + knock * 0.3) * Quat::from_rotation_z((beat * 19.0).sin() * jump * 0.03);
            }
        }
        shines.0 = 2.3 + swell * 0.9 + knock * 1.6;

        let turn = Quat::from_rotation_y(chest.yaw);
        // The gap is in front, under the lid.
        let mut gap = |salt: i32| {
            *count = (*count + 1) % 100_000;
            let dice = |n: i32| hash(*count, salt * 10 + n, 57);
            (stands + turn * Vec3::new((dice(1) - 0.5) * 1.0, 0.42, -0.38), dice(2), dice(3))
        };
        let every = |rate: f32| (t * rate).floor() != ((t - dt) * rate).floor();
        // Threads of light, as over a rare weapon, to be seen from afar.
        if every(5.0) {
            let (at, a, _) = gap(3);
            streak(&mut commands, &chips, &ink, if a > 0.4 { Mat::Glow } else { Mat::Flower }, at, at + Vec3::Y * (0.7 + a * 1.3), 0.035, 0.8);
        }
        if every(9.0) {
            let (at, a, b) = gap(1);
            let speed = turn * Vec3::new((a - 0.5) * 0.4, 0.55 + b * 0.5, -0.25);
            spark(&mut commands, &chips, &ink, if a > 0.4 { Mat::Glow } else { Mat::Flower }, at, speed, -0.3, 1.1 + b * 0.7, 0.05 + a * 0.04);
        }
        // Rays when it knocks.
        if jump > 0.2 && every(26.0) {
            let (at, a, b) = gap(2);
            let way = turn * Vec3::new((a - 0.5) * 0.9, 0.5 + b * 0.6, -0.8);
            streak(&mut commands, &chips, &ink, if b > 0.5 { Mat::Glow } else { Mat::Flower }, at, at + way * (0.45 + b * 0.45), 0.05, 0.26);
        }
    }
}

/// The lid flies up, goes a little too far and settles, and light comes out.
fn open(
    mut commands: Commands,
    time: Res<Time>,
    mut chests: Query<(&Chest, &mut Shines, &Children, Option<&Raised>)>,
    mut lids: Query<(&mut Lid, &mut Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
) {
    for (chest, mut shines, children, raised) in chests.iter_mut().filter(|(chest, ..)| chest.open) {
        for child in children.iter() {
            let Ok((mut lid, mut drawn)) = lids.get_mut(child) else { continue };
            if lid.0 >= 1.0 {
                continue;
            }
            if lid.0 == 0.0 {
                let at = raised.map_or(chest.at, |raised| raised.0) + Vec3::Y * 0.5;
                ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Glow], at, Vec3::Y, 20, 4.5, 0.42, 0.34);
                for i in 0..34 {
                    let dice = |salt: i32| hash(i, salt, 83);
                    let speed = Vec3::new((dice(1) - 0.5) * 3.0, 2.0 + dice(2) * 3.0, (dice(3) - 0.5) * 3.0);
                    spark(&mut commands, &chips, &ink, [Mat::Glow, Mat::Flower, Mat::Sprout][i as usize % 3], at, speed, 5.0, 0.6 + dice(4) * 0.6, 0.05 + dice(5) * 0.05);
                }
            }
            lid.0 = (lid.0 + time.delta_secs() / 0.7).min(1.0);
            let t = lid.0;
            let angle = 1.95 * (ramp(0.0, 0.5, t) + (ramp(0.4, 1.0, t) * std::f32::consts::TAU).sin() * 0.08 * (1.0 - t));
            drawn.rotation = Quat::from_rotation_x(angle);
            shines.0 = 3.6 * ramp(0.0, 0.3, t) - 1.4 * ramp(0.5, 1.0, t);
        }
    }
}
