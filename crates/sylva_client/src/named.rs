//! What the named items of the great places look like where they act: the second strike of Late
//! Sting, the shell of the eggshell cloak, the Wandering Light, the ring of Ram's Fall, the lily
//! pads and what the lamp hat shows. The rules are in `named.rs` of the simulation, which tells
//! what happened (`Chimed`), so that a guest sees the same.

use crate::{
    camera::AWAY,
    capture::{Capture, View},
    menu::Menu,
    effects::{Chips, ring, spark, streak},
    look::Ink,
    magic::Shines,
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Intent, Place, Player, SimSystems,
    arms::{Arms, Gear, Knack, Rank, SLOTS_LIMIT, Weapon},
    fight::Vitals,
    hours::Clock,
    loot::Chest,
    movement::on_water,
    named::{self, Chime, Chimed},
    wear::{Piece, Wear},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash, terrain::WATER_LEVEL};

pub struct NamedPlugin;

impl Plugin for NamedPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, shapes)
            .add_systems(Update, (chimes, domes, orbs, pads, lamps).after(SimSystems))
            .add_systems(PostUpdate, shown.after(crate::camera::follow).before(TransformSystems::Propagate));
    }
}

/// Seconds a lily pad stays behind a step, and how far apart they open.
const PAD_LASTS: f32 = 1.1;
const PAD_APART: f32 = 0.5;

#[derive(Resource)]
struct Shapes {
    pad: Handle<Mesh>,
    orb: Handle<Mesh>,
    mark: Handle<Mesh>,
    hidden: Handle<Mesh>,
    /// The pieces of the eggshell, each with the way it lies from the middle.
    plates: Vec<(Vec3, Handle<Mesh>)>,
}

/// The shell around a hero, and how long it still shows.
#[derive(Component)]
struct Dome {
    around: Entity,
    left: f32,
}

/// One piece of it.
#[derive(Component)]
struct Plate(Vec3);

/// Half the width and half the height of the egg, and the size of its voxels.
const EGG: Vec2 = Vec2::new(0.95, 1.2);
const EGG_VOXEL: f32 = 0.065;
/// Seconds in which the pieces close round the hero, and in which they fly off at the end.
const SHUTS: f32 = 0.18;
const BREAKS: f32 = 0.22;

/// The shell, broken into pieces with cracks between them: the way each lies and its voxels. Every
/// voxel of the skin of the egg goes to the closest of thirteen points spread over it, and is left
/// out where two are about as close.
fn eggshell() -> Vec<(Vec3, VoxelModel)> {
    let seeds: Vec<Vec3> = (0..13)
        .map(|i| {
            let high = 1.0 - (i as f32 + 0.5) / 13.0 * 2.0;
            let turn = i as f32 * 2.4;
            let wide = (1.0 - high * high).sqrt();
            Vec3::new(turn.cos() * wide, high, turn.sin() * wide)
        })
        .collect();
    let size = IVec3::new((EGG.x * 2.0 / EGG_VOXEL) as i32 + 2, (EGG.y * 2.0 / EGG_VOXEL) as i32 + 2, (EGG.x * 2.0 / EGG_VOXEL) as i32 + 2);
    // Where a voxel lies on the unit ball, if it is of the skin.
    let on_skin = move |p: IVec3| {
        let at = (p.as_vec3() + Vec3::splat(0.5) - size.as_vec3() / 2.0) * EGG_VOXEL;
        // Narrower at the top than at the foot.
        let wide = EGG.x * (1.0 - 0.14 * (at.y / EGG.y).clamp(-1.0, 1.0));
        let q = at / Vec3::new(wide, EGG.y, wide);
        ((q.length() - 1.0).abs() < EGG_VOXEL * 0.75).then(|| q.normalize())
    };
    seeds
        .iter()
        .enumerate()
        .map(|(plate, way)| {
            let model = VoxelModel::from_fn(size, |p| {
                let way = on_skin(p)?;
                // Jagged, as a shell breaks.
                let jag = |i: usize| hash(p.x / 2 + i as i32 * 31, p.y / 2, p.z / 2) * 0.09;
                let mut near: Vec<(f32, usize)> = seeds.iter().enumerate().map(|(i, seed)| (way.distance(*seed) + jag(i), i)).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                (near[0].1 == plate && near[1].0 - near[0].0 > 0.16).then(|| if hash(p.x, p.y, p.z + 91) > 0.93 { Mat::Path } else { Mat::Flower })
            });
            (*way, model)
        })
        .collect()
}

