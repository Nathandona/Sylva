//! The tracks to follow (`tracks.rs` of the world and of the simulation): the great prints with
//! their pale flowers, what says where the trail goes on, and the beast. All that moves here is
//! drawn from what the beast was told to do.

use crate::{
    chest::Raised,
    effects::{Chips, spark},
    look::Ink,
    meshing::{Strokes, mesh_of, standing},
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use sylva_sim::{
    Body, Player, Place, SimSystems,
    loot::Chest,
    tracks::{self as rules, Beast, Doing},
    wild::Lair,
};
use sylva_worldgen::{
    Assembly, Biome, FindKind, Mat, Part, RegionId, Terrain, VoxelModel,
    detours::turned,
    noise::hash,
    tracks::{Print, Sign, SignKind, Tracks},
};

pub struct TracksPlugin;

impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, crate::trackviews::rehearse, dress, live, reveal, saddle, breathe).chain().after(SimSystems));
    }
}

/// What goes with its region.
#[derive(Component)]
struct Stands(RegionId);

/// A print the beast leaves as it goes: of which flight, and how many metres into it.
#[derive(Component)]
struct Fresh {
    region: RegionId,
    flight: u8,
    along: f32,
}

fn put(out: &mut Assembly, size: [i32; 3], pivot: [f32; 3], at: Vec3, turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) {
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), at, turn, voxel));
}

/// A small pale flower on its stalk, which shines.
fn bloom(out: &mut Assembly, at: Vec3, tall: f32, salt: i32) {
    let v = 0.052;
    let long = (tall / v).round().max(2.0) as i32;
    let turn = Quat::from_rotation_y(hash(salt, 1, 3) * TAU) * Quat::from_rotation_z((hash(salt, 2, 3) - 0.5) * 0.45);
    put(out, [1, long, 1], [0.5, 0.0, 0.5], at, turn, v, |_| Some(Mat::MossDark));
    let petals = if hash(salt, 4, 3) > 0.3 { Mat::Ice } else { Mat::Sprout };
    put(out, [3, 2, 3], [1.5, 0.0, 1.5], at + turn * Vec3::Y * long as f32 * v, turn, v, |p| {
        let middle = p.x == 1 && p.z == 1;
        let corner = p.x != 1 && p.z != 1;
        match p.y {
            0 => (!corner).then_some(petals),
            _ => middle.then_some(Mat::Glow),
        }
    });
}

/// One print on the ground as it lies: a broad pad and three toes pressed deep, the soil pushed
/// up around them, with small flowers that came up in it. It follows the ground voxel by voxel.
fn print(out: &mut Assembly, terrain: &Terrain, print: &Print, centre: Vec3, salt: i32) {
    const V: f32 = 0.1;
    let turn = Quat::from_rotation_y(print.yaw);
    let base = print.at;
    // How far inside the print a point of it is: over 0 within, and just under 0 on its rim.
    let inside = |q: Vec2| {
        let pad = 1.0 - ((q - Vec2::new(0.0, 2.0)) / Vec2::new(5.4, 4.6)).length();
        let toes = [(-4.6, -4.4), (0.0, -6.4), (4.6, -4.4)].map(|(x, z)| 1.0 - (q - Vec2::new(x, z)).length() / 2.1);
        toes.into_iter().fold(pad, f32::max)
    };
    put(out, [16, 18, 20], [8.0, 9.0, 10.0], base - centre, turn, V, |p| {
        let q = Vec2::new(p.x as f32 - 7.5, p.z as f32 - 9.5);
        let deep = inside(q);
        if deep < -0.32 {
            return None;
        }
        let at = base + turn * Vec3::new(q.x * V, 0.0, q.y * V);
        let level = ((terrain.surface(at.x, at.z) - base.y) / V).round() as i32 + 9;
        if deep > 0.0 {
            (p.y == level || p.y == level - 1).then_some(if deep > 0.45 { Mat::Ink } else { Mat::BarkDark })
        } else {
            // Pushed up around it, and broken in places.
            let high = level + 1 - (hash(p.x, p.z, salt) > 0.6) as i32;
            (p.y >= level - 1 && p.y <= high).then_some(if hash(p.x, p.z, salt + 1) > 0.5 { Mat::Path } else { Mat::Earth })
        }
    });
    for i in 0..3 {
        // Two in the pad and one by a toe: low, so that the shape reads.
        let dice = |n: i32| hash(salt, i, n);
        let q = match i {
            0 => Vec2::new(-0.2, 0.3),
            1 => Vec2::new(0.25, 0.08),
            _ => Vec2::new((dice(2) * 3.0).floor() - 1.0, -0.9) * Vec2::new(0.46, 0.55),
        } + Vec2::new(dice(3) - 0.5, dice(4) - 0.5) * 0.18;
        let at = base + turn * Vec3::new(q.x, 0.0, q.y);
        let at = at.with_y(terrain.surface(at.x, at.z) + 0.08);
        bloom(out, at - centre, 0.1 + dice(5) * 0.16, salt * 7 + i);
    }
}

fn leaves(salt: i32, p: IVec3) -> Mat {
    match hash(p.x / 2 + salt, p.y / 2, p.z / 2) {
        v if v > 0.66 => Mat::LeafLight,
        v if v < 0.25 => Mat::LeafDark,
        _ => Mat::LeafMid,
    }
}

fn barked(p: IVec3, salt: i32) -> Mat {
    match hash(p.x + p.z * 3, p.y / 4, salt) {
        v if v > 0.75 => Mat::Earth,
        v if v < 0.3 => Mat::BarkDark,
        _ => Mat::Bark,
    }
}

/// How much larger than it is laid out a sign is drawn: it is looked for from a few strides.
const SIGN_SIZE: f32 = 1.35;

