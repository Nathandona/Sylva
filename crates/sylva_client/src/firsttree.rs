//! The First Tree as it is seen: the tree itself, from as far as one likes, the walls of roots of
//! the last place, the roots that close the way in and die back one by one, and the clipped trees
//! and hedges of the avenue. The garden of the Gardener is dressed by `garden.rs`. Where all of it stands is `first_tree.rs` of the world.

use crate::{
    look::{Ink, SUN_ONLY},
    meshing::{Strokes, standing},
    stream::{Landmark, Triangles, sent},
};
use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{Place, SimSystems, ending::progress, region::Regions};
use sylva_worldgen::{
    Assembly, Mat, Part, Terrain, VoxelModel,
    first_tree::{ARENA_AT, AVENUE_END, BED, GATE_AT, Last, STAIR, TALL, TRUNK, WAY_IN, avenue_trees, hedges},
    noise::hash,
};

pub struct FirstTreePlugin;

impl Plugin for FirstTreePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (raise, seal, far).chain().after(SimSystems));
    }
}

/// Further than this the tree is drawn at this distance, smaller, so that it never leaves the sky.
const FARTHEST: f32 = 620.0;
/// And never smaller than this share of itself.
const SMALLEST: f32 = 0.55;
/// Closer than this it is drawn with all its detail.
const CLOSE: f32 = 150.0;

/// The tree, its two shapes, and where its foot is.
#[derive(Component)]
struct Tree {
    fine: (Handle<Mesh>, Triangles),
    rough: (Handle<Mesh>, Triangles),
    foot: Vec3,
}

/// The roots across the way in, for this many broken and open or not.
#[derive(Component)]
struct Seal(usize, bool);

pub(crate) fn put(out: &mut Assembly, size: [i32; 3], pivot: [f32; 3], at: Vec3, turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) {
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), at, turn, voxel));
}

fn bark(p: IVec3, salt: i32) -> Mat {
    match hash((p.x + p.z * 2) / 2, p.y / 7, salt) {
        v if v > 0.66 => Mat::Bark,
        v if v < 0.1 => Mat::MossDark,
        _ => Mat::BarkDark,
    }
}

/// A limb from `a` to `b`, so thick at each end, in metres.
pub(crate) fn limb(out: &mut Assembly, a: Vec3, b: Vec3, thick: f32, thin: f32, voxel: f32, salt: i32, skin: fn(IVec3, i32) -> Mat) {
    let way = b - a;
    let long = way.length() / voxel;
    let wide = (thick.max(thin) / voxel).ceil() as i32 * 2 + 1;
    let middle = wide as f32 / 2.0;
    put(out, [wide, long.ceil() as i32 + 1, wide], [middle, 0.0, middle], a, Quat::from_rotation_arc(Vec3::Y, way.normalize()), voxel, |p| {
        let t = (p.y as f32 / long).min(1.0);
        let r = Vec2::new(p.x as f32 + 0.5 - middle, p.z as f32 + 0.5 - middle).length();
        (r * voxel < thick + (thin - thick) * t).then(|| skin(p, salt))
    });
}

/// A flat cloud of leaves, as old paintings draw the crown of a pine.
pub(crate) fn pad(out: &mut Assembly, at: Vec3, wide: f32, high: f32, voxel: f32, salt: i32) {
    let (w, h) = ((wide / voxel).ceil() as i32 + 2, (high / voxel).ceil() as i32 + 2);
    let middle = Vec3::new(w as f32, h as f32 * 0.6, w as f32);
    put(out, [w * 2, h * 2, w * 2], middle.into(), at, Quat::from_rotation_y(salt as f32), voxel, |p| {
        let q = (p.as_vec3() + 0.5 - middle) * voxel;
        let angle = q.z.atan2(q.x);
        // Scalloped at the edge, domed above, nearly flat below.
        let edge = wide * (1.0 + 0.11 * (angle * 7.0 + salt as f32).sin() + 0.06 * (angle * 17.0).cos());
        let tall = if q.y > 0.0 { high } else { high * 0.35 };
        let lumps = (q.x * 0.55 + salt as f32).sin() * (q.z * 0.6).sin() * 0.12;
        if (q.x * q.x + q.z * q.z) / (edge * edge) + (q.y / tall).powi(2) > 1.0 + lumps {
            return None;
        }
        let speck = hash(p.x / 2 + salt, p.y, p.z / 2);
        Some(match q.y / high {
            v if v > 0.55 => if speck > 0.6 { Mat::LeafLight } else { Mat::LeafMid },
            v if v > 0.1 => if speck > 0.75 { Mat::LeafLight } else if speck > 0.3 { Mat::LeafMid } else { Mat::LeafDark },
            _ => Mat::LeafDark,
        })
    });
}

