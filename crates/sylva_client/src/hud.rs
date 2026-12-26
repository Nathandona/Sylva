//! Health, stamina, the mark over a locked enemy, and the mist that closes on a fallen hero.
//! All of it is voxels hanging in front of the camera or above a head.

use crate::{
    camera::{Lock, Orbit},
    effects::voxel,
    look::HudInk,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{
    Body, Player, SimSystems,
    fight::{Fighter, Side, Vitals},
};
use sylva_worldgen::{Mat, noise::hash};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, (dress_foes, own_bars, mist).after(SimSystems))
            // After the camera has moved.
            .add_systems(PostUpdate, (foe_bars, mark).before(TransformSystems::Propagate));
    }
}

const PIPS: usize = 10;
const AWAY: f32 = 0.5;
const PIP: f32 = 0.0125;
const TILES: IVec2 = IVec2::new(16, 9);

#[derive(Resource)]
struct Shapes {
    dark: Handle<Mesh>,
    red: Handle<Mesh>,
}

/// Holds the bars. `shown` goes from 0 to 1, `last` is the health it showed before.
#[derive(Component, Default)]
struct Bars {
    shown: f32,
    last: f32,
    jolt: f32,
}

#[derive(Component)]
struct Pip {
    index: usize,
    stamina: bool,
}

#[derive(Component)]
struct Tile(IVec2);

#[derive(Component)]
struct Mark;

#[derive(Component)]
struct FoeBar {
    foe: Entity,
    fill: bool,
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, ink: Res<HudInk>, mut meshes: ResMut<Assets<Mesh>>) {
    let [dark, red, green, pale] = [Mat::Ink, Mat::Cinnabar, Mat::LeafLight, Mat::Flower].map(|mat| meshes.add(voxel(mat)));
    let drawn = |mesh: &Handle<Mesh>, at: Transform| (Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), at, NotShadowCaster);
    commands.entity(*camera).with_children(|camera| {
        camera.spawn((Bars::default(), Transform::default(), Visibility::default())).with_children(|bars| {
            let wide = PIPS as f32 * PIP * 1.12;
            for (y, high) in [(0.0, PIP * 1.35), (-PIP * 1.3, PIP * 0.75)] {
                let slab = Transform::from_xyz(wide / 2.0, y, -0.004).with_scale(Vec3::new(wide + PIP * 0.5, high, 0.002));
                bars.spawn(drawn(&dark, slab));
            }
            for index in 0..PIPS {
                for (stamina, mesh) in [(false, &red), (true, &green)] {
                    bars.spawn((Pip { index, stamina }, drawn(mesh, Transform::default())));
                }
            }
        });
        for x in 0..TILES.x {
            for y in 0..TILES.y {
                camera.spawn((Tile(IVec2::new(x, y)), drawn(&pale, Transform::default()), Visibility::Hidden));
            }
        }
    });
    commands.spawn((Mark, drawn(&red, Transform::default()), Visibility::Hidden));
    commands.insert_resource(Shapes { dark, red });
}

/// Half of the view's width and height, one metre away.
fn view_size(projection: &Projection) -> Vec2 {
    let Projection::Perspective(view) = projection else { return Vec2::ONE };
    let high = (view.fov / 2.0).tan();
    Vec2::new(high * view.aspect_ratio, high)
}

