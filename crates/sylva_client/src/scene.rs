//! Builds the clearing: ground, water, trees, props and the heart-tree.

use crate::{
    grown::Gourds,
    look::{Glows, Ink, MAX_GLOWS, SUN_ONLY},
    meshing::{MeshBuilder, mesh_of, placed},
};
use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, platform::collections::HashMap, prelude::*, tasks::ComputeTaskPool};
use sylva_sim::{Place, arms::Seed, region::Region};
use sylva_worldgen::{Assembly, Clearing, Kind, Mat, clearing::CENTRE, flora, props, terrain::WATER_LEVEL};

const SEED: i32 = 7;
/// Width of one square of ground, in metres.
const SQUARE: f32 = 16.0;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Place(Clearing::new(SEED)))
            .add_systems(Startup, (ground, water, plants, landmarks, drifting_leaves))
            .add_systems(Update, (drift, turn_leaves));
    }
}

fn grow(kind: Kind, variant: u32) -> Assembly {
    let seed = variant * 13 + 3;
    match kind {
        Kind::Giant => flora::giant(seed, flora::NEAR),
        Kind::GiantFar => flora::giant(seed, flora::FAR),
        Kind::Crooked => flora::crooked(seed, flora::NEAR),
        Kind::CrookedFar => flora::crooked(seed, flora::FAR),
        Kind::Bamboo => flora::bamboo(seed),
        Kind::Fern => flora::fern(seed),
        Kind::Tuft => flora::tuft(variant),
        Kind::Boulder => props::boulder(seed),
        Kind::ScholarRock => props::scholar_rock(seed),
        Kind::Peak => props::peak(seed),
    }
}

/// Builds meshes on every core and returns them in order.
fn in_parallel<T: Sync>(items: &[T], build: impl Fn(&T) -> Mesh + Sync) -> Vec<Mesh> {
    let build = &build;
    ComputeTaskPool::get().scope(|scope| {
        for item in items {
            scope.spawn(async move { build(item) });
        }
    })
}

fn ground(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let terrain = place.0.terrain;
    let mut squares = Vec::new();
    let reach = 30;
    for k in -reach..reach {
        for i in -reach..reach {
            let origin = Vec2::new(i as f32, k as f32) * SQUARE;
            let away = (origin + SQUARE / 2.0).distance(CENTRE);
            let step = match away {
                d if d < 52.0 => 0.25,
                d if d < 90.0 => 0.5,
                d if d < 150.0 => 1.0,
                d if d < 460.0 => 4.0,
                _ => continue,
            };
            squares.push((origin, step));
        }
    }
    let built = in_parallel(&squares, |(origin, step)| {
        let mut builder = MeshBuilder::default();
        builder.ground(&terrain, *origin, (SQUARE / step) as i32, *step);
        builder.build()
    });
    for mesh in built {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(ink.0.clone()), NotShadowCaster));
    }
}

fn water(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut builder = MeshBuilder::default();
    for i in -60..60 {
        let x = i as f32 * 2.0;
        let z = place.0.terrain.stream_z(x + 1.0);
        builder.sheet(Vec2::new(x, z - 6.0), Vec2::new(x + 2.0, z + 6.0), WATER_LEVEL, Mat::Water);
    }
    commands.spawn((Mesh3d(meshes.add(builder.build())), MeshMaterial3d(ink.0.clone()), NotShadowCaster));
}

