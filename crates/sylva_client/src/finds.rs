//! The places between two heart-trees: camps under their smoke, gourds of stone to be lit, springs
//! and waystones. What they do is in `finds.rs` of the simulation.

use crate::{
    camera::Orbit,
    effects::{Chips, ring, spark, streak},
    hero::ramp,
    look::Ink,
    magic::Shines,
    meshing::{Strokes, mesh_of, standing},
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Place, SimSystems,
    finds::{BURNS, Lantern, SPRING_REACH, Solved, Spring},
    region::Regions,
    wild::Lair,
};
use sylva_worldgen::{Assembly, Find, FindKind, Mat, Part, RegionId, Terrain, VoxelModel, noise::hash};

pub struct FindsPlugin;

impl Plugin for FindsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, dress, smoke, burn, well, solved).chain().after(SimSystems));
    }
}

/// Metres of a voxel of these places.
const VOXEL: f32 = 0.06;
/// Puffs in the column of smoke over a camp, and how high it goes.
const PUFFS: usize = 16;
const HIGH: f32 = 52.0;
/// Nothing moves further than this from the camera.
const SEEN: f32 = 240.0;
const LIVELY: f32 = 60.0;

/// Part of a place, which goes with its region.
#[derive(Component)]
struct Stands(RegionId);

/// Smoke and fire, as long as the camp is kept.
#[derive(Component)]
struct Puff {
    camp: Lair,
    foot: Vec3,
    which: usize,
}

#[derive(Component)]
struct Fire(Lair);

/// The carving of a waystone, which shines once it was read.
#[derive(Component)]
struct Runes(RegionId);

#[derive(Component)]
struct Flame {
    shown: f32,
    lit: bool,
}

#[derive(Component)]
struct Pool;

fn put(out: &mut Assembly, size: [i32; 3], pivot: [f32; 3], at: Vec3, turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) {
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), at, turn, voxel));
}

fn stone(p: IVec3, salt: i32) -> Mat {
    match hash(p.x / 3 + p.z / 2, p.y / 3, salt) {
        v if v > 0.55 => Mat::RockDark,
        _ => Mat::Rock,
    }
}

/// Logs driven into the ground around a fire, sharp and leaning, with red rags at the way in.
fn camp(find: &Find) -> Assembly {
    let mut out = Assembly::default();
    let last = find.marks.len().saturating_sub(1);
    for (i, mark) in find.marks.iter().enumerate() {
        let (at, salt) = (*mark - find.at, i as i32 + (find.at.x * 3.0) as i32);
        let gate = i == 0 || i == last;
        // Each mark is a stretch of wall.
        for k in 0..5 {
            let dice = |n: i32| hash(salt, n + k * 7, 23);
            let tall = ((if gate && k == 2 { 48.0 } else { 23.0 }) + dice(1) * 14.0) as i32;
            let around = at.xz().normalize_or_zero();
            let aside = around.perp() * (k as f32 - 2.0) * 0.46;
            let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::new(around.x * 0.28 + dice(2) * 0.2 - 0.1, 1.0, around.y * 0.28 + dice(3) * 0.2 - 0.1).normalize());
            let foot = at + Vec3::new(aside.x, -0.25, aside.y);
            put(&mut out, [6, tall, 6], [3.0, 0.0, 3.0], foot, lean * Quat::from_rotation_y(dice(4) * TAU), VOXEL, |p| {
                let r = Vec2::new(p.x as f32 - 2.5, p.z as f32 - 2.5).length();
                let left = (tall - p.y) as f32;
                let tied = (p.y - tall * 3 / 5).abs() < 2;
                let wide = 2.7f32.min(left * 0.42) + if tied { 0.5 } else { 0.0 };
                (r < wide).then_some(match hash(p.x, p.y / 6, salt + p.z) {
                    _ if tied => if gate { Mat::CinnabarDark } else { Mat::Earth },
                    _ if left < 7.0 => Mat::Path,
                    v if v > 0.6 => Mat::Bark,
                    _ => Mat::BarkDark,
                })
            });
            if gate && k == 2 {
                // A rag that hangs from it.
                let top = foot + lean * Vec3::Y * tall as f32 * VOXEL * 0.6;
                put(&mut out, [9, 16, 2], [4.5, 15.0, 1.0], top + Vec3::new(around.x, 0.0, around.y) * 0.2, Quat::from_rotation_y((-around.y).atan2(around.x) + PI / 2.0), VOXEL, |p| {
                    let torn = (hash(p.x / 2, salt, 3) * 7.0) as i32;
                    (p.y > torn && p.z == (p.y / 5) % 2).then_some(if p.y > 13 { Mat::CinnabarDark } else { Mat::Cinnabar })
                });
            }
        }
    }
    // Stones around the fire, and what is left of the logs.
    for i in 0..9 {
        let turn = Quat::from_rotation_y(i as f32 * TAU / 9.0);
        put(&mut out, [7, 6, 6], [3.5, 1.5, 3.0], turn * Vec3::Z * 0.68, turn * Quat::from_rotation_x(hash(i, 2, 9) * 0.5), VOXEL, |p| {
            let r = (Vec3::new(p.x as f32 - 3.0, p.y as f32 - 2.5, p.z as f32 - 2.5) / Vec3::new(3.6, 3.1, 3.1)).length();
            (r < 1.0).then_some(stone(p, i))
        });
    }
    for i in 0..5 {
        let turn = Quat::from_rotation_y(i as f32 * TAU / 5.0 + 0.4) * Quat::from_rotation_x(-0.75);
        put(&mut out, [4, 14, 4], [2.0, 0.0, 2.0], turn * Vec3::new(0.0, -0.55, 0.0) + Vec3::Y * 0.55, turn, VOXEL, |p| {
            let r = Vec2::new(p.x as f32 - 1.5, p.z as f32 - 1.5).length();
            (r < 2.0).then_some(if p.y > 8 { Mat::Ink } else { Mat::BarkDark })
        });
    }
    out
}

