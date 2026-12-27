//! Health, stamina and what hangs over an enemy. All of it is carved like the hero's staff,
//! from voxels, in front of the camera or above a head.

use crate::{
    camera::{Lock, Orbit},
    look::HudInk,
    meshing::mesh_of,
    seeds::seed_shape,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{
    Body, Player, SimSystems,
    arms::{Arms, SLOTS_LIMIT, Seed, Seeds},
    fight::{Fighter, Side, Vitals},
    foe::Foe,
    loot::HEALTH_LIMIT,
    risk::Flasks,
};
use sylva_worldgen::{Assembly, Dweller, Mat, Part, VoxelModel, noise::hash};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, (dress_foes, own_bars, lengthen, fall).after(SimSystems))
            // After the camera has moved.
            .add_systems(PostUpdate, (foe_bars, mark).before(TransformSystems::Propagate));
    }
}

const PIPS: i32 = 10;
/// What one berry of the health bar holds. More health makes the staff longer.
pub(crate) const BERRY: f32 = 10.0;
/// Distance from the camera, and width of one voxel there.
const AWAY: f32 = 0.5;
pub(crate) const VOXEL: f32 = 0.0021;
/// Pips and their bars, in voxels: width of a pip with its gap, height, left end, bottom.
pub(crate) const HEALTH: [i32; 4] = [8, 7, 19, 9];
const STAMINA: [i32; 4] = [6, 3, 19, 3];
/// The view's corner shows things from the side, so what hangs there is nearly flat.
const FLAT: f32 = 0.4;
/// Voxels of a foe's bar are larger, as it is far.
const FOE_VOXEL: f32 = 0.026;
const FOE_WIDTH: i32 = 30;

#[derive(Resource)]
struct Shapes {
    frame: Handle<Mesh>,
    fill: Handle<Mesh>,
    lost: Handle<Mesh>,
}

#[derive(Component, Default)]
pub(crate) struct Bars {
    /// 0 out of the view, 1 in place.
    shown: f32,
    /// What the bars show, which follows the real values.
    health: f32,
    stamina: f32,
    jolt: f32,
    /// Seeds shown, and seconds left to show that they changed.
    seeds: Seeds,
    changed: f32,
}

/// A seed in its socket, or waiting beside them.
#[derive(Component)]
struct Planted(Seed);

/// A hollow for a seed, by its place in the row.
#[derive(Component)]
struct Socket(usize);

/// The laid-down staff, and how many berries it has room for.
#[derive(Component)]
struct Carved(i32);

#[derive(Component)]
struct Pip {
    index: i32,
    stamina: bool,
}

/// The seed in the crook: it beats like a heart.
#[derive(Component)]
struct Heart;

