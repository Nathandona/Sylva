//! The giant nest on screen: the boulders that sleep are eggs like the others, but greyer, and
//! they breathe. One that wakes breaks its shell, and a great roll against the rim shakes all.

use crate::{
    camera::Orbit,
    effects::{Chip, Chips},
    look::Ink,
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Place,
    foe::Foe,
    places::{Dormant, Keeper, Shape, nest::Rattled},
};
use sylva_worldgen::{Assembly, GreatKind, Mat, Part, VoxelModel, noise::hash};

/// How much larger the great one is drawn: its boulder is 0.62 across from its middle.
pub const GREAT: f32 = 1.75;
/// Voxels of the shell, and half its width and height in them.
const VOXEL: f32 = 0.085;
const WIDE: f32 = 9.0;
const TALL: f32 = 12.0;

#[derive(Component)]
pub struct Shell;

#[derive(Resource)]
pub struct Shells(Handle<Mesh>);

/// A shell the colour of a stone, mossed below, cracked here and there. It is wider below than on
/// top, as the eggs of the nest are.
fn shell() -> Assembly {
    let (w, h) = (WIDE as i32 * 2 + 1, TALL as i32 * 2 + 1);
    let model = VoxelModel::from_fn(IVec3::new(w, h, w), |p| {
        let q = p.as_vec3() - Vec3::new(WIDE, TALL, WIDE);
        let up = q.y / TALL;
        let wide = WIDE * (1.0 - 0.16 * up.max(0.0));
        let r = (q.x / wide).powi(2) + up.powi(2) + (q.z / wide).powi(2);
        if !(0.62..=1.02).contains(&r) {
            return None;
        }
        let crack = (q.x - 2.0 - (q.y * 0.9).sin() * 1.4).abs() < 0.6 && q.z < 0.0 && q.y > -2.0 && q.y < 9.0
            || (q.z + 1.0 + (q.y * 0.7).cos() * 1.6).abs() < 0.55 && q.x > 0.0 && q.y < 1.0 && q.y > -8.0;
        Some(match hash(p.x / 3, p.y / 2, p.z / 3) {
            _ if crack => Mat::Ink,
            v if q.y < -TALL * 0.55 => if v > 0.4 { Mat::MossDark } else { Mat::RockDark },
            v if q.y < -TALL * 0.2 && v > 0.55 => Mat::Moss,
            v if v > 0.66 => Mat::Rock,
            _ => Mat::RockDark,
        })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(WIDE + 0.5, 0.0, WIDE + 0.5), Vec3::ZERO, Quat::IDENTITY, VOXEL));
    out
}

pub(super) fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Shells(meshes.add(mesh_of(&shell()))));
}

