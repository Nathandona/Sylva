//! The giant mushroom on screen: the soft caps, which give way under whoever they throw and
//! spring back, the light on its top, seen from afar, the glimmer that is that light until
//! somebody comes close, and the spores that rise inside the stem.

use crate::{
    camera::Orbit,
    effects::{Chip, Chips},
    look::Ink,
    meshing::mesh_of,
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Place, Player,
    elites::Elite,
    foe::{Brain, Foe, foe},
    places::{Dormant, Keeper, Shape},
    region::Regions,
};
use sylva_worldgen::{Assembly, Dweller, Great, GreatKind, Mat, Part, RegionId, VoxelModel, noise::hash};

/// How much larger the great glimmer is drawn than others.
const GREAT: f32 = 1.9;
/// How far over the cap the light hangs: high and over the middle from afar, so that the rim does
/// not hide it, then down to where the glimmer floats over its post as somebody comes close.
const HIGH: f32 = 15.0;
const LOW: f32 = 1.6;
/// Spores that rise inside one stem.
const SPORES: usize = 46;
/// Seconds a soft cap takes to spring back.
const SPRINGS: f32 = 0.9;
/// Its light is seen from no further than this.
const SEEN: f32 = 900.0;

#[derive(Resource)]
pub struct Shapes {
    cap: Handle<Mesh>,
    light: Handle<Mesh>,
    mote: [Handle<Mesh>; 2],
}

/// A soft cap, and how long ago it last threw somebody.
#[derive(Component)]
pub struct Cushion {
    at: Vec3,
    since: f32,
}

#[derive(Component)]
pub struct Beacon(RegionId);

fn afar(eye: Vec2, under: Vec3) -> f32 {
    ((eye.distance(under.xz()) - 14.0) / 30.0).clamp(0.0, 1.0)
}

/// A mote of the light or a spore of the stem: where it goes round, and its own number.
#[derive(Component)]
pub struct Mote {
    round: Vec3,
    spore: bool,
    which: u32,
}

/// A voxel dome on a short stalk, pink with pale spots, its top where one stands on it.
fn cap() -> Assembly {
    const VOXEL: f32 = 0.1;
    let (wide, tall) = (27, 6);
    let half = wide as f32 / 2.0;
    let model = VoxelModel::from_fn(IVec3::new(wide, tall, wide), |p| {
        let q = (Vec2::new(p.x as f32, p.z as f32) + 0.5 - half) * VOXEL;
        let (far, y) = (q.length() / 1.3, (p.y as f32 + 0.5) * VOXEL);
        // The stalk, then the gills, then the cushion, which is lower at its rim.
        if y < 0.2 {
            return (far < 0.38).then_some(Mat::Flower);
        }
        let top = 0.56 - (far * far * far) * 0.3;
        if far >= 1.0 || y > top {
            return None;
        }
        let spot = [(0.0, 0.1, 0.24), (0.62, -0.35, 0.17), (-0.55, -0.5, 0.2), (-0.72, 0.38, 0.14), (0.3, 0.7, 0.18), (0.8, 0.3, 0.1)]
            .iter()
            .any(|(x, z, r)| (q - Vec2::new(*x, *z)).length() < *r);
        Some(match () {
            _ if y < 0.3 && far < 0.82 => if (q.y.atan2(q.x) * 26.0 / TAU).rem_euclid(1.0) < 0.45 { Mat::Flower } else { Mat::Petal },
            _ if y > top - VOXEL && spot => Mat::Flower,
            _ => Mat::Petal,
        })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(half, 0.0, half), Vec3::ZERO, Quat::IDENTITY, VOXEL));
    out
}

/// A round of light with a loose skin of sparks about it.
fn light() -> Assembly {
    const VOXEL: f32 = 0.25;
    let wide = 21;
    let half = wide as f32 / 2.0;
    let model = VoxelModel::from_fn(IVec3::splat(wide), |p| {
        let far = ((p.as_vec3() + 0.5 - half) * VOXEL).length();
        let dice = hash(p.x * 7 + p.z, p.y * 13, p.z * 3 + 1);
        match () {
            _ if far < 1.25 => Some(if dice > 0.75 { Mat::Flower } else { Mat::Sprout }),
            _ if far < 1.6 => (dice > 0.62).then_some(Mat::Sprout),
            _ if far < 2.6 => (dice > 0.975).then_some(Mat::Ice),
            _ => None,
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::splat(half), Vec3::ZERO, Quat::IDENTITY, VOXEL));
    out
}

fn cube(mat: Mat, size: f32) -> Assembly {
    let model = VoxelModel::from_fn(IVec3::ONE, |_| Some(mat));
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::splat(0.5), Vec3::ZERO, Quat::IDENTITY, size));
    out
}