/// What says where the trail goes on. Its way is -z.
fn sign(kind: SignKind, salt: i32) -> Assembly {
    let mut out = Assembly::default();
    match kind {
        SignKind::Branch => {
            // What is left standing, splintered.
            put(&mut out, [6, 16, 6], [3.0, 0.0, 3.0], Vec3::new(0.0, -0.1, 0.5), Quat::from_rotation_x(-0.12), 0.08, |p| {
                let round = Vec2::new(p.x as f32 - 2.5, p.z as f32 - 2.5).length() < 2.9;
                let splinter = p.y > 11 && hash(p.x, p.z, salt) * 6.0 < (p.y - 11) as f32 * 1.6;
                (round && !splinter).then_some(if p.y > 10 { Mat::Path } else { barked(p, salt) })
            });
            // The limb, fallen the way it went, with its blossom at the far end.
            let limb = Quat::from_rotation_x(-FRAC_PI_2 + 0.33);
            put(&mut out, [3, 24, 3], [1.5, 0.0, 1.5], Vec3::new(0.05, 0.72, 0.4), limb, 0.08, |p| Some(barked(p, salt + 1)));
            for (i, (x, z, s)) in [(0.0f32, -1.55f32, 1.0f32), (0.3, -1.15, 0.7), (-0.32, -1.3, 0.75)].into_iter().enumerate() {
                put(&mut out, [9, 6, 9], [4.5, 0.0, 4.5], Vec3::new(x, 0.0, z), Quat::from_rotation_y(i as f32), 0.075 * s, |p| {
                    let q = (p.as_vec3() - Vec3::new(4.0, 1.5, 4.0)) / Vec3::new(4.6, 3.6, 4.6);
                    (q.length() < 1.0 && hash(p.x, p.y + i as i32 * 9, p.z) > 0.3).then(|| if p.y > 2 && hash(p.x, p.z, salt + 9) > 0.45 { Mat::Petal } else { leaves(salt, p) })
                });
            }
        }
        SignKind::Bark => {
            put(&mut out, [9, 30, 9], [4.5, 0.0, 4.5], Vec3::new(0.0, -0.1, 0.0), Quat::from_rotation_z(0.07), 0.08, |p| {
                let q = Vec2::new(p.x as f32 - 4.0, p.z as f32 - 4.0);
                let wide = 3.6 - p.y as f32 * 0.05 + if p.y < 4 { (4 - p.y) as f32 * 0.4 } else { 0.0 };
                let broken = p.y > 24 && hash(p.x, p.z, salt) * 6.0 < (p.y - 23) as f32;
                // Rubbed bare on the side it brushed past, at the height of its flank.
                let scraped = q.y < -1.0 && (8..21).contains(&p.y) && q.x.abs() < 3.0 - ((p.y - 14).abs() as f32) * 0.2;
                (q.length() < wide && !broken && !(scraped && q.y < -2.6)).then_some(if scraped { if hash(p.x, p.y / 3, salt) > 0.75 { Mat::Earth } else { Mat::Path } } else { barked(p, salt) })
            });
            for i in 0..11 {
                let dice = |n: i32| hash(i, n + salt, 5);
                let at = Vec3::new(dice(1) - 0.5, 0.02, -0.3 - dice(2) * 1.3);
                put(&mut out, [2, 1, 5], [1.0, 0.0, 2.5], at, Quat::from_rotation_y((dice(3) - 0.5) * 1.6), 0.07, |_| Some(if i % 3 == 0 { Mat::Bark } else { Mat::Path }));
            }
            // A moss that shines on its way side.
            put(&mut out, [5, 3, 2], [2.5, 0.0, 1.0], Vec3::new(0.0, 1.72, -0.29), Quat::IDENTITY, 0.07, |p| (hash(p.x, p.y, salt) > 0.3).then_some(Mat::Moss));
        }
        SignKind::Trampled => {
            // Stalks laid flat, all one way.
            for i in 0..46 {
                let dice = |n: i32| hash(i, n + salt, 8);
                let at = Vec3::new((dice(1) - 0.5) * 1.5, 0.03 + dice(4) * 0.07, 0.9 - dice(2) * 2.6);
                let turn = Quat::from_rotation_y((dice(3) - 0.5) * 0.35) * Quat::from_rotation_x((dice(5) - 0.5) * 0.12);
                let long = 9 + (dice(6) * 8.0) as i32;
                put(&mut out, [1, 1, long], [0.5, 0.0, long as f32], at, turn, 0.055, |p| Some(if p.z < 2 { Mat::Ochre } else if i % 3 == 0 { Mat::Bamboo } else if i % 3 == 1 { Mat::Grass } else { Mat::Path }));
            }
            // And the ones it only bent.
            for i in 0..14 {
                let dice = |n: i32| hash(i, n + salt, 9);
                let side = if i % 2 == 0 { 0.85 } else { -0.85 };
                let at = Vec3::new(side + (dice(1) - 0.5) * 0.3, 0.0, 0.8 - dice(2) * 2.3);
                put(&mut out, [1, 11, 1], [0.5, 0.0, 0.5], at, Quat::from_rotation_x(-0.55 - dice(3) * 0.4), 0.055, |p| Some(if p.y > 8 { Mat::Ochre } else { Mat::Grass }));
            }
        }
        SignKind::Moss => {
            // A stone it leaned on, with the moss it left there.
            put(&mut out, [9, 16, 7], [4.5, 1.0, 3.5], Vec3::new(0.55, 0.0, -0.2), Quat::from_rotation_z(-0.14), 0.085, |p| {
                let q = (p.as_vec3() - Vec3::new(4.0, 3.0, 3.0)) / Vec3::new(4.4, 13.0, 3.6);
                let tuft = p.y > 9 && p.z < 4 && hash(p.x, p.y / 2, salt + 5) > 0.3;
                (q.length() < 1.0).then_some(if tuft { if hash(p.x, p.y, salt) > 0.7 { Mat::Grass } else { Mat::Moss } } else if hash(p.x / 2, p.y / 3, salt) > 0.7 { Mat::Rock } else { Mat::RockDark })
            });
            for i in 0..7 {
                let dice = |n: i32| hash(i, n + salt, 12);
                let size = 1.0 - i as f32 * 0.09;
                let at = Vec3::new((dice(1) - 0.5) * 0.4, -0.04, 0.5 - i as f32 * 0.55);
                put(&mut out, [9, 5, 9], [4.5, 0.0, 4.5], at, Quat::from_rotation_y(dice(2) * TAU), 0.07 * size, |p| {
                    let q = (p.as_vec3() - Vec3::new(4.0, 0.0, 4.0)) / Vec3::new(4.6, 4.6, 4.6);
                    (q.length() < 1.0 && hash(p.x, p.y, p.z + salt) > 0.18).then_some(if p.y > 2 { Mat::Moss } else { Mat::MossDark })
                });
                bloom(&mut out, at + Vec3::Y * 0.2 * size, 0.1, salt + i);
            }
        }
    }
    // A clump of the flowers, taller: it catches the eye.
    for i in 0..5 {
        let dice = |n: i32| hash(i, n + salt, 21);
        bloom(&mut out, Vec3::new((dice(1) - 0.5) * 0.8, -0.02, 0.35 + dice(2) * 0.45), 0.45 + dice(3) * 0.5, salt * 3 + i);
    }
    out
}