/// The First Tree, about its foot. `voxel` is the size of the voxels of its trunk.
fn tree(last: &Last, voxel: f32) -> Assembly {
    let mut out = Assembly::default();
    let axis = Vec3::new(last.axis.x, 0.0, last.axis.y);
    // Five old trunks wound around one another, wide at the foot.
    let tall = TALL * 0.66;
    let strand = |i: i32, y: f32| {
        let t = y / tall;
        let angle = i as f32 / 5.0 * TAU + t * 3.6;
        let out = TRUNK * (0.5 - 0.2 * t) + (1.0 - t * 3.0).max(0.0).powi(2) * 1.4;
        let lean = Vec3::new((t * 3.1).sin() * 1.6, 0.0, (t * 2.3).sin() * 1.2);
        Vec3::new(angle.cos() * out, y, angle.sin() * out) + lean * t
    };
    for i in 0..5 {
        const STEPS: i32 = 9;
        for k in 0..STEPS {
            let (a, b) = (k as f32 / STEPS as f32, (k + 1) as f32 / STEPS as f32);
            let thick = |t: f32| TRUNK * (0.47 - 0.27 * t);
            limb(&mut out, strand(i, a * tall - 0.6), strand(i, b * tall + 0.3), thick(a), thick(b), voxel, i * 17 + 3, bark);
        }
    }
    // Great roots that hold the ground. Those towards the arena stay short.
    for i in 0..11 {
        let angle = i as f32 / 11.0 * TAU + 0.3;
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        let far = if way.dot(axis) > 0.25 { TRUNK + 1.0 } else { TRUNK + 6.0 + hash(i, 2, 5) * 7.0 };
        let knee = way * (TRUNK * 0.95) + Vec3::Y * (1.8 + hash(i, 3, 5) * 2.2);
        limb(&mut out, way * (TRUNK * 0.4) + Vec3::Y * 11.0, knee, 1.7, 1.4, voxel, i + 40, bark);
        limb(&mut out, knee, way * far - Vec3::Y * 0.6, 1.4, 0.45, voxel, i + 60, bark);
    }
    // Limbs that reach out flat, each with its clouds.
    for i in 0..13 {
        let t = i as f32 / 13.0;
        let angle = i as f32 * 2.4;
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        let from = strand(i % 5, tall * (0.62 + t * 0.38));
        let reach = 27.0 - t * 14.0 + hash(i, 5, 7) * 6.0;
        let bend = from + way * reach * 0.5 + Vec3::Y * (2.0 + hash(i, 6, 7) * 5.0);
        let end = from + way * reach + Vec3::Y * (4.0 + hash(i, 8, 7) * 6.0);
        limb(&mut out, from, bend, 2.2 - t, 1.4 - t * 0.6, voxel, i + 80, bark);
        limb(&mut out, bend, end, 1.4 - t * 0.6, 0.7, voxel, i + 90, bark);
        pad(&mut out, end + Vec3::Y * 1.2, 11.5 - t * 3.0, 4.4, voxel * 1.5, i);
        pad(&mut out, bend + Vec3::Y * 2.4 + way.cross(Vec3::Y) * 4.0, 7.0 - t * 2.0, 3.0, voxel * 1.5, i + 20);
    }
    for (i, (at, wide)) in [(Vec3::new(0.0, TALL - 9.0, 0.0), 17.0), (Vec3::new(6.0, TALL - 3.0, -3.0), 10.0), (Vec3::new(-7.0, TALL - 15.0, 5.0), 13.0)].into_iter().enumerate() {
        limb(&mut out, strand(i as i32 * 2, tall - 1.0), at, 2.4, 0.8, voxel, i as i32 + 110, bark);
        pad(&mut out, at + Vec3::Y * 1.5, wide, 6.0, voxel * 1.5, i as i32 + 50);
    }
    out
}