fn embers() -> Assembly {
    let mut out = Assembly::default();
    for i in 0..7 {
        let dice = |n: i32| hash(i, n, 41);
        let tall = 6 + (dice(1) * 10.0) as i32;
        let turn = Quat::from_rotation_y(dice(2) * TAU) * Quat::from_rotation_x(dice(3) * 0.35);
        let at = Quat::from_rotation_y(i as f32 * TAU / 7.0) * Vec3::Z * 0.2 * (i % 3) as f32;
        put(&mut out, [6, tall, 6], [3.0, 0.0, 3.0], at, turn, VOXEL, |p| {
            let t = p.y as f32 / tall as f32;
            let r = Vec2::new(p.x as f32 - 2.5, p.z as f32 - 2.5).length();
            (r < 2.8 * (1.0 - t).powf(0.7)).then_some(if r < 1.3 && t < 0.6 { Mat::Flame } else { Mat::Ember })
        });
    }
    out
}

fn puff() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [11, 11, 11], [5.5; 3], Vec3::ZERO, Quat::IDENTITY, 0.1, |p| {
        let q = p.as_vec3() - 5.0;
        let lumps = (q.x * 0.9).sin() * (q.y * 1.1 + 1.0).sin() * (q.z * 0.8 + 2.0).sin();
        (q.length() + lumps * 1.8 < 4.6).then_some(if q.y > 2.0 { Mat::RockDark } else { Mat::BarkDark })
    });
    out
}

/// A pillar of stone that carries a gourd: gourds hang from the heart-trees, and this is where
/// they were copied.
fn pillar() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [16, 5, 16], [8.0, 2.0, 8.0], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let r = Vec2::new(p.x as f32 - 7.5, p.z as f32 - 7.5).length();
        (r < 7.8 - p.y as f32 * 0.5).then(|| if p.y == 4 && hash(p.x / 2, 1, p.z / 2) > 0.6 { Mat::Moss } else { stone(p, 1) })
    });
    put(&mut out, [10, 13, 10], [5.0, 0.0, 5.0], Vec3::Y * 0.15, Quat::from_rotation_y(0.4), VOXEL, |p| {
        let q = (p.xz().as_vec2() - 4.5).abs();
        let wide = if p.y > 10 { 4.8 } else { 3.1 };
        (q.x.max(q.y) < wide && q.x + q.y < wide * 1.6).then(|| stone(p, 2))
    });
    out
}

