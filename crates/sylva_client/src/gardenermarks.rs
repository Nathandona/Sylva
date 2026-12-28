//! What the Gardener's work puts on the ground of its garden: every stroke and every spell told in
//! red before it lands, the gravel they throw up, the marks they leave in the raked lines, and a
//! ring of gold round whatever of its body can be struck. The rules are in `gardener.rs` of the
//! simulation, the body itself in `gardenerfolk.rs`.

use crate::{
    camera::Orbit,
    effects::{Chips, spark},
    hero::ramp,
    look::Ink,
    meshing::mesh_of,
    signs::Signs,
};
use bevy::{light::NotShadowCaster, platform::collections::HashSet, prelude::*};
use std::{collections::VecDeque, f32::consts::TAU};
use sylva_sim::{
    Body, Place, Player, SimSystems,
    gardener::{
        BALL, BLOCK, FIRE, FLARE, GRAB, Hex, HexKind, LAMP, LOTUS, PRISON, RAKE_EVERY, RAKE_HALF, SHEAR_HALF, SHEAR_REACH, SNAP, STAB, Stroke, THICK, WALL, WAVE_FROM, WHIRL, Weak, Work,
    },
};
use sylva_worldgen::{
    Assembly, Mat, Part, VoxelModel, World,
    first_tree::{ARENA_AT, GARDEN},
    noise::hash,
};

pub struct GardenerMarksPlugin;

impl Plugin for GardenerMarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Footprints>()
            .add_systems(Startup, carve)
            .add_systems(Update, (lay, spell, tell, play, glint, fade).chain().after(SimSystems));
    }
}

/// Metres of a voxel of the marks, and of the wide ones.
const FINE: f32 = 0.1;
const BROAD: f32 = 0.2;
/// Chunks of gravel along the ring of a stamp.
const CHUNKS: usize = 72;
/// Marks left in the gravel: how many at once, and how long each lasts before it is raked away.
const PRINTS: usize = 140;
const LASTS: f32 = 14.0;

/// What one kind of spell is drawn with: its outline, what fills it, and its body once it happens.
#[derive(Resource)]
struct Spells(Vec<(HexKind, Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)>);

#[derive(Resource)]
struct Shapes {
    arc: [Handle<Mesh>; 2],
    jaws: [Handle<Mesh>; 2],
    stab: [Handle<Mesh>; 2],
    flare: [Handle<Mesh>; 2],
    lamp: [Handle<Mesh>; 2],
    lane: Handle<Mesh>,
    stamp: Handle<Mesh>,
    chunk: Handle<Mesh>,
    burst: Handle<Mesh>,
    ball: Handle<Mesh>,
    halo: [Handle<Mesh>; 2],
}

#[derive(Component, Clone, Copy)]
enum Shown {
    Outline,
    Fill,
    Body,
}

fn block(size: [i32; 3], pivot: [f32; 3], turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) -> Part {
    Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), Vec3::ZERO, turn, voxel)
}

fn at(mut part: Part, p: Vec3) -> Part {
    part.transform.translation += bevy::math::Vec3A::from(p);
    part
}

fn of(parts: Vec<Part>) -> Assembly {
    let mut out = Assembly::default();
    parts.into_iter().for_each(|part| out.push(part));
    out
}

/// A flat mark on the ground from a test of where it is, within `wide` and `deep` metres of its
/// middle, in voxels of `grain` metres.
fn mark(wide: f32, deep: f32, grain: f32, f: impl Fn(Vec2) -> Option<Mat>) -> Assembly {
    let (x, z) = ((wide / grain).ceil() as i32 * 2, (deep / grain).ceil() as i32 * 2);
    of(vec![block([x, 1, z], [x as f32 / 2.0, 0.0, z as f32 / 2.0], Quat::IDENTITY, grain, |p| {
        f((Vec2::new(p.x as f32, p.z as f32) + 0.5 - Vec2::new(x as f32, z as f32) / 2.0) * grain)
    })])
}

/// The red edge of a round, and the rings that grow in it.
fn round(r: f32, grain: f32) -> [Assembly; 2] {
    [
        mark(r, r, grain, |p| (p.length() < r && p.length() > r - grain * 1.7).then_some(Mat::Ember)),
        mark(r, r, grain, |p| (p.length() < r - 0.1 && (p.length() * 1.7).rem_euclid(1.6) < 0.5).then_some(Mat::Ember)),
    ]
}