/// Where the print at `i` of a way stands, in metres along it.
fn along(way: &[Vec2], i: usize) -> f32 {
    way[..=i].windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

/// How many prints are one shape: few enough to be left out when behind.
const TOGETHER: usize = 10;

fn stand(mut commands: Commands, place: Res<Place>, old: Query<(Entity, &Stands)>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    if !place.is_changed() {
        return;
    }
    for (entity, _) in old.iter().filter(|(_, stands)| place.0.site(stands.0).is_none()) {
        commands.entity(entity).despawn();
    }
    let terrain = place.0.terrain;
    for site in place.0.sites().filter(|site| !old.iter().any(|(_, stands)| stands.0 == site.id)) {
        let Some(tracks) = &site.tracks else { continue };
        let mut shape = |commands: &mut Commands, assembly: &Assembly, at: Transform| {
            commands.spawn((Stands(site.id), Mesh3d(meshes.add(standing(assembly, Strokes::Short).build())), MeshMaterial3d(ink.0.clone()), at, NotShadowCaster)).id()
        };
        let mut salt = site.id.x * 131 + site.id.y * 977;
        for way in &tracks.stretches {
            for prints in Tracks::prints(&terrain, way).chunks(TOGETHER) {
                let centre = prints[prints.len() / 2].at;
                let mut out = Assembly::default();
                for one in prints {
                    salt += 1;
                    print(&mut out, &terrain, one, centre, salt);
                }
                shape(&mut commands, &out, Transform::from_translation(centre));
            }
        }
        for (flight, way) in tracks.flights.iter().enumerate() {
            for (i, one) in Tracks::prints(&terrain, way).iter().enumerate() {
                let mut out = Assembly::default();
                salt += 1;
                print(&mut out, &terrain, one, one.at, salt);
                let entity = shape(&mut commands, &out, Transform::from_translation(one.at));
                commands.entity(entity).insert((Fresh { region: site.id, flight: flight as u8, along: along(way, i) }, Visibility::Hidden));
            }
        }
        for (i, mark) in tracks.signs.iter().enumerate() {
            let Sign { kind, at, yaw } = *mark;
            shape(&mut commands, &sign(kind, salt + i as i32 * 13), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(SIGN_SIZE)));
        }
    }
}

/// The prints of a flight show one after the other as the beast makes them, and stay.
fn reveal(beasts: Query<(&Beast, &Living)>, mut fresh: Query<(&Fresh, &mut Visibility)>) {
    for (print, mut visibility) in &mut fresh {
        let made = beasts.iter().any(|(beast, living)| beast.region == print.region && (beast.rest > print.flight || beast.rest == print.flight && beast.doing == Doing::Trots && living.along > print.along + 1.0));
        visibility.set_if_neq(if made { Visibility::Inherited } else { Visibility::Hidden });
    }
}

// The beast. It looks towards -z, and the ground is at 0. Its voxels are broad: it is seen whole.
const HIDE: f32 = 0.085;

/// Where it is taken apart to move.
const NECK: Vec3 = Vec3::new(0.0, 1.22, -1.55);
const HIPS: [Vec3; 4] = [Vec3::new(-0.98, 0.95, -0.95), Vec3::new(0.98, 0.95, -0.95), Vec3::new(-1.08, 0.95, 1.25), Vec3::new(1.08, 0.95, 1.25)];
/// Where its chest is, on its back.
const SADDLE: Vec3 = Vec3::new(0.0, 2.36, -0.45);
const TAIL: Vec3 = Vec3::new(0.0, 1.15, 2.02);

fn skin(p: IVec3) -> Mat {
    match hash(p.x / 3, p.y / 2, p.z / 3 + 41) {
        v if v > 0.8 => Mat::RockDark,
        _ => Mat::Rock,
    }
}

/// How high its back is over a point of it, in metres.
fn back(x: f32, z: f32) -> f32 {
    let q = Vec2::new(x / 1.62, (z - 0.2) / 2.05);
    let dome = (1.0 - q.length().powf(2.4)).max(0.0).powf(0.55);
    0.95 + dome * 1.3 + (hash((x * 2.2).floor() as i32, (z * 2.2).floor() as i32, 3) - 0.5) * 0.1
}