/// The bed under the trunk where the last seed goes: a ring of small lights in the roots.
fn bed(terrain: &Terrain, last: &Last) -> Assembly {
    let mut out = Assembly::default();
    for i in 0..16 {
        let at = last.at(BED, 0.0) + Vec2::from_angle(i as f32 / 16.0 * TAU) * 1.9;
        let foot = Vec3::new(at.x, terrain.surface(at.x, at.y), at.y);
        let tall = 2 + (hash(i, 9, 2) * 4.0) as i32;
        put(&mut out, [3, tall, 3], [1.5, 0.0, 1.5], foot, Quat::from_rotation_y(i as f32), 0.14, |p| {
            (p.y == tall - 1 || (p.x == 1 && p.z == 1)).then_some(if p.y == tall - 1 { Mat::Sprout } else { Mat::MossDark })
        });
    }
    out
}

/// The roots that make one circle of walls: posts that twist, and boughs from one to the next.
fn wall(terrain: &Terrain, posts: &[Vec2]) -> Assembly {
    let mut out = Assembly::default();
    let foot = |p: Vec2| Vec3::new(p.x, terrain.surface(p.x, p.y) - 0.3, p.y);
    for (i, post) in posts.iter().enumerate() {
        let salt = (post.x * 3.0 + post.y * 7.0) as i32;
        let dice = |n: i32| hash(salt, n, 71);
        // Low along the stair down to the garden, where the camera looks over them.
        let stair = (ARENA_AT..STAIR.1 + 4.0).contains(&terrain.last().measure(*post).0);
        let high = (1.7 + dice(1) * 1.3 + if i % 7 == 3 { 1.8 } else { 0.0 }) * if stair { 0.5 } else { 1.0 };
        let lean = Vec3::new(dice(2) - 0.5, 0.0, dice(3) - 0.5) * 0.9;
        let knee = foot(*post) + Vec3::Y * high * 0.55 + lean;
        let top = foot(*post) + Vec3::Y * high - lean * 0.4;
        limb(&mut out, foot(*post), knee, 1.15, 0.8, 0.28, salt, bark);
        limb(&mut out, knee, top, 0.8, 0.22, 0.28, salt + 1, bark);
        // To the next one, unless a way in lies between them.
        let next = posts.iter().skip(i + 1).chain(posts.iter().take(i)).next();
        if let Some(next) = next.filter(|next| next.distance(*post) < 3.0) {
            limb(&mut out, knee, foot(*next) + Vec3::Y * (0.5 + dice(4) * 1.2), 0.4, 0.3, 0.28, salt + 2, bark);
        }
    }
    out
}

/// The avenue: two rows of great trees pruned exactly alike and clipped hedges, in too good an
/// order, growing stiller and paler towards the gate. `pale` is the half next to it.
fn avenue(terrain: &Terrain, last: &Last, pale: bool) -> Assembly {
    let mut out = Assembly::default();
    let stood = |p: Vec2| Vec3::new(p.x, terrain.surface(p.x, p.y) - 0.2, p.y);
    let near = |p: Vec2| last.measure(p).0 < (WAY_IN + AVENUE_END) / 2.0;
    let skin: fn(IVec3, i32) -> Mat = if pale { |p, salt| if hash(p.x, p.y / 6, p.z + salt) > 0.5 { Mat::Rock } else { Mat::RockDark } } else { bark };
    let (under, over) = if pale { (Mat::RockDark, Mat::Rock) } else { (Mat::LeafDark, Mat::LeafMid) };
    let side = Vec3::new(-last.axis.y, 0.0, last.axis.x);
    for at in avenue_trees(last).into_iter().filter(|p| near(*p) == pale) {
        let foot = stood(at);
        let inward = side * -last.measure(at).1.signum();
        limb(&mut out, foot, foot + Vec3::Y * 8.6, 0.85, 0.42, 0.2, 3, skin);
        // Three arms a side, each ending in one flat disc, every tree the same.
        for (high, reach, wide) in [(3.6, 2.6, 1.7), (5.8, 2.0, 1.45), (7.8, 1.2, 1.2)] {
            for way in [inward, -inward] {
                let from = foot + Vec3::Y * (high - 0.7);
                let end = foot + Vec3::Y * high + way * reach;
                limb(&mut out, from, end, 0.26, 0.17, 0.16, 5, skin);
                disc(&mut out, end + Vec3::Y * 0.3, wide, under, over);
            }
        }
        disc(&mut out, foot + Vec3::Y * 9.0, 1.5, under, over);
    }
    for at in hedges(last).into_iter().filter(|p| near(*p) == pale) {
        let turn = Quat::from_rotation_y((-last.axis.y).atan2(last.axis.x));
        put(&mut out, [8, 9, 6], [4.0, 0.0, 3.0], stood(at), turn, 0.14, |p| {
            Some(if p.y == 8 { over } else { under })
        });
    }
    out
}