/// A lost pip on its way out of the view.
#[derive(Component)]
struct Lost {
    speed: Vec3,
    spin: f32,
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

/// The staff laid down: its crook on the left, two hollows for the pips, and a last twig.
fn frame(berries: i32) -> Mesh {
    let centre = Vec2::new(10.0, 11.0);
    let [step, high, left, low] = HEALTH;
    let [small, thin, start, bottom] = STAMINA;
    let (end, short_end) = (left + berries * step, start + PIPS * small);
    carved([42 + berries * HEALTH[0], 26, 7], [0.0; 3], VOXEL, move |p| {
        let at = Vec2::new(p.x as f32, p.y as f32);
        let wood = |salt: i32| match hash(p.x / 5, p.y, salt) {
            v if v > 0.72 => Mat::Earth,
            v if v < 0.12 => Mat::BarkDark,
            _ => Mat::Path,
        };
        // The crook, open at the top right like the real one.
        let from = at - centre;
        let around = from.y.atan2(from.x);
        let open = (0.35..1.15).contains(&around);
        let thick = 1.9 + (around * 3.0).sin() * 0.35;
        if !open && (from.length() - 7.6).hypot((p.z as f32 - 3.0) * 0.8) < thick {
            return Some(if hash(p.x / 2, p.y / 2, 3) > 0.7 { Mat::Bark } else { Mat::Ochre });
        }
        let hollow = |x0: i32, x1: i32, y0: i32, y1: i32| {
            // Rim one voxel thick, which wanders a little like whittled wood.
            let rough = (hash(p.x / 7, y0, 9) > 0.6) as i32;
            let inside = (x0..x1).contains(&p.x) && (y0..y1).contains(&p.y);
            let rim = (x0 - 1..x1 + 1).contains(&p.x) && (y0 - 1..y1 + 1 + rough).contains(&p.y);
            match () {
                _ if inside => (p.z == 0).then_some(Mat::Ink),
                _ if rim && p.z < 3 => Some(wood(y0)),
                _ => None,
            }
        };
        if p.x >= 17 {
            let found = hollow(left, end - 1, low, low + high).or_else(|| hollow(start, short_end - 1, bottom, bottom + thin));
            if found.is_some() {
                return found;
            }
        }
        // The tip goes on past the bar, forks, and bears two leaves.
        let x = p.x - end;
        if (0..18).contains(&x) && (1..4).contains(&p.z) {
            let middle = low as f32 + 3.0;
            let q = Vec2::new(x as f32, p.y as f32 - middle);
            if x < 9 && q.y.abs() < 2.2 - x as f32 * 0.17 {
                return Some(wood(5));
            }
            // Each leaf: where it starts, which way it points, how long and wide it is.
            for (from, way, long, wide, mat) in [
                (Vec2::new(5.0, 1.0), Vec2::new(0.75, 0.66), 11.0, 2.7, Mat::LeafMid),
                (Vec2::new(3.0, -1.0), Vec2::new(0.86, -0.5), 8.0, 2.2, Mat::LeafLight),
            ] {
                let (along, across) = ((q - from).dot(way) / long, (q - from).perp_dot(way).abs());
                if (0.0..1.0).contains(&along) && across < wide * (along * std::f32::consts::PI).sin().max(0.2) && p.z == 2 {
                    return Some(mat);
                }
            }
        }
        None
    })
}

fn pip(stamina: bool) -> Mesh {
    let [step, high, ..] = if stamina { STAMINA } else { HEALTH };
    let wide = step - 1;
    let deep = if stamina { 2 } else { 4 };
    carved([wide, high, deep], [0.0, 0.0, 0.0], VOXEL, move |p| {
        if stamina {
            return Some(if p.x == wide - 1 { Mat::LeafMid } else { Mat::Bamboo });
        }
        let corner = (p.x == 0 || p.x == wide - 1) && (p.y == 0 || p.y == high - 1);
        if corner {
            return None;
        }
        // A berry: shaded below, one glint above.
        Some(match () {
            _ if p.y >= high - 2 && p.x == 1 && p.z == deep - 1 => Mat::Flower,
            _ if p.y < 2 => Mat::CinnabarDark,
            _ => Mat::Cinnabar,
        })
    })
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, ink: Res<HudInk>, mut meshes: ResMut<Assets<Mesh>>) {
    let drawn = |mesh: Handle<Mesh>| (Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::default(), NotShadowCaster);
    let seed = meshes.add(carved([7, 7, 7], [3.5; 3], VOXEL, |p| {
        ((p - 3).as_vec3().length() < 3.4).then_some(Mat::Glow)
    }));
    let pips = [false, true].map(|stamina| meshes.add(pip(stamina)));
    let whole = meshes.add(frame(PIPS));
    // Knots in the wood, as many as the weapon holds seeds.
    let socket = meshes.add(carved([19, 19, 3], [9.5, 9.5, 0.0], VOXEL, |p| {
        let r = Vec2::new(p.x as f32 - 9.0, p.y as f32 - 9.0).length();
        match () {
            _ if r < 7.4 => (p.z == 0).then_some(Mat::Ink),
            _ if r < 9.4 => Some(if hash(p.x / 2, p.y / 2, 11) > 0.6 { Mat::Earth } else { Mat::Path }),
            _ => None,
        }
    }));
    let sockets = Seed::ALL.map(|kind| meshes.add(mesh_of(&seed_shape(kind, VOXEL * 0.64))));
    commands.entity(*camera).with_children(|camera| {
        camera.spawn((Bars::default(), Transform::default(), Visibility::default())).with_children(|bars| {
            bars.spawn((Carved(PIPS), drawn(whole)));
            bars.spawn((Heart, drawn(seed)));
            for i in 0..SLOTS_LIMIT {
                bars.spawn((Socket(i), drawn(socket.clone()))).insert(Transform::from_translation(row(i as f32)).with_scale(Vec3::ZERO));
            }
            for (kind, mesh) in Seed::ALL.into_iter().zip(sockets) {
                bars.spawn((Planted(kind), drawn(mesh))).insert(Transform::from_translation(row(0.0)).with_scale(Vec3::ZERO));
            }
            for (stamina, count) in [(false, (HEALTH_LIMIT / BERRY) as i32), (true, PIPS)] {
                for index in 0..count {
                    bars.spawn((Pip { index, stamina }, drawn(pips[stamina as usize].clone())));
                }
            }
        });
    });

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

/// A place in the row of sockets.
fn row(i: f32) -> Vec3 {
    Vec3::new(31.0 + i * 21.0, 31.0, 0.0) * VOXEL
}

/// Half of the view's width and height, one metre away.
pub fn view_size(projection: &Projection) -> Vec2 {
    let Projection::Perspective(view) = projection else { return Vec2::ONE };
    let high = (view.fov / 2.0).tan();
    Vec2::new(high * view.aspect_ratio, high)
}

fn own_bars(
    mut commands: Commands,
    time: Res<Time>,
    lock: Res<Lock>,
    heroes: Query<(&Player, &Vitals, &Arms, &Flasks)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut bars: Single<(Entity, &mut Bars, &mut Transform)>,
    mut pips: Query<(&Pip, &mut Transform, &Mesh3d, &MeshMaterial3d<crate::look::HudMaterial>), Without<Bars>>,
    mut seed: Single<&mut Transform, (With<Heart>, Without<Bars>, Without<Pip>)>,
    mut planted: Query<(&Planted, &mut Transform), (Without<Heart>, Without<Bars>, Without<Pip>)>,
    mut sockets: Query<(&Socket, &mut Transform), (Without<Planted>, Without<Heart>, Without<Bars>, Without<Pip>)>,
    mut beat: Local<f32>,
) {
    let Some((_, vitals, arms, flasks)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    let (group, bars, place) = &mut *bars;
    bars.changed -= dt;
    if bars.seeds != arms.seeds {
        bars.seeds = arms.seeds;
        bars.changed = 2.5;
    }
    for (Planted(kind), mut drawn) in &mut planted {
        // One that waits outside the weapon is small, and stands after the sockets.
        let within = arms.planted().position(|seed| seed == *kind);
        let waits = || Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed) && !arms.seeds.has(*seed));
        let wanted = if within.is_some() { 1.0 } else if arms.found.has(*kind) { 0.5 } else { 0.0 };
        let place = within.map(|i| i as f32).or_else(|| Some(arms.gear.slots as f32 - 0.1 + waits().position(|seed| seed == *kind)? as f32 * 0.6));
        if let Some(place) = place {
            let at = row(place) + Vec3::Z * 6.0 * VOXEL;
            drawn.translation = if drawn.scale.x < 0.01 { at } else { drawn.translation.lerp(at, ease(14.0)) };
        }
        let size = drawn.scale.x + (wanted - drawn.scale.x) * ease(14.0);
        drawn.scale = Vec3::splat(size.max(0.001));
        drawn.rotation = Quat::from_euler(EulerRot::XYZ, 0.25, (time.elapsed_secs() * 1.3).sin() * 0.6, 0.0);
    }
    for (Socket(i), mut drawn) in &mut sockets {
        let wanted = (*i < arms.gear.slots) as i32 as f32;
        drawn.scale = Vec3::splat((drawn.scale.x + (wanted - drawn.scale.x) * ease(14.0)).max(0.001));
    }
    // Out of the way when there is nothing to tell.
    let full = vitals.health >= vitals.health_most && vitals.stamina >= vitals.stamina_most && flasks.used == 0;
    let needed = lock.0.is_some() || vitals.calm < 4.0 || !full || vitals.arriving > 0.0 || bars.changed > 0.0;
    bars.shown += (needed as i32 as f32 - bars.shown) * ease(if needed { 9.0 } else { 3.0 });

    let health = vitals.health / BERRY;
    let stamina = vitals.stamina / vitals.stamina_most * PIPS as f32;
    let before = bars.health;
    // Losses show at once, gains flow in.
    bars.health = if health < before { health } else { before + (health - before) * ease(5.0) };
    bars.stamina += (stamina - bars.stamina) * ease(16.0);
    if health < before - 0.2 {
        bars.jolt = 1.0;
    }
    bars.jolt *= 1.0 - ease(6.0);

    // Far enough for the sockets, which stand above the bars, to leave the view too.
    let hidden = (1.0 - bars.shown) * 0.16;
    let corner = -view_size(&projection) * AWAY;
    let t = time.elapsed_secs();
    let jolt = Vec2::new((t * 61.0).sin(), (t * 53.0).cos()) * bars.jolt * 0.005;
    place.translation = Vec3::new(corner.x + 0.03 + jolt.x, corner.y + 0.026 + jolt.y - hidden, -AWAY);

    place.scale.z = FLAT;

    // The seed beats faster as health runs out.
    let weak = 1.0 - (vitals.health / vitals.health_most).clamp(0.0, 1.0);
    *beat = (*beat + dt * (0.7 + weak * 1.6)).fract();
    let thump = (-*beat * 7.0).exp() + (-(*beat - 0.22).rem_euclid(1.0) * 9.0).exp() * 0.6;
    let alive = if vitals.is_down() { 0.0 } else { 1.0 };
    let size = alive * (0.8 + 0.3 * (1.0 - weak) + thump * (0.06 + weak * 0.3));
    let shrunk = seed.scale.x + (size - seed.scale.x) * ease(20.0);
    **seed = Transform::from_translation(Vec3::new(10.5, 11.5, 3.5) * VOXEL)
        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.3, t * 0.4, 0.2))
        .with_scale(Vec3::splat(shrunk.max(0.001)));

    for (pip, mut drawn, mesh, ink) in &mut pips {
        let ([step, _, left, low], value) = if pip.stamina { (STAMINA, bars.stamina) } else { (HEALTH, bars.health) };
        let part = |value: f32| (value - pip.index as f32).clamp(0.0, 1.0);
        // It empties from its right side.
        let at = Vec3::new((left + pip.index * step) as f32, low as f32, 1.0) * VOXEL;
        *drawn = Transform::from_translation(at).with_scale(if part(value) > 0.03 { Vec3::new(part(value), 1.0, 1.0) } else { Vec3::ZERO });
        if !pip.stamina && part(before) > 0.3 && part(value) < 0.05 && health < before - 0.2 {
            let dice = |salt: i32| hash(pip.index, (t * 60.0) as i32, salt) - 0.5;
            commands.spawn((
                Lost { speed: Vec3::new(dice(1) * 0.16, 0.13 + dice(2) * 0.08, 0.03), spin: dice(3) * 22.0 },
                mesh.clone(),
                ink.clone(),
                Transform::from_translation(at + Vec3::Z * 4.0 * VOXEL),
                NotShadowCaster,
                ChildOf(*group),
            ));
        }
    }
}