/// The body: grey hide below, a mantle of moss over it with flowers, ferns and stones.
fn shell() -> Assembly {
    let mut out = Assembly::default();
    let (w, h, l) = (40, 27, 50);
    put(&mut out, [w, h, l], [w as f32 / 2.0, 0.0, l as f32 / 2.0], Vec3::new(0.0, 0.0, 0.2), Quat::IDENTITY, HIDE, |p| {
        let at = (p.as_vec3() + 0.5 - Vec3::new(w as f32 / 2.0, 0.0, l as f32 / 2.0)) * HIDE + Vec3::Z * 0.2;
        let q = Vec2::new(at.x / 1.62, (at.z - 0.2) / 2.05);
        let round = q.length();
        if round > 1.0 {
            return None;
        }
        let top = back(at.x, at.z);
        // A belly that is drawn up at the ends.
        let under = 0.5 + round.powi(4) * 0.45;
        if at.y > top || at.y < under {
            return None;
        }
        let ragged = hash(p.x / 2, p.z / 2, 17);
        // The mantle hangs down over the hide in tongues.
        let mantle = 1.34 - ragged * 0.34 + (q.y.min(0.0) * -0.2);
        if at.y > mantle {
            let tuft = hash(p.x / 2, p.y, p.z / 2 + 5);
            return Some(if at.y < mantle + 0.14 || tuft < 0.28 { Mat::MossDark } else if tuft > 0.93 { Mat::Grass } else { Mat::Moss });
        }
        Some(if at.y < 0.66 { Mat::RockDark } else { skin(p) })
    });
    // Flowers in drifts over its back.
    for i in 0..86 {
        let dice = |n: i32| hash(i, n, 71);
        let at = Vec2::from_angle(dice(1) * TAU) * dice(2).sqrt() * Vec2::new(1.4, 1.75) + Vec2::new(0.0, 0.2);
        // Not where the chest sits.
        if at.distance(Vec2::new(SADDLE.x, SADDLE.z)) < 0.72 {
            continue;
        }
        let foot = Vec3::new(at.x, back(at.x, at.y) - 0.04, at.y);
        if i % 3 == 0 {
            bloom(&mut out, foot, 0.12 + dice(3) * 0.2, 900 + i);
        } else {
            put(&mut out, [3, 2, 3], [1.5, 0.0, 1.5], foot, Quat::from_rotation_y(dice(4) * TAU), 0.055, |p| {
                let corner = p.x != 1 && p.z != 1;
                if p.y == 0 { (!corner).then_some(if i % 3 == 1 { Mat::Flower } else { Mat::Petal }) } else { (p.x == 1 && p.z == 1).then_some(Mat::Ochre) }
            });
        }
    }
    // Stones that came to rest on it, low down on the mantle.
    for i in 0..9 {
        let dice = |n: i32| hash(i, n, 72);
        let angle = i as f32 / 9.0 * TAU + dice(1) * 0.4;
        let at = Vec2::from_angle(angle) * Vec2::new(1.3, 1.65) + Vec2::new(0.0, 0.2);
        put(&mut out, [6, 4, 6], [3.0, 1.0, 3.0], Vec3::new(at.x, back(at.x, at.y) - 0.05, at.y), Quat::from_rotation_y(dice(2) * TAU), 0.07 + dice(3) * 0.03, |p| {
            let q = (p.as_vec3() - Vec3::new(2.5, 1.0, 2.5)) / Vec3::new(3.0, 2.6, 3.0);
            (q.length() < 1.0).then_some(if p.y == 3 { Mat::Moss } else { Mat::RockDark })
        });
    }
    out
}

/// What grows on its back, which tells its land. Its foot is at 0.
fn growth(biome: Biome) -> Assembly {
    let mut out = Assembly::default();
    let crown = |out: &mut Assembly, at: Vec3, size: [f32; 3], voxel: f32, salt: i32, paint: &dyn Fn(IVec3, f32) -> Mat| {
        let n = IVec3::new((size[0] / voxel) as i32, (size[1] / voxel) as i32, (size[2] / voxel) as i32);
        put(out, [n.x, n.y, n.z], [n.x as f32 / 2.0, n.y as f32 * 0.4, n.z as f32 / 2.0], at, Quat::from_rotation_y(salt as f32), voxel, |p| {
            let q = (p.as_vec3() + 0.5 - n.as_vec3() * Vec3::new(0.5, 0.4, 0.5)) / (n.as_vec3() * Vec3::new(0.5, 0.56, 0.5));
            let r = q.length() + (hash(p.x / 3 + salt, p.y / 3, p.z / 3) - 0.5) * 0.45;
            // Flat below, as the clouds of the paintings.
            (r < 1.0 && q.y > -0.55 && !(r < 0.55)).then(|| paint(p, q.y))
        });
    };
    let trunk = |out: &mut Assembly, from: Vec3, to: Vec3, wide: f32, salt: i32| {
        let long = from.distance(to);
        let n = (long / 0.075).ceil() as i32;
        let w = (wide / 0.075).ceil() as i32;
        put(out, [w, n, w], [w as f32 / 2.0, 0.0, w as f32 / 2.0], from, Quat::from_rotation_arc(Vec3::Y, (to - from) / long), 0.075, |p| {
            let q = Vec2::new(p.x as f32 + 0.5 - w as f32 / 2.0, p.z as f32 + 0.5 - w as f32 / 2.0);
            (q.length() < w as f32 / 2.0 * (1.0 - p.y as f32 / n as f32 * 0.4) + 0.3).then_some(barked(p, salt))
        });
    };
    match biome {
        Biome::Hollow => {
            // Caps in three storeys, with gills that shine.
            for (i, (x, z, tall, wide)) in [(0.0f32, 0.0f32, 1.55f32, 1.5f32), (0.55, 0.3, 0.9, 0.9), (-0.5, -0.1, 0.65, 0.7)].into_iter().enumerate() {
                trunk(&mut out, Vec3::new(x * 0.6, -0.15, z * 0.6), Vec3::new(x, tall, z), 0.3 * wide.min(1.0), 5);
                let n = (wide / 0.085) as i32;
                put(&mut out, [n, 7, n], [n as f32 / 2.0, 1.0, n as f32 / 2.0], Vec3::new(x, tall, z), Quat::from_rotation_z(x * -0.25), 0.085, |p| {
                    let r = Vec2::new(p.x as f32 + 0.5 - n as f32 / 2.0, p.z as f32 + 0.5 - n as f32 / 2.0).length() / (n as f32 / 2.0);
                    let top = 6.0 * (1.0 - r * r);
                    let y = p.y as f32;
                    if r > 1.0 || y > top.max(1.2) {
                        return None;
                    }
                    Some(if y < 1.0 { if (p.x + p.z) % 3 == 0 { Mat::Ice } else { Mat::ClothLight } } else if hash(p.x / 3, p.z / 3, i as i32) > 0.8 && y > top - 1.2 { Mat::Gale } else if y > 3.0 { Mat::Cloth } else { Mat::LeafDark })
                });
            }
        }
        Biome::OldForest => {
            trunk(&mut out, Vec3::new(0.0, -0.25, 0.0), Vec3::new(0.18, 0.75, 0.05), 0.34, 2);
            trunk(&mut out, Vec3::new(0.18, 0.72, 0.05), Vec3::new(-0.2, 1.35, 0.15), 0.26, 3);
            trunk(&mut out, Vec3::new(0.15, 0.7, 0.05), Vec3::new(0.7, 1.15, -0.1), 0.18, 4);
            let pink = |p: IVec3, up: f32| match hash(p.x / 2, p.y / 2, p.z / 2 + 3) {
                v if v > 0.55 && up > -0.1 => Mat::Petal,
                v if v < 0.18 => Mat::LeafLight,
                _ => Mat::Flower,
            };
            crown(&mut out, Vec3::new(-0.3, 1.55, 0.18), [1.7, 0.85, 1.5], 0.085, 1, &pink);
            crown(&mut out, Vec3::new(0.75, 1.32, -0.12), [1.05, 0.6, 1.0], 0.085, 4, &pink);
            crown(&mut out, Vec3::new(0.15, 2.0, 0.05), [0.95, 0.55, 0.9], 0.085, 7, &pink);
        }
        Biome::CloudSea | Biome::RedCanyon => {
            // A pine that the wind bent.
            trunk(&mut out, Vec3::new(0.0, -0.25, 0.0), Vec3::new(0.3, 0.7, 0.0), 0.32, 2);
            trunk(&mut out, Vec3::new(0.3, 0.68, 0.0), Vec3::new(-0.1, 1.25, 0.1), 0.24, 3);
            trunk(&mut out, Vec3::new(-0.1, 1.22, 0.1), Vec3::new(-0.6, 1.7, 0.15), 0.18, 4);
            let dry = biome == Biome::RedCanyon;
            let needles = move |p: IVec3, up: f32| if up > 0.25 && hash(p.x, p.y, p.z) > 0.5 { if dry { Mat::Grass } else { Mat::LeafLight } } else if hash(p.x / 2, p.y, p.z / 2) > 0.4 { Mat::LeafMid } else { Mat::LeafDark };
            crown(&mut out, Vec3::new(-0.7, 1.8, 0.15), [1.45, 0.45, 1.25], 0.075, 2, &needles);
            crown(&mut out, Vec3::new(0.55, 1.15, -0.05), [1.1, 0.38, 0.95], 0.075, 5, &needles);
            crown(&mut out, Vec3::new(-0.05, 1.52, 0.35), [0.85, 0.34, 0.8], 0.075, 8, &needles);
        }
    }
    // What grows around its foot.
    for i in 0..22 {
        let dice = |n: i32| hash(i, n, 75);
        let at = Vec3::new(dice(1) - 0.5, 0.0, dice(2) - 0.5) * 1.5;
        let tall = 4 + (dice(3) * 5.0) as i32;
        let mat = match biome {
            Biome::RedCanyon => if i % 3 == 0 { Mat::Ochre } else { Mat::Grass },
            Biome::CloudSea => if i % 4 == 0 { Mat::Cloud } else { Mat::LeafLight },
            Biome::Hollow => if i % 4 == 0 { Mat::Gale } else { Mat::LeafMid },
            Biome::OldForest => if i % 4 == 0 { Mat::LeafLight } else { Mat::Grass },
        };
        put(&mut out, [1, tall, 1], [0.5, 1.0, 0.5], at - Vec3::Y * 0.06, Quat::from_rotation_x((dice(4) - 0.5) * 0.9) * Quat::from_rotation_z((dice(5) - 0.5) * 0.9), 0.06, |_| Some(mat));
    }
    out
}