fn plants(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut kinds: Vec<(Kind, u32)> = place
        .0
        .placements
        .iter()
        .filter(|p| p.kind != Kind::Tuft)
        .map(|p| (p.kind, p.variant))
        .collect();
    kinds.sort_by_key(|(kind, variant)| (*kind as u8, *variant));
    kinds.dedup();
    let built = in_parallel(&kinds, |(kind, variant)| mesh_of(&grow(*kind, *variant)));
    let shapes: HashMap<_, _> = kinds.into_iter().zip(built.into_iter().map(|m| meshes.add(m))).collect();

    for plant in place.0.placements.iter().filter(|p| p.kind != Kind::Tuft) {
        let mut entity = commands.spawn((
            Mesh3d(shapes[&(plant.kind, plant.variant)].clone()),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(plant.at)
                .with_rotation(Quat::from_rotation_y(plant.yaw))
                .with_scale(Vec3::splat(plant.scale)),
        ));
        if plant.kind != Kind::Boulder && plant.kind != Kind::ScholarRock {
            entity.insert(NotShadowCaster);
        }
    }

    // Detailed trees are far too heavy to draw again for shadows, so rough copies that
    // only the sun can see cast them.
    let stand_in = |kind, variant| match kind {
        Kind::Giant | Kind::GiantFar => Some(flora::giant(variant * 13 + 3, flora::SHADOW)),
        Kind::Crooked => Some(flora::crooked(variant * 13 + 3, flora::SHADOW)),
        _ => None,
    };
    let mut casters: HashMap<_, Handle<Mesh>> = HashMap::default();
    for plant in &place.0.placements {
        if Vec2::new(plant.at.x, plant.at.z).distance(CENTRE) > 80.0 {
            continue;
        }
        let Some(shape) = stand_in(plant.kind, plant.variant) else { continue };
        let mesh = casters
            .entry((plant.kind, plant.variant))
            .or_insert_with(|| meshes.add(mesh_of(&shape)))
            .clone();
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_translation(plant.at)
                .with_rotation(Quat::from_rotation_y(plant.yaw))
                .with_scale(Vec3::splat(plant.scale)),
            RenderLayers::layer(SUN_ONLY),
        ));
    }

    // Thousands of tufts would be thousands of entities, so each patch of grass is one mesh.
    let tufts: Vec<Assembly> = (0..Kind::Tuft.variants()).map(|v| grow(Kind::Tuft, v)).collect();
    let mut patches: HashMap<IVec2, Vec<usize>> = HashMap::default();
    for (i, plant) in place.0.placements.iter().enumerate() {
        if plant.kind == Kind::Tuft {
            let patch = (Vec2::new(plant.at.x, plant.at.z) / SQUARE).floor().as_ivec2();
            patches.entry(patch).or_default().push(i);
        }
    }
    let patches: Vec<_> = patches.into_values().collect();
    let placements = &place.0.placements;
    let built = in_parallel(&patches, |patch| {
        let mut builder = MeshBuilder::default();
        for &i in patch {
            let plant = &placements[i];
            for part in tufts[plant.variant as usize].transformed(placed(plant.at, plant.yaw, plant.scale)) {
                builder.part(&part);
            }
        }
        builder.build()
    });
    for mesh in built {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(ink.0.clone()), NotShadowCaster));
    }
}

fn landmarks(
    mut commands: Commands,
    place: Res<Place>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut glows: ResMut<Glows>,
) {
    let heart = flora::heart_tree(11);
    let at = place.0.heart_tree;
    glows.0 = heart.lights.iter().take(MAX_GLOWS).map(|l| (*l + at).extend(8.0)).collect();
    // The gourds apart: a planted seed changes their light.
    let is_gourd = |part: &sylva_worldgen::Part| {
        let size = part.model.size;
        (0..size.x).any(|x| part.model.get(IVec3::new(x, 4, size.z / 2)) == Mat::Cinnabar as u8)
    };
    let (gourds, wood) = heart.assembly.parts.into_iter().partition(is_gourd);
    let (gourds, wood) = (Assembly { parts: gourds }, Assembly { parts: wood });
    commands.spawn((Mesh3d(meshes.add(mesh_of(&gourds))), Gourds(gourds), MeshMaterial3d(ink.0.clone()), Transform::from_translation(at)));
    commands.spawn((
        Mesh3d(meshes.add(mesh_of(&wood))),
        MeshMaterial3d(ink.0.clone()),
        Transform::from_translation(at),
    ));
    commands.spawn((
        Mesh3d(meshes.add(mesh_of(&props::bridge()))),
        MeshMaterial3d(ink.0.clone()),
        Transform::from_translation(place.0.bridge),
    ));
}

