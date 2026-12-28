//! The names of friends, small above their heads.

use crate::{Me, journey::AtTitle, letters, look::HudMaterial, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_net::Identity;
use sylva_sim::{Body, Player};
use sylva_worldgen::Mat;

pub struct NamesPlugin;

impl Plugin for NamesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, ink).add_systems(PostUpdate, (hang, follow).chain().after(crate::camera::follow).before(TransformSystems::Propagate));
    }
}

/// Above the ground the hero stands on, over the sapling of their hat.
const OVER: f32 = 2.35;
/// Metres to a voxel of a letter at one metre of distance, so that a name keeps its size, and how
/// far that goes: beyond it, it shrinks as everything does.
const PER_METRE: f32 = 0.0026;
const AS_FAR: f32 = 26.0;

#[derive(Resource)]
struct Ink(Handle<HudMaterial>);

/// The name of the hero who is this entity.
#[derive(Component)]
struct Name(Entity, String);

fn ink(mut commands: Commands, mut inks: ResMut<Assets<HudMaterial>>) {
    commands.insert_resource(Ink(inks.add(HudMaterial::default())));
}

fn hang(
    mut commands: Commands,
    me: Res<Me>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    heroes: Query<(Entity, &Player, &Identity), With<Body>>,
    names: Query<(Entity, &Name)>,
) {
    for (entity, name) in &names {
        if heroes.get(name.0).map_or(true, |(_, player, who)| *player == me.0 || who.name != name.1) {
            commands.entity(entity).despawn();
        }
    }
    for (hero, player, who) in &heroes {
        if *player == me.0 || names.iter().any(|(_, name)| name.0 == hero && name.1 == who.name) {
            continue;
        }
        // Cut around its middle, with its own shadow a voxel lower to be read against the sky.
        let wide = letters::width(&who.name) as f32;
        let mut shape = letters::line(&who.name, Mat::Ink);
        shape.parts[0].transform.translation += bevy::math::Vec3A::new(1.0, -1.0, -1.0);
        shape.parts.extend(letters::line(&who.name, Mat::Silk).parts);
        shape.parts.iter_mut().for_each(|part| part.transform.translation.x -= wide / 2.0);
        commands.spawn((
            crate::journey::Bound,
            Name(hero, who.name.clone()),
            Mesh3d(meshes.add(mesh_of(&shape))),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_scale(Vec3::ZERO),
            NotShadowCaster,
        ));
    }
}

fn follow(
    title: Option<Res<AtTitle>>,
    fixed: Res<Time<Fixed>>,
    camera: Single<&Transform, (With<Camera3d>, Without<Name>)>,
    bodies: Query<&Body>,
    mut names: Query<(&Name, &mut Transform)>,
) {
    for (name, mut drawn) in &mut names {
        let Ok(body) = bodies.get(name.0) else { continue };
        let at = body.before.lerp(body.at, fixed.overstep_fraction()) + Vec3::Y * OVER;
        let away = at.distance(camera.translation);
        *drawn = Transform {
            translation: at,
            rotation: camera.rotation,
            scale: Vec3::splat(if title.is_some() { 0.0 } else { away.min(AS_FAR) * PER_METRE }),
        };
    }
}
