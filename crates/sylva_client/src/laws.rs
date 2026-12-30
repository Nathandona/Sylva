//! The far lands to the eye: what drifts in the air of a region shows its laws, one kind of mote for
//! each (the law of night shows in the sky instead, see `grown.rs`). Also the views `f-<law>` of
//! `--capture`, and `--try far`. What the laws do is in the simulation.

use crate::{camera::Orbit, capture::View, endtry, look::Ink, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{Body, Place, Player, arms::Arms, fight::Vitals};
use sylva_worldgen::{Assembly, Law, Mat, Part, RegionId, Site, Terrain, VoxelModel, noise::hash, terrain::WATER_LEVEL};

pub struct FarPlugin;

impl Plugin for FarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, hang).add_systems(Update, drift);
    }
}

/// How many drift around the hero, over what square, and how high over the ground.
const MOTES: i32 = 66;
const AROUND: f32 = 28.0;
const HIGH: f32 = 4.0;
/// Edge of one voxel of a mote, in metres.
const GRAIN: f32 = 0.075;

/// The shape of each law's mote.
#[derive(Resource)]
struct Shapes(Vec<(Law, Handle<Mesh>)>);

#[derive(Component)]
struct Mote {
    which: i32,
    ground: f32,
    law: Option<Law>,
}

/// Colour, and size in voxels. A pair leaves its middle empty.
fn shape(law: Law) -> Option<(Mat, IVec3)> {
    Some(match law {
        Law::Twins => (Mat::Petal, IVec3::new(3, 1, 1)),
        Law::Rising => (Mat::Sprout, IVec3::new(1, 2, 1)),
        Law::Night => return None,
        Law::Thirst => (Mat::Ochre, IVec3::ONE),
        Law::Chill => (Mat::Ice, IVec3::ONE),
        Law::Briar => (Mat::LeafDark, IVec3::new(2, 2, 1)),
        Law::Squall => (Mat::Gale, IVec3::new(5, 1, 1)),
        Law::Burst => (Mat::Flame, IVec3::ONE),
        Law::Still => (Mat::Cloud, IVec3::splat(2)),
        Law::Restless => (Mat::Rock, IVec3::splat(2)),
    })
}