pub(super) fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Shapes {
        cap: meshes.add(mesh_of(&cap())),
        light: meshes.add(mesh_of(&light())),
        mote: [Mat::Sprout, Mat::Ice].map(|mat| meshes.add(mesh_of(&cube(mat, 1.0)))),
    });
}

/// The mushroom of a region, once it is known: nobody waits for it.
fn known(place: &Place, region: RegionId) -> Option<std::sync::Arc<Great>> {
    place.0.terrain.known_great(region).flatten().filter(|great| great.kind == GreatKind::Mushroom)
}

/// Hangs what each giant mushroom that is near enough to be seen has, and takes it away behind.
#[allow(clippy::too_many_arguments)]
pub(super) fn hang(
    mut commands: Commands,
    place: Res<Place>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
    camera: Single<&Transform, With<Camera3d>>,
    mut hung: Local<HashMap<RegionId, Vec<Entity>>>,
    there: Query<(), With<Beacon>>,
) {
    let eye = camera.translation.xz();
    let character = GreatKind::Mushroom.design().character;
    let terrain = place.0.terrain;
    let near: HashMap<RegionId, std::sync::Arc<Great>> = terrain
        .regions_near(eye, SEEN)
        .into_iter()
        .filter(|id| terrain.character(*id) == Some(character))
        .filter_map(|id| Some((id, known(&place, id)?)))
        .collect();
    hung.retain(|region, shown| {
        // All of them go when the world is another one.
        let keep = near.contains_key(region) && shown.first().is_some_and(|first| there.contains(*first));
        if !keep {
            shown.iter().for_each(|entity| commands.entity(*entity).try_despawn());
        }
        keep
    });
    for (region, great) in near {
        if hung.contains_key(&region) {
            continue;
        }
        let mesh = |handle: &Handle<Mesh>| (Mesh3d(handle.clone()), MeshMaterial3d(ink.0.clone()), NotShadowCaster);
        // The light and its motes are moved over their post by `shine`.
        let over = great.keep;
        let mut shown = vec![commands.spawn((Beacon(region), mesh(&shapes.light), Transform::from_translation(over), Visibility::default(), Landmark)).id()];
        for soft in &great.softs {
            // Its foot stands on the floor, half a metre under its top.
            let foot = soft.at - Vec3::Y * sylva_worldgen::mushroom::SOFT_HIGH;
            shown.push(commands.spawn((Cushion { at: foot, since: SPRINGS }, mesh(&shapes.cap), Transform::from_translation(foot), Visibility::default())).id());
        }
        for i in 0..7 {
            let mote = Mote { round: over, spore: false, which: i };
            shown.push(commands.spawn((mote, Beacon(region), mesh(&shapes.mote[(i % 2) as usize]), Transform::from_translation(over), Visibility::default(), Landmark)).id());
        }
        for i in 0..SPORES as u32 {
            let mote = Mote { round: Vec3::new(great.at.x, great.at.y, great.at.z), spore: true, which: i };
            shown.push(commands.spawn((mote, mesh(&shapes.mote[usize::from(i % 3 == 0)]), Transform::from_translation(great.at), Visibility::default())).id());
        }
        hung.insert(region, shown);
    }
}

