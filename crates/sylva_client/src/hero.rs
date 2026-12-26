//! The wanderer: how the simulated body looks and moves on screen.

use crate::{look::Ink, meshing::mesh_of};
use bevy::prelude::*;
use std::f32::consts::TAU;
use sylva_sim::{Body, Player, SimSystems, movement::ROLL_TIME};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

const VOXEL: f32 = 0.06;

pub struct HeroPlugin;

impl Plugin for HeroPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (follow_body, animate).chain().after(SimSystems));
    }
}

/// Drawn body of a player.
#[derive(Component)]
pub struct Hero {
    /// Smoothed height, so voxel steps do not shake the camera.
    height: f32,
    stride: f32,
    pace: f32,
}

#[derive(Component, Clone, Copy)]
enum Limb {
    Torso,
    LeftLeg,
    RightLeg,
    Cloak,
    Head,
    Staff,
}

fn solid(size: IVec3, f: impl FnMut(IVec3) -> Option<Mat>) -> VoxelModel {
    VoxelModel::from_fn(size, f)
}

fn part(model: VoxelModel, pivot: Vec3, at: Vec3, rotation: Quat) -> Part {
    Part::new(model, pivot, at * VOXEL, rotation, VOXEL)
}

fn torso() -> Assembly {
    let mut body = Assembly::default();
    let mut coat = VoxelModel::new(9, 10, 7);
    coat.fill([0, 0, 0], [9, 10, 7], Mat::Cloth);
    coat.fill([0, 3, 0], [9, 4, 7], Mat::Ochre);
    coat.fill([4, 4, 0], [5, 10, 1], Mat::Flower);
    body.push(part(coat, Vec3::new(4.5, 0.0, 3.5), Vec3::ZERO, Quat::IDENTITY));
    let mut bag = VoxelModel::new(3, 4, 4);
    bag.fill([0, 0, 0], [3, 4, 4], Mat::Bark);
    bag.fill([0, 2, 0], [3, 4, 4], Mat::Ochre);
    body.push(part(bag, Vec3::ZERO, Vec3::new(4.3, 0.0, 0.0), Quat::from_rotation_z(-0.1)));
    body
}

fn leg() -> Assembly {
    let mut leg = VoxelModel::new(3, 6, 4);
    leg.fill([0, 2, 1], [3, 6, 4], Mat::Cloth);
    leg.fill([0, 0, 0], [3, 2, 4], Mat::Ink);
    let mut out = Assembly::default();
    out.push(part(leg, Vec3::new(1.5, 6.0, 2.5), Vec3::ZERO, Quat::IDENTITY));
    out
}

/// Hangs from the shoulders, open at the front, ragged at the hem.
fn cloak() -> Assembly {
    let size = IVec3::new(19, 14, 15);
    let model = solid(size, |p| {
        let down = (13 - p.y) as f32;
        let (x, z) = (p.x as f32 - 9.0, p.z as f32 - 6.0);
        let r = (x / (5.4 + down * 0.27)).hypot(z / (4.4 + down * 0.3));
        let hem = p.y as f32 >= hash(p.x / 2, 5, p.z / 2) * 3.0;
        let open = z < -2.0 && x.abs() < 4.0 + down * 0.1 && p.y < 11;
        let shell = r < 1.0 && (r > 0.76 || p.y >= 12);
        (shell && hem && !open).then_some(if p.y == 3 || (hash(p.x / 3, 2, p.z / 3) > 0.8 && p.y < 9) {
            Mat::CinnabarDark
        } else {
            Mat::Cinnabar
        })
    });
    let mut out = Assembly::default();
    out.push(part(model, Vec3::new(9.5, 13.0, 6.5), Vec3::ZERO, Quat::IDENTITY));
    out
}