/// Upright shards in a row or a circle: `f` says how tall one stands and what it is made of.
fn shard(out: &mut Vec<Part>, foot: Vec3, lean: Quat, thick: f32, tall: f32, mat: Mat, tip: Mat) {
    const GRAIN: f32 = 0.09;
    let (w, h) = ((thick / GRAIN).ceil() as i32 * 2 + 1, (tall / GRAIN) as i32 + 1);
    let middle = w as f32 / 2.0;
    out.push(at(block([w, h, w], [middle, 0.0, middle], lean, GRAIN, move |p| {
        let t = p.y as f32 / h as f32;
        let off = (p.x as f32 + 0.5 - middle).abs() + (p.z as f32 + 0.5 - middle).abs();
        (off * GRAIN < thick * (1.0 - t * 0.85)).then_some(if t > 0.75 { tip } else { mat })
    }), foot));
}

fn leaning(out: Vec3, by: f32) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out.normalize_or_zero() * by).normalize())
}

fn ring(i: i32, count: i32, far: f32) -> Vec3 {
    let angle = i as f32 / count as f32 * TAU;
    Vec3::new(angle.cos() * far, 0.0, angle.sin() * far)
}

fn accent(kind: HexKind) -> Mat {
    match kind {
        HexKind::Prison | HexKind::Ice => Mat::Ice,
        HexKind::Wall => Mat::LeafDark,
        HexKind::Lotus => Mat::Petal,
        HexKind::Fire => Mat::Flame,
        HexKind::Whirl => Mat::Gale,
    }
}

fn radius(kind: HexKind) -> f32 {
    match kind {
        HexKind::Prison => PRISON,
        HexKind::Ice => BLOCK,
        HexKind::Wall => THICK,
        HexKind::Lotus => LOTUS,
        HexKind::Fire => FIRE,
        HexKind::Whirl => WHIRL,
    }
}

/// Red all round what it will reach, with marks in the colour of the seed just inside.
fn outline(kind: HexKind) -> Assembly {
    let r = radius(kind);
    if kind == HexKind::Wall {
        return mark(WALL + r, r, FINE, |p| {
            let off = (p.x.abs() - WALL).max(0.0).hypot(p.y);
            (off < r && off > r - 0.14).then_some(Mat::Ember).or(((p.y.abs() < 0.08) && (p.x * 2.0).rem_euclid(1.6) < 0.5 && p.x.abs() < WALL).then_some(accent(kind)))
        });
    }
    mark(r, r, FINE, |p| {
        let far = p.length();
        let dashed = (p.to_angle() * r * 1.6).rem_euclid(1.0) < 0.45;
        if far < r && far > r - 0.16 { Some(Mat::Ember) } else { (far < r - 0.3 && far > r - 0.46 && dashed).then_some(accent(kind)) }
    })
}

/// Grows from the middle as the moment comes.
fn fill(kind: HexKind) -> Assembly {
    let r = radius(kind);
    if kind == HexKind::Wall {
        return mark(WALL, r * 0.8, FINE, |p| (((p.x + p.y) * 3.0).rem_euclid(1.6) < 0.45).then_some(Mat::Ember));
    }
    mark(r, r, FINE, |p| (p.length() < r - 0.1 && (p.length() * 2.6).rem_euclid(1.3) < 0.35).then_some(Mat::Ember))
}

