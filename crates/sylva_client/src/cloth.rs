//! The hero's cloak: a small net of points hanging from the shoulders, pulled by its weight
//! and the air. The voxel mesh is stretched over the net. Only for the eyes, so it lives
//! outside the simulation.

use crate::{
    clothes,
    hero::Hero,
    look::{Ink, InkMaterial},
    meshing::mesh_of,
    shatter::Crumbs,
    wanderer::{self, CLOAK_LENGTH},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    mesh::{
        VertexAttributeValues,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
};
use std::f32::consts::{PI, TAU};
use sylva_sim::{arms::Arms, wear::{Piece, Spot}};

const COLUMNS: usize = 7;
const ROWS: usize = 7;
/// The first row is sewn to the shoulders, this many voxels down.
const SEAM: f32 = 4.0;
/// How far around the front the cloak reaches, past the sides.
const WRAP: f32 = 0.9;
const STEP: f32 = 1.0 / 120.0;
const WEIGHT: f32 = 20.0;
/// Half width and half depth of the body, which the cloth may not enter.
const BODY: Vec2 = Vec2::new(0.27, 0.21);
/// How much wider the skirt makes it, below the hips.
const SKIRT: Vec2 = Vec2::new(0.09, 0.1);

#[derive(Component)]
pub struct Cloak {
    /// Points of the net in the world, row by row.
    at: Vec<Vec3>,
    speed: Vec<Vec3>,
    joints: Vec<Entity>,
    left_over: f32,
    /// The one that is drawn, and what it is drawn on.
    wears: Option<Piece>,
    sheet: Entity,
}

fn index(row: usize, column: usize) -> usize {
    row * COLUMNS + column
}

/// Where a point of the net rests, in the cloak's own space.
fn rest(row: usize, column: usize) -> Vec3 {
    let turn = -WRAP + (PI + 2.0 * WRAP) * column as f32 / (COLUMNS - 1) as f32;
    wanderer::cloak_surface(turn, SEAM + (CLOAK_LENGTH - SEAM) * row as f32 / (ROWS - 1) as f32)
}

fn net() -> Vec<Vec3> {
    (0..ROWS * COLUMNS).map(|i| rest(i / COLUMNS, i % COLUMNS)).collect()
}

/// Ties each vertex to the four points of the net around it.
fn tie(mesh: &mut Mesh) {
    let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let (mut joints, mut weights) = (Vec::new(), Vec::new());
    for &[x, y, z] in positions {
        let turn = (z.atan2(x) + PI / 2.0).rem_euclid(TAU) - PI / 2.0;
        let across = ((turn + WRAP) / (PI + 2.0 * WRAP)).clamp(0.0, 1.0) * (COLUMNS - 1) as f32;
        let down = (wanderer::cloak_down(y) - SEAM) / (CLOAK_LENGTH - SEAM);
        let down = down.clamp(0.0, 1.0) * (ROWS - 1) as f32;
        let (column, row) = ((across as usize).min(COLUMNS - 2), (down as usize).min(ROWS - 2));
        let (s, t) = (across - column as f32, down - row as f32);
        joints.push([index(row, column), index(row, column + 1), index(row + 1, column), index(row + 1, column + 1)].map(|i| i as u16));
        weights.push([(1.0 - s) * (1.0 - t), s * (1.0 - t), (1.0 - s) * t, s * t]);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints));
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
}