/// Dark stone, or light behind a red skin.
fn gourd(lit: bool) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [13, 21, 13], [6.5, 0.0, 6.5], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let (y, q) = (p.y as f32, p.xz().as_vec2() - 6.0);
        let round = |middle: f32, wide: f32| (wide * wide - (y - middle).powi(2)).max(0.0).sqrt();
        let wide = round(5.4, 6.1).max(round(14.0, 4.0)).max(if y > 16.0 { 1.4 } else { 0.0 });
        let r = q.length();
        if r > wide {
            return None;
        }
        let rib = (q.y.atan2(q.x) * 4.0).cos() > 0.72;
        Some(match () {
            _ if !lit => if rib || y > 17.0 || (9.0..11.5).contains(&y) { Mat::RockDark } else { Mat::Rock },
            _ if y > 17.0 => Mat::BarkDark,
            _ if (9.0..11.5).contains(&y) => Mat::CinnabarDark,
            _ if rib => Mat::Cinnabar,
            _ => Mat::Glow,
        })
    });
    out
}

/// How high the water of a spring is over its middle: above all the ground it covers.
fn brim(terrain: &Terrain, at: Vec3) -> f32 {
    let high = (0..24).map(|i| at.xz() + Vec2::from_angle(i as f32 * TAU / 12.0) * if i < 12 { 1.0 } else { 1.9 }).map(|p| terrain.surface(p.x, p.y)).fold(at.y, f32::max);
    high - at.y + 0.1
}

/// Rocks around the water, each down to its own ground.
fn rim(terrain: &Terrain, at: Vec3) -> Assembly {
    let mut out = Assembly::default();
    let brim = brim(terrain, at);
    for i in 0..13 {
        let dice = |n: i32| hash(i, n + (at.x * 7.0) as i32, 61);
        let turn = Quat::from_rotation_y((i as f32 + dice(1) * 0.4) * TAU / 13.0);
        let to = turn * Vec3::Z * (2.05 + dice(2) * 0.25);
        let ground = terrain.surface(at.x + to.x, at.z + to.z) - at.y;
        let top = brim + 0.08 + dice(3) * 0.3;
        let tall = (((top - ground + 0.35) / 0.08).ceil() as i32).max(5);
        put(&mut out, [15, tall, 11], [7.5, 0.0, 5.5], to.with_y(top - tall as f32 * 0.08), turn * Quat::from_rotation_z((dice(4) - 0.5) * 0.24), 0.08, |p| {
            let t = p.y as f32 / tall as f32;
            let q = Vec2::new((p.x as f32 - 7.0) / 7.4, (p.z as f32 - 5.0) / 5.4);
            let wide = 1.0 - (t - 0.72).max(0.0) * 1.3;
            (q.length() + (hash(p.x / 3, p.y / 3, p.z / 3 + i) - 0.5) * 0.2 < wide).then(|| if p.y > tall - 3 && hash(p.x / 3, i, p.z / 3) > 0.45 { Mat::Moss } else { stone(p, i) })
        });
    }
    // One stands higher, and the water comes from under it.
    let turn = Quat::from_rotation_y(dice_of(at) * TAU);
    put(&mut out, [16, 26, 12], [8.0, 6.0, 6.0], turn * Vec3::Z * 2.15 + Vec3::Y * brim, turn * Quat::from_rotation_x(0.12), 0.08, |p| {
        let t = p.y as f32 / 26.0;
        let q = Vec2::new((p.x as f32 - 7.5) / (7.6 - t * 3.6), (p.z as f32 - 5.5) / (5.8 - t * 2.4));
        let mouth = Vec2::new(p.x as f32 - 7.5, p.y as f32 - 9.0).length() < 2.6 && p.z < 5;
        (q.length() + (hash(p.x / 4, p.y / 4, p.z / 4) - 0.5) * 0.25 < 1.0).then(|| match () {
            _ if mouth => Mat::Sprout,
            _ if t > 0.88 => Mat::Moss,
            _ => stone(p, 77),
        })
    });
    out
}

fn dice_of(at: Vec3) -> f32 {
    hash(at.x as i32, 5, at.z as i32)
}