/// The head, from its neck: broad, heavy and soft of muzzle, with a beard of moss.
fn head() -> Assembly {
    let mut out = Assembly::default();
    let v = 0.075;
    // Skull and muzzle as one rounded mass.
    put(&mut out, [24, 20, 24], [12.0, 10.0, 22.0], Vec3::new(0.0, 0.02, 0.12), Quat::IDENTITY, v, |p| {
        let at = p.as_vec3() + 0.5 - Vec3::new(12.0, 10.0, 22.0);
        let skull = (at - Vec3::new(0.0, 0.5, -7.0)) / Vec3::new(10.6, 8.6, 8.5);
        let muzzle = (at - Vec3::new(0.0, -2.2, -15.0)) / Vec3::new(7.4, 5.6, 7.2);
        let fat = |q: Vec3| q.x.abs().powf(2.6) + q.y.abs().powf(2.6) + q.z.abs().powf(2.6) < 1.0;
        let (head, nose) = (fat(skull), fat(muzzle));
        if !head && !nose {
            return None;
        }
        let top = at.y > 4.6 + hash(p.x / 3, p.z / 3, 6) * 3.0;
        Some(match () {
            _ if top => if hash(p.x, p.y, p.z) > 0.7 { Mat::MossDark } else { Mat::Moss },
            // Nostrils, and the line of the mouth.
            _ if at.z < -20.0 && (at.x.abs() - 3.0).abs() < 1.2 && (at.y + 1.0).abs() < 1.1 => Mat::Ink,
            _ if nose && !head && (at.y + 4.6).abs() < 0.6 => Mat::RockDark,
            _ if nose && at.z < -13.0 && at.y < -0.5 => Mat::Path,
            _ => skin(p),
        })
    });
    // Its beard.
    for i in 0..16 {
        let dice = |n: i32| hash(i, n, 61);
        let at = Vec3::new((dice(1) - 0.5) * 0.75, -0.48 + dice(2) * 0.08, -0.55 - dice(3) * 0.6);
        let long = 3 + (dice(4) * 4.0) as i32;
        put(&mut out, [2, long, 2], [1.0, long as f32, 1.0], at, Quat::from_rotation_z((dice(5) - 0.5) * 0.3), 0.055, |p| Some(if p.y < 2 { Mat::MossDark } else { Mat::Moss }));
    }
    // A sprig with a flower between its ears.
    for i in 0..5 {
        bloom(&mut out, Vec3::new((hash(i, 1, 62) - 0.5) * 0.5, 0.6, -0.45 - hash(i, 2, 62) * 0.4), 0.1 + hash(i, 3, 62) * 0.16, 700 + i);
    }
    out
}

/// Its eyes shut, two soft lines; or open, dark with a glint.
fn eyes(open: bool) -> Assembly {
    let mut out = Assembly::default();
    for side in [-1.0f32, 1.0] {
        let turn = Quat::from_rotation_y(-side * 0.55);
        let at = Vec3::new(side * 0.63, 0.14, -0.87);
        put(&mut out, [6, 5, 2], [3.0, 2.5, 1.0], at, turn, 0.06, |p| {
            let (x, y) = (p.x as f32 - 2.5, p.y as f32 - 2.0);
            if open {
                (x.abs() + y.abs() * 0.8 < 3.2).then_some(if p.z == 0 && (p.x == if side < 0.0 { 3 } else { 2 }) && p.y == 3 { Mat::Flower } else { Mat::Ink })
            } else {
                // A curve that turns down at its ends.
                (p.z == 0 && (y + (x.abs() * 0.42).powi(2) - 0.4).abs() < 0.7).then_some(Mat::Ink)
            }
        });
        // A brow of moss over each.
        put(&mut out, [7, 2, 3], [3.5, 0.0, 1.5], at + Vec3::new(0.0, if open { 0.2 } else { 0.14 }, 0.0), turn, 0.06, |p| Some(if p.y == 1 { Mat::Moss } else { Mat::MossDark }));
    }
    out
}