pub fn dress(
    mut commands: Commands,
    heroes: Query<(Entity, &sylva_sim::Player), Added<Hero>>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut poses: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    for (hero, player) in &heroes {
        let shape = crate::hero::dye(clothes::cloak(None), *player);
        let mut mesh = mesh_of(&shape);
        tie(&mut mesh);
        let net = net();
        let bind: Vec<Mat4> = net.iter().map(|p| Mat4::from_translation(-*p)).collect();
        // Each joint keeps the bits of cloth around it.
        let joints: Vec<Entity> = Crumbs::shared(&shape, &net)
            .into_iter()
            .map(|crumbs| commands.spawn((crumbs, Transform::default(), ChildOf(hero))).id())
            .collect();
        let sheet = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d::<InkMaterial>(ink.0.clone()),
            SkinnedMesh { inverse_bindposes: poses.add(SkinnedMeshInverseBindposes::from(bind)), joints: joints.clone() },
            // Its box does not follow the cloth.
            NoFrustumCulling,
            ChildOf(hero),
        )).id();
        commands.entity(hero).insert(Cloak {
            at: vec![Vec3::INFINITY; net.len()],
            speed: vec![Vec3::ZERO; net.len()],
            joints,
            left_over: 0.0,
            wears: None,
            sheet,
        });
    }
}

/// Another cloak on the same net.
pub fn redress(
    mut heroes: Query<(&sylva_sim::Player, &Arms, &mut Cloak), Changed<Arms>>,
    mut sheets: Query<&mut Mesh3d>,
    mut joints: Query<&mut Crumbs>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (player, arms, mut cloak) in &mut heroes {
        let wears = arms.outfit.at(Spot::Cloak);
        if cloak.wears == wears {
            continue;
        }
        let Ok(mut drawn) = sheets.get_mut(cloak.sheet) else { continue };
        cloak.wears = wears;
        let shape = crate::hero::dye(clothes::cloak(wears), *player);
        let mut mesh = mesh_of(&shape);
        tie(&mut mesh);
        drawn.0 = meshes.add(mesh);
        for (joint, crumbs) in cloak.joints.iter().zip(Crumbs::shared(&shape, &net())) {
            if let Ok(mut old) = joints.get_mut(*joint) {
                *old = crumbs;
            }
        }
    }
}

pub fn flow(time: Res<Time>, mut heroes: Query<(&Hero, &Transform, &mut Cloak)>, mut joints: Query<&mut Transform, Without<Hero>>) {
    let now = time.elapsed_secs();
    for (hero, root, mut cloak) in &mut heroes {
        let cloak = &mut *cloak;
        let world = root.compute_affine() * hero.shoulders.compute_affine();
        let sewn: Vec<Vec3> = (0..cloak.at.len()).map(|i| world.transform_point3(rest(i / COLUMNS, i % COLUMNS))).collect();
        // First frame, or moved from one place to another.
        if !(cloak.at[0].distance(sewn[0]) < 1.5) {
            cloak.at.clone_from(&sewn);
            cloak.speed.fill(Vec3::ZERO);
        }

        cloak.left_over = (cloak.left_over + time.delta_secs()).min(0.1);
        let steps = (cloak.left_over / STEP) as usize;
        cloak.left_over -= steps as f32 * STEP;
        let from: Vec<Vec3> = cloak.at[..COLUMNS].to_vec();
        for step in 1..=steps {
            let before = cloak.at.clone();
            for column in 0..COLUMNS {
                cloak.at[column] = from[column].lerp(sewn[column], step as f32 / steps as f32);
            }
            for i in COLUMNS..cloak.at.len() {
                let (row, column) = ((i / COLUMNS) as f32, (i % COLUMNS) as f32);
                let speed = cloak.speed[i];
                let pace = speed.length();
                // A breeze when still, and folds that travel down the cloth when moving.
                let wave = (now * (2.0 + pace * 1.6) - row * 0.9 + column * 0.8).sin();
                let ripple = (now * (1.3 + pace * 1.1) - row * 0.7 + column * 1.7).cos();
                let gust = Vec3::new(ripple * 0.5, wave * 0.45, wave * 0.5) * (0.7 + pace.min(9.0) * 2.2);
                let air = -speed * (1.2 + pace * 0.5);
                // A long stride lifts it off the back.
                let lifted = Vec3::Y * WEIGHT * 0.55 * hero.strides * row / (ROWS - 1) as f32;
                cloak.speed[i] += (Vec3::NEG_Y * WEIGHT + lifted + air + gust) * STEP;
                cloak.at[i] += cloak.speed[i] * STEP;
            }
            for _ in 0..5 {
                hold_together(&mut cloak.at);
                keep_outside(&mut cloak.at, world, hero.feet.y, 1.0 - hero.drawn, hero.slung);
            }
            for i in COLUMNS..cloak.at.len() {
                cloak.speed[i] = (cloak.at[i] - before[i]) / STEP;
            }
        }
        // Curled up in a roll, the cloak is wrapped around the body.
        if hero.tuck > 0.0 {
            let grip = 1.0 - (1.0 - hero.tuck).powi(3);
            for (at, sewn) in cloak.at.iter_mut().zip(&sewn) {
                *at = at.lerp(*sewn, grip);
            }
            cloak.speed.iter_mut().for_each(|speed| *speed *= 1.0 - grip);
        }

        let to_hero = root.compute_affine().inverse();
        for (i, joint) in cloak.joints.iter().enumerate() {
            let Ok(mut joint) = joints.get_mut(*joint) else { continue };
            let (row, column) = (i / COLUMNS, i % COLUMNS);
            let (above, below) = (row.saturating_sub(1), (row + 1).min(ROWS - 1));
            let hangs = to_hero.transform_vector3(cloak.at[index(below, column)] - cloak.at[index(above, column)]);
            let rested = rest(below, column) - rest(above, column);
            joint.translation = to_hero.transform_point3(if row == 0 { sewn[i] } else { cloak.at[i] });
            joint.rotation = if row == 0 {
                hero.shoulders.rotation
            } else {
                Quat::from_rotation_arc(rested.normalize(), hangs.normalize_or(Vec3::NEG_Y))
            };
        }
    }
}

