//! Thin clouds that pass at foot level above the sea of clouds. They are only for the eyes: a few
//! veils full of holes that the wind carries around whoever is there.

use crate::{look::Ink, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::Place;
use sylva_worldgen::{Assembly, Biome, Character, Mat, Part, VoxelModel, noise::hash, terrain::{CLOUD_LEVEL, WATER_LEVEL}};

pub struct MistPlugin;

impl Plugin for MistPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, gather).add_systems(PostUpdate, drift);
    }
}

/// How many pass at once, and the side of the square around the camera they stay in, in metres.
const WISPS: i32 = 18;
const AROUND: f32 = 52.0;
/// Where the wind takes them, in metres per second.
const WIND: Vec2 = Vec2::new(0.9, 0.35);
/// How high over the ground they float.
const FLOATS: f32 = 0.45;
/// How much of the middle of one is filled, 0 to 1.
const THICKNESS: f32 = 0.4;

#[derive(Component)]
struct Wisp {
    /// Where it was when the game began, and how much faster than the wind it goes.
    from: Vec2,
    pace: f32,
}

/// A long torn veil of tiny voxels with much air between them: thicker in the middle, gone at the ends.
fn wisp(salt: i32) -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(64, 3, 22), |p| {
        let bend = (p.x as f32 * 0.14 + salt as f32).sin() * 4.0;
        let q = Vec2::new((p.x as f32 - 31.5) / 32.0, (p.z as f32 - 10.5 - bend) / 7.0);
        let thick = 1.0 - q.length() - (p.y - 1).abs() as f32 * 0.3;
        (hash(p.x, p.y + salt, p.z) < thick * THICKNESS).then_some(Mat::Cloud)
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(32.0, 0.0, 11.0), Vec3::ZERO, Quat::IDENTITY, 0.07));
    out
}

fn gather(mut commands: Commands, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let shapes: Vec<Handle<Mesh>> = (0..3).map(|salt| meshes.add(mesh_of(&wisp(salt * 7 + 1)))).collect();
    for i in 0..WISPS {
        // Spread evenly, then each pushed a little.
        let cell = Vec2::new((i % 6) as f32, (i / 6) as f32) / Vec2::new(6.0, WISPS as f32 / 6.0);
        let from = (cell + Vec2::new(hash(i, 1, 5), hash(i, 2, 5)) * 0.14) * AROUND;
        commands.spawn((
            Wisp { from, pace: 0.7 + hash(i, 3, 5) * 0.6 },
            Mesh3d(shapes[i as usize % 3].clone()),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_scale(Vec3::splat(0.8 + hash(i, 4, 5) * 0.6)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

fn drift(
    time: Res<Time>,
    place: Res<Place>,
    camera: Single<&Transform, (With<Camera3d>, Without<Wisp>)>,
    mut wisps: Query<(&Wisp, &mut Transform, &mut Visibility)>,
) {
    let terrain = place.0.terrain;
    let eye = camera.translation.xz();
    // A little ahead of the camera, where the hero is.
    let middle = eye + camera.forward().xz().normalize_or_zero() * 14.0;
    // Over a marsh too, lower and on the water.
    let marsh = terrain.character_at(middle) == Character::Marsh;
    let here = !crate::roots::below(camera.translation) && (marsh || terrain.biome(terrain.region(middle)) == Biome::CloudSea);
    for (wisp, mut at, mut seen) in &mut wisps {
        let free = wisp.from + WIND * wisp.pace * time.elapsed_secs();
        let p = middle + (free - middle + AROUND / 2.0).rem_euclid(Vec2::splat(AROUND)) - AROUND / 2.0;
        // Over the void it goes on at the height of the land it left.
        let ground = if here { terrain.surface(p.x, p.y) } else { 0.0 };
        let show = here && (marsh || ground > CLOUD_LEVEL + 1.0) && p.distance(eye) > 3.0;
        let ground = if marsh { ground.max(WATER_LEVEL) } else { ground };
        seen.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if show {
            at.translation = Vec3::new(p.x, ground + FLOATS, p.y);
            at.rotation = Quat::from_rotation_y((-WIND.y).atan2(WIND.x));
        }
    }
}
