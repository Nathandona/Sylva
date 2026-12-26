//! Chests: a hollow log bound with bamboo, moss on its lid, and light inside once it opens.

use crate::{
    effects::{Chips, ring, spark},
    hero::ramp,
    hollow::{moved, piece},
    look::Ink,
    magic::Shines,
    meshing::mesh_of,
};
use bevy::prelude::*;
use sylva_sim::{SimSystems, loot::Chest};
use sylva_worldgen::{Assembly, Mat, noise::hash};

pub struct ChestPlugin;

impl Plugin for ChestPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (dress, open).chain().after(SimSystems));
    }
}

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
            return (y < 5.0).then_some(if hash(p.x, p.z, 9) > 0.35 { Mat::Glow } else { Mat::Flower });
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

fn dress(mut commands: Commands, new: Query<(Entity, &Chest), Added<Chest>>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    if new.is_empty() {
        return;
    }
    let [body, lid] = [body(), lid()].map(|shape| meshes.add(mesh_of(&shape)));
    for (entity, chest) in &new {
        commands
            .entity(entity)
            .insert((
                Mesh3d(body.clone()),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(chest.at - Vec3::Y * 0.03).with_rotation(Quat::from_rotation_y(chest.yaw)),
                Shines(0.0),
            ))
            .with_children(|chest| {
                chest.spawn((Lid(0.0), Mesh3d(lid.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_xyz(0.0, 0.4, 0.35)));
            });
    }
}

/// The lid flies up, goes a little too far and settles, and light comes out.
fn open(
    mut commands: Commands,
    time: Res<Time>,
    mut chests: Query<(&Chest, &mut Shines, &Children)>,
    mut lids: Query<(&mut Lid, &mut Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
) {
    for (chest, mut shines, children) in chests.iter_mut().filter(|(chest, ..)| chest.open) {
        for child in children.iter() {
            let Ok((mut lid, mut drawn)) = lids.get_mut(child) else { continue };
            if lid.0 >= 1.0 {
                continue;
            }
            if lid.0 == 0.0 {
                let at = chest.at + Vec3::Y * 0.5;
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