fn solid(kind: HexKind) -> Assembly {
    let mut out = Vec::new();
    let dice = |i: i32, n: i32| hash(i, n, kind as i32 + 5);
    match kind {
        HexKind::Prison => (0..22).for_each(|i| {
            let foot = ring(i, 22, PRISON - 0.25);
            shard(&mut out, foot, leaning(foot, -0.45), 0.2, 1.5 + dice(i, 1) * 0.7, Mat::Ice, Mat::Cinnabar);
        }),
        HexKind::Ice => (0..7).for_each(|i| {
            let foot = if i == 0 { Vec3::ZERO } else { ring(i, 6, BLOCK * 0.6) };
            shard(&mut out, foot, leaning(foot, 0.25), if i == 0 { 0.6 } else { 0.34 }, if i == 0 { 2.2 } else { 1.1 + dice(i, 2) * 0.5 }, Mat::Ice, Mat::Cloud);
        }),
        HexKind::Wall => (0..30).for_each(|i| {
            let x = -WALL + i as f32 / 29.0 * WALL * 2.0;
            let foot = Vec3::new(x, 0.0, (dice(i, 3) - 0.5) * THICK);
            let lean = Quat::from_rotation_z((dice(i, 4) - 0.5) * 1.3) * Quat::from_rotation_x((dice(i, 5) - 0.5) * 0.7);
            shard(&mut out, foot, lean, 0.17, 0.7 + dice(i, 6) * 0.9, Mat::LeafDark, Mat::Cinnabar);
        }),
        HexKind::Lotus => {
            for i in 0..12 {
                let foot = ring(i, 12, LOTUS * 0.35);
                shard(&mut out, foot, leaning(foot, 2.4), 0.3, LOTUS * 0.66, Mat::Petal, Mat::Cinnabar);
            }
            for i in 0..8 {
                let foot = ring(i, 8, 0.35);
                shard(&mut out, foot, leaning(foot, 0.6), 0.2, 0.9, Mat::Petal, Mat::Flower);
            }
            shard(&mut out, Vec3::ZERO, Quat::IDENTITY, 0.35, 0.7, Mat::Sprout, Mat::Cinnabar);
        }
        HexKind::Fire => (0..36).for_each(|i| {
            let far = FIRE * dice(i, 7).sqrt() * 0.92;
            let foot = ring(i, 36, far);
            shard(&mut out, foot, leaning(foot, 0.3), 0.3, 1.0 + (1.0 - far / FIRE) * 1.6 + dice(i, 8) * 0.5, Mat::Ember, Mat::Flame);
        }),
        HexKind::Whirl => {
            for level in 0..6 {
                let (high, far) = (0.15 + level as f32 * 0.34, WHIRL * (0.35 + level as f32 * 0.12));
                for i in 0..5 {
                    let angle = i as f32 / 5.0 * TAU + level as f32 * 0.9;
                    let foot = Vec3::new(angle.cos() * far, high, angle.sin() * far);
                    // Lying along the circle.
                    let along = Vec3::new(-angle.sin(), 0.18, angle.cos()).normalize();
                    shard(&mut out, foot, Quat::from_rotation_arc(Vec3::Y, along), 0.1, far, Mat::Gale, if level % 2 == 0 { Mat::Cinnabar } else { Mat::Cloud });
                }
            }
        }
    }
    of(out)
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut put = |shape: &Assembly| meshes.add(mesh_of(shape));
    let kinds = [HexKind::Prison, HexKind::Ice, HexKind::Wall, HexKind::Lotus, HexKind::Fire, HexKind::Whirl];
    commands.insert_resource(Spells(kinds.map(|kind| (kind, put(&outline(kind)), put(&fill(kind)), put(&solid(kind)))).into()));

    // The sector of the wide cut, ahead being -z.
    let inside = |p: Vec2| p.length() < SHEAR_REACH && Vec2::new(0.0, -1.0).angle_to(p).abs() < SHEAR_HALF;
    let arc = [
        mark(SHEAR_REACH, SHEAR_REACH, BROAD, |p| {
            let edge = inside(p) && (p.length() > SHEAR_REACH - 0.4 || Vec2::new(0.0, -1.0).angle_to(p).abs() > SHEAR_HALF - 0.4 / p.length().max(1.0));
            edge.then_some(Mat::Ember)
        }),
        mark(SHEAR_REACH, SHEAR_REACH, BROAD, |p| (inside(p) && p.length() % 2.2 < 0.45).then_some(Mat::Ember)),
    ];
    // Where the blades shut, long along z, and one jaw of the fill, hinged at its outer edge.
    let jaws = [
        mark(SNAP.y, SNAP.x, FINE, |p| (p.x.abs() < SNAP.y && p.y.abs() < SNAP.x && (p.x.abs() > SNAP.y - 0.18 || p.y.abs() > SNAP.x - 0.18)).then_some(Mat::Ember)),
        {
            let mut jaw = mark(SNAP.y / 2.0, SNAP.x, FINE, |p| {
                // Teeth towards the middle.
                let tooth = SNAP.y / 2.0 - ((p.y * 1.3).rem_euclid(1.0) - 0.5).abs() * 0.9;
                (p.x < tooth && p.y.abs() < SNAP.x - 0.2 && ((p.x + p.y) * 2.2).rem_euclid(1.4) < 0.6).then_some(Mat::Ember)
            });
            jaw.parts.iter_mut().for_each(|part| part.transform.translation.x += SNAP.y / 2.0);
            jaw
        },
    ];
    let lamp = [
        mark(LAMP.1, LAMP.1, BROAD, |p| {
            let far = p.length();
            (far > LAMP.0 && far < LAMP.0 + 0.4 || far < LAMP.1 && far > LAMP.1 - 0.4).then_some(Mat::Ember)
        }),
        mark(LAMP.1, LAMP.1, BROAD, |p| {
            let far = p.length();
            (far > LAMP.0 + 0.5 && far < LAMP.1 - 0.5 && (p.to_angle() * 9.0).rem_euclid(1.0) < 0.22).then_some(Mat::Ember)
        }),
    ];
    // Ahead is -z, one metre long from the middle out: stretched to what it crosses.
    let lane = mark(GRAB, 0.5, FINE, |p| (p.x.abs() < GRAB && (p.x.abs() > GRAB - 0.18 || (p.y * 4.0).rem_euclid(1.0) < 0.3 && p.x.abs() < GRAB * 0.4)).then_some(Mat::Ember));
    let stamp = mark(WAVE_FROM, WAVE_FROM, FINE, |p| {
        let far = p.length();
        (far < WAVE_FROM && far > WAVE_FROM - 0.25 && (p.to_angle() * 6.0).rem_euclid(1.0) < 0.6).then_some(Mat::Ember)
    });
    // One heap of the gravel a stamp throws up, red along its crest.
    let mut heap = Vec::new();
    for i in 0..5 {
        let dice = |n: i32| hash(i, n, 61);
        let foot = Vec3::new((dice(1) - 0.5) * 1.1, 0.0, (dice(2) - 0.5) * 0.7);
        shard(&mut heap, foot, Quat::from_rotation_z((dice(3) - 0.5) * 0.9), 0.34, 0.8 + dice(4) * 0.8, if i % 2 == 0 { Mat::Ember } else { Mat::RockDark }, Mat::Ember);
    }
    let mut roots = Vec::new();
    for i in 0..44 {
        let dice = |n: i32| hash(i, n, 62);
        let foot = ring(i, 44, 1.6 + dice(1) * (FLARE - 1.9));
        shard(&mut roots, foot, leaning(foot, 0.45), 0.28, 1.1 + dice(2) * 1.4, Mat::BarkDark, Mat::Cinnabar);
    }
    let mut ball = Vec::new();
    for turn in [Quat::IDENTITY, Quat::from_rotation_x(1.6), Quat::from_rotation_z(1.6)] {
        let n = (BALL / 0.14).ceil() as i32 * 2;
        ball.push(block([n, n, n], [n as f32 / 2.0; 3], turn, 0.14, move |p| {
            let q = (p.as_vec3() + 0.5 - Vec3::splat(n as f32 / 2.0)) * 0.14;
            let r = (q / Vec3::new(1.0, 0.6, 1.0)).length();
            let grain = hash(p.x, p.y * 17, p.z);
            (r < BALL - grain * 0.25).then_some(if grain > 0.93 { Mat::Cinnabar } else if q.y > 0.2 { Mat::LeafMid } else { Mat::LeafDark })
        }));
    }
    let halo = [1.0, 1.1].map(|r: f32| mark(r, r, FINE, move |p| {
        let far = p.length();
        (far < r && far > r - 0.3 && (p.to_angle() * 3.0).rem_euclid(1.0) < 0.7).then_some(Mat::Ochre)
    }));
    let shapes = Shapes {
        arc: arc.map(|shape| put(&shape)),
        jaws: jaws.map(|shape| put(&shape)),
        stab: round(STAB, FINE).map(|shape| put(&shape)),
        flare: round(FLARE, FINE).map(|shape| put(&shape)),
        lamp: lamp.map(|shape| put(&shape)),
        lane: put(&lane),
        stamp: put(&stamp),
        chunk: put(&of(heap)),
        burst: put(&of(roots)),
        ball: put(&of(ball)),
        halo: halo.map(|shape| put(&shape)),
    };
    commands.insert_resource(shapes);
}