fn head() -> Assembly {
    let mut out = Assembly::default();
    let mut face = VoxelModel::new(9, 8, 8);
    face.fill([0, 0, 0], [9, 8, 8], Mat::Skin);
    face.fill([0, 0, 2], [9, 8, 8], Mat::Ink);
    face.fill([0, 6, 0], [9, 8, 8], Mat::Ink);
    face.fill([2, 2, 0], [3, 5, 1], Mat::Ink);
    face.fill([6, 2, 0], [7, 5, 1], Mat::Ink);
    out.push(part(face, Vec3::new(4.5, 0.0, 4.0), Vec3::ZERO, Quat::IDENTITY));

    // Overlapping bark plates in the middle, a rim of living leaves.
    let hat = solid(IVec3::new(23, 7, 23), |p| {
        let (x, z) = (p.x as f32 - 11.0, p.z as f32 - 11.0);
        let r = x.hypot(z);
        let petal = 1.0 + 0.09 * (z.atan2(x) * 8.0).cos();
        let top = 5.4 - r * 0.44;
        let y = p.y as f32;
        if r > 11.0 * petal || y > top + 0.6 || y < top - 1.6 {
            return None;
        }
        Some(match r {
            r if r > 7.4 => if hash(p.x / 2, 1, p.z / 2) > 0.5 { Mat::LeafLight } else { Mat::LeafMid },
            r if (r as i32) % 3 == 0 => Mat::BarkDark,
            _ => Mat::Bark,
        })
    });
    let tilt = Quat::from_rotation_x(0.1) * Quat::from_rotation_z(-0.06);
    out.push(part(hat, Vec3::new(11.5, 1.6, 11.5), Vec3::Y * 6.6, tilt));

    let mut stem = VoxelModel::new(5, 7, 3);
    stem.fill([2, 0, 1], [3, 4, 2], Mat::Bark);
    stem.fill([3, 3, 1], [4, 7, 2], Mat::Bark);
    stem.fill([1, 3, 1], [2, 6, 2], Mat::Bark);
    out.push(part(stem, Vec3::new(2.5, 0.0, 1.5), Vec3::new(0.0, 10.4, 0.0), tilt));
    for (at, size) in [(Vec3::new(2.0, 18.0, 0.3), 3), (Vec3::new(-2.2, 16.6, -0.6), 2), (Vec3::new(0.4, 16.0, 2.2), 2)] {
        let n = size * 2 + 1;
        let pad = solid(IVec3::new(n, 3, n), |p| {
            let r = Vec2::new((p.x - size) as f32, (p.z - size) as f32).length();
            (r + p.y as f32 * 0.8 < size as f32 + 0.6 && hash(p.x, p.y + size, p.z) > 0.12)
                .then_some(if p.y > 0 { Mat::LeafLight } else { Mat::LeafMid })
        });
        let pivot = Vec3::new(n as f32 / 2.0, 1.0, n as f32 / 2.0);
        out.push(part(pad, pivot, at, Quat::IDENTITY).swaying(0.012));
    }
    out
}

fn staff() -> Assembly {
    let mut out = Assembly::default();
    let mut arm = VoxelModel::new(3, 3, 8);
    arm.fill([0, 0, 2], [3, 3, 8], Mat::Cloth);
    arm.fill([0, 0, 0], [3, 3, 2], Mat::Skin);
    out.push(part(arm, Vec3::new(1.5, 1.5, 7.0), Vec3::ZERO, Quat::from_rotation_x(-0.45)));
    let mut rod = VoxelModel::new(6, 31, 1);
    for y in 0..29 {
        let x = 1 + (y > 9) as i32 - (y > 20) as i32;
        rod.fill([x, y, 0], [x + 1, y + 1, 1], if y % 7 == 3 { Mat::BarkDark } else { Mat::Bark });
    }
    rod.fill([1, 29, 0], [5, 30, 1], Mat::Bark);
    rod.fill([4, 27, 0], [5, 29, 1], Mat::Bark);
    let at = Vec3::new(0.0, -2.5, -6.6);
    out.push(part(rod, Vec3::new(2.5, 14.0, 0.5), at, Quat::from_rotation_y(0.7)));
    out
}