/// A Wandering Light where its owner stood.
#[derive(Component)]
struct Orb(f32);

#[derive(Component)]
struct Pad(f32);

/// The light a lamp hat throws, carried over its wearer.
#[derive(Component)]
struct Carried(Entity);

/// A sign over something hidden, seen through walls.
#[derive(Component)]
pub struct Shown;

fn shape(model: VoxelModel, voxel: f32) -> Mesh {
    let mut out = Assembly::default();
    let middle = model.size.as_vec3() / 2.0;
    out.push(Part::new(model, middle, Vec3::ZERO, Quat::IDENTITY, voxel));
    mesh_of(&out)
}

fn shapes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    // Round, with the notch a lily pad has, and a small flower beside some edge.
    let pad = VoxelModel::from_fn(IVec3::new(15, 2, 15), |p| {
        let at = Vec2::new(p.x as f32 - 7.0, p.z as f32 - 7.0);
        let notch = at.y < 0.0 && at.x.abs() < -at.y * 0.35;
        if p.y == 1 {
            return (at.distance(Vec2::new(4.0, 3.0)) < 1.6).then_some(Mat::Petal);
        }
        (at.length() < 7.4 && !notch).then_some(if at.length() > 6.0 { Mat::LeafDark } else if at.x.abs() < 0.6 { Mat::LeafLight } else { Mat::LeafMid })
    });
    let orb = VoxelModel::from_fn(IVec3::splat(7), |p| {
        let far = (p.as_vec3() - Vec3::splat(3.0)).length();
        (far < 3.2).then_some(if far < 2.2 { Mat::Glow } else { Mat::Flower })
    });
    // A hollow diamond for a chest, and a doorway for a way.
    let mark = VoxelModel::from_fn(IVec3::new(9, 9, 1), |p| {
        let sum = (p.x - 4).abs() + (p.y - 4).abs();
        ((3..=4).contains(&sum) || sum == 0).then_some(Mat::Glow)
    });
    let hidden = VoxelModel::from_fn(IVec3::new(7, 9, 1), |p| {
        let side = (p.x - 3).abs();
        let arch = if p.y > 5 { (Vec2::new(side as f32, p.y as f32 - 5.0).length() - 2.8).abs() < 0.8 } else { side >= 2 };
        arch.then_some(Mat::Ice)
    });
    commands.insert_resource(Shapes {
        pad: meshes.add(shape(pad, 0.05)),
        orb: meshes.add(shape(orb, 0.045)),
        mark: meshes.add(shape(mark, 1.0 / 9.0)),
        hidden: meshes.add(shape(hidden, 1.0 / 9.0)),
        plates: eggshell().into_iter().map(|(way, model)| (way, meshes.add(shape(model, EGG_VOXEL)))).collect(),
    });
}