/// Gives each new spell its three shapes.
fn lay(mut commands: Commands, new: Query<(Entity, &Hex), Added<Hex>>, spells: Res<Spells>, ink: Res<Ink>) {
    for (entity, hex) in &new {
        let Some((_, outline, fill, body)) = spells.0.iter().find(|(kind, ..)| *kind == hex.kind) else { continue };
        let turn = Quat::from_rotation_y((-hex.way.y).atan2(hex.way.x));
        commands.entity(entity).insert((Transform::from_translation(hex.at).with_rotation(turn), Visibility::default())).with_children(|own| {
            for (shown, mesh, high) in [(Shown::Outline, outline, 0.09), (Shown::Fill, fill, 0.07), (Shown::Body, body, 0.0)] {
                own.spawn((shown, Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_xyz(0.0, high, 0.0).with_scale(Vec3::ZERO), NotShadowCaster));
            }
        });
    }
}

fn spell(mut hexes: Query<(&Hex, &mut Transform, &Children), Without<Shown>>, mut parts: Query<(&Shown, &mut Transform)>) {
    for (hex, mut root, children) in &mut hexes {
        root.translation = hex.at;
        let warned = if hex.warns > 0.0 { (hex.age / hex.warns).clamp(0.0, 1.0) } else { 1.0 };
        let live = hex.age - hex.warns;
        for child in children.iter() {
            let Ok((shown, mut drawn)) = parts.get_mut(child) else { continue };
            let size = match shown {
                // The mark stays while the thing can still catch someone.
                Shown::Outline => Vec3::splat(if hex.kind == HexKind::Ice { 0.0 } else { 1.0 }),
                Shown::Fill if !hex.warning() => Vec3::ZERO,
                Shown::Fill if hex.kind == HexKind::Wall => Vec3::new(warned, 1.0, 1.0),
                Shown::Fill => Vec3::new(warned, 1.0, warned),
                Shown::Body if hex.warning() => Vec3::ZERO,
                Shown::Body => {
                    // Comes up fast, goes down as it ends.
                    let up = ramp(0.0, 0.12, live) * (1.0 - ramp(hex.lasts - 0.25, hex.lasts, live));
                    Vec3::new(1.0, up.max(0.01), 1.0)
                }
            };
            drawn.scale = size;
            if matches!(shown, Shown::Body) && hex.kind == HexKind::Whirl {
                drawn.rotation = Quat::from_rotation_y(hex.age * 7.0);
            }
        }
    }
}