/// The light is out while its glimmer is awake, and for good once it is beaten.
pub(super) fn shine(
    time: Res<Time>,
    regions: Res<Regions>,
    keepers: Query<(&Keeper, Has<Dormant>)>,
    place: Res<Place>,
    camera: Single<&Transform, (With<Camera3d>, Without<Beacon>, Without<Mote>)>,
    mut beacons: Query<(&Beacon, &mut Visibility, &mut Transform, Option<&Mote>)>,
    mut motes: Query<(&Mote, &mut Transform), Without<Beacon>>,
) {
    let t = time.elapsed_secs();
    for (beacon, mut shown, mut at, mote) in &mut beacons {
        let out = regions.conquered.contains(&(beacon.0.x, beacon.0.y)) || keepers.iter().any(|(keeper, asleep)| keeper.region == beacon.0 && !asleep);
        let wanted = if out { Visibility::Hidden } else { Visibility::Inherited };
        if *shown != wanted {
            *shown = wanted;
        }
        let Some(great) = known(&place, beacon.0) else { continue };
        let far_off = afar(camera.translation.xz(), great.keep);
        let middle = Vec3::new(great.at.x, great.keep.y, great.at.z);
        let over = great.keep.lerp(middle, far_off) + Vec3::Y * LOW.lerp(HIGH, far_off);
        match mote {
            Some(mote) => {
                let turn = mote.which as f32 * TAU / 7.0 + t * (0.35 + 0.05 * mote.which as f32);
                let far = 2.2 + (t * 0.7 + mote.which as f32 * 1.9).sin() * 0.6;
                at.translation = over + Vec3::new(turn.cos() * far, (t * 0.9 + mote.which as f32 * 2.3).sin() * 1.1, turn.sin() * far);
                at.scale = Vec3::splat(0.22 + 0.06 * (t * 3.0 + mote.which as f32).sin());
            }
            None => {
                at.translation = over;
                // It breathes, as a lamp would not.
                // Larger from afar, so that it is seen.
                at.scale = Vec3::splat((1.0 + 0.07 * (t * 1.4).sin() + 0.02 * (t * 5.3).sin()) * 1.0_f32.lerp(1.8, far_off));
                at.rotation = Quat::from_rotation_y(t * 0.25);
            }
        }
    }
    for (mote, mut at) in &mut motes {
        if !mote.spore {
            continue;
        }
        let dice = |salt: i32| hash(mote.which as i32, salt, 31);
        let up = (dice(1) * 22.0 + t * (0.25 + dice(2) * 0.4)) % 22.0;
        let turn = dice(3) * TAU + t * (dice(4) - 0.5) * 0.25;
        let far = 1.5 + dice(5) * 4.0;
        at.translation = mote.round + Vec3::new(turn.cos() * far, 0.3 + up, turn.sin() * far);
        // Born small and gone small.
        let grown = (up.min(22.0 - up) / 2.0).min(1.0);
        at.scale = Vec3::splat((0.04 + dice(6) * 0.05) * grown * (1.0 + 0.3 * (t * 2.0 + dice(7) * 9.0).sin()));
    }
}

/// A cap squashes under whoever it throws, then springs back.
pub(super) fn give(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    heroes: Query<&Body, With<Player>>,
    mut cushions: Query<(&mut Cushion, &mut Transform)>,
) {
    for (mut cushion, mut at) in &mut cushions {
        let thrown = heroes.iter().any(|body| {
            body.sprung && body.velocity.y > 8.0 && body.at.xz().distance(cushion.at.xz()) < 1.7 && (0.0..1.8).contains(&(body.at.y - cushion.at.y))
        });
        if thrown && cushion.since > 0.3 {
            cushion.since = 0.0;
            for i in 0..14 {
                let dice = |salt: i32| hash(i, salt, (cushion.at.y * 3.0) as i32);
                let way = Vec2::from_angle(dice(1) * TAU) * (1.0 + dice(2) * 2.0);
                commands.spawn((
                    Chip { speed: Vec3::new(way.x, 1.0 + dice(3) * 2.0, way.y), weight: 5.0, life: 0.5 + dice(4) * 0.5, size: Vec3::splat(0.06 + dice(5) * 0.06), floor: cushion.at.y, ..default() },
                    chips.of([Mat::Petal, Mat::Flower, Mat::Sprout][i as usize % 3]),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_translation(cushion.at + Vec3::new(way.x * 0.6, 0.6, way.y * 0.6)),
                    NotShadowCaster,
                ));
            }
        }
        cushion.since = (cushion.since + time.delta_secs()).min(SPRINGS);
        // Down fast, then a wobble that dies.
        let t = cushion.since / SPRINGS;
        let squash = if t < 1.0 { (1.0 - t).powi(2) * (cushion.since * 17.0).cos() * 0.55 } else { 0.0 };
        let scale = Vec3::new(1.0 + squash * 0.35, 1.0 - squash, 1.0 + squash * 0.35);
        if at.scale != scale {
            at.scale = scale;
        }
    }
}