/// A cloud of needles clipped flat, as no wind would leave it.
fn disc(out: &mut Assembly, at: Vec3, wide: f32, under: Mat, over: Mat) {
    const GRAIN: f32 = 0.18;
    let n = (wide / GRAIN) as i32 * 2 + 1;
    let middle = n as f32 / 2.0;
    put(out, [n, 4, n], [middle, 2.0, middle], at, Quat::IDENTITY, GRAIN, |p| {
        let r = Vec2::new(p.x as f32 + 0.5 - middle, p.z as f32 + 0.5 - middle).length() * GRAIN;
        (r < wide - if p.y == 0 || p.y == 3 { 0.25 } else { 0.0 }).then_some(if p.y >= 2 { over } else { under })
    });
}

/// One of the five roots across the way in: alive and arched, dead and grey, or lying once open.
fn root(terrain: &Terrain, last: &Last, i: usize, dead: bool, open: bool) -> Assembly {
    let mut out = Assembly::default();
    let at = last.gate()[i];
    let foot = Vec3::new(at.x, terrain.surface(at.x, at.y) - 0.3, at.y);
    let (side, on) = (Vec3::new(-last.axis.y, 0.0, last.axis.x), Vec3::new(last.axis.x, 0.0, last.axis.y));
    let grey: fn(IVec3, i32) -> Mat = |p, salt| if hash(p.x, p.y / 3, p.z + salt) > 0.6 { Mat::Rock } else { Mat::RockDark };
    // Which way it leans: towards the middle.
    let towards = if i < 2 { 1.0 } else if i > 2 { -1.0 } else { 0.0 };
    if open {
        limb(&mut out, foot + Vec3::Y * 0.35, foot + Vec3::Y * 0.3 + on * 1.3 - side * towards * 0.9 + side * if i == 2 { 0.8 } else { 0.0 }, 0.3, 0.12, 0.16, i as i32, grey);
    } else if dead {
        let knee = foot + Vec3::Y * 1.0 + on * 0.2;
        limb(&mut out, foot, knee, 0.75, 0.55, 0.2, i as i32, grey);
        limb(&mut out, knee, knee + Vec3::Y * 0.5 - on * 0.5 + side * 0.3, 0.4, 0.1, 0.2, i as i32 + 3, grey);
        limb(&mut out, knee - Vec3::Y * 0.3, foot + on * 1.9 + Vec3::Y * 0.35, 0.3, 0.14, 0.2, i as i32 + 5, grey);
    } else {
        let knee = foot + Vec3::Y * (2.6 + (i % 2) as f32 * 0.7) + side * towards * 0.5 + on * 0.5;
        let top = foot + Vec3::Y * (4.6 - towards.abs() * 0.5) + side * towards * 2.6;
        limb(&mut out, foot, knee, 1.0, 0.75, 0.2, i as i32, bark);
        limb(&mut out, knee, top, 0.75, 0.3, 0.2, i as i32 + 7, bark);
        limb(&mut out, foot + Vec3::Y * 0.9, foot + Vec3::Y * 2.0 + side * (1.6 - (i % 2) as f32 * 3.2) - on * 0.3, 0.45, 0.25, 0.2, i as i32 + 9, bark);
    }
    out
}

/// What is left when five are dead and the seeds were not different enough: a knot that holds.
fn knot(terrain: &Terrain, last: &Last) -> Assembly {
    let mut out = Assembly::default();
    let at = last.at(GATE_AT + 0.4, 0.0);
    let middle = Vec3::new(at.x, terrain.surface(at.x, at.y) + 1.5, at.y);
    let side = Vec3::new(-last.axis.y, 0.0, last.axis.x);
    for i in 0..7 {
        let turn = |a: f32| middle + side * a.cos() * 2.8 + Vec3::Y * a.sin() * 1.3;
        let a = i as f32 / 7.0 * TAU;
        limb(&mut out, turn(a), turn(a + 2.6), 0.42, 0.34, 0.18, i + 200, bark);
    }
    out
}