fn lengthen(heroes: Query<(&Player, &Vitals)>, mut staff: Single<(&mut Carved, &mut Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some((_, vitals)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let berries = (vitals.health_most / BERRY).ceil() as i32;
    let (carved, mesh) = &mut *staff;
    if carved.0 != berries {
        carved.0 = berries;
        mesh.0 = meshes.add(frame(berries));
    }
}

fn fall(mut commands: Commands, time: Res<Time>, mut lost: Query<(Entity, &mut Lost, &mut Transform)>) {
    let dt = time.delta_secs();
    for (entity, mut pip, mut drawn) in &mut lost {
        pip.speed.y -= 0.75 * dt;
        drawn.translation += pip.speed * dt;
        drawn.rotate_z(pip.spin * dt);
        if drawn.translation.y < -0.12 {
            commands.entity(entity).despawn();
        }
    }
}

fn dress_foes(mut commands: Commands, new: Query<(Entity, &Fighter), Added<Fighter>>, shapes: Res<Shapes>, ink: Res<HudInk>) {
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

/// Height of an enemy's bar above its feet, and how much larger it is.
fn above(kind: Dweller) -> (f32, f32) {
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
    }
}

fn foe_bars(
    mut commands: Commands,
    time: Res<Time>,
    lock: Res<Lock>,
    orbit: Res<Orbit>,
    foes: Query<(&Transform, &Vitals, &Foe), With<Body>>,
    mut bars: Query<(Entity, &mut FoeBar, &mut Transform, &mut Visibility), Without<Body>>,
) {
    let facing = Quat::from_rotation_y(orbit.yaw);
    for (entity, mut bar, mut drawn, mut shown) in &mut bars {
        let Ok((foe, vitals, kind)) = foes.get(bar.foe) else {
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
        let (high, large) = above(kind.0);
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
    foes: Query<(&Transform, &Foe), (With<Body>, Without<Mark>)>,
    mut mark: Single<(&mut Transform, &mut Visibility), With<Mark>>,
) {
    let (drawn, shown) = &mut *mark;
    let Some((foe, kind)) = lock.0.and_then(|foe| foes.get(foe).ok()) else {
        **shown = Visibility::Hidden;
        return;
    };
    let t = time.elapsed_secs();
    let (high, large) = above(kind.0);
    **shown = Visibility::Inherited;
    **drawn = Transform::from_translation(foe.translation + Vec3::Y * (high + 0.14 * large + (t * 3.5).sin() * 0.03))
        .with_rotation(Quat::from_rotation_y(t * 1.5))
        .with_scale(Vec3::splat(large.sqrt()));
}
