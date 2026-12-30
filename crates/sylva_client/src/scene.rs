//! The one bridge laid by hand, and the leaves in the air.

use crate::{grown::Air, journey::Bound, look::Ink, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Place, arms::Seed};
use sylva_worldgen::{Assembly, Mat, World, props};

pub struct ScenePlugin {
    pub seed: i32,
}

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Place(World::new(self.seed))).add_systems(Startup, (bridge, drifting_leaves)).add_systems(Update, (drift, turn_leaves));
    }
}

pub fn bridge(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(at) = place.0.home().bridge else { return };
    commands.spawn((Bound, Mesh3d(meshes.add(mesh_of(&props::bridge()))), MeshMaterial3d(ink.0.clone()), Transform::from_translation(at)));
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

/// Snow, petals or sparks fall in their place where something is planted.
fn turn_leaves(air: Res<Air>, mut last: Local<Option<Option<Seed>>>, mut leaves: Query<(&Leaf, &mut Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    if last.replace(air.falls()) == Some(air.falls()) {
        return;
    }
    let one = |model: sylva_worldgen::VoxelModel, voxel: f32| {
        let middle = model.size.as_vec3() / 2.0;
        let mut leaf = Assembly::default();
        leaf.push(sylva_worldgen::Part::new(model, middle, Vec3::ZERO, Quat::IDENTITY, voxel));
        mesh_of(&leaf)
    };
    let leaf = |mat: Mat| one(sylva_worldgen::VoxelModel::from_fn(IVec3::new(2, 1, 1), |_| Some(mat)), 0.055);
    let flake = |mat: Mat| one(sylva_worldgen::VoxelModel::from_fn(IVec3::ONE, |_| Some(mat)), 0.05);
    // A petal: round at one end, pointed at the other, and bent.
    let petal = |mat: Mat| one(sylva_worldgen::VoxelModel::from_fn(IVec3::new(4, 2, 3), |p| ((p.x < 3 || p.z == 1) && (p.x > 0 || p.z != 2) && p.y == (p.x == 3 || p.x == 0) as i32).then_some(mat)), 0.04);
    let shapes = match air.falls() {
        Some(Seed::Frost) => [flake(Mat::Flower), flake(Mat::Ice)],
        Some(Seed::Bloom) => [petal(Mat::Petal), petal(Mat::Flower)],
        Some(Seed::Thorn) => [flake(Mat::Sprout), leaf(Mat::LeafLight)],
        // Sparks among the leaves.
        Some(Seed::Ember) => [leaf(Mat::Ochre), flake(Mat::Flame)],
        Some(Seed::Gale) => [petal(Mat::Gale), petal(Mat::Flower)],
        _ => [leaf(Mat::LeafLight), leaf(Mat::Ochre)],
    }
    .map(|shape| meshes.add(shape));
    for (Leaf(i), mut mesh) in &mut leaves {
        // Mostly the first.
        mesh.0 = shapes[(*i as usize % 4 == 0) as usize].clone();
    }
}

/// Leaves fall in a box around the camera and wrap, so a few seem to fill the forest.
fn drift(
    time: Res<Time>,
    camera: Single<&Transform, (With<Camera3d>, Without<Leaf>)>,
    mut leaves: Query<(&Leaf, &mut Transform)>,
    place: Res<Place>,
) {
    let (width, height) = (34.0, 13.0);
    // Nothing blows about in the halls of a mine.
    let eye = camera.translation;
    let indoors = place.0.around(eye).great.as_ref().is_some_and(|great| great.kind == sylva_worldgen::GreatKind::Mine && great.covers(eye.xz(), 0.0) && eye.y < great.at.y + 22.0);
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
        leaf.scale = Vec3::splat(if indoors { 0.0 } else { ((away - 1.0) / 1.5).clamp(0.0, 1.0) });
        leaf.rotation = Quat::from_euler(EulerRot::XYZ, t * 1.3, t * 0.9 + i, (t * 1.1).sin());
    }
}