/// The sleeper is only its shell: the rest of it is hidden until it wakes.
pub(super) fn dress(
    mut commands: Commands,
    shells: Res<Shells>,
    ink: Res<Ink>,
    sleepers: Query<(Entity, &Dormant, &Children), With<Foe>>,
    mut parts: Query<(&mut Visibility, Has<Shell>)>,
) {
    for (entity, dormant, children) in &sleepers {
        if dormant.0 != Shape::Egg {
            continue;
        }
        let mut shelled = false;
        for child in children.iter() {
            if let Ok((mut shown, shell)) = parts.get_mut(child) {
                shelled |= shell;
                *shown = if shell { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        if !shelled {
            commands.entity(entity).with_child((Shell, Mesh3d(shells.0.clone()), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::default()));
        }
    }
}

/// Slow and deep, as whoever sleeps.
pub(super) fn breathe(time: Res<Time>, sleepers: Query<(&Children, Has<Keeper>), With<Dormant>>, mut shells: Query<&mut Transform, With<Shell>>) {
    for (children, great) in &sleepers {
        for child in children.iter() {
            let Ok(mut place) = shells.get_mut(child) else { continue };
            let slow = if great { 1.3 } else { 1.9 };
            let breath = (time.elapsed_secs() * slow + child.index_u32() as f32).sin();
            place.scale = Vec3::new(1.0 - 0.03 * breath, 1.0 + 0.07 * breath, 1.0 - 0.03 * breath);
            place.rotation = Quat::from_rotation_z((time.elapsed_secs() * slow * 0.5).sin() * 0.025);
        }
    }
}

/// The keeper is larger than any.
pub(super) fn grow(place: Res<Place>, mut great: Query<(&Keeper, &mut Transform), With<Foe>>) {
    for (keeper, mut drawn) in &mut great {
        let nest = place.0.site(keeper.region).and_then(|site| site.great.as_ref()).is_some_and(|great| great.kind == GreatKind::Nest);
        if nest && drawn.scale.x < GREAT {
            drawn.scale = Vec3::splat(GREAT);
        }
    }
}

/// Bits of shell fly off as one wakes, and its shell is gone.
#[allow(clippy::too_many_arguments)]
pub(super) fn hatch(
    mut commands: Commands,
    mut woken: RemovedComponents<Dormant>,
    ink: Res<Ink>,
    chips: Res<Chips>,
    foes: Query<(&Body, &Children, Has<Keeper>)>,
    shells: Query<(), With<Shell>>,
    mut parts: Query<&mut Visibility, Without<Shell>>,
) {
    for entity in woken.read() {
        let Ok((body, children, great)) = foes.get(entity) else { continue };
        if !children.iter().any(|child| shells.contains(child)) {
            continue;
        }
        for child in children.iter() {
            if shells.contains(child) {
                commands.entity(child).despawn();
            } else if let Ok(mut shown) = parts.get_mut(child) {
                *shown = Visibility::Inherited;
            }
        }
        let size = if great { GREAT } else { 1.0 };
        burst(&mut commands, &chips, &ink, body.at, size, if great { 90 } else { 46 });
    }
}

pub(super) fn burst(commands: &mut Commands, chips: &Chips, ink: &Ink, at: Vec3, size: f32, count: i32) {
    for i in 0..count {
        let dice = |salt: i32| hash(i, salt, (at.x * 7.0 + at.z) as i32);
        let way = Vec2::from_angle(dice(1) * TAU);
        let speed = Vec3::new(way.x * (1.0 + dice(2) * 2.5), 1.5 + dice(3) * 3.5, way.y * (1.0 + dice(2) * 2.5));
        let scale = Vec3::splat((0.07 + dice(4) * 0.13) * size);
        commands.spawn((
            Chip { speed, weight: 11.0, life: 0.7 + dice(5) * 0.6, size: scale, floor: at.y, ..default() },
            chips.of([Mat::RockDark, Mat::RockDark, Mat::Rock, Mat::Moss][i as usize % 4]),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(at + Vec3::new(way.x * 0.4 * size, 0.3 + dice(6) * 1.4 * size, way.y * 0.4 * size)).with_scale(scale),
            NotShadowCaster,
        ));
    }
}

/// The nest shakes: the eye with it, and straw and dust come down around.
pub(super) fn rattle(mut commands: Commands, mut news: MessageReader<Rattled>, chips: Res<Chips>, ink: Res<Ink>, mut orbit: ResMut<Orbit>, camera: Single<&Transform, With<Camera3d>>) {
    for rattled in news.read() {
        let near = 1.0 - (camera.translation.distance(rattled.at) / 34.0).min(1.0);
        orbit.shake = orbit.shake.max(near * 0.9);
        for i in 0..36 {
            let dice = |salt: i32| hash(i, salt, (rattled.at.x * 3.0) as i32);
            let way = Vec2::from_angle(dice(1) * TAU) * (1.5 + dice(2) * 5.0);
            let scale = Vec3::new(0.05 + dice(3) * 0.06, 0.05, 0.14 + dice(4) * 0.2);
            commands.spawn((
                Chip { speed: Vec3::new(0.0, 0.8 + dice(5), 0.0), weight: 5.0, life: 1.0 + dice(6), size: scale, floor: rattled.at.y, ..default() },
                chips.of([Mat::Path, Mat::Ochre, Mat::Bark][i as usize % 3]),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(rattled.at + Vec3::new(way.x, 1.0 + dice(7) * 3.0, way.y)).with_rotation(Quat::from_rotation_y(dice(8) * PI)).with_scale(scale),
                NotShadowCaster,
            ));
        }
    }
}