/// One piece of what a stroke puts on the ground.
#[derive(Component, Clone, Copy, PartialEq)]
enum Piece {
    Outline,
    Fill,
    /// The two jaws of a snap, -1 and 1.
    Jaw(f32),
    Chunk(usize),
    Burst,
    Ball,
    /// The sign over its head.
    Sign,
}

/// On a stroke once it is drawn: whether it has landed yet.
#[derive(Component)]
struct Told {
    landed: bool,
}

/// The lines of the rake across the whole garden, clipped to it: edges, then stripes between them.
fn furrows(stroke: &Stroke, middle: Vec2) -> [Assembly; 2] {
    let (at, way) = (stroke.at.xz(), stroke.way);
    let reach = GARDEN;
    let lines = move |p: Vec2, grain: f32, edge: bool| {
        let world = middle + p;
        if p.length() > reach {
            return false;
        }
        let across = (world - at).perp_dot(way);
        let off = (across - (across / RAKE_EVERY).round() * RAKE_EVERY).abs();
        if edge { off < RAKE_HALF && off > RAKE_HALF - grain * 1.5 } else { off < RAKE_HALF - 0.4 && (world.dot(way) * 1.1).rem_euclid(2.0) < 0.5 }
    };
    [true, false].map(|edge| mark(reach, reach, BROAD, |p| lines(p, BROAD, edge).then_some(Mat::Ember)))
}