/// An ear, from its root: small and round, like a leaf.
fn ear() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [9, 10, 3], [4.5, 0.0, 1.5], Vec3::ZERO, Quat::IDENTITY, 0.065, |p| {
        let q = (Vec2::new(p.x as f32 - 4.0, p.y as f32 - 4.5)) / Vec2::new(4.6, 5.6);
        (q.length() < 1.0).then_some(if p.z == 0 && q.length() < 0.6 { Mat::Path } else if p.y > 7 { Mat::Moss } else { Mat::Rock })
    });
    out
}

/// A leg, from its hip: short and thick, with three pale nails.
fn leg() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [11, 13, 11], [5.5, 13.0, 5.5], Vec3::ZERO, Quat::IDENTITY, HIDE, |p| {
        let q = Vec2::new(p.x as f32 - 5.0, p.z as f32 - 5.0);
        let wide = 4.6 + if p.y < 3 { 0.8 } else { (p.y as f32 - 3.0) * 0.05 };
        (q.length() < wide).then_some(if p.y < 1 { Mat::RockDark } else { skin(p) })
    });
    for x in [-0.22f32, 0.0, 0.22] {
        put(&mut out, [2, 2, 2], [1.0, 0.0, 1.0], Vec3::new(x, -13.0 * HIDE, -0.42 + x.abs() * 0.3), Quat::IDENTITY, HIDE, |_| Some(Mat::ClothLight));
    }
    out
}

fn tail() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [6, 6, 12], [3.0, 3.0, 0.0], Vec3::ZERO, Quat::from_rotation_x(0.35), 0.075, |p| {
        let wide = 3.0 - p.z as f32 * 0.14;
        (Vec2::new(p.x as f32 - 2.5, p.y as f32 - 2.5).length() < wide).then_some(if p.z > 7 { Mat::Moss } else { skin(p) })
    });
    bloom(&mut out, Vec3::new(0.0, -0.24, 0.8), 0.18, 333);
    out
}

/// A beast that follows no trail: one of the acts of `--motion`, which stays where it is put.
#[derive(Component)]
pub struct Puppet {
    pub at: Vec3,
    pub yaw: f32,
    pub cue: Doing,
    pub clock: f32,
}

/// The parts of a beast that move.
#[derive(Component)]
struct Living {
    /// As drawn: it comes to what it is told without a jump.
    at: Vec3,
    yaw: f32,
    pitch: f32,
    /// How far into its flight, carried on between what is told.
    along: f32,
    doing: Doing,
    since: f32,
    /// How high its head is (0 asleep on the ground, 1 high), how far down it knelt, how much it
    /// trots, and the way its head is turned.
    head: f32,
    knelt: f32,
    pace: f32,
    look: f32,
    steps: f32,
    frame: Entity,
    neck: Entity,
    lids: [Entity; 2],
    ears: [Entity; 2],
    legs: [Entity; 4],
    tree: Entity,
    tail: Entity,
}

fn dress(
    mut commands: Commands,
    place: Res<Place>,
    new: Query<(Entity, &Beast, Option<&Puppet>), Without<Living>>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (entity, beast, puppet) in &new {
        let Some(site) = place.0.site(beast.region) else { continue };
        let ink = || MeshMaterial3d(ink.0.clone());
        let mut of = |assembly: &Assembly| Mesh3d(meshes.add(mesh_of(assembly)));
        let (at, yaw) = match (puppet, &site.tracks) {
            (Some(puppet), _) => (puppet.at.xz(), puppet.yaw),
            (None, Some(tracks)) => rules::pose(tracks, beast, 0.0),
            (None, None) => continue,
        };
        let at = Vec3::new(at.x, place.0.terrain.surface(at.x, at.y), at.y);
        let frame = commands.spawn((ChildOf(entity), Transform::default(), Visibility::default())).id();
        let part = |commands: &mut Commands, parent: Entity, mesh: Mesh3d, at: Vec3| commands.spawn((ChildOf(parent), mesh, ink(), Transform::from_translation(at), Landmark)).id();
        part(&mut commands, frame, of(&shell()), Vec3::ZERO);
        let tree = part(&mut commands, frame, of(&growth(site.biome)), Vec3::new(0.05, back(0.0, 0.85) - 0.1, 0.85));
        let tail = part(&mut commands, frame, of(&tail()), TAIL);
        let neck = commands.spawn((ChildOf(frame), Transform::from_translation(NECK), Visibility::default())).id();
        part(&mut commands, neck, of(&head()), Vec3::ZERO);
        let lids = [false, true].map(|open| part(&mut commands, neck, of(&eyes(open)), Vec3::ZERO));
        let flap = of(&ear());
        let ears = [-1.0, 1.0].map(|side| part(&mut commands, neck, flap.clone(), Vec3::new(side * 0.62, 0.52, -0.3)));
        let thick = of(&leg());
        let legs = HIPS.map(|hip| part(&mut commands, entity, thick.clone(), hip));
        let knelt = if beast.doing == Doing::Kneels { 1.0 } else { 0.0 };
        let living = Living { at, yaw, pitch: 0.0, along: 0.0, doing: beast.doing, since: 10.0, head: 0.0, knelt, pace: 0.0, look: 0.0, steps: 0.0, frame, neck, lids, ears, legs, tree, tail };
        commands.entity(entity).insert((living, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default()));
    }
}