/// Turns what the simulation says into something to see. A chime comes once, on the host and on a
/// guest alike.
fn chimes(mut commands: Commands, news: Query<&Chimed, Added<Chimed>>, shapes: Res<Shapes>, chips: Res<Chips>, ink: Res<Ink>) {
    for news in &news {
        let (at, to) = (news.at, news.to);
        match news.chime {
            // A thin thread along where the blow went, for as long as it waits.
            Chime::Waits => {
                for i in 0..3 {
                    let lift = Vec3::Y * (i as f32 * 0.35 - 0.35);
                    streak(&mut commands, &chips, &ink, Mat::Ochre, at + lift, to + lift, 0.015, named::STINGS_AFTER);
                }
            }
            Chime::Stings => {
                for i in 0..3 {
                    let lift = Vec3::Y * (i as f32 * 0.35 - 0.35);
                    streak(&mut commands, &chips, &ink, if i == 1 { Mat::Flame } else { Mat::Ochre }, at + lift, to + lift, 0.09, 0.2);
                }
                ring(&mut commands, &chips, &ink, &[Mat::Ochre, Mat::Flame, Mat::Ink], to, Vec3::Y, 14, 6.0, 0.4, 0.3);
            }
            Chime::Shell => {
                commands.spawn((Dome { around: news.by, left: named::SHELL_LASTS }, Shines(2.6), Transform::from_translation(at + Vec3::Y * 0.95), Visibility::default())).with_children(|egg| {
                    for (way, plate) in &shapes.plates {
                        egg.spawn((Plate(*way), Mesh3d(plate.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_translation(*way * 0.7), NotShadowCaster));
                    }
                });
                ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::ClothLight], at + Vec3::Y * 0.9, Vec3::Y, 20, 4.0, 0.3, 0.35);
            }
            Chime::Lit => {
                commands.spawn((Orb(named::LIGHT_LASTS), Shines(3.0), Mesh3d(shapes.orb.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_translation(at + Vec3::Y * 0.9), NotShadowCaster));
            }
            Chime::Burst => {
                for axis in [Vec3::Y, Vec3::X, Vec3::Z] {
                    ring(&mut commands, &chips, &ink, &[Mat::Glow, Mat::Flower], at + Vec3::Y * 0.9, axis, 18, 8.0, 0.45, 0.35);
                }
            }
            // Dust in a ring as wide as the blow reaches, thicker from higher up.
            Chime::Lands(share) => {
                let count = 16 + (share * 32.0) as usize;
                for i in 0..count {
                    let out = Vec2::from_angle(i as f32 * TAU / count as f32);
                    let way = Vec3::new(out.x, 0.0, out.y);
                    let speed = way * named::FALL_REACH * 3.0 + Vec3::Y * (1.0 + share * 3.0);
                    let mat = [Mat::Path, Mat::Earth, Mat::Rock][i % 3];
                    spark(&mut commands, &chips, &ink, mat, at + way * 0.5 + Vec3::Y * 0.2, speed, 9.0, 0.35, 0.06 + share * 0.07);
                    streak(&mut commands, &chips, &ink, Mat::Path, at + way * (named::FALL_REACH - 0.6) + Vec3::Y * 0.1, at + way * named::FALL_REACH + Vec3::Y * 0.1, 0.05 + share * 0.06, 0.3);
                }
            }
        }
    }
}

/// The egg of shell round a hero for as long as nothing hurts them: its pieces close, turn slowly
/// with them, and fly apart at the end.
fn domes(
    mut commands: Commands,
    time: Res<Time>,
    mut domes: Query<(Entity, &mut Dome, &mut Transform, &Children), Without<Plate>>,
    mut plates: Query<(&Plate, &mut Transform)>,
    heroes: Query<&Body>,
    chips: Res<Chips>,
    ink: Res<Ink>,
) {
    let (now, delta) = (time.elapsed_secs(), time.delta_secs());
    for (entity, mut dome, mut place, pieces) in &mut domes {
        let whole = dome.left > 0.0;
        dome.left -= delta;
        let Ok(body) = heroes.get(dome.around) else {
            commands.entity(entity).despawn();
            continue;
        };
        if whole && dome.left <= 0.0 {
            for i in 0..24 {
                let way = Vec3::new(hash(i, 1, 7) - 0.5, hash(i, 2, 7) - 0.3, hash(i, 3, 7) - 0.5).normalize_or(Vec3::Y);
                spark(&mut commands, &chips, &ink, Mat::Flower, place.translation + way, way * 3.0, 9.0, 0.5, 0.09);
            }
        }
        if dome.left <= -BREAKS {
            commands.entity(entity).despawn();
            continue;
        }
        place.translation = body.at + Vec3::Y * 0.95;
        place.rotation = Quat::from_rotation_y(now * 0.5);
        let age = named::SHELL_LASTS - dome.left;
        let apart = (1.0 - age / SHUTS).max(0.0) * 0.7 + (-dome.left).max(0.0) * 6.0;
        for piece in pieces {
            if let Ok((plate, mut at)) = plates.get_mut(*piece) {
                at.translation = plate.0 * apart;
            }
        }
    }
}