fn water() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [44, 3, 44], [22.0, 3.0, 22.0], Vec3::ZERO, Quat::IDENTITY, 0.1, |p| {
        let q = p.xz().as_vec2() - 21.5;
        let r = q.length();
        let wave = (r * 0.75 + (q.y.atan2(q.x) * 3.0).sin() * 0.8).sin();
        (r < 21.5).then_some(match () {
            _ if p.y < 2 => Mat::Water,
            _ if wave > 0.93 && hash(p.x / 3, 3, p.z / 3) > 0.35 => Mat::Sprout,
            _ if hash(p.x / 2, 9, p.z / 2) > 0.965 => Mat::Flower,
            _ => Mat::Water,
        })
    });
    // Leaves that float on it.
    for (i, (x, z, wide)) in [(0.9f32, 0.8f32, 4.6f32), (-1.1, 0.3, 3.6), (0.2, -1.2, 4.0)].into_iter().enumerate() {
        put(&mut out, [10, 1, 10], [5.0, 0.0, 5.0], Vec3::new(x, 0.02, z), Quat::from_rotation_y(i as f32 * 2.0), 0.08, |p| {
            let q = p.xz().as_vec2() - 4.5;
            (q.length() < wide && q.y.atan2(q.x).abs() > 0.35).then_some(if q.length() > wide - 1.0 { Mat::LeafMid } else { Mat::LeafLight })
        });
    }
    out
}

/// A tall slab, and the signs cut in it: a tree between two rivers, with four stars.
fn slab(runes: bool) -> Assembly {
    let mut out = Assembly::default();
    const SIGNS: [&str; 17] = [
        "......#......", ".....#.#.....", "....#...#....", "...#..#..#...", ".....#.#.....", "...##...##...", "..#...#...#..", "......#......", "......#......",
        "...#######...", ".............", ".............", ".##..##..##..", "#..##..##..##", ".............", "..##..##..##.", "##..##..##..#",
    ];
    let lean = Quat::from_rotation_z(0.05) * Quat::from_rotation_x(-0.04);
    put(&mut out, [27, 52, 13], [13.5, 6.0, 6.5], Vec3::ZERO, lean, VOXEL, |p| {
        let (x, y) = (p.x as f32 - 13.0, p.y as f32);
        let half = 12.2 - y * 0.055 + (y * 0.31).sin() * 0.5 - ((y - 44.0).max(0.0) * 0.62 + x * 0.12).max(0.0);
        let deep = 5.2 - y * 0.03;
        let z = p.z as f32 - 6.0;
        if x.abs() > half || z.abs() > deep || x.abs() / half + z.abs() / deep > 1.72 {
            return None;
        }
        // On both faces.
        let dot = |face: f32| {
            let (i, j) = ((x * face + 13.0) as i32 / 2, (47 - p.y) / 2);
            SIGNS.get(j as usize).filter(|_| p.y <= 47).and_then(|row| row.as_bytes().get(i as usize)).is_some_and(|dot| *dot == b'#')
        };
        let front = (deep - z.abs()) < 1.0 && dot(z.signum());
        if runes {
            return front.then_some(Mat::Sprout);
        }
        Some(match () {
            _ if front => Mat::Ink,
            _ if y < 13.0 && hash(p.x / 3, p.y / 3, p.z / 3) > 0.3 + y * 0.05 => Mat::Moss,
            _ if y > 45.0 && hash(p.x / 3, 8, p.z / 3) > 0.4 => Mat::Moss,
            _ => stone(p, 13),
        })
    });
    if !runes {
        for i in 0..7 {
            let turn = Quat::from_rotation_y(i as f32 * TAU / 7.0 + 0.3);
            put(&mut out, [11, 8, 8], [5.5, 3.0, 4.0], turn * Vec3::Z * (0.95 + hash(i, 1, 4) * 0.25), turn, VOXEL, |p| {
                let r = (Vec3::new(p.x as f32 - 5.0, p.y as f32 - 3.0, p.z as f32 - 3.5) / Vec3::new(5.6, 3.8, 4.0)).length();
                (r < 1.0).then(|| if p.y > 5 { Mat::Moss } else { stone(p, i + 30) })
            });
        }
    }
    out
}

#[derive(Default)]
struct Shapes {
    embers: Handle<Mesh>,
    puff: Handle<Mesh>,
    slab: Handle<Mesh>,
    runes: Handle<Mesh>,
}

