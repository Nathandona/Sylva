//! The flasks: small gourds beside the health bar, the paler part of that bar which a bloom seed can
//! still win back, and the gourd a hero drinks from.

use crate::{
    hud::{BERRY, Bars, HEALTH, VOXEL},
    look::HudInk,
    meshing::mesh_of,
    settings::{Do, Settings},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Player, SimSystems, fight::Vitals, loot::HEALTH_LIMIT, risk::Flasks};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel};

pub struct FlaskPlugin;

impl Plugin for FlaskPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, carve).add_systems(Update, (hang, fill, pale).chain().after(SimSystems));
    }
}

/// The most anyone carries.
const MOST: usize = 5;
/// A gourd in voxels, the gap to the next one, and how far they hang past the end of the bar.
const SIZE: [i32; 3] = [9, 14, 5];
const APART: i32 = 11;
const PAST: i32 = 24;

#[derive(Resource)]
struct Gourds {
    full: Handle<Mesh>,
    empty: Handle<Mesh>,
    pale: Handle<Mesh>,
}

/// A gourd by its place in the row.
#[derive(Component)]
struct Gourd(usize);

/// A berry that can still be won back.
#[derive(Component)]
struct Pale(i32);

/// Two bulbs and a cork. Empty, it is only its skin.
pub fn gourd(full: bool, voxel: f32) -> Assembly {
    let [wide, high, deep] = SIZE;
    let model = VoxelModel::from_fn(IVec3::new(wide, high, deep), |p| {
        let at = Vec3::new((p.x - 4) as f32, p.y as f32, (p.z - 2) as f32 * 1.4);
        // The lower bulb and the upper one, as how far inside each the voxel is.
        let inside = |middle: f32, round: f32| round - Vec3::new(at.x, at.y - middle, at.z).length();
        let skin = inside(4.0, 4.5).max(inside(9.5, 2.9));
        match () {
            _ if p.y >= high - 2 && at.x.abs() <= 0.5 && at.z.abs() < 1.0 => Some(Mat::BarkDark),
            _ if skin < 0.0 => None,
            _ if p.y == 7 => Some(Mat::Cinnabar),
            _ if !full => Some(if skin < 1.3 { Mat::BarkDark } else { Mat::Ink }),
            _ if at.x < -1.0 && (p.y == 5 || p.y == 10) => Some(Mat::Flower),
            _ => Some(if p.y < 2 || at.x > 2.0 { Mat::Earth } else { Mat::Ochre }),
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0, 0.0, deep as f32 / 2.0), Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let [step, high, ..] = HEALTH;
    let pale = VoxelModel::from_fn(IVec3::new(step - 1, high, 2), |p| {
        let corner = (p.x == 0 || p.x == step - 2) && (p.y == 0 || p.y == high - 1);
        (!corner).then_some(Mat::Flower)
    });
    let mut out = Assembly::default();
    out.push(Part::new(pale, Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, VOXEL));
    commands.insert_resource(Gourds { full: meshes.add(mesh_of(&gourd(true, VOXEL))), empty: meshes.add(mesh_of(&gourd(false, VOXEL))), pale: meshes.add(mesh_of(&out)) });
}

fn hang(mut commands: Commands, bars: Query<Entity, Added<Bars>>, shapes: Option<Res<Gourds>>, ink: Res<HudInk>, mut waiting: Local<Option<Entity>>) {
    *waiting = bars.iter().next().or(*waiting);
    let Some(shapes) = shapes else { return };
    let Some(bars) = waiting.take() else { return };
    let drawn = |mesh: &Handle<Mesh>| (Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster, ChildOf(bars));
    for place in 0..MOST {
        commands.spawn((Gourd(place), drawn(&shapes.full)));
    }
    for index in 0..(HEALTH_LIMIT / BERRY) as i32 {
        commands.spawn((Pale(index), drawn(&shapes.pale)));
    }
}

fn fill(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    heroes: Query<(&Player, &Vitals, &Flasks)>,
    shapes: Res<Gourds>,
    mut gourds: Query<(&Gourd, &mut Transform, &mut Mesh3d)>,
    mut jolt: Local<f32>,
) {
    let Some((_, vitals, flasks)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let dt = time.delta_secs();
    // Nothing left: they rattle.
    if flasks.left() == 0 && settings.just_pressed(&keys, Do::Drink) {
        *jolt = 1.0;
    }
    *jolt *= (-5.0 * dt).exp();
    let end = HEALTH[2] + (vitals.health_most / BERRY).ceil() as i32 * HEALTH[0] + PAST;
    for (Gourd(place), mut drawn, mut mesh) in &mut gourds {
        let here = *place < flasks.most as usize;
        let full = *place < flasks.left() as usize;
        let shape = if full { &shapes.full } else { &shapes.empty };
        if mesh.0 != *shape {
            mesh.0 = shape.clone();
        }
        // The one being drunk from is lifted and tipped.
        let drunk = flasks.drinking.filter(|_| *place + 1 == flasks.left() as usize);
        let lift = drunk.map_or(0.0, |since| (since * 6.0).min(1.0));
        let rattle = (time.elapsed_secs() * 47.0 + *place as f32 * 2.0).sin() * *jolt * 0.35;
        *drawn = Transform::from_translation(Vec3::new((end + *place as i32 * APART) as f32, 5.0 + lift * 4.0, 2.0) * VOXEL)
            .with_rotation(Quat::from_rotation_z(lift * 0.6 + rattle))
            .with_scale(if here { Vec3::ONE } else { Vec3::ZERO });
    }
}

fn pale(heroes: Query<(&Player, &Vitals)>, mut berries: Query<(&Pale, &mut Transform)>) {
    let Some((_, vitals)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let (health, held) = (vitals.health / BERRY, vitals.winnable() / BERRY);
    let [step, _, left, low] = HEALTH;
    for (Pale(index), mut drawn) in &mut berries {
        let part = (health + held - *index as f32).clamp(0.0, 1.0);
        // Behind the red ones, which hide what is still there.
        let shown = held > 0.01 && part > 0.03 && (*index as f32) + 1.0 > health;
        *drawn = Transform::from_translation(Vec3::new((left + index * step) as f32, low as f32, 0.6) * VOXEL).with_scale(if shown { Vec3::new(part, 1.0, 1.0) } else { Vec3::ZERO });
    }
}