fn hang(mut commands: Commands, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    let shapes = Law::ALL.into_iter().filter_map(|law| {
        let (mat, size) = shape(law)?;
        let mut mote = Assembly::default();
        let model = VoxelModel::from_fn(size, |p| (law != Law::Twins || p.x != 1).then_some(mat));
        mote.push(Part::new(model, size.as_vec3() / 2.0, Vec3::ZERO, Quat::IDENTITY, GRAIN));
        Some((law, meshes.add(mesh_of(&mote))))
    });
    let shapes: Vec<_> = shapes.collect();
    for which in 0..MOTES {
        commands.spawn((Mote { which, ground: f32::NAN, law: None }, Mesh3d(shapes[0].1.clone()), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
    commands.insert_resource(Shapes(shapes));
}

/// `v` moved by whole sizes until it is around `middle`.
fn wrap(v: f32, middle: f32, size: f32) -> f32 {
    middle + (v - middle).rem_euclid(size) - size / 2.0
}

/// Each law moves in its own way: dust falls, the fallen's sparks rise, the still ones hang.
#[allow(clippy::too_many_arguments)]
fn drift(me: Res<crate::Me>, time: Res<Time>, place: Res<Place>, shapes: Res<Shapes>, heroes: Query<(&Player, &Body)>, shrines: Query<&sylva_sim::shrine::Shrine>, mut motes: Query<(&mut Mote, &mut Mesh3d, &mut Transform, &mut Visibility)>, mut turn: Local<i32>) {
    let Some((_, hero)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let terrain = place.0.terrain;
    // Down in the rooms, what drifts is what the room is under.
    let under = place.0.room().filter(|_| crate::roots::below(hero.at)).map_or_else(|| terrain.laws(terrain.region(hero.at.xz())), |room| room.laws);
    // And the curses of a shrine one stands in.
    let under = shrines.iter().filter(|shrine| shrine.within(hero.at) && matches!(shrine.stage, sylva_sim::shrine::Stage::Fighting | sylva_sim::shrine::Stage::Calm)).fold(under, |under, shrine| under.and(sylva_worldgen::shrine::cursed(sylva_sim::shrine::curses(&place.0, shrine.region), shrine.lit)));
    let laws: Vec<Law> = under.iter().filter(|law| *law != Law::Night).collect();
    *turn = (*turn + 1) % MOTES;
    let now = time.elapsed_secs_wrapped();
    for (mut mote, mut mesh, mut drawn, mut seen) in &mut motes {
        let law = (!laws.is_empty()).then(|| laws[mote.which as usize % laws.len()]);
        let wanted = if law.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != wanted {
            *seen = wanted;
        }
        let Some(law) = law else { continue };
        if mote.law != Some(law) {
            mote.law = Some(law);
            if let Some((_, shape)) = shapes.0.iter().find(|(of, _)| *of == law) {
                mesh.0 = shape.clone();
            }
        }
        let i = mote.which;
        let (a, b, c) = (hash(i, 1, 33), hash(i, 2, 33), hash(i, 3, 33));
        let t = now * (0.06 + c * 0.05) + a * 7.0;
        let sway = if law == Law::Still { 0.0 } else { 1.0 };
        let gust = if law == Law::Squall { now * 5.0 } else { 0.0 };
        let x = wrap(a * AROUND + gust + (now * 0.17 + b * 9.0).sin() * sway, hero.at.x, AROUND);
        let z = wrap(b * AROUND + (now * 0.13 + c * 9.0).cos() * sway, hero.at.z, AROUND);
        // Asking for the ground is slow: one of them each frame, and those that jumped.
        if mote.ground.is_nan() || mote.which == *turn || drawn.translation.xz().distance(Vec2::new(x, z)) > 2.0 {
            mote.ground = terrain.surface(x, z).max(WATER_LEVEL);
        }
        let up = match law {
            Law::Thirst | Law::Chill => 1.0 - t.fract(),
            Law::Still => 0.2 + c * 0.6,
            Law::Restless => (now * (2.0 + c * 2.0) + b * 9.0).sin().abs() * 0.12,
            Law::Squall => 0.15 + c * 0.6,
            Law::Burst => (t * 2.5).fract(),
            _ => t.fract(),
        };
        let size = match law {
            Law::Still | Law::Restless | Law::Squall => 0.7 + c * 0.5,
            _ => (up * std::f32::consts::PI).sin() * (0.7 + c * 0.6),
        };
        drawn.translation = Vec3::new(x, mote.ground + 0.15 + up * HIGH, z);
        drawn.scale = Vec3::splat(size);
    }
}

/// The closest region past the lawless ones that has this law, east first.
pub fn region_with(land: &Terrain, law: Law) -> Option<RegionId> {
    (7..14).flat_map(|far| (-far..=far).map(move |z| RegionId::new(far, z))).find(|id| land.laws(*id).has(law))
}

macro_rules! view {
    ($($name:literal),*) => { &[$(View { name: $name, at: Vec2::ZERO, yaw: 0.0, pitch: -0.16, distance: 7.0, walk: Vec2::ZERO }),*] };
}

pub const VIEWS: &[View] = view!("f-twins", "f-rising", "f-night", "f-thirst", "f-chill", "f-briar", "f-squall", "f-burst", "f-still", "f-restless", "f-map");

/// On the way to the heart-tree of a region that has the law of the view.
fn before(land: &Terrain, id: RegionId) -> (Vec3, f32) {
    let heart = land.heart(id);
    let at = heart + Vec2::new(2.0, 24.0);
    (Vec3::new(at.x, land.surface(at.x, at.y), at.y), 0.0)
}

pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    let which = VIEWS.iter().position(|view| view.name == name)?;
    // The map is looked at where the most laws are.
    let law = Law::ALL.get(which).copied();
    law.map_or_else(|| Some(RegionId::new(12, 0)), |law| region_with(land, law)).map(|id| before(land, id))
}

/// `--try far`: an armed hero in a land with two laws.
pub fn try_out(mut place: ResMut<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    let land = place.0.terrain;
    let Some(id) = (9..11).flat_map(|far| (-far..=far).map(move |z| RegionId::new(far, z))).find(|id| !land.laws(*id).has(Law::Night)) else { return };
    let (at, yaw) = before(&land, id);
    for (mut body, mut arms, mut vitals) in &mut heroes {
        endtry::arm(&mut arms, &mut vitals);
        *body = Body::new(at);
        body.yaw = yaw;
        vitals.return_to(Site::new(land, id).spawn);
        orbit.yaw = yaw;
    }
    place.set_changed();
}