#[allow(clippy::too_many_arguments)]
fn tell(
    mut commands: Commands,
    place: Res<Place>,
    new: Query<(Entity, &Stroke), Without<Told>>,
    shapes: Res<Shapes>,
    signs: Res<Signs>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let land = place.0.terrain;
    let middle = land.last().at(ARENA_AT, 0.0);
    for (entity, stroke) in &new {
        let mut pieces: Vec<(Piece, Handle<Mesh>)> = Vec::new();
        let pair = |pieces: &mut Vec<(Piece, Handle<Mesh>)>, shape: &[Handle<Mesh>; 2]| {
            pieces.extend([(Piece::Outline, shape[0].clone()), (Piece::Fill, shape[1].clone())]);
        };
        match stroke.work {
            Work::Shear => pair(&mut pieces, &shapes.arc),
            Work::Snap => pieces.extend([(Piece::Outline, shapes.jaws[0].clone()), (Piece::Jaw(-1.0), shapes.jaws[1].clone()), (Piece::Jaw(1.0), shapes.jaws[1].clone())]),
            Work::Stab => pair(&mut pieces, &shapes.stab),
            Work::Flare => {
                pair(&mut pieces, &shapes.flare);
                pieces.push((Piece::Burst, shapes.burst.clone()));
            }
            Work::Stamp => {
                pieces.push((Piece::Outline, shapes.stamp.clone()));
                pieces.extend((0..CHUNKS).map(|i| (Piece::Chunk(i), shapes.chunk.clone())));
            }
            Work::Rake => {
                let [edges, stripes] = furrows(stroke, middle);
                pair(&mut pieces, &[meshes.add(mesh_of(&edges)), meshes.add(mesh_of(&stripes))]);
            }
            Work::Grab => pieces.push((Piece::Outline, shapes.lane.clone())),
            Work::Topiary => pieces.extend([(Piece::Outline, shapes.lane.clone()), (Piece::Ball, shapes.ball.clone()), (Piece::Fill, shapes.halo[1].clone())]),
            Work::Lamp => pair(&mut pieces, &shapes.lamp),
        }
        if let Some(mesh) = stroke.work.tell().and_then(|tell| signs.of(tell)) {
            pieces.push((Piece::Sign, mesh));
        }
        commands.entity(entity).insert((Told { landed: false }, Transform::default(), Visibility::default())).with_children(|own| {
            for (piece, mesh) in pieces {
                own.spawn((piece, Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
            }
        });
    }
}

/// Moves what tells each stroke, and throws up the gravel as it lands.
#[allow(clippy::too_many_arguments)]
fn play(
    me: Res<crate::Me>,
    mut commands: Commands,
    place: Res<Place>,
    mut strokes: Query<(&Stroke, &mut Told, &Children)>,
    mut pieces: Query<(&Piece, &mut Transform)>,
    heroes: Query<(&Body, &Player)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut prints: ResMut<Footprints>,
) {
    let land = place.0.terrain;
    let middle = land.last().at(ARENA_AT, 0.0);
    for (stroke, mut told, children) in &mut strokes {
        let (warns, lasts, _) = stroke.work.times();
        let warned = stroke.warned();
        let since = stroke.age - warns;
        let flat = |way: Vec2| Quat::from_rotation_y((-way.x).atan2(-way.y));
        let up = Vec3::Y * 0.09;
        let from = stroke.from + up;
        let at = stroke.at + up;
        let way_of = stroke.way;
        // While it can still hurt.
        let shows = since < lasts;
        let shown = |size: Vec3| if shows { size } else { Vec3::ZERO };
        for child in children.iter() {
            let Ok((piece, mut drawn)) = pieces.get_mut(child) else { continue };
            let base = match stroke.work {
                Work::Shear | Work::Flare | Work::Lamp | Work::Stamp => Transform::from_translation(from).with_rotation(flat(stroke.way)),
                Work::Snap | Work::Stab => Transform::from_translation(at).with_rotation(flat(stroke.way)),
                Work::Rake => Transform::from_translation(Vec3::new(middle.x, from.y, middle.y)),
                Work::Grab => {
                    let long = stroke.at.xz().distance(stroke.from.xz()) + 2.0;
                    let mid = stroke.from.xz() + stroke.way * long / 2.0;
                    Transform::from_translation(Vec3::new(mid.x, from.y, mid.y)).with_rotation(flat(stroke.way)).with_scale(Vec3::new(1.0, 1.0, long))
                }
                Work::Topiary => {
                    let long = 7.0;
                    let mid = stroke.ball() + stroke.way * long / 2.0;
                    Transform::from_translation(Vec3::new(mid.x, from.y, mid.y)).with_rotation(flat(stroke.way)).with_scale(Vec3::new(1.0, 1.0, long))
                }
            };
            *drawn = match *piece {
                // In front of its mask, gone once the blow has landed.
                Piece::Sign => {
                    let at = from + Vec3::new(way_of.x, 0.0, way_of.y) * 3.4 + Vec3::Y * 8.6;
                    let grown = (stroke.age / 0.12).min(1.0) * (1.0 + 0.35 * (1.0 - (stroke.age / 0.24).min(1.0)));
                    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(orbit.yaw)).with_scale(Vec3::splat(if stroke.warning() { grown * 3.4 } else { 0.0 }))
                }
                Piece::Outline => base.with_scale(shown(base.scale)),
                Piece::Fill if stroke.work == Work::Topiary => {
                    let ball = stroke.ball();
                    let size = if stroke.returned { Vec3::splat(1.0) } else { Vec3::splat(1.3) };
                    Transform::from_xyz(ball.x, from.y + 0.02, ball.y).with_rotation(Quat::from_rotation_y(stroke.age * 5.0)).with_scale(shown(size))
                }
                Piece::Fill => base.with_scale(if stroke.warning() { Vec3::new(warned, 1.0, warned) * Vec3::new(base.scale.x, 1.0, base.scale.z) } else { Vec3::ZERO }).with_translation(base.translation - Vec3::Y * 0.02),
                Piece::Jaw(side) => {
                    // Shut from both sides as the moment comes.
                    let turn = flat(stroke.way) * if side > 0.0 { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
                    let hinge = at + flat(stroke.way) * Vec3::X * side * SNAP.y - Vec3::Y * 0.02;
                    Transform::from_translation(hinge).with_rotation(turn).with_scale(shown(Vec3::new(if stroke.warning() { warned } else { 1.0 }, 1.0, 1.0)))
                }
                Piece::Chunk(i) => {
                    let angle = i as f32 / CHUNKS as f32 * TAU;
                    let far = stroke.wave();
                    let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let inside = (stroke.from.xz() + out.xz() * far).distance(middle) < GARDEN + 0.6;
                    let tall = 1.0 + (hash(i as i32, 3, 63) - 0.5) * 0.6;
                    let size = if since > 0.0 && since < lasts && inside { Vec3::new(1.0 + far * 0.04, tall, 1.0) } else { Vec3::ZERO };
                    Transform::from_translation(stroke.from + out * far).with_rotation(Quat::from_rotation_y(-angle + std::f32::consts::FRAC_PI_2)).with_scale(size)
                }
                Piece::Burst => {
                    let grown = ramp(0.0, 0.1, since) * (1.0 - ramp(lasts + 0.35, lasts + 0.9, since));
                    Transform::from_translation(stroke.from).with_scale(Vec3::new(1.0, grown, 1.0) * f32::from(u8::from(grown > 0.0)))
                }
                Piece::Ball => {
                    let ball = stroke.ball();
                    let roll = since.max(0.0) * 6.5;
                    let hop = (since.max(0.0) * 9.0).sin().abs() * 0.3;
                    let size = if stroke.warning() { ramp(0.5, 1.0, warned) } else { 1.0 };
                    Transform::from_xyz(ball.x, stroke.from.y + BALL * 0.75 + hop, ball.y)
                        .with_rotation(Quat::from_axis_angle(Vec3::new(stroke.way.y, 0.0, -stroke.way.x).normalize_or(Vec3::X), roll))
                        .with_scale(shown(Vec3::splat(size)))
                }
            };
        }
        if told.landed || stroke.warning() {
            continue;
        }
        told.landed = true;
        // Where it bites into the gravel, and how hard.
        let floor = |p: Vec2| Vec3::new(p.x, place.0.floor(p.x, p.y, stroke.from.y), p.y);
        let spread = |count: i32, f: &dyn Fn(i32) -> Vec2| (0..count).map(f).collect::<Vec<_>>();
        let way = stroke.way;
        let (points, shake) = match stroke.work {
            Work::Stab => (spread(14, &|i| stroke.at.xz() + Vec2::from_angle(i as f32 * 0.45) * (0.3 + (i % 3) as f32 * 0.5)), 1.0),
            Work::Stamp => (spread(20, &|i| stroke.from.xz() + Vec2::from_angle(i as f32 * 0.314) * 3.0), 1.0),
            Work::Flare => (spread(20, &|i| stroke.from.xz() + Vec2::from_angle(i as f32 * 0.8) * (2.0 + (i % 4) as f32)), 0.7),
            Work::Snap => (spread(14, &|i| stroke.at.xz() + way * ((i / 2) as f32 - 3.0) + way.perp() * if i % 2 == 0 { 0.3 } else { -0.3 }), 0.6),
            Work::Shear => (spread(22, &|i| stroke.from.xz() + Vec2::from_angle((i as f32 / 21.0 - 0.5) * 2.0 * SHEAR_HALF).rotate(way) * (6.5 + (i % 3) as f32 * 1.4)), 0.4),
            Work::Rake => (spread(36, &|i| {
                let across = ((i % 6) as f32 - 2.5) * RAKE_EVERY;
                stroke.at.xz() - way.perp() * across + way * ((i / 6) as f32 - 2.5) * 4.0
            }), 0.7),
            Work::Grab => (spread(10, &|i| stroke.from.xz() + way * (3.0 + i as f32)), 0.3),
            Work::Lamp => (spread(24, &|i| stroke.from.xz() + Vec2::from_angle(i as f32 * 0.26) * (LAMP.0 + (i % 4) as f32 * 2.2)), 0.2),
            Work::Topiary => (Vec::new(), 0.0),
        };
        for (i, point) in points.iter().enumerate() {
            if point.distance(middle) > GARDEN {
                continue;
            }
            let foot = floor(*point);
            let along = if stroke.work == Work::Rake || stroke.work == Work::Snap { way } else { (*point - stroke.from.xz()).normalize_or(way).perp() };
            prints.press(&mut commands, &chips, &ink, &place.0, foot, Vec3::new(along.x, 0.0, along.y), Vec2::new(0.3, 1.2));
            for k in 0..3 {
                let dice = |salt: i32| hash(i as i32 * 5 + k, salt, (stroke.age * 100.0) as i32) - 0.5;
                let speed = Vec3::new(dice(1) * 4.0, 2.5 + dice(2) * 3.0, dice(3) * 4.0);
                let mat = if stroke.work == Work::Lamp { Mat::Glow } else if k == 0 { Mat::Rock } else { Mat::Cloud };
                spark(&mut commands, &chips, &ink, mat, foot + Vec3::Y * 0.1, speed, 9.0, 0.8, 0.12 + dice(4).abs() * 0.16);
            }
        }
        // Felt from anywhere in the garden.
        if heroes.iter().any(|(body, player)| *player == me.0 && body.at.xz().distance(middle) < GARDEN + 8.0) {
            orbit.shake = orbit.shake.max(shake);
        }
    }
}

/// The ring of gold round a part that can be struck.
#[derive(Component)]
struct Glint(Entity);

fn glint(
    mut commands: Commands,
    time: Res<Time>,
    weak: Query<(Entity, &Weak, &Body)>,
    mut rings: Query<(Entity, &Glint, &mut Transform)>,
    mut seen: Local<HashSet<Entity>>,
    shapes: Option<Res<Shapes>>,
    ink: Res<Ink>,
) {
    let Some(shapes) = shapes else { return };
    for (entity, part, body) in &weak {
        if seen.insert(entity) {
            let mesh = shapes.halo[usize::from(part.mask)].clone();
            commands.spawn((Glint(entity), Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::from_translation(body.at + Vec3::Y * 0.12), NotShadowCaster));
        }
    }
    let beat = 1.0 + (time.elapsed_secs() * 6.0).sin() * 0.08;
    for (entity, glint, mut drawn) in &mut rings {
        match weak.get(glint.0) {
            Ok((_, _, body)) => {
                *drawn = Transform::from_translation(body.at + Vec3::Y * 0.12).with_rotation(Quat::from_rotation_y(time.elapsed_secs())).with_scale(Vec3::new(beat, 1.0, beat));
            }
            Err(_) => {
                seen.remove(&glint.0);
                commands.entity(entity).despawn();
            }
        }
    }
}

/// A dark mark in the gravel.
#[derive(Component)]
struct Print {
    age: f32,
    size: Vec2,
}

/// The marks in the gravel, oldest first.
#[derive(Resource, Default)]
pub struct Footprints(VecDeque<Entity>);

impl Footprints {
    /// Presses a mark `size` wide and long into the gravel, lying along `way`.
    #[allow(clippy::too_many_arguments)]
    pub fn press(&mut self, commands: &mut Commands, chips: &Chips, ink: &Ink, world: &World, at: Vec3, way: Vec3, size: Vec2) {
        let middle = world.terrain.last().at(ARENA_AT, 0.0);
        // Only the gravel takes a mark.
        if at.xz().distance(middle) > GARDEN {
            return;
        }
        let y = world.floor(at.x, at.z, at.y + 0.3) + 0.01;
        let turn = Quat::from_rotation_y(way.x.atan2(way.z));
        let entity = commands
            .spawn((
                Print { age: 0.0, size },
                chips.of(Mat::RockDark),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_xyz(at.x, y, at.z).with_rotation(turn).with_scale(Vec3::new(size.x, 0.05, size.y)),
                NotShadowCaster,
            ))
            .id();
        self.0.push_back(entity);
        if self.0.len() > PRINTS {
            if let Some(oldest) = self.0.pop_front() {
                commands.entity(oldest).try_despawn();
            }
        }
    }
}

/// The gravel is raked smooth again, little by little.
fn fade(mut commands: Commands, time: Res<Time>, mut prints: Query<(Entity, &mut Print, &mut Transform)>, mut kept: ResMut<Footprints>) {
    for (entity, mut print, mut drawn) in &mut prints {
        print.age += time.delta_secs();
        let left = 1.0 - ramp(LASTS * 0.6, LASTS, print.age);
        drawn.scale = Vec3::new(print.size.x * left, 0.05 * left.max(0.1), print.size.y);
        if print.age > LASTS {
            kept.0.retain(|other| *other != entity);
            commands.entity(entity).despawn();
        }
    }
}
