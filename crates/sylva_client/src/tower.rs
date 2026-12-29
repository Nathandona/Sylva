//! The old watchtowers: their stones, which the world lays (`tower.rs` there), and the lamp that
//! still burns at the top.

use crate::{
    look::Ink,
    magic::Shines,
    meshing::{Strokes, mesh_of, standing},
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Place, SimSystems};
use sylva_worldgen::{Assembly, Mat, Part, RegionId, VoxelModel};

pub struct TowerPlugin;

impl Plugin for TowerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, flicker).chain().after(SimSystems));
    }
}

#[derive(Component)]
struct Stands(RegionId);

#[derive(Component)]
struct Lamp;

/// A gourd of red skin and light, on a hook.
fn lamp() -> Assembly {
    let mut out = Assembly::default();
    let model = VoxelModel::from_fn(IVec3::new(9, 13, 9), |p| {
        let (y, r) = (p.y as f32, Vec2::new(p.x as f32 - 4.0, p.z as f32 - 4.0).length());
        let round = |middle: f32, wide: f32| (wide * wide - (y - middle).powi(2)).max(0.0).sqrt();
        let wide = round(3.5, 4.4).max(round(8.5, 3.0)).max(if y > 10.0 { 1.0 } else { 0.0 });
        (r <= wide).then_some(if y > 10.0 { Mat::BarkDark } else if p.y == 6 { Mat::CinnabarDark } else { Mat::Glow })
    });
    out.push(Part::new(model, Vec3::new(4.5, 0.0, 4.5), Vec3::ZERO, Quat::IDENTITY, 0.07));
    out
}

fn stand(mut commands: Commands, place: Res<Place>, old: Query<(Entity, &Stands)>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    if !place.is_changed() {
        return;
    }
    for (entity, _) in old.iter().filter(|(_, stands)| place.0.site(stands.0).is_none()) {
        commands.entity(entity).despawn();
    }
    for site in place.0.sites().filter(|site| !old.iter().any(|(_, stands)| stands.0 == site.id)) {
        let Some(tower) = site.tower else { continue };
        let ink = || MeshMaterial3d(ink.0.clone());
        commands.spawn((Stands(site.id), Landmark, Mesh3d(meshes.add(standing(&tower.assembly(), Strokes::Short).build())), ink(), Transform::from_translation(tower.at)));
        commands.spawn((Stands(site.id), Lamp, Landmark, Shines(2.0), Mesh3d(meshes.add(mesh_of(&lamp()))), ink(), Transform::from_translation(tower.lamp()), NotShadowCaster));
    }
}

fn flicker(time: Res<Time>, mut lamps: Query<(&mut Shines, &mut Transform), With<Lamp>>) {
    let t = time.elapsed_secs();
    for (mut shines, mut drawn) in &mut lamps {
        shines.0 = 2.4 + (t * 7.0 + drawn.translation.x).sin() * 0.2 + (t * 12.7).sin() * 0.12;
        drawn.rotation = Quat::from_rotation_z((t * 1.1 + drawn.translation.z).sin() * 0.07);
    }
}