fn spawn(
    mut commands: Commands,
    place: Res<sylva_sim::Place>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let at = place.0.spawn;
    let limbs = [
        (Limb::Torso, torso(), Vec3::new(0.0, 5.5, 0.0)),
        (Limb::LeftLeg, leg(), Vec3::new(-2.2, 6.0, 0.0)),
        (Limb::RightLeg, leg(), Vec3::new(2.2, 6.0, 0.0)),
        (Limb::Cloak, cloak(), Vec3::new(0.0, 14.6, 0.0)),
        (Limb::Head, head(), Vec3::new(0.0, 15.6, -0.3)),
        (Limb::Staff, staff(), Vec3::new(6.2, 12.5, -1.0)),
    ];
    commands
        .spawn((
            Player(0),
            Body::new(at),
            Hero { height: at.y, stride: 0.0, pace: 0.0 },
            Transform::from_translation(at),
            Visibility::default(),
        ))
        .with_children(|hero| {
            for (limb, shape, joint) in limbs {
                hero.spawn((
                    limb,
                    Mesh3d(meshes.add(mesh_of(&shape))),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_translation(joint * VOXEL),
                ));
            }
        });
}

fn follow_body(time: Res<Time>, fixed: Res<Time<Fixed>>, mut heroes: Query<(&Body, &mut Hero, &mut Transform)>) {
    let dt = time.delta_secs();
    for (body, mut hero, mut transform) in &mut heroes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let speed = Vec2::new(body.velocity.x, body.velocity.z).length();
        let gap = at.y - hero.height;
        let catch_up = if body.grounded && gap.abs() < 1.0 { 1.0 - (-18.0 * dt).exp() } else { 1.0 };
        hero.height += gap * catch_up;
        hero.pace += (speed - hero.pace) * (1.0 - (-12.0 * dt).exp());
        hero.stride = (hero.stride + speed * dt * 2.3) % TAU;

        transform.translation = at.with_y(hero.height);
        transform.rotation = Quat::from_rotation_y(body.yaw);
        if body.roll > 0.0 {
            // Turn around the middle of the body, not the feet.
            let turn = Quat::from_rotation_x(-TAU * (1.0 - body.roll / ROLL_TIME));
            let middle = Vec3::Y * 0.6;
            let shift = transform.rotation * (middle - turn * middle) - Vec3::Y * 0.1;
            transform.translation += shift;
            transform.rotation *= turn;
        }
    }
}

fn animate(
    time: Res<Time>,
    heroes: Query<(&Hero, &Body, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Hero>>,
) {
    let t = time.elapsed_secs();
    for (hero, body, children) in &heroes {
        let effort = (hero.pace / 7.0).min(1.0);
        let swing = hero.stride.sin() * effort.sqrt();
        let bob = (hero.stride * 2.0).cos().abs() * effort * 0.05;
        let breath = (t * 1.8).sin() * 0.006;
        let air = if body.grounded { 0.0 } else { 1.0 };
        for child in children.iter() {
            let Ok((limb, mut joint)) = limbs.get_mut(child) else { continue };
            let (height, rotation) = match limb {
                Limb::LeftLeg => (6.0, Quat::from_rotation_x(swing * 0.95 + air * 0.5)),
                Limb::RightLeg => (6.0, Quat::from_rotation_x(-swing * 0.95 - air * 0.35)),
                Limb::Torso => (5.5, Quat::from_rotation_x(-0.16 * effort)),
                Limb::Head => (15.6, Quat::from_rotation_x(-0.05 * effort) * Quat::from_rotation_z(swing * 0.035)),
                Limb::Cloak => {
                    let flap = (t * 7.0).sin() * 0.05 * effort + (t * 1.3).sin() * 0.015;
                    (14.6, Quat::from_rotation_x(-0.42 * effort - air * 0.25 + flap))
                }
                Limb::Staff => (12.5, Quat::from_rotation_x(-swing * 0.3)),
            };
            let lift = if matches!(limb, Limb::LeftLeg | Limb::RightLeg) { 0.0 } else { bob + breath };
            joint.translation.y = height * VOXEL + lift;
            joint.rotation = rotation;
        }
    }
}