fn orbs(mut commands: Commands, time: Res<Time>, mut orbs: Query<(Entity, &mut Orb, &mut Transform)>, chips: Res<Chips>, ink: Res<Ink>) {
    let (now, delta) = (time.elapsed_secs(), time.delta_secs());
    for (entity, mut orb, mut place) in &mut orbs {
        orb.0 -= delta;
        if orb.0 <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        place.translation.y += (now * 5.0).sin() * delta * 0.4;
        // Faster and larger as it comes to burst.
        let close = 1.0 - orb.0 / named::LIGHT_LASTS;
        place.scale = Vec3::splat(1.0 + close * 0.6 + (now * (8.0 + close * 20.0)).sin() * 0.12);
        place.rotation = Quat::from_rotation_y(now * 3.0);
        let turn = now * 7.0;
        let from = place.translation + Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.45;
        spark(&mut commands, &chips, &ink, Mat::Flower, from, Vec3::Y * 0.5, 0.0, 0.25, 0.04);
    }
}

/// A pad under each step on water, for every hero who wears the boots.
fn pads(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<(Entity, &Body), With<Player>>,
    mut open: Query<(Entity, &mut Pad, &mut Transform)>,
    mut last: Local<bevy::platform::collections::HashMap<Entity, Vec3>>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
) {
    for (entity, mut pad, mut at) in &mut open {
        pad.0 -= time.delta_secs();
        if pad.0 <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Opens at once, and closes as it goes under.
        let age = PAD_LASTS - pad.0;
        at.scale = Vec3::splat((age * 8.0).min(1.0) * (pad.0 * 2.5).min(1.0));
    }
    for (hero, body) in &heroes {
        let water = body.lily && body.at.y < WATER_LEVEL + 0.15 && body.at.y > WATER_LEVEL - 0.3 && on_water(&place.0, body.at.xz());
        if !water || last.get(&hero).is_some_and(|at| at.distance(body.at) < PAD_APART) {
            continue;
        }
        last.insert(hero, body.at);
        let turn = Quat::from_rotation_y(hash((body.at.x * 7.0) as i32, (body.at.z * 7.0) as i32, 5) * TAU);
        let under = Vec3::new(body.at.x, WATER_LEVEL + 0.01, body.at.z);
        commands.spawn((Pad(PAD_LASTS), Mesh3d(shapes.pad.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_translation(under).with_rotation(turn).with_scale(Vec3::ZERO), NotShadowCaster));
    }
}

/// How far the lamp hat lights in daylight and in the dead of night, in metres, and how high it
/// hangs. In the dark that is a warm pool a few metres wide on the ground.
const LAMP_REACH: (f32, f32) = (3.2, 7.5);
const LAMP_HIGH: f32 = 1.5;

/// The light round whoever wears a lamp hat. It is one of the lights of magic (`flashes` in
/// `look.rs`), which may move every frame: the lamps of the land may not.
fn lamps(mut commands: Commands, clock: Res<Clock>, heroes: Query<(Entity, &Body, &Arms), With<Player>>, mut carried: Query<(Entity, &Carried, &mut Shines, &mut Transform)>) {
    // `dark` is 2 at night.
    // Past sundown it is also marked to shine twice as strong (`magic` in `ink.wesl`).
    let reach = LAMP_REACH.0.lerp(LAMP_REACH.1, clock.dark() / 2.0) + if clock.dark() > 1.0 { 32.0 } else { 0.0 };
    for (entity, carried, mut shines, mut at) in &mut carried {
        match heroes.get(carried.0) {
            Ok((_, body, arms)) if arms.outfit.wears(Wear::LampHat) => (shines.0, at.translation) = (reach, body.at + Vec3::Y * LAMP_HIGH),
            _ => commands.entity(entity).despawn(),
        }
    }
    for (hero, body, arms) in &heroes {
        if arms.outfit.wears(Wear::LampHat) && !carried.iter().any(|(_, carried, ..)| carried.0 == hero) {
            commands.spawn((Carried(hero), Shines(reach), Transform::from_translation(body.at + Vec3::Y * LAMP_HIGH)));
        }
    }
}

/// How far from the eye the signs hang: nearer than any wall, so that none hides them.
const NEAR: f32 = 0.6;

/// What the lamp shows, to its wearer alone: unopened chests and the hidden ways of great places.
fn shown(
    mut commands: Commands,
    me: Res<crate::Me>,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<(&Player, &Body, &Arms)>,
    chests: Query<&Chest>,
    camera: Single<&Transform, (With<Camera3d>, Without<Shown>)>,
    mut signs: Query<(Entity, &mut Transform, &mut Mesh3d), With<Shown>>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
) {
    let mine = heroes.iter().find(|(player, ..)| **player == me.0);
    let mut found: Vec<(Vec3, &Handle<Mesh>)> = Vec::new();
    if let Some((_, body, arms)) = mine
        && arms.outfit.wears(Wear::LampHat)
    {
        let near = |at: Vec3| at.distance(body.at) < named::LAMP_SHOWS;
        found.extend(chests.iter().filter(|chest| !chest.open && near(chest.at)).map(|chest| (chest.at + Vec3::Y * 0.7, &shapes.mark)));
        let ways = place.0.sites().filter_map(|site| site.great.as_deref()).filter_map(|great| great.hidden.get(1));
        found.extend(ways.filter(|at| near(**at)).map(|at| (*at + Vec3::Y * 1.2, &shapes.hidden)));
    }
    let eye = camera.translation;
    let pulse = 1.0 + (time.elapsed_secs() * 4.0).sin() * 0.12;
    // The same size on the screen however far: a sign, and not a thing that lies there.
    let stands = |to: Vec3| {
        let way = (to - eye).normalize_or(Vec3::NEG_Z);
        Transform::from_translation(eye + way * NEAR).with_rotation(camera.rotation).with_scale(Vec3::splat(NEAR * 0.028 * pulse))
    };
    let mut found = found.into_iter();
    for (entity, mut at, mut mesh) in &mut signs {
        match found.next() {
            Some((to, shape)) => {
                *at = stands(to);
                if mesh.0 != *shape {
                    mesh.0 = shape.clone();
                }
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (to, shape) in found {
        commands.spawn((Shown, Mesh3d(shape.clone()), MeshMaterial3d(ink.0.clone()), stands(to), NotShadowCaster));
    }
}

/// The views of `--capture`: the board that shows them all, each one worn, then each where it acts.
pub const VIEWS: &[View] = &[
    View { name: "named-board", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "named-worn", at: Vec2::new(0.0, 1.0), yaw: 0.35, pitch: -0.14, distance: 3.8, walk: Vec2::ZERO },
    View { name: "named-worn-front", at: Vec2::new(0.0, 1.0), yaw: PI - 0.35, pitch: -0.14, distance: 3.8, walk: Vec2::ZERO },
    View { name: "named-sting", at: Vec2::new(0.0, 1.0), yaw: 0.55, pitch: -0.28, distance: 5.0, walk: Vec2::ZERO },
    View { name: "named-boots", at: Vec2::ZERO, yaw: 0.0, pitch: -0.62, distance: 6.0, walk: Vec2::ZERO },
    View { name: "named-shell", at: Vec2::new(0.0, 1.0), yaw: 0.35, pitch: -0.14, distance: 4.4, walk: Vec2::ZERO },
    View { name: "named-lamp-night", at: Vec2::ZERO, yaw: 0.0, pitch: -0.16, distance: 4.4, walk: Vec2::ZERO },
    View { name: "named-fall", at: Vec2::new(0.0, 1.0), yaw: PI - 0.7, pitch: -0.38, distance: 5.5, walk: Vec2::ZERO },
    View { name: "named-light", at: Vec2::new(0.0, 1.0), yaw: 0.45, pitch: -0.2, distance: 4.4, walk: Vec2::ZERO },
];

/// The three weapons, of the kind that carries each in `--try named`, and the three pieces.
fn arm(arms: &mut Arms) {
    let one = |kind, knack| Gear { kind, rank: Rank::Rare, power: 16, slots: SLOTS_LIMIT, knack: Some(knack), temper: None };
    arms.gear = one(Weapon::Staff, Knack::LateSting);
    arms.bag = vec![one(Weapon::Sword, Knack::RamsFall), one(Weapon::Daggers, Knack::Wandering)];
    arms.folded.clear();
    for wear in Wear::NAMED {
        arms.outfit.put(Piece::plain(wear));
    }
}

/// Whether nothing stands between the camera, `back` metres behind `at`, and the hero there.
fn open_behind(world: &sylva_worldgen::World, at: Vec2, ahead: Vec2, back: f32, floor: f32) -> bool {
    (1..=12).map(|i| at - ahead * (i as f32 * back / 12.0)).all(|p| !world.blocked(p, 1.0) && world.terrain.surface(p.x, p.y) < floor + 1.0 && world.floor(p.x, p.y, floor + 8.0) < floor + 1.0)
}

/// Where the water runs on for a few steps in the open, from the nearest place to the heart-tree,
/// and which way.
fn water(world: &sylva_worldgen::World) -> Option<(Vec2, Vec2)> {
    let heart = world.home().heart_tree.xz();
    (1..300).find_map(|ring| {
        let around = (0..ring * 6).map(move |i| heart + Vec2::from_angle(i as f32 * TAU / (ring * 6) as f32) * ring as f32 * 0.7);
        around.filter(|p| on_water(world, *p)).find_map(|p| {
            let ways = (0..16).map(|i| Vec2::from_angle(i as f32 * TAU / 16.0));
            // Open water all the way: no bridge over it, no stone in it.
            let clear = |q: Vec2| on_water(world, q) && !world.blocked(q, 1.0) && world.floor(q.x, q.y, WATER_LEVEL + 8.0) < WATER_LEVEL + 0.01;
            let mut runs = ways.filter(|way| (0..14).all(|i| clear(p + *way * i as f32 * 0.5)));
            runs.find(|way| open_behind(world, p, *way, 6.0, WATER_LEVEL)).map(|way| (p, way))
        })
    })
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(world: &sylva_worldgen::World, name: &str) -> Option<(Vec3, f32)> {
    match name {
        "named-boots" => {
            let (at, way) = water(world)?;
            Some((Vec3::new(at.x, WATER_LEVEL, at.y), (-way.x).atan2(-way.y)))
        }
        // Some way off the first chest, with a rise between if there is one, and room for the
        // camera.
        "named-lamp-night" => {
            let chest = world.home().chests[0].0.xz();
            let ways = (0..24).map(|i| Vec2::from_angle(i as f32 * TAU / 24.0));
            let high = |p: Vec2| world.terrain.surface(p.x, p.y);
            let hidden = |at: Vec2| (1..20).any(|i| high(at.lerp(chest, i as f32 / 20.0)) > (high(at) + 2.0).lerp(high(chest) + 0.5, i as f32 / 20.0));
            // Dry ground all round, for the pool to lie on.
            let dry = |p: Vec2| (0..16).all(|i| high(p + Vec2::from_angle(i as f32 * TAU / 16.0) * 4.0) > WATER_LEVEL + 0.4) && high(p) > WATER_LEVEL + 0.4;
            let spots = [30.0, 24.0, 18.0].into_iter().flat_map(|far| ways.clone().map(move |way| (chest - way * far, way)));
            let mut open = spots.filter(|(at, way)| dry(*at) && !world.blocked(*at, 2.0) && open_behind(world, *at, *way, 5.0, high(*at)));
            let (at, way) = open.clone().find(|(at, _)| hidden(*at)).or_else(|| open.next())?;
            Some((Vec3::new(at.x, world.terrain.surface(at.x, at.y), at.y), (-way.x).atan2(-way.y)))
        }
        _ => None,
    }
}

/// Puts on what each view shows and makes it act in time for the picture.
pub fn stage(place: Res<Place>, mut commands: Commands, capture: Res<Capture>, mut menu: ResMut<Menu>, mut hero: Single<(Entity, &mut Body, &mut Intent, &mut Arms), With<Player>>) {
    let Some((view, frame)) = capture.current() else { return };
    if !view.name.starts_with("named-") {
        return;
    }
    let settle = if capture.first() { 270 } else { 45 };
    let (who, body, intent, arms) = &mut *hero;
    if frame == 1 {
        arm(arms);
        let held = match view.name {
            "named-fall" => Some(0),
            "named-light" => Some(1),
            _ => None,
        };
        if let Some(which) = held {
            let next = arms.bag.remove(which);
            let was = std::mem::replace(&mut arms.gear, next);
            arms.bag.push(was);
        }
        if view.name == "named-board" {
            menu.point(1);
        }
    }
    let ahead = Vec2::new(-body.yaw.sin(), -body.yaw.cos());
    let way = Vec3::new(ahead.x, 0.0, ahead.y);
    // From the top of the water again (standing, they sank), and off along it.
    if view.name == "named-boots"
        && frame + 30 >= settle
        && let Some((from, along)) = water(&place.0)
    {
        if frame + 30 == settle {
            **body = Body { yaw: (-along.x).atan2(-along.y), ..Body::new(Vec3::new(from.x, WATER_LEVEL, from.y)) };
        }
        (intent.walk, intent.run) = (along, true);
    }
    // A sword rests on the back: a cut brings it out to be seen.
    if view.name == "named-fall" && frame + 16 == settle {
        intent.attack = true;
    }
    let mut chime = |before: u32, at: Vec3, to: Vec3, chime: Chime| {
        if frame + before == settle {
            commands.spawn(Chimed { by: *who, at, to, chime });
        }
    };
    let at = body.at;
    match view.name {
        "named-sting" => {
            chime(14, at + Vec3::Y + way, at + Vec3::Y + way * 5.0, Chime::Waits);
            chime(5, at + Vec3::Y + way, at + Vec3::Y + way * 5.0, Chime::Stings);
        }
        "named-shell" => chime(20, at, at, Chime::Shell),
        "named-fall" => chime(7, at, at, Chime::Lands(1.0)),
        "named-light" => chime(30, at + way * 2.0 + way.cross(Vec3::Y), at, Chime::Lit),
        _ => {}
    }
}

/// `--try named`: an armed hero with all six, Late Sting in hand. Nothing is saved.
pub fn try_out(mut heroes: Query<(&mut Arms, &mut Vitals), With<Player>>) {
    for (mut arms, mut vitals) in &mut heroes {
        crate::endtry::arm(&mut arms, &mut vitals);
        arm(&mut arms);
    }
}