fn own_bars(
    time: Res<Time>,
    lock: Res<Lock>,
    heroes: Query<(&Player, &Vitals)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut bars: Single<(&mut Bars, &mut Transform)>,
    mut pips: Query<(&Pip, &mut Transform), Without<Bars>>,
) {
    let Some((_, vitals)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let ease = 1.0 - (-10.0 * time.delta_secs()).exp();
    let (bars, place) = &mut *bars;
    // Out of the way when there is nothing to tell.
    let needed = lock.0.is_some() || vitals.calm < 4.0 || vitals.health < vitals.health_most || vitals.stamina < vitals.stamina_most;
    bars.shown += (needed as i32 as f32 - bars.shown) * ease * 0.6;
    if vitals.health < bars.last - 1.0 {
        bars.jolt = 1.0;
    }
    bars.last = vitals.health;
    bars.jolt *= 1.0 - ease * 0.7;
    let corner = -view_size(&projection) * AWAY;
    let jolt = (time.elapsed_secs() * 60.0).sin() * bars.jolt * 0.006;
    place.translation = Vec3::new(corner.x + 0.035 + jolt, corner.y + 0.05 - (1.0 - bars.shown) * 0.12, -AWAY);

    for (pip, mut drawn) in &mut pips {
        let (value, most) = if pip.stamina { (vitals.stamina, vitals.stamina_most) } else { (vitals.health, vitals.health_most) };
        let full = (value / most * PIPS as f32 - pip.index as f32).clamp(0.0, 1.0);
        let i = pip.index as i32;
        let crooked = Quat::from_rotation_z((hash(i, pip.stamina as i32, 3) - 0.5) * 0.22);
        let size = if pip.stamina { Vec3::new(PIP * 0.95, PIP * 0.5, PIP * 0.3) } else { Vec3::new(PIP * 0.95, PIP * 0.95, PIP * 0.4) };
        let y = if pip.stamina { -PIP * 1.3 } else { 0.0 };
        *drawn = Transform::from_xyz((pip.index as f32 + 0.5) * PIP * 1.12, y, 0.0)
            .with_rotation(crooked)
            .with_scale(drawn.scale.lerp(size * full.max(0.001), ease));
    }
}

/// Blocks of mist cover the view while the hero is taken back, then open again.
fn mist(
    time: Res<Time>,
    heroes: Query<(&Player, &Vitals)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut closed: Local<f32>,
    mut tiles: Query<(&Tile, &mut Transform, &mut Visibility)>,
) {
    let Some((_, vitals)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let way = if vitals.down > 1.9 { 1.0 } else { -1.0 };
    let before = *closed;
    *closed = (*closed + way * time.delta_secs() / 0.8).clamp(0.0, 1.0);
    if *closed == 0.0 && before == 0.0 {
        return;
    }
    let half = view_size(&projection) * 0.3;
    let size = (half.x * 2.0 / TILES.x as f32).max(half.y * 2.0 / TILES.y as f32);
    for (Tile(at), mut drawn, mut shown) in &mut tiles {
        let late = hash(at.x, at.y, 17) * 0.5;
        let grown = ((*closed - late) / 0.5).clamp(0.0, 1.0);
        let middle = (at.as_vec2() + 0.5 - TILES.as_vec2() / 2.0) * size;
        *drawn = Transform::from_translation(middle.extend(-0.3)).with_scale(Vec3::new(grown * 1.03, grown * 1.03, 0.1) * size);
        *shown = if grown > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn dress_foes(mut commands: Commands, new: Query<(Entity, &Fighter), Added<Fighter>>, shapes: Res<Shapes>, ink: Res<HudInk>) {
    for (foe, fighter) in &new {
        if fighter.side != Side::Foes {
            continue;
        }
        for (fill, mesh) in [(false, &shapes.dark), (true, &shapes.red)] {
            commands.spawn((
                FoeBar { foe, fill },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(ink.0.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
}

const ABOVE: f32 = 2.25;

fn foe_bars(
    mut commands: Commands,
    lock: Res<Lock>,
    orbit: Res<Orbit>,
    foes: Query<(&Transform, &Vitals), With<Body>>,
    mut bars: Query<(Entity, &FoeBar, &mut Transform, &mut Visibility), Without<Body>>,
) {
    let facing = Quat::from_rotation_y(orbit.yaw);
    for (entity, bar, mut drawn, mut shown) in &mut bars {
        let Ok((foe, vitals)) = foes.get(bar.foe) else {
            commands.entity(entity).despawn();
            continue;
        };
        let hurt = vitals.health < vitals.health_most && vitals.calm < 8.0;
        let visible = !vitals.is_down() && (hurt || lock.0 == Some(bar.foe));
        *shown = if visible { Visibility::Inherited } else { Visibility::Hidden };
        let left = vitals.health / vitals.health_most;
        let (wide, size) = (0.8, Vec3::new(0.86, 0.1, 0.02));
        let (shift, size) = if bar.fill {
            (Vec3::new(wide * (left - 1.0) / 2.0, 0.0, 0.03), Vec3::new(wide * left.max(0.001), 0.055, 0.03))
        } else {
            (Vec3::ZERO, size)
        };
        *drawn = Transform::from_translation(foe.translation + Vec3::Y * ABOVE + facing * shift).with_rotation(facing).with_scale(size);
    }
}

fn mark(time: Res<Time>, lock: Res<Lock>, foes: Query<&Transform, (With<Body>, Without<Mark>)>, mut mark: Single<(&mut Transform, &mut Visibility), With<Mark>>) {
    let (drawn, shown) = &mut *mark;
    let Some(foe) = lock.0.and_then(|foe| foes.get(foe).ok()) else {
        **shown = Visibility::Hidden;
        return;
    };
    let t = time.elapsed_secs();
    **shown = Visibility::Inherited;
    **drawn = Transform::from_translation(foe.translation + Vec3::Y * (ABOVE + 0.24 + (t * 3.0).sin() * 0.03))
        // A cube standing on its corner.
        .with_rotation(Quat::from_rotation_y(t * 1.5) * Quat::from_rotation_arc(Vec3::ONE.normalize(), Vec3::Y))
        .with_scale(Vec3::splat(0.11));
}