/// Puts up whatever is not standing: at the start, and again when another journey is loaded.
fn raise(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, standing_already: Query<(), With<Tree>>) {
    if !standing_already.is_empty() {
        return;
    }
    let terrain = place.0.terrain;
    let last = terrain.last();
    let foot = Vec3::new(last.tree.x, terrain.surface(last.tree.x, last.tree.y), last.tree.y);
    let fine = sent(&mut meshes, standing(&tree(&last, 0.6), Strokes::Long).packed());
    let rough = sent(&mut meshes, standing(&tree(&last, 1.3), Strokes::Long).packed());
    commands.spawn((
        Tree { fine, rough: rough.clone(), foot },
        Mesh3d(rough.0.clone()),
        rough.1,
        MeshMaterial3d(ink.0.clone()),
        Transform::from_translation(foot),
        Landmark,
        NotShadowCaster,
    ));
    // What casts its shadow, for whoever walks beneath.
    commands.spawn((Mesh3d(rough.0), rough.1, MeshMaterial3d(ink.0.clone()), Transform::from_translation(foot), RenderLayers::layer(SUN_ONLY)));

    let posts = last.walls();
    // The garden has its own walls (`garden.rs`): only the chambers are ringed here.
    let mut shapes: Vec<Assembly> = last.rings().iter().skip(1).map(|(middle, radius, _)| {
        let own: Vec<Vec2> = posts.iter().copied().filter(|p| (p.distance(*middle) - radius).abs() < 0.05).collect();
        wall(&terrain, &own)
    }).collect();
    shapes.push(wall(&terrain, &last.passages()));
    shapes.extend([avenue(&terrain, &last, false), avenue(&terrain, &last, true), bed(&terrain, &last)]);
    for shape in shapes {
        // Made about the middle of itself, or it would be hidden by its distance to nowhere.
        let builder = standing(&shape, Strokes::Short);
        commands.spawn((Mesh3d(meshes.add(builder.build())), MeshMaterial3d(ink.0.clone()), Transform::default(), Landmark));
    }
}

/// The roots across the way in follow what was planted.
fn seal(
    mut commands: Commands,
    place: Res<Place>,
    regions: Res<Regions>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    shown: Query<(Entity, &Seal)>,
) {
    let terrain = place.0.terrain;
    let first = terrain.first_tree();
    let how = progress(&regions, first);
    let (broken, open) = (how.broken(), how.open() || regions.tamed.contains(&first));
    if shown.iter().any(|(_, seal)| seal.0 == broken && seal.1 == open) {
        return;
    }
    shown.iter().for_each(|(entity, _)| commands.entity(entity).despawn());
    let last = terrain.last();
    let mut shapes: Vec<Assembly> = (0..5).map(|i| root(&terrain, &last, i, i < broken, open)).collect();
    if broken == 5 && !open {
        shapes.push(knot(&terrain, &last));
    }
    for shape in shapes {
        let builder = standing(&shape, Strokes::Short);
        commands.spawn((Seal(broken, open), Mesh3d(meshes.add(builder.build())), MeshMaterial3d(ink.0.clone()), Transform::default(), Landmark));
    }
}

/// From afar the tree stands closer and smaller than it is, so that it is always there to walk to.
fn far(camera: Query<&Transform, (With<Camera3d>, Without<Tree>)>, mut trees: Query<(&Tree, &mut Transform, &mut Mesh3d, &mut Triangles)>) {
    let Some(camera) = camera.iter().next() else { return };
    for (tree, mut place, mut mesh, mut triangles) in &mut trees {
        let eye = camera.translation;
        let gap = tree.foot.xz() - eye.xz();
        let away = gap.length();
        let wanted = if away < CLOSE { &tree.fine } else { &tree.rough };
        if mesh.0 != wanted.0 {
            mesh.0 = wanted.0.clone();
            *triangles = wanted.1;
        }
        let (at, size) = if away > FARTHEST {
            let shown = eye.xz() + gap / away * FARTHEST;
            (Vec3::new(shown.x, tree.foot.y, shown.y), (FARTHEST / away).max(SMALLEST))
        } else {
            (tree.foot, 1.0)
        };
        let next = Transform::from_translation(at).with_scale(Vec3::splat(size));
        if *place != next {
            *place = next;
        }
    }
}