/// Camps and stones come with their region.
#[allow(clippy::too_many_arguments)]
fn stand(
    mut commands: Commands,
    place: Res<Place>,
    old: Query<(Entity, &Stands)>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shapes: Local<Option<Shapes>>,
) {
    if !place.is_changed() {
        return;
    }
    for (entity, _) in old.iter().filter(|(_, stands)| place.0.site(stands.0).is_none()) {
        commands.entity(entity).despawn();
    }
    let ink = || MeshMaterial3d(ink.0.clone());
    for site in place.0.sites().filter(|site| !old.iter().any(|(_, stands)| stands.0 == site.id)) {
        let shapes = shapes.get_or_insert_with(|| {
            let mut cut = |shape: Assembly| meshes.add(mesh_of(&shape));
            Shapes { embers: cut(embers()), puff: cut(puff()), slab: cut(slab(false)), runes: cut(slab(true)) }
        });
        for find in &site.finds {
            let foot = Transform::from_translation(find.at);
            match (find.kind, find.chest) {
                (FindKind::Camp, Some(which)) => {
                    let camp = Lair { region: site.id, which };
                    commands.spawn((Stands(site.id), Mesh3d(meshes.add(standing(&self::camp(find), Strokes::Short).build())), ink(), foot));
                    commands.spawn((Stands(site.id), Fire(camp), Shines(0.0), Mesh3d(shapes.embers.clone()), ink(), foot, NotShadowCaster));
                    for which in 0..PUFFS {
                        commands.spawn((Stands(site.id), Puff { camp, foot: find.at, which }, Landmark, Mesh3d(shapes.puff.clone()), ink(), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
                    }
                }
                (FindKind::Waystone, _) => {
                    let foot = foot.with_rotation(Quat::from_rotation_y(find.yaw));
                    commands.spawn((Stands(site.id), Mesh3d(shapes.slab.clone()), ink(), foot));
                    // A hair larger, so that it covers the dark ones.
                    commands.spawn((Stands(site.id), Runes(site.id), Shines(0.0), Mesh3d(shapes.runes.clone()), ink(), foot.with_scale(Vec3::ZERO), NotShadowCaster));
                }
                _ => {}
            }
        }
    }
}

/// Lanterns and springs are part of the rules: they only need a body.
#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    place: Res<Place>,
    lanterns: Query<(Entity, &Lantern), Added<Lantern>>,
    springs: Query<(Entity, &Spring), Added<Spring>>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shapes: Local<Option<[Handle<Mesh>; 4]>>,
) {
    if lanterns.is_empty() && springs.is_empty() {
        return;
    }
    let [pillar, dark, lit, water] = shapes.get_or_insert_with(|| [pillar(), gourd(false), gourd(true), water()].map(|shape| meshes.add(mesh_of(&shape)))).clone();
    let ink = || MeshMaterial3d(ink.0.clone());
    for (entity, lantern) in &lanterns {
        let turn = Quat::from_rotation_y(dice_of(lantern.at) * TAU);
        commands.entity(entity).insert((Mesh3d(pillar.clone()), ink(), Transform::from_translation(lantern.at).with_rotation(turn), Visibility::default(), Shines(0.0))).with_children(|on| {
            let top = Transform::from_xyz(0.0, 0.92, 0.0);
            on.spawn((Mesh3d(dark.clone()), ink(), top));
            on.spawn((Flame { shown: 0.0, lit: lantern.done }, Mesh3d(lit.clone()), ink(), top.with_scale(Vec3::ZERO), NotShadowCaster));
        });
    }
    for (entity, spring) in &springs {
        let terrain = place.0.terrain;
        let brim = brim(&terrain, spring.at);
        commands.entity(entity).insert((Mesh3d(meshes.add(standing(&rim(&terrain, spring.at), Strokes::Short).build())), ink(), Transform::from_translation(spring.at), Visibility::default(), Shines(0.0))).with_children(|on| {
            on.spawn((Pool, Mesh3d(water.clone()), ink(), Transform::from_xyz(0.0, brim, 0.0), NotShadowCaster));
        });
    }
}

/// Whether something happens during this moment that happens `rate` times in a second.
fn every(t: f32, dt: f32, rate: f32) -> bool {
    (t * rate).floor() != ((t - dt) * rate).floor()
}

/// Smoke stands over a camp until it is beaten, and its fire goes out with it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn smoke(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<&Transform, With<Camera3d>>,
    chests: Query<(&Lair, &sylva_sim::loot::Chest)>,
    mut puffs: Query<(&Puff, &mut Transform), Without<Camera3d>>,
    mut fires: Query<(&Fire, &mut Shines, &mut Transform), (Without<Puff>, Without<Camera3d>)>,
    mut left: Local<std::collections::HashMap<Lair, f32>>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (fire, mut shines, mut drawn) in &mut fires {
        let kept = chests.iter().any(|(lair, chest)| *lair == fire.0 && chest.seal.is_some());
        let burns = left.entry(fire.0).or_insert(if kept { 1.0 } else { 0.0 });
        *burns = (*burns + if kept { dt } else { -dt / 5.0 }).clamp(0.0, 1.0);
        if drawn.translation.distance(camera.translation) > SEEN {
            continue;
        }
        let beat = 1.0 + (t * 11.0 + drawn.translation.x).sin() * 0.07 + (t * 17.3).sin() * 0.05;
        shines.0 = *burns * 4.6 * beat;
        drawn.scale = Vec3::new(1.35, 1.7 * beat, 1.35) * burns.max(0.001);
        drawn.rotation = Quat::from_rotation_y((t * 1.7).sin() * 0.2);
        if *burns > 0.3 && drawn.translation.distance(camera.translation) < LIVELY && every(t, dt, 7.0) {
            *count = (*count + 1) % 100_000;
            let dice = |n: i32| hash(*count, n, 19);
            let at = drawn.translation + Vec3::new(dice(1) - 0.5, 0.5, dice(2) - 0.5) * 0.7;
            spark(&mut commands, &chips, &ink, if dice(3) > 0.4 { Mat::Ember } else { Mat::Flame }, at, Vec3::new(dice(4) - 0.5, 1.4 + dice(5) * 1.4, dice(6) - 0.5), 0.0, 1.3 + dice(7), 0.05);
        }
    }
    for (puff, mut drawn) in &mut puffs {
        let burns = left.get(&puff.camp).copied().unwrap_or(0.0);
        if burns == 0.0 || puff.foot.distance(camera.translation) > SEEN * 1.6 {
            if drawn.scale != Vec3::ZERO {
                drawn.scale = Vec3::ZERO;
            }
            continue;
        }
        let i = puff.which as f32;
        let k = (t * 0.05 + i / PUFFS as f32 + puff.foot.x * 0.13).rem_euclid(1.0);
        let drift = Vec3::new(k.powf(1.6) * 14.0 + (k * 7.0 + i).sin() * 0.5 * k, 1.2 + k * HIGH, (k * 5.0 + i * 2.0).cos() * 0.6 * k + k * k * 5.0);
        // Thin where it leaves the fire and where it ends.
        let size = (0.7 + k.powf(0.8) * 5.2) * ramp(0.0, 0.04, k) * (1.0 - ramp(0.72, 1.0, k)) * burns;
        *drawn = Transform::from_translation(puff.foot + drift).with_rotation(Quat::from_euler(EulerRot::YXZ, i + t * 0.1, i * 2.0, 0.0)).with_scale(Vec3::splat(size));
    }
}