fn hold_together(at: &mut [Vec3]) {
    let mut pull = |a: usize, b: usize, least: f32, most: f32| {
        let gap = at[b] - at[a];
        let length = gap.length().max(0.0001);
        let fix = gap * (1.0 - length.clamp(least, most) / length);
        if a < COLUMNS {
            at[b] -= fix;
        } else {
            at[a] += fix * 0.5;
            at[b] -= fix * 0.5;
        }
    };
    for row in 1..ROWS {
        for column in 0..COLUMNS {
            let length = rest(row, column).distance(rest(row - 1, column));
            pull(index(row - 1, column), index(row, column), length, length);
            if column > 0 {
                // Sideways the cloth may bunch up, but hardly stretch.
                let width = rest(row, column).distance(rest(row, column - 1));
                pull(index(row, column - 1), index(row, column), width * 0.6, width * 1.12);
            }
        }
    }
}

/// Where a shield on the back lies, behind the shoulders, in metres: how far out, how far down
/// and how wide. The cloth stays under it.
const SHIELD: (f32, f32, f32) = (0.39, 0.72, 0.36);

fn keep_outside(at: &mut [Vec3], world: bevy::math::Affine3A, ground: f32, slung: f32, shield: bool) {
    let to_body = world.inverse();
    for p in &mut at[COLUMNS..] {
        let mut local = to_body.transform_point3(*p);
        let half = BODY + SKIRT * ((-0.45 - local.y) / 0.35).clamp(0.0, 1.0);
        let depth = (local.x / half.x).hypot(local.z / half.y);
        if depth < 1.0 {
            let out = Vec2::new(local.x, local.z) / depth.max(0.05);
            local = Vec3::new(out.x, local.y, out.y);
            *p = world.transform_point3(local);
        }
        let (out, down, wide) = SHIELD;
        if shield && slung > 0.5 && local.z > out && local.x.abs() < wide && (-down..0.02).contains(&local.y) {
            local.z = out;
            *p = world.transform_point3(local);
        }
        p.y = p.y.max(ground + 0.04);
    }
}
