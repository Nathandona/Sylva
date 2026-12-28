//! Trials to the eye: the best score won at a heart-tree, written over it, the views `t-*` of
//! `--capture`, and `--try trial`. The board is `menu/trial.rs`, the rules are in the simulation.

use crate::{camera::Orbit, capture::View, endtry, letters, look::HudMaterial, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Body, Place, Player, arms::Arms, fight::Vitals, region::Regions};
use sylva_worldgen::{HOME, Mat, RegionId, Terrain};

pub struct TrialsPlugin;

impl Plugin for TrialsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, ink).add_systems(PostUpdate, (hang, turn).chain().after(crate::camera::follow).before(TransformSystems::Propagate));
    }
}

/// Above the foot of the tree, in front of its gate, and how far it is read.
const OVER: f32 = 4.2;
const BEFORE: f32 = 1.6;
const READ: f32 = 45.0;
/// Metres to a voxel of a letter at one metre of distance.
const PER_METRE: f32 = 0.0042;
const AS_FAR: f32 = 26.0;

#[derive(Resource)]
struct Ink(Handle<HudMaterial>);

/// The best score of the tree of this region.
#[derive(Component)]
struct Score(RegionId, u8);

fn ink(mut commands: Commands, mut inks: ResMut<Assets<HudMaterial>>) {
    commands.insert_resource(Ink(inks.add(HudMaterial::default())));
}

fn hang(mut commands: Commands, ink: Res<Ink>, place: Res<Place>, regions: Res<Regions>, mut meshes: ResMut<Assets<Mesh>>, scores: Query<(Entity, &Score)>) {
    for (entity, score) in &scores {
        if regions.best.get(&(score.0.x, score.0.y)) != Some(&score.1) || place.0.site(score.0).is_none() {
            commands.entity(entity).despawn();
        }
    }
    for site in place.0.sites() {
        let Some(best) = regions.best.get(&(site.id.x, site.id.y)).copied() else { continue };
        if scores.iter().any(|(_, score)| score.0 == site.id && score.1 == best) {
            continue;
        }
        // Cut around its middle, with its own shadow a voxel lower to be read against the sky.
        let says = format!("Trial {best}");
        let wide = letters::width(&says) as f32;
        let mut shape = letters::line(&says, Mat::Ink);
        shape.parts[0].transform.translation += bevy::math::Vec3A::new(1.0, -1.0, -1.0);
        shape.parts.extend(letters::line(&says, Mat::Gold).parts);
        shape.parts.iter_mut().for_each(|part| part.transform.translation.x -= wide / 2.0);
        let at = site.heart_tree + Vec3::new(0.0, OVER, BEFORE);
        commands.spawn((crate::journey::Bound, Score(site.id, best), Mesh3d(meshes.add(mesh_of(&shape))), MeshMaterial3d(ink.0.clone()), Transform::from_translation(at).with_scale(Vec3::ZERO), NotShadowCaster));
    }
}

fn turn(camera: Single<&Transform, (With<Camera3d>, Without<Score>)>, mut scores: Query<&mut Transform, With<Score>>) {
    for mut drawn in &mut scores {
        let away = drawn.translation.distance(camera.translation);
        drawn.rotation = camera.rotation;
        drawn.scale = Vec3::splat(if away < READ { away.min(AS_FAR) * PER_METRE } else { 0.0 });
    }
}

macro_rules! view {
    ($($name:literal),*) => { &[$(View { name: $name, at: Vec2::ZERO, yaw: 0.0, pitch: -0.12, distance: 7.0, walk: Vec2::ZERO }),*] };
}

pub const VIEWS: &[View] = view!("t-board", "t-tree", "t-map", "t-won");

/// Before the heart-tree of a region.
fn before(land: &Terrain, id: RegionId, out: f32) -> (Vec3, f32) {
    let at = land.heart(id) + Vec2::new(0.0, out);
    (Vec3::new(at.x, land.surface(at.x, at.y), at.y), 0.0)
}

pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    VIEWS.iter().any(|view| view.name == name).then(|| before(land, HOME, if name == "t-tree" { 9.0 } else { 4.0 }))
}

/// `--try trial`: an armed hero at the first heart-tree, freed.
pub fn try_out(mut regions: ResMut<Regions>, mut place: ResMut<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    let land = place.0.terrain;
    let (at, yaw) = before(&land, HOME, 4.0);
    regions.forget(HOME);
    regions.tamed.insert(HOME);
    regions.reached.insert(HOME);
    for (mut body, mut arms, mut vitals) in &mut heroes {
        endtry::arm(&mut arms, &mut vitals);
        *body = Body::new(at);
        body.yaw = yaw;
        orbit.yaw = yaw;
    }
    place.set_changed();
}