/// The flame of a lantern sinks with the time it has left, and trembles before it goes out.
fn burn(mut commands: Commands, time: Res<Time>, mut lanterns: Query<(&Lantern, &mut Shines, &Children)>, mut flames: Query<(&mut Flame, &mut Transform)>, chips: Res<Chips>, ink: Res<Ink>, mut count: Local<i32>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (lantern, mut shines, children) in &mut lanterns {
        for child in children.iter() {
            let Ok((mut flame, mut drawn)) = flames.get_mut(child) else { continue };
            let top = lantern.at + Vec3::Y * 1.4;
            if lantern.is_lit() && !flame.lit {
                ring(&mut commands, &chips, &ink, &[Mat::Glow, Mat::Flower], top, Vec3::Y, 16, 3.4, 0.4, 0.34);
            }
            if !lantern.is_lit() && flame.lit {
                // It went out.
                for i in 0..9 {
                    let dice = |n: i32| hash(i, n, 91);
                    spark(&mut commands, &chips, &ink, Mat::RockDark, top, Vec3::new(dice(1) - 0.5, 1.0 + dice(2), dice(3) - 0.5), 0.0, 1.0 + dice(4) * 0.7, 0.08);
                }
            }
            flame.lit = lantern.is_lit();
            let share = if lantern.done { 1.0 } else { lantern.left / BURNS };
            let worry = if share < 0.35 { (t * 24.0).sin() * 0.5 + 0.5 } else { 1.0 };
            let wanted = flame.lit as i32 as f32;
            flame.shown += (wanted - flame.shown) * (1.0 - (-14.0 * dt).exp());
            drawn.scale = Vec3::splat(if flame.shown < 0.02 { 0.0 } else { 1.03 * flame.shown });
            shines.0 = flame.shown * (1.4 + share * 1.8) * (0.55 + 0.45 * worry);
            if flame.lit && every(t + lantern.at.x, dt, if lantern.done { 2.0 } else { 3.0 + share * 9.0 }) {
                *count = (*count + 1) % 100_000;
                let dice = |n: i32| hash(*count, n, 67);
                spark(&mut commands, &chips, &ink, if dice(1) > 0.4 { Mat::Glow } else { Mat::Flower }, top + Vec3::new(dice(2) - 0.5, 0.3, dice(3) - 0.5) * 0.5, Vec3::Y * (0.6 + dice(4)), 0.0, 1.0, 0.045);
            }
        }
    }
}

