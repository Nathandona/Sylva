//! What hangs over an enemy: its bar and the mark of the one that is locked. The hero's own health,
//! spells and gourds are in `row.rs`.

use crate::{
    camera::{Lock, Orbit},
    look::HudInk,
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{
    Body, SimSystems,
    elites::{Elite, LARGE},
    fight::{Fighter, Side, Vitals},
    foe::Foe,
    gardener::{Gardener, Weak},
};
use sylva_worldgen::{Assembly, Dweller, Mat, Part, VoxelModel, noise::hash};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, (dress_foes, friends).after(SimSystems))
            // After the camera has moved.
            .add_systems(PostUpdate, (foe_bars, mark).before(TransformSystems::Propagate));
    }
}

/// Voxels of a foe's bar are larger, as it is far.
pub(crate) const FOE_VOXEL: f32 = 0.026;
pub(crate) const FOE_WIDTH: i32 = 30;

#[derive(Resource)]
struct Shapes {
    frame: Handle<Mesh>,
    fill: Handle<Mesh>,
    lost: Handle<Mesh>,
}

#[derive(Component)]
struct Mark;

#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Frame,
    Lost,
    Fill,
}

#[derive(Component)]
struct FoeBar {
    foe: Entity,
    layer: Layer,
    value: f32,
}

fn carved(size: [i32; 3], pivot: [f32; 3], voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) -> Mesh {
    let mut out = Assembly::default();
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), Vec3::ZERO, Quat::IDENTITY, voxel));
    mesh_of(&out)
}

fn spawn(mut commands: Commands, ink: Res<HudInk>, mut meshes: ResMut<Assets<Mesh>>) {
    let drawn = |mesh: Handle<Mesh>| (Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::default(), NotShadowCaster);
    // Points down at the enemy.
    let arrow = meshes.add(carved([7, 6, 7], [3.5, 0.0, 3.5], 0.035, |p| {
        let half = 1 + p.y * 3 / 5;
        let (x, z) = ((p.x - 3).abs(), (p.z - 3).abs());
        (x + z < half + 1 && x.max(z) < half).then_some(if p.y == 5 { Mat::CinnabarDark } else { Mat::Cinnabar })
    }));
    commands.spawn((Mark, drawn(arrow), Visibility::Hidden));

    let wide = FOE_WIDTH;
    let frame = carved([wide + 2, 5, 3], [(wide + 2) as f32 / 2.0, 2.5, 1.5], FOE_VOXEL, move |p| {
        let rim = p.x == 0 || p.x == wide + 1 || p.y == 0 || p.y == 4;
        let corner = (p.x == 0 || p.x == wide + 1) && (p.y == 0 || p.y == 4);
        match () {
            _ if corner => None,
            _ if rim => Some(if hash(p.x / 4, p.y, 2) > 0.6 { Mat::Bark } else { Mat::BarkDark }),
            _ => (p.z == 0).then_some(Mat::Ink),
        }
    });
    let mut bar = |main: Mat, low: Mat| {
        // Its left end is its origin, so that it shrinks towards it.
        meshes.add(carved([wide, 3, 1], [0.0, 1.5, 0.5], FOE_VOXEL, |p| Some(if p.y == 0 { low } else { main })))
    };
    let (fill, lost) = (bar(Mat::Cinnabar, Mat::CinnabarDark), bar(Mat::Flower, Mat::Flower));
    commands.insert_resource(Shapes { frame: meshes.add(frame), fill, lost });
}

/// Half of the view's width and height, one metre away.
pub fn view_size(projection: &Projection) -> Vec2 {
    let Projection::Perspective(view) = projection else { return Vec2::ONE };
    let high = (view.fov / 2.0).tan();
    Vec2::new(high * view.aspect_ratio, high)
}