/// While it sleeps the glimmer is only the light: its body is not shown, and awake it is larger
/// than any. Its waking bursts the light.
#[allow(clippy::too_many_arguments)]
pub(super) fn dress(
    mut commands: Commands,
    place: Res<Place>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut keepers: Query<(&Keeper, &mut Visibility, &mut Transform, Option<&Dormant>), With<Foe>>,
    mut slept: Local<HashMap<RegionId, bool>>,
) {
    for (keeper, mut shown, mut drawn, dormant) in &mut keepers {
        let Some(great) = known(&place, keeper.region) else { continue };
        let asleep = dormant.is_some_and(|dormant| dormant.0 == Shape::Light);
        let wanted = if asleep { Visibility::Hidden } else { Visibility::Inherited };
        if *shown != wanted {
            *shown = wanted;
        }
        if drawn.scale.x < GREAT {
            drawn.scale = Vec3::splat(GREAT);
        }
        if slept.insert(keeper.region, asleep) == Some(true) && !asleep {
            orbit.shake = orbit.shake.max(0.8);
            let over = great.keep + Vec3::Y * LOW;
            for i in 0..80 {
                let dice = |salt: i32| hash(i, salt, 53);
                let way = Vec3::new(dice(1) - 0.5, dice(2) - 0.4, dice(3) - 0.5).normalize_or(Vec3::Y);
                commands.spawn((
                    Chip { speed: way * (3.0 + dice(4) * 6.0), weight: 6.0, life: 0.6 + dice(5) * 0.7, size: Vec3::splat(0.1 + dice(6) * 0.18), floor: great.keep.y, ..default() },
                    chips.of([Mat::Sprout, Mat::Sprout, Mat::Ice, Mat::Flower][i as usize % 4]),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::from_translation(over + way).with_rotation(Quat::from_rotation_y(dice(7) * PI)),
                    NotShadowCaster,
                ));
            }
        }
    }
}

/// For the views of `--capture`: a hero in the air over a soft cap, and the glimmer awake.
pub(super) fn pose(
    mut commands: Commands,
    posed: Option<Res<super::Posed>>,
    place: Res<Place>,
    mut heroes: Query<&mut Body, With<Player>>,
    keepers: Query<Entity, With<Keeper>>,
    mut cushions: Query<&mut Cushion>,
    brains: Query<Entity, (With<Keeper>, With<Brain>)>,
) {
    let Some(name) = posed.map(|posed| posed.0).filter(|name| name.starts_with("mushroom-")) else {
        // A keeper posed for one view is gone from the next.
        keepers.iter().filter(|keeper| !brains.contains(*keeper)).for_each(|keeper| commands.entity(keeper).despawn());
        return;
    };
    let mine = heroes.iter().next().and_then(|body| {
        place.0.sites().filter_map(|site| Some((site.id, site.great.clone().filter(|great| great.kind == GreatKind::Mushroom)?))).min_by(|a, b| a.1.at.distance(body.at).total_cmp(&b.1.at.distance(body.at)))
    });
    let Some((region, great)) = mine else { return };
    // Just over a cap, or half way up to the next floor, seen from below.
    let thrown = match name {
        "mushroom-soft" => Some((great.softs[1], 1.5)),
        "mushroom-inside" => Some((great.softs[0], 4.5)),
        _ => None,
    };
    if let Some((soft, over)) = thrown {
        for mut body in &mut heroes {
            let at = soft.at + Vec3::Y * over;
            (body.at, body.before, body.velocity, body.grounded, body.sprung) = (at, at, Vec3::Y * 10.0, false, true);
        }
        for mut cushion in &mut cushions {
            if cushion.at.distance(soft.at) < 1.0 {
                cushion.since = 0.04;
            }
        }
    }
    if name == "mushroom-keeper" && keepers.is_empty() {
        let kind = Dweller::Glimmer;
        let mut new = commands.spawn(foe(kind, great.keep, 1));
        new.remove::<Brain>().insert((Keeper { region }, Body { yaw: 0.0, ..Body::new(great.keep) }));
        if let Some(rule) = Elite::of(kind) {
            new.insert(rule);
        }
    }
}