/// The water sinks as somebody drinks, and rises again.
#[allow(clippy::too_many_arguments)]
fn well(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    camera: Single<&Transform, With<Camera3d>>,
    mut springs: Query<(&Spring, &mut Shines, &Children)>,
    mut pools: Query<&mut Transform, (With<Pool>, Without<Camera3d>)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (spring, mut shines, children) in &mut springs {
        if spring.at.distance(camera.translation) > LIVELY {
            shines.0 = 0.0;
            continue;
        }
        let brim = brim(&place.0.terrain, spring.at);
        for child in children.iter() {
            if let Ok(mut pool) = pools.get_mut(child) {
                pool.translation.y = brim - (1.0 - spring.full()) * 0.16 + (t * 1.3).sin() * 0.012;
                pool.rotation = Quat::from_rotation_y((t * 0.12).sin() * 0.25);
            }
        }
        shines.0 = spring.full() * 2.2 + if spring.drunk { 1.2 } else { 0.0 };
        let rate = if spring.drunk { 30.0 } else { 5.0 * spring.full() };
        if every(t + spring.at.x, dt, rate) {
            *count = (*count + 1) % 100_000;
            let dice = |n: i32| hash(*count, n, 47);
            let out = Vec2::from_angle(dice(1) * TAU) * dice(2).sqrt() * SPRING_REACH * 0.8;
            let at = spring.at + Vec3::new(out.x, brim + 0.05, out.y);
            let mat = [Mat::Sprout, Mat::Flower, Mat::Glow][*count as usize % 3];
            spark(&mut commands, &chips, &ink, mat, at, Vec3::Y * (0.4 + dice(3) * if spring.drunk { 1.8 } else { 0.5 }), 0.0, 1.2 + dice(4) * 0.7, 0.045 + dice(5) * 0.03);
        }
    }
}

/// What it looks like when a place gives what it had.
#[allow(clippy::too_many_arguments)]
fn solved(
    mut commands: Commands,
    time: Res<Time>,
    regions: Res<Regions>,
    mut news: MessageReader<Solved>,
    mut runes: Query<(&Runes, &mut Shines, &mut Transform)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
) {
    for found in news.read() {
        let shades = match found.kind {
            FindKind::Waystone => [Mat::Sprout, Mat::Flower],
            _ => [Mat::Glow, Mat::Flower],
        };
        ring(&mut commands, &chips, &ink, &shades, found.at + Vec3::Y * 0.4, Vec3::Y, 30, 7.0, 0.7, 0.55);
        for i in 0..46 {
            let dice = |n: i32| hash(i, n, 53);
            let out = Vec2::from_angle(dice(1) * TAU) * (0.5 + dice(2) * 1.2);
            let from = found.at + Vec3::new(out.x, dice(3) * 1.4, out.y);
            streak(&mut commands, &chips, &ink, shades[i as usize % 2], from, from + Vec3::Y * (0.8 + dice(4) * 2.4), 0.045, 0.5 + dice(5) * 0.9);
        }
        orbit.shake = orbit.shake.max(0.3);
    }
    let t = time.elapsed_secs();
    for (rune, mut shines, mut drawn) in &mut runes {
        let read = regions.read.contains(&rune.0) as i32 as f32;
        shines.0 += (read * (2.2 + (t * 1.4).sin() * 0.4) - shines.0) * (1.0 - (-3.0 * time.delta_secs()).exp());
        drawn.scale = if read > 0.0 { Vec3::new(1.004, 1.0, 1.03) } else { Vec3::ZERO };
    }
}