fn dress_foes(mut commands: Commands, new: Query<(Entity, &Fighter), (Added<Fighter>, Without<Gardener>, Without<Weak>)>, shapes: Res<Shapes>, ink: Res<HudInk>) {
    for (foe, fighter) in &new {
        if fighter.side != Side::Foes {
            continue;
        }
        for (layer, mesh) in [(Layer::Frame, &shapes.frame), (Layer::Lost, &shapes.lost), (Layer::Fill, &shapes.fill)] {
            commands.spawn((
                FoeBar { foe, layer, value: 1.0 },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(ink.0.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
}

/// The same for an elite, which stands taller.
pub(crate) fn over(kind: Dweller, elite: bool) -> (f32, f32) {
    let (high, large) = above(kind);
    if elite { (high * LARGE + 0.25, large * 1.25) } else { (high, large) }
}

/// Height of an enemy's bar above its feet, and how much larger it is.
pub fn above(kind: Dweller) -> (f32, f32) {
    match kind {
        Dweller::Hollow => (2.25, 1.0),
        Dweller::Thistle => (1.75, 1.0),
        Dweller::Boulder => (1.65, 1.0),
        Dweller::Elder => (4.9, 2.2),
        Dweller::Stalker => (3.5, 1.5),
        Dweller::Crane => (2.35, 1.0),
        Dweller::Ram => (2.0, 1.0),
        Dweller::Bell => (2.35, 1.0),
        Dweller::Lion => (3.5, 2.2),
        Dweller::Scorpion => (2.3, 1.0),
        Dweller::Lizard => (1.5, 1.0),
        Dweller::Whirl => (2.6, 1.0),
        Dweller::Mantis => (4.3, 2.2),
        Dweller::Puffball => (1.6, 1.0),
        Dweller::Shellcap => (2.3, 1.0),
        Dweller::Glimmer => (2.6, 1.0),
        Dweller::Moth => (4.2, 2.2),
        Dweller::Gardener => (3.6, 2.4),
        Dweller::Strider => (4.4, 1.5),
    }
}

fn foe_bars(
    mut commands: Commands,
    time: Res<Time>,
    lock: Res<Lock>,
    orbit: Res<Orbit>,
    foes: Query<(&Transform, &Vitals, &Foe, Has<Elite>), With<Body>>,
    mut bars: Query<(Entity, &mut FoeBar, &mut Transform, &mut Visibility), Without<Body>>,
) {
    let facing = Quat::from_rotation_y(orbit.yaw);
    for (entity, mut bar, mut drawn, mut shown) in &mut bars {
        let Ok((foe, vitals, kind, elite)) = foes.get(bar.foe) else {
            commands.entity(entity).despawn();
            continue;
        };
        // It stays long enough to be seen empty.
        let hurt = vitals.health < vitals.health_most && vitals.calm < 8.0;
        let gone = vitals.down > 0.45 || vitals.arriving > 0.0;
        *shown = if !gone && (hurt || lock.0 == Some(bar.foe)) { Visibility::Inherited } else { Visibility::Hidden };
        let left = vitals.health / vitals.health_most;
        // What was just lost stays pale for a moment, then drains.
        if bar.layer == Layer::Fill || left > bar.value {
            bar.value = left;
        } else if vitals.calm > 0.35 {
            bar.value += (left - bar.value) * (1.0 - (-9.0 * time.delta_secs()).exp());
        }
        let (high, large) = over(kind.0, elite);
        let from_left = Vec3::X * FOE_WIDTH as f32 / -2.0;
        let (shift, scale) = match bar.layer {
            Layer::Frame => (Vec3::ZERO, Vec3::ONE),
            Layer::Lost => (from_left, Vec3::new(bar.value.max(0.001), 1.0, 1.0)),
            Layer::Fill => (from_left + Vec3::Z * 0.6, Vec3::new(bar.value.max(0.001), 1.0, 1.0)),
        };
        *drawn = Transform::from_translation(foe.translation + Vec3::Y * high + facing * shift * FOE_VOXEL * large)
            .with_rotation(facing)
            .with_scale(scale * large);
    }
}

fn mark(
    time: Res<Time>,
    lock: Res<Lock>,
    foes: Query<(&Transform, &Foe, Has<Elite>), (With<Body>, Without<Mark>)>,
    weak: Query<&Body, With<Weak>>,
    mut mark: Single<(&mut Transform, &mut Visibility), With<Mark>>,
) {
    let (drawn, shown) = &mut *mark;
    let found = lock.0.and_then(|foe| {
        let own = foes.get(foe).ok().map(|(at, kind, elite)| {
            let (high, large) = over(kind.0, elite);
            // On its chest, in front of the trunk, where it can be seen.
            let out = if kind.0 == Dweller::Gardener { at.forward() * 2.4 } else { Vec3::ZERO };
            (at.translation + out, high, large)
        });
        own.or_else(|| weak.get(foe).ok().map(|body| (body.at, 1.4, 2.0)))
    });
    let Some((foe, high, large)) = found else {
        **shown = Visibility::Hidden;
        return;
    };
    let t = time.elapsed_secs();
    **shown = Visibility::Inherited;
    **drawn = Transform::from_translation(foe + Vec3::Y * (high + 0.14 * large + (t * 3.5).sin() * 0.03))
        .with_rotation(Quat::from_rotation_y(t * 1.5))
        .with_scale(Vec3::splat(large.sqrt()));
}

/// A small pale diamond above each friend. It goes away with the body.
fn friends(
    mut commands: Commands,
    me: Res<crate::Me>,
    heroes: Query<(Entity, &sylva_sim::Player), Added<crate::hero::Hero>>,
    mut meshes: ResMut<Assets<Mesh>>,
    ink: Res<HudInk>,
    mut shape: Local<Option<Handle<Mesh>>>,
) {
    for (who, player) in &heroes {
        if *player == me.0 { continue }
        let mesh = shape.get_or_insert_with(|| meshes.add(carved([7, 9, 7], [3.5, 4.5, 3.5], 0.025, |p| {
            let r = (p.x - 3).abs() + (p.z - 3).abs() + (p.y - 4).abs() * 3 / 4;
            (r <= 3).then_some(if p.y < 4 { Mat::Ochre } else { Mat::Flower })
        })));
        commands.spawn((ChildOf(who), Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()),
            Transform::from_xyz(0.0, 2.65, 0.0), NotShadowCaster));
    }
}