#[derive(Component)]
struct Leaf(f32);

fn drifting_leaves(mut commands: Commands, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let shapes = [Mat::Ochre, Mat::LeafLight].map(|mat| {
        let mut model = sylva_worldgen::VoxelModel::new(2, 1, 1);
        model.fill([0, 0, 0], [2, 1, 1], mat);
        let mut leaf = Assembly::default();
        leaf.push(sylva_worldgen::Part::new(model, Vec3::splat(0.5), Vec3::ZERO, Quat::IDENTITY, 0.055));
        meshes.add(mesh_of(&leaf))
    });
    for i in 0..70 {
        commands.spawn((
            Leaf(i as f32),
            Mesh3d(shapes[i % 2].clone()),
            MeshMaterial3d(ink.0.clone()),
            Transform::default(),
            NotShadowCaster,
        ));
    }
}

/// Snow or petals fall in their place once something is planted.
fn turn_leaves(region: Res<Region>, mut leaves: Query<(&Leaf, &mut Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(seed) = region.planted.filter(|_| region.is_changed()) else { return };
    let mut shape = |mat: Mat| {
        let model = if seed == Seed::Frost {
            sylva_worldgen::VoxelModel::from_fn(IVec3::ONE, |_| Some(mat))
        } else {
            // A petal: round at one end, pointed at the other, and bent.
            sylva_worldgen::VoxelModel::from_fn(IVec3::new(4, 2, 3), |p| ((p.x < 3 || p.z == 1) && (p.x > 0 || p.z != 2) && p.y == (p.x == 3 || p.x == 0) as i32).then_some(mat))
        };
        let middle = model.size.as_vec3() / 2.0;
        let mut leaf = Assembly::default();
        leaf.push(sylva_worldgen::Part::new(model, middle, Vec3::ZERO, Quat::IDENTITY, if seed == Seed::Frost { 0.05 } else { 0.04 }));
        meshes.add(mesh_of(&leaf))
    };
    let shapes = if seed == Seed::Frost { [shape(Mat::Flower), shape(Mat::Ice)] } else { [shape(Mat::Petal), shape(Mat::Flower)] };
    for (Leaf(i), mut mesh) in &mut leaves {
        // Mostly pink.
        mesh.0 = shapes[(*i as usize % 4 == 0) as usize].clone();
    }
}

/// Leaves fall in a box around the camera and wrap, so a few seem to fill the forest.
fn drift(
    time: Res<Time>,
    camera: Single<&Transform, (With<Camera3d>, Without<Leaf>)>,
    mut leaves: Query<(&Leaf, &mut Transform)>,
) {
    let (width, height) = (34.0, 13.0);
    for (Leaf(i), mut leaf) in &mut leaves {
        let t = time.elapsed_secs() + i * 37.0;
        let wrap = |v: f32, around: f32, size: f32| around + (v - around).rem_euclid(size) - size / 2.0;
        let x = i * 7.31 + t * 0.55 + (t * 0.9 + i).sin() * 0.7;
        let z = i * 11.17 + t * 0.25 + (t * 0.7 + i).cos() * 0.7;
        let y = i * 3.7 - t * 0.62;
        leaf.translation = Vec3::new(
            wrap(x, camera.translation.x, width),
            wrap(y, camera.translation.y + 2.0, height),
            wrap(z, camera.translation.z, width),
        );
        // Never right against the lens.
        let away = leaf.translation.distance(camera.translation);
        leaf.scale = Vec3::splat(((away - 1.0) / 1.5).clamp(0.0, 1.0));
        leaf.rotation = Quat::from_euler(EulerRot::XYZ, t * 1.3, t * 0.9 + i, (t * 1.1).sin());
    }
}