fn towards(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

fn turned_to(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + ((to - from + PI).rem_euclid(TAU) - PI) * (1.0 - (-rate * dt).exp())
}

/// Breathing, dozing, lifting its head, trotting off and kneeling.
#[allow(clippy::type_complexity)]
fn live(
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<&Body, With<Player>>,
    mut beasts: Query<(&Beast, &mut Living, &mut Transform, Option<&Puppet>)>,
    mut parts: Query<(&mut Transform, Option<&mut Visibility>), Without<Living>>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (beast, mut live, mut drawn, puppet) in &mut beasts {
        let tracks = place.0.site(beast.region).and_then(|site| site.tracks.as_ref());
        if live.doing != beast.doing {
            if live.doing == Doing::Trots {
                live.along = 0.0;
            }
            (live.doing, live.since) = (beast.doing, 0.0);
        }
        live.since += dt;
        let trots = beast.doing == Doing::Trots;
        if let Some(tracks) = tracks.filter(|_| trots) {
            let told = rules::flight(tracks, beast.rest) * beast.gone as f32 / 255.0;
            live.along = (live.along + rules::TROT * dt).max(told);
        }
        // One of `--motion` trots on the spot.
        let (at, yaw) = match (puppet, tracks) {
            (Some(puppet), _) => (puppet.at.xz(), puppet.yaw),
            (None, Some(tracks)) => rules::pose(tracks, beast, live.along),
            (None, None) => continue,
        };
        let ground = |p: Vec2| place.0.terrain.surface(p.x, p.y);
        let target = Vec3::new(at.x, ground(at), at.y);
        live.at = if live.at.distance(target) > 12.0 { target } else { live.at.lerp(target, 1.0 - (-9.0 * dt).exp()) };
        live.yaw = turned_to(live.yaw, yaw, if trots { 6.0 } else { 1.6 }, dt);
        // It leans with the slope it lies on.
        let ahead = turned(live.yaw, Vec2::NEG_Y);
        let slope = ((ground(at + ahead * 1.3) - ground(at - ahead * 1.3)) / 2.6).atan().clamp(-0.25, 0.25);
        live.pitch = towards(live.pitch, slope, 3.0, dt);

        let knelt = if beast.doing == Doing::Kneels { 1.0 } else { 0.0 };
        live.knelt = towards(live.knelt, knelt, 2.4, dt);
        live.pace = towards(live.pace, if trots { 1.0 } else { 0.0 }, 5.0, dt);
        // Who stands closest, which it looks at when it looks.
        let closest = heroes.iter().map(|body| body.at).min_by(|a, b| a.distance(live.at).total_cmp(&b.distance(live.at)));
        let near = closest.map(|at| (at.xz() - live.at.xz(), at.distance(live.at)));
        let watched = beast.doing == Doing::Looks || beast.doing == Doing::Kneels && near.is_some_and(|(_, far)| far < 16.0);
        let (lift, rate) = match beast.doing {
            // A twitch first, then halfway up: the sign.
            Doing::Stirs => (0.34 + (live.since * 14.0).sin() * 0.06 * (1.0 - live.since * 1.6).max(0.0), 5.0),
            Doing::Looks => (1.0, 5.5),
            Doing::Sighs => (0.12, 1.5),
            Doing::Rises | Doing::Trots => (0.72, 4.0),
            Doing::Settles => (0.45, 2.0),
            Doing::Kneels if watched && live.since > 1.6 => (0.42, 1.8),
            _ => (0.0, 1.8),
        };
        live.head = towards(live.head, lift, rate, dt);
        let turn = near.filter(|_| watched).map_or(0.0, |(way, _)| {
            let heading = (-way.x).atan2(-way.y);
            ((heading - live.yaw + PI).rem_euclid(TAU) - PI).clamp(-1.25, 1.25)
        });
        live.look = towards(live.look, turn, 3.0, dt);
        live.steps += dt * 7.5 * live.pace;

        let breath = (t * 1.5 + live.at.x).sin();
        let calm = 1.0 - live.pace;
        let bob = (live.steps * 2.0).sin().abs() * 0.09 * live.pace;
        // Down on its knees, or heaved up to leave.
        let low = live.knelt * 0.42 + if beast.doing == Doing::Dozes { 0.07 } else { 0.0 };
        drawn.translation = live.at;
        drawn.rotation = Quat::from_rotation_y(live.yaw) * Quat::from_rotation_x(live.pitch);
        if let Ok((mut frame, _)) = parts.get_mut(live.frame) {
            frame.translation.y = frame.translation.y + (bob - low - frame.translation.y) * (1.0 - (-6.0 * dt).exp()) + breath * 0.012 * calm * dt;
            frame.rotation = Quat::from_rotation_x(-live.knelt * 0.11) * Quat::from_rotation_z((live.steps).sin() * 0.025 * live.pace);
            frame.scale = Vec3::new(1.0 + breath * 0.008 * calm, 1.0 + breath * 0.022 * calm, 1.0);
        }
        if let Ok((mut neck, _)) = parts.get_mut(live.neck) {
            // Chin on the ground, or held high.
            neck.translation = NECK + Vec3::new(0.0, -0.5 + live.head * 1.0, -0.12 + live.head * 0.12);
            neck.rotation = Quat::from_rotation_y(live.look) * Quat::from_rotation_x(-0.2 + live.head * 0.42 + (live.steps * 2.0).sin() * 0.05 * live.pace);
        }
        let open = matches!(beast.doing, Doing::Looks | Doing::Rises | Doing::Trots) || beast.doing == Doing::Stirs && live.since > 0.75 || beast.doing == Doing::Kneels && watched && live.since > 1.6 && (t * 0.27).fract() > 0.3;
        for (i, lid) in live.lids.iter().enumerate() {
            if let Ok((_, Some(mut visibility))) = parts.get_mut(*lid) {
                visibility.set_if_neq(if (i == 1) == open { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        for (side, ear) in [-1.0f32, 1.0].into_iter().zip(live.ears) {
            if let Ok((mut ear, _)) = parts.get_mut(ear) {
                // Flat while it dozes, up at the first sound.
                let perk = match beast.doing {
                    Doing::Stirs | Doing::Looks => 0.15,
                    Doing::Dozes | Doing::Sighs => 1.05,
                    _ => 0.6,
                };
                let flick = if beast.doing == Doing::Stirs { (live.since * 26.0).sin() * 0.3 * (1.0 - live.since).max(0.0) } else { ((t * 0.9 + side).sin() * 8.0 - 7.0).max(0.0) * 0.25 };
                ear.rotation = ear.rotation.slerp(Quat::from_rotation_z(-side * (perk + flick)) * Quat::from_rotation_y(-side * 0.25), 1.0 - (-9.0 * dt).exp());
            }
        }
        for (i, (leg, hip)) in live.legs.into_iter().zip(HIPS).enumerate() {
            if let Ok((mut leg, _)) = parts.get_mut(leg) {
                // Opposite corners together.
                let swing = (live.steps + if i == 0 || i == 3 { 0.0 } else { PI }).sin() * live.pace;
                let front = i < 2;
                leg.translation = hip + Vec3::new(0.0, -low * 0.35 + swing.max(0.0) * 0.14 - if front { live.knelt * 0.32 } else { 0.0 }, 0.0);
                // The front ones fold back under it, as a camel kneels.
                let fold = if front { live.knelt * -1.35 } else { live.knelt * 0.25 };
                leg.rotation = Quat::from_rotation_x(swing * 0.42 + fold) * Quat::from_rotation_z(if hip.x < 0.0 { -live.knelt * 0.12 } else { live.knelt * 0.12 });
                leg.scale.y = 1.0 - live.knelt * if front { 0.3 } else { 0.5 } - if beast.doing == Doing::Dozes { 0.07 } else { 0.0 };
            }
        }
        if let Ok((mut tree, _)) = parts.get_mut(live.tree) {
            tree.rotation = Quat::from_rotation_z((t * 0.8).sin() * 0.02 + (live.steps).sin() * 0.045 * live.pace) * Quat::from_rotation_x((live.steps * 2.0).sin() * 0.03 * live.pace);
        }
        if let Ok((mut tail, _)) = parts.get_mut(live.tail) {
            tail.rotation = Quat::from_rotation_y((t * 1.1).sin() * 0.25 + (live.steps).sin() * 0.3 * live.pace);
        }
    }
}

/// Its chest rides on its back.
#[allow(clippy::type_complexity)]
fn saddle(
    mut commands: Commands,
    place: Res<Place>,
    beasts: Query<(&Beast, &Living, &Transform), (Without<Chest>, Without<Puppet>)>,
    frames: Query<&Transform, (Without<Living>, Without<Chest>)>,
    mut chests: Query<(Entity, &Chest, &Lair, &mut Transform, Option<&Raised>), Without<Living>>,
) {
    for (beast, live, root) in &beasts {
        let Some(site) = place.0.site(beast.region) else { continue };
        let Some(which) = site.finds.iter().find(|find| find.kind == FindKind::Tracks).and_then(|find| find.chest) else { continue };
        let Some((entity, chest, _, mut drawn, raised)) = chests.iter_mut().find(|(_, _, lair, ..)| lair.region == beast.region && lair.which == which) else { continue };
        let frame = frames.get(live.frame).copied().unwrap_or_default();
        let at = root.transform_point(frame.transform_point(SADDLE));
        // It faces the side it is taken from, once that is known.
        let yaw = if beast.doing == Doing::Kneels { chest.yaw } else { live.yaw - FRAC_PI_2 };
        (drawn.translation, drawn.rotation) = (at, root.rotation * frame.rotation * Quat::from_rotation_y(yaw - live.yaw));
        if raised.is_none_or(|raised| raised.0.distance_squared(at) > 0.0025) {
            commands.entity(entity).insert(Raised(at));
        }
    }
}

/// Puffs from its nose as it dozes, petals that fall as it stirs, dust under its feet.
fn breathe(
    mut commands: Commands,
    time: Res<Time>,
    beasts: Query<(&Beast, &Living, &Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    if dt == 0.0 {
        return;
    }
    let every = |rate: f32, shift: f32| ((t + shift) * rate).floor() != ((t - dt + shift) * rate).floor();
    for (beast, live, root) in &beasts {
        let mut dice = |n: i32| {
            *count = (*count + 1) % 100_000;
            hash(*count, n, 91)
        };
        let turn = Quat::from_rotation_y(live.yaw);
        let nose = root.translation + turn * Quat::from_rotation_y(live.look) * Vec3::new(0.0, 0.55 + live.head * 1.0, -3.0);
        let asleep = matches!(beast.doing, Doing::Dozes | Doing::Sighs | Doing::Kneels);
        // In time with its breath.
        if asleep && ((t * 1.5 + live.at.x) % TAU) > 3.6 && ((t * 1.5 + live.at.x) % TAU) < 4.4 && every(14.0, 0.0) {
            for side in [-1.0, 1.0] {
                let speed = turn * Vec3::new(side * 0.25 + (dice(1) - 0.5) * 0.2, -0.05, -0.55 - dice(2) * 0.3);
                spark(&mut commands, &chips, &ink, Mat::Cloud, nose + turn * Vec3::X * side * 0.22, speed, -0.25, 0.9 + dice(3) * 0.5, 0.05 + dice(4) * 0.04);
            }
        }
        // Motes over it, to be found by from afar.
        if every(2.5, 1.0) {
            let at = root.translation + turn * Vec3::new((dice(5) - 0.5) * 2.6, 2.2 + dice(6), (dice(7) - 0.5) * 3.0);
            spark(&mut commands, &chips, &ink, if dice(8) > 0.5 { Mat::Glow } else { Mat::Ice }, at, Vec3::new((dice(9) - 0.5) * 0.2, 0.25 + dice(10) * 0.25, (dice(11) - 0.5) * 0.2), -0.05, 2.0 + dice(12), 0.04);
        }
        // Petals shaken off as it stirs: the sign.
        if beast.doing == Doing::Stirs && live.since < 0.5 {
            for _ in 0..3 {
                let at = root.translation + turn * Vec3::new((dice(13) - 0.5) * 2.4, 2.1 + dice(14) * 0.9, (dice(15) - 0.5) * 3.0);
                let speed = Vec3::new((dice(16) - 0.5) * 2.4, 0.6 + dice(17) * 1.6, (dice(18) - 0.5) * 2.4);
                spark(&mut commands, &chips, &ink, [Mat::Petal, Mat::Flower, Mat::Moss][(dice(19) * 2.99) as usize], at, speed, 2.6, 1.2 + dice(20), 0.07);
            }
        }
        if beast.doing == Doing::Trots && every(7.0, 0.0) {
            for _ in 0..4 {
                let at = root.translation + turn * Vec3::new(if dice(21) > 0.5 { 1.05 } else { -1.05 }, 0.08, 1.4 - dice(22));
                let speed = Vec3::new((dice(23) - 0.5) * 1.6, 0.3 + dice(24) * 0.8, (dice(25) - 0.5) * 1.6);
                spark(&mut commands, &chips, &ink, if dice(26) > 0.5 { Mat::Path } else { Mat::Earth }, at, speed, 3.0, 0.7, 0.08);
            }
        }
    }
}
