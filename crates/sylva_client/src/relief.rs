//! The small map in the top right corner: a round block cut out of the world, seen at a slant,
//! with what is worth walking to standing on it and the name of the land under it. Up on it is
//! where the player looks.
//!
//! The land is built on another thread, in columns around where the hero was, and `hud.wesl`
//! slides, turns and cuts it, so that no mesh is built while the hero only walks and turns.

use crate::{
    board::{Carved, Fade, fine, hung_by, view_of},
    camera::Orbit,
    effects::Chips,
    chart::{Chart, Known, Sign, Spot, drawn, ground_of, places, trees},
    letters,
    look::{HudMaterial, Relief},
    menu::Menu,
    meshing::mesh_of,
    seeds::seed_shape,
    settings::Settings,
    titles::Face,
    words,
};
use bevy::{
    asset::{AssetEventSystems, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    math::Affine3A,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    trials::{HURRIED, Hardship, Trials, score},Body, Place, Player, arms::Seed, ending::progress, region::Regions};
use sylva_worldgen::{Assembly, Kind, Mat, Part, Placement, RegionId, Terrain, VoxelModel, noise::hash, terrain::{CLOUD_LEVEL, WATER_LEVEL}, woods::TILE};

pub struct ReliefPlugin;

/// What hangs in the corner: the title screen puts it away.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompassSystems;

impl Plugin for ReliefPlugin {
    fn build(&self, app: &mut App) {
        // After the camera has turned, and early enough that a new land is there the same frame.
        app.add_systems(PostStartup, spawn).add_systems(PostUpdate, (turn, decreed).in_set(CompassSystems).before(TransformSystems::Propagate).before(AssetEventSystems));
    }
}

/// How far around the hero it shows, in metres, and how large that is, in points.
const AROUND: f32 = 84.0;
const RADIUS: f32 = 54.0;
/// Points to a metre.
const SCALE: f32 = RADIUS / AROUND;
/// Heights are drawn taller than they are, or hills would not be seen: the flatter the land, the
/// more. `TIP` and `HALF` are also in `hud.wesl`.
const TALL: (f32, f32) = (1.3, 3.5);
/// Most of the land around is drawn no higher than this from the hero's ground, in points.
const RISES: f32 = 17.0;
const TIP: Vec2 = Vec2::new(0.788, 0.616);
/// How high and how low the land may go from the hero's feet, and how far down the block is cut at
/// least and at most, in points.
const UP: f32 = 19.0;
const DOWN: f32 = 10.0;
const DEPTH: (f32, f32) = (11.0, 19.0);
/// The side of a column in metres, and half the number of them: no more than 32.
const CELL: f32 = 4.0;
const HALF: i32 = 25;
/// It is built again once the hero is this far from where it was, and not shown from this far on,
/// after a journey by magic.
const AGAIN: f32 = 8.0;
const LOST: f32 = 14.0;
/// Heights go by steps of so many metres, so that slopes read as voxels.
const STEP: f32 = 1.2;
/// The foot of the block and the top of the lip under it: told apart from heights in the shader.
const FOOT: f32 = -100_000.0;
const LIP: f32 = -90_000.0;
/// How deep the soil of a kind of ground goes before bare earth shows, in metres.
const SOD: f32 = 2.0;
/// So many metres of bare earth are cut through before the darker earth under it.
const ROCK: f32 = 5.0;
/// Heart-trees already reached are told of up to here, in metres.
const REACH: f32 = 950.0;
/// Signs at once, and among them the heart-trees that are further than the edge.
const SIGNS: usize = 10;
const FAR_TREES: usize = 3;
/// From the edge of the view to the block.
const MARGIN: f32 = 12.0;
/// Space at the right edge for the map, including the signs on its rim.
pub(crate) const CORNER: f32 = 2.0 * (RADIUS + MARGIN);
/// Without the land only the signs and the north stand in a smaller ring.
const BARE: f32 = 0.6;
/// How long one must be in another land before its name changes.
const SETTLED: f32 = 0.7;

#[derive(Component)]
struct Root {
    fade: Fade,
    ink: Handle<HudMaterial>,
    land_ink: Handle<HudMaterial>,
    name_ink: Handle<HudMaterial>,
    marks: Vec<Mark>,
    wait: f32,
    built: Option<Built>,
    coming: Option<Task<Built>>,
    /// The height that the block is level with, which follows the ground under the hero.
    level: f32,
    tall: f32,
    depth: f32,
    /// Where the hero was a moment ago: a journey by magic changes all at once.
    was: Vec2,
    name: &'static str,
    /// What the name is about to be, and since when.
    next: (&'static str, f32),
    shown_name: f32,
}

/// The land as it was last built.
struct Built {
    mesh: Option<Mesh>,
    at: Vec2,
    seed: i32,
    /// Built with the islands the hero stood on, this high.
    high: Option<f32>,
    heights: Vec<f32>,
    /// How much taller than they are its heights are drawn, and how far down it is cut.
    tall: f32,
    depth: f32,
}

#[derive(Component)]
struct Land;

#[derive(Component)]
struct Pin(usize, Option<Shape>);

/// The ground on which the arrow lies.
#[derive(Component)]
struct Arrow;

#[derive(Component)]
struct North;

/// What the signs stand on when the land is not shown.
#[derive(Component)]
struct Plate;

/// The name of the land, and under it what is straight ahead.
#[derive(Component)]
struct Name;

/// A line under the name of the land, and what it says.
#[derive(Component)]
struct Decree(usize, String);

/// As many laws as a land can have, and the two lines of a trial.
const LINES: usize = 5;
/// From one line under the block to the next.
const LINE: f32 = 13.0;

#[derive(Component, Default)]
struct Tag {
    says: String,
    shown: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Sign(Sign),
    Seed(Seed),
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: Vec2,
    shape: Shape,
    /// What to call it when it is looked at.
    name: &'static str,
}

/// How far to the right of where one looks, from -PI to PI.
fn aside(yaw: f32, way: Vec2) -> f32 {
    // North is -z, and yaw turns to the left.
    let right = way.x.atan2(-way.y) + yaw;
    (right + PI).rem_euclid(TAU) - PI
}

/// A height in metres above the level of the block, as points: soft at both ends.
fn squash(metres: f32, tall: f32) -> f32 {
    let y = metres * SCALE * tall;
    let most = if y > 0.0 { UP } else { DOWN };
    most * (y / most).tanh()
}

/// Where something `way` metres from the hero is seen, in points from the middle of the block.
/// The same as `tipped` in `hud.wesl`.
fn seen(yaw: f32, way: Vec2, above: f32, tall: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    let (right, ahead) = (way.x * c - way.y * s, -way.x * s - way.y * c);
    Vec2::new(right * SCALE, ahead * SCALE * TIP.x + squash(above, tall) * TIP.y)
}

/// Which column of the land built at `middle` lies over a point.
fn column(middle: Vec2, p: Vec2) -> Option<usize> {
    let cell = ((p - middle) / CELL).round().as_ivec2() + IVec2::splat(HALF);
    (cell.cmpge(IVec2::ZERO).all() && cell.cmplt(IVec2::splat(HALF * 2)).all()).then(|| (cell.y * HALF * 2 + cell.x) as usize)
}

/// What grows tall enough to be seen from above: how wide in columns, how high, and of what.
fn crown(kind: Kind) -> Option<(f32, f32, Mat)> {
    Some(match kind {
        Kind::Giant => (1.2, 5.0, Mat::LeafDark),
        Kind::Colossus => (1.2, 8.0, Mat::LeafDark),
        Kind::Crooked | Kind::Willow => (1.1, 3.5, Mat::LeafDark),
        Kind::Pine | Kind::Cliffpine => (1.0, 3.5, Mat::LeafDark),
        Kind::Culms | Kind::Bamboo => (0.8, 3.5, Mat::Bamboo),
        Kind::Palm => (0.8, 3.0, Mat::LeafMid),
        Kind::DeadTree | Kind::Snag | Kind::Deadwood => (0.4, 3.0, Mat::Bark),
        Kind::Shroom => (1.2, 5.0, Mat::Flower),
        Kind::Parasol | Kind::Toadstool => (0.9, 3.5, Mat::Flower),
        Kind::Shelf => (0.9, 3.0, Mat::Ochre),
        Kind::Needle | Kind::Spire | Kind::Hoodoo | Kind::Column => (0.7, 5.0, Mat::Rock),
        Kind::Butte => (1.2, 9.0, Mat::Ochre),
        Kind::Wall | Kind::Gate => (0.9, 2.5, Mat::Rock),
        _ => return None,
    })
}

/// The columns as they are drawn: every face flat, in one of the colours of the biome.
#[derive(Default)]
struct Columns {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    inks: Vec<[f32; 2]>,
    which: Vec<[f32; 2]>,
    /// Tops are drawn first: nearly all of the sides lie hidden behind them.
    tops: Vec<u32>,
    sides: Vec<u32>,
}

impl Columns {
    /// A face, its corners turning left as seen from outside.
    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3, mat: Mat, shade: f32, which: usize) {
        let first = self.positions.len() as u32;
        for corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.inks.push([mat as u8 as f32, shade]);
            self.which.push([1.0, which as f32]);
        }
        let indices = if normal.y > 0.5 { &mut self.tops } else { &mut self.sides };
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    /// The side of a column that looks `way`, from one height to another.
    fn side(&mut self, middle: Vec2, half: f32, way: IVec2, from: f32, to: f32, mat: Mat, shade: f32, which: usize) {
        let out = way.as_vec2();
        let along = Vec2::new(out.y, -out.x);
        let (a, b) = (middle + (out - along) * half, middle + (out + along) * half);
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        self.quad([at(a, from), at(b, from), at(b, to), at(a, to)], Vec3::new(out.x, 0.0, out.y), mat, shade, which);
    }

    fn top(&mut self, middle: Vec2, half: f32, y: f32, mat: Mat, shade: f32, which: usize) {
        let at = |x: f32, z: f32| Vec3::new(middle.x + x * half, y, middle.y + z * half);
        self.quad([at(-1.0, -1.0), at(-1.0, 1.0), at(1.0, 1.0), at(1.0, -1.0)], Vec3::Y, mat, shade, which);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.inks)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.which)
            .with_inserted_indices(Indices::U32([self.tops, self.sides].concat()))
    }
}

const SIDES: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];

/// The land around `at`. `roofs` are the islands or great caps under the hero, column by column,
/// and `grown` what was planted by hand.
fn build(terrain: Terrain, at: Vec2, roofs: Vec<Option<f32>>, high: Option<f32>, grown: Vec<Placement>) -> Built {
    let side = HALF * 2;
    // Columns stay on the same ground from one build to the next, or it would swim.
    let middle = (at / CELL).round() * CELL;
    let spot = |cell: IVec2| middle + (cell - IVec2::splat(HALF)).as_vec2() * CELL;
    let cells = || (0..side * side).map(move |i| IVec2::new(i % side, i / side));
    let mut ground: Vec<(f32, Mat)> = cells()
        .map(|cell| {
            let p = spot(cell);
            let shape = terrain.shape(p.x, p.y);
            let world = (p / CELL).round().as_ivec2();
            let mat = ground_of(terrain, &shape, p, world, Some(CELL * 0.7));
            match mat {
                Mat::Water => (WATER_LEVEL - 1.5, mat),
                Mat::Cloud | Mat::Flower if shape.clouds > 0.5 && shape.height < CLOUD_LEVEL => (CLOUD_LEVEL, mat),
                // Roads are pale here: they are what one follows.
                Mat::Earth if shape.road < CELL * 0.7 => (shape.height, Mat::Path),
                _ => (shape.height, mat),
            }
        })
        .collect();
    // Islands and great caps over the land, where the hero is up on one of them.
    for (column, roof) in ground.iter_mut().zip(&roofs) {
        if let Some(roof) = roof {
            let hollow = column.1 == Mat::BarkDark || column.1 == Mat::RockDark;
            *column = (*roof, if hollow { Mat::Flower } else { Mat::Moss });
        }
    }
    for column in &mut ground {
        if !matches!(column.1, Mat::Water | Mat::Cloud) {
            column.0 = (column.0 / STEP).round() * STEP;
        }
    }
    // The great rocks stand on it.
    let reach = (HALF as f32 * CELL) + sylva_worldgen::woods::RANGE;
    let range = sylva_worldgen::woods::RANGE;
    let (least, most) = (((middle - reach) / range).floor().as_ivec2(), ((middle + reach) / range).ceil().as_ivec2());
    for peak in (least.y..=most.y).flat_map(|z| (least.x..=most.x).map(move |x| IVec2::new(x, z))).filter_map(|cell| terrain.peak(cell)) {
        let Some(solid) = peak.solid() else { continue };
        for (cell, column) in cells().zip(&mut ground) {
            let away = spot(cell).distance(peak.at.xz());
            if away < solid.radius {
                let inner = away < solid.radius * 0.55;
                let mat = match peak.kind {
                    Kind::Peak if inner => Mat::LeafMid,
                    Kind::Peak => Mat::Rock,
                    _ if inner => Mat::Path,
                    _ => Mat::Ochre,
                };
                let up = peak.at.y + 22.0 * peak.scale * if inner { 1.0 } else { 0.55 } + hash(cell.x, 5, cell.y) * 3.0;
                if up > column.0 {
                    *column = (up, mat);
                }
            }
        }
    }
    let heights: Vec<f32> = ground.iter().map(|column| column.0).collect();
    let tile = |p: Vec2| (p / TILE).floor().as_ivec2();
    let (least, most) = (tile(middle - AROUND - LOST), tile(middle + AROUND + LOST));
    let mut crowns: Vec<Option<(f32, f32, Mat)>> = vec![None; heights.len()];
    let wild = (least.y..=most.y).flat_map(|z| (least.x..=most.x).map(move |x| IVec2::new(x, z))).flat_map(|tile| terrain.trees(tile));
    for plant in wild.chain(grown) {
        let (Some(new), Some(i)) = (crown(plant.kind), column(middle, plant.at.xz())) else { continue };
        let water = matches!(ground[i].1, Mat::Water | Mat::Path);
        if !water && crowns[i].is_none_or(|old| old.1 < new.1 * plant.scale) {
            crowns[i] = Some((new.0, new.1 * plant.scale, new.2));
        }
    }

    // Small trees that touch would be a speckle: of two neighbours only one is drawn.
    for i in 0..crowns.len() {
        let small = |i: usize| crowns[i].is_some_and(|crown| crown.0 < 1.15);
        if small(i) && [1, side as usize, side as usize + 1, side as usize - 1].into_iter().any(|back| i >= back && small(i - back)) {
            crowns[i] = None;
        }
    }
    let level = heights[(HALF * side + HALF) as usize];
    // By how far nearly all of it lies from the ground at the middle.
    let mut around: Vec<f32> = cells().filter(|cell| (*cell - IVec2::splat(HALF)).as_vec2().length() * CELL < AROUND).map(|cell| heights[(cell.y * side + cell.x) as usize] - level).collect();
    let tenth = around.len() / 10;
    let mut apart: Vec<f32> = around.iter().map(|high| high.abs()).collect();
    apart.sort_by(f32::total_cmp);
    let tall = (RISES / (SCALE * apart[apart.len() - tenth - 1].max(0.1))).clamp(TALL.0, TALL.1);
    // The block is cut under nearly the lowest of it.
    around.sort_by(f32::total_cmp);
    let depth = (9.0 - squash(around[tenth], tall)).clamp(DEPTH.0, DEPTH.1);
    let mut out = Columns::default();
    let height = |cell: IVec2| (cell.cmpge(IVec2::ZERO).all() && cell.cmplt(IVec2::splat(side)).all()).then(|| heights[(cell.y * side + cell.x) as usize]);
    for cell in cells() {
        let i = (cell.y * side + cell.x) as usize;
        let which = (cell.y * 64 + cell.x) as usize;
        let (top, mat) = ground[i];
        let p = spot(cell) - middle;
        // Never on the block, wherever the hero goes before the next one.
        if p.abs().max_element() > AROUND + LOST + CELL || p.length() > AROUND + LOST + CELL {
            continue;
        }
        let world = (spot(cell) / CELL).round().as_ivec2();
        // A slope that faces the north west takes the light, the other side lies in shade.
        let slope = height(cell - IVec2::ONE).map_or(0.0, |other| (top - other).clamp(-3.0, 3.0));
        let grain = (hash(world.x, 8, world.y) - 0.5) * 0.09;
        // And what is high is paler than what lies low.
        let shade = if matches!(mat, Mat::Water) { 0.98 + grain * 0.4 } else { 1.0 + slope * 0.085 + grain + (top - level).clamp(-12.0, 14.0) * 0.012 };
        out.top(p, CELL / 2.0, top, mat, shade, which);
        // Only those that can come to the edge need sides all the way down.
        let edge = p.length() > AROUND - LOST - CELL;
        for way in SIDES {
            // Only a side that looks outwards can be left standing at the cut.
            let down = if edge && way.as_vec2().dot(p) > 0.0 { FOOT } else { height(cell + way).unwrap_or(FOOT) };
            if down >= top {
                continue;
            }
            let sod = (top - SOD).max(down);
            out.side(p, CELL / 2.0, way, sod, top, mat, shade * 0.9, which);
            let soil = if matches!(mat, Mat::Rock | Mat::RockDark) { Mat::RockDark } else { Mat::Earth };
            // Each column a shade of its own, so that the cut reads as laid in blocks.
            let laid = 0.88 + 0.24 * hash(world.x, 9, world.y);
            if down == FOOT {
                // Earth under every column, and darker earth further down.
                let deep = (sod - ROCK).min(level - ROCK).max(sod - ROCK * 2.0);
                out.side(p, CELL / 2.0, way, deep, sod, soil, 0.95 * laid, which);
                out.side(p, CELL / 2.0, way, LIP, deep, Mat::BarkDark, 0.82 * laid, which);
                out.side(p, CELL / 2.0, way, FOOT, LIP, Mat::Lacquer, 1.0, which);
            } else if down < sod {
                out.side(p, CELL / 2.0, way, down, sod, soil, 0.95 * laid, which);
            }
        }
        if let Some((wide, high, leaf)) = crowns[i] {
            let lift = |out: &mut Columns, half: f32, from: f32, to: f32, mat: Mat| {
                out.top(p, half, to, mat, 1.0 + grain, which);
                SIDES.into_iter().for_each(|way| out.side(p, half, way, from, to, mat, 0.92, which));
            };
            let half = CELL / 2.0 * wide * 0.94;
            lift(&mut out, half, top, top + high * 0.75, leaf);
            if wide >= 0.7 {
                lift(&mut out, half * 0.55, top + high * 0.75, top + high, if leaf == Mat::LeafDark { Mat::LeafMid } else { leaf });
            }
        }
    }
    Built { mesh: Some(out.mesh()), at: middle, seed: terrain.seed, high, heights, tall, depth }
}

/// Letters with a dark rim of one voxel, to be read over a bright sky.
fn inked(mut shape: Assembly) -> Assembly {
    for part in &mut shape.parts {
        let model = &part.model;
        let letter = |p: IVec3| model.get(IVec3::new(p.x - 1, p.y - 1, 0));
        part.model = VoxelModel::from_fn(IVec3::new(model.size.x + 2, model.size.y + 2, 2), |p| {
            let mat = Mat::ALL[(letter(p).max(1) - 1) as usize];
            match () {
                _ if letter(p) != 0 => Some(mat),
                _ => (p.z == 0 && (-1..=1).any(|i| (-1..=1).any(|j| letter(p + IVec3::new(i, j, 0)) != 0))).then_some(Mat::Ink),
            }
        });
        part.transform = part.transform * Affine3A::from_translation(Vec3::new(-1.0, -1.0, -1.0));
    }
    shape
}

/// A round thin slab of lacquer with a ring marked on it, seen from above.
fn plate(radius: i32) -> Assembly {
    let wide = radius * 2 + 1;
    let model = VoxelModel::from_fn(IVec3::new(wide, wide, 2), |p| {
        let far = (p.truncate() - IVec2::splat(radius)).as_vec2().length() / radius as f32;
        (far <= 1.0).then_some(if p.z == 1 && (far - 0.78).abs() < 0.5 / radius as f32 { Mat::LacquerMarked } else { Mat::Lacquer })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0, wide as f32 / 2.0, 1.0), Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, mut huds: ResMut<Assets<HudMaterial>>, mut meshes: ResMut<Assets<Mesh>>, chips: Res<Chips>) {
    let [ink, land_ink, name_ink] = [(); 3].map(|_| huds.add(HudMaterial::default()));
    let gone = Transform::from_scale(Vec3::ZERO);
    // Stands for what is not shaped yet, under a scale of nothing.
    let empty = chips.of(Mat::Path).0;
    let drawn_with = |mesh: Handle<Mesh>, ink: &Handle<HudMaterial>| (Mesh3d(mesh), MeshMaterial3d(ink.clone()), NotShadowCaster);
    let north = meshes.add(mesh_of(&inked(letters::line("N", Mat::Silk))));
    let arrow = meshes.add(mesh_of(&drawn(Sign::Hero(0))));
    let slab = meshes.add(mesh_of(&plate((RADIUS * BARE) as i32)));
    let root = Root { fade: Fade::default(), ink: ink.clone(), land_ink: land_ink.clone(), name_ink: name_ink.clone(), marks: Vec::new(), wait: 0.0, built: None, coming: None, level: 0.0, tall: TALL.1, depth: DEPTH.0, was: Vec2::ZERO, name: "", next: ("", 0.0), shown_name: 0.0 };
    commands.spawn((root, gone, Visibility::default(), ChildOf(*camera))).with_children(|map| {
        map.spawn((Land, drawn_with(empty.clone(), &land_ink), NoFrustumCulling, gone));
        map.spawn((Arrow, gone, Visibility::default())).with_children(|lie| {
            lie.spawn((drawn_with(arrow, &ink), Transform::default()));
        });
        map.spawn((Plate, drawn_with(slab, &ink), gone));
        map.spawn((North, drawn_with(north, &ink), gone));
        for i in 0..SIGNS {
            map.spawn((Pin(i, None), drawn_with(empty.clone(), &ink), gone));
        }
        map.spawn((Name, drawn_with(empty.clone(), &name_ink), gone));
        for i in 0..LINES {
            map.spawn((Decree(i, String::new()), drawn_with(empty.clone(), &name_ink), gone));
        }
        map.spawn((Tag::default(), drawn_with(empty.clone(), &ink), gone));
    });
}

/// Heart-trees, where the hero fell and the places close by, the most wanted first.
fn marks(terrain: &Terrain, regions: &Regions, chart: &Chart, at: Vec2) -> Vec<Mark> {
    let mut out: Vec<Mark> = chart.fell.map(|fell| Mark { at: fell.xz(), shape: Shape::Sign(Sign::Fell), name: "You fell here" }).into_iter().collect();
    // Once the first planting has told where it lies, the First Tree is always on it.
    let first = terrain.first_tree();
    if progress(regions, first).planted > 0 && !regions.tamed.contains(&first) {
        out.push(Mark { at: terrain.heart(first), shape: Shape::Sign(Sign::Tree), name: "The First Tree" });
    }
    // A waystone that was read has nothing more to say.
    let read = |spot: &Spot| spot.sign == Sign::Waystone && regions.read.contains(&terrain.region(spot.at.xz()));
    let near = places(terrain, regions, chart, at, AROUND - 2.0).into_iter().filter(|spot| !read(spot));
    out.extend(near.take(4).map(|spot| Mark { at: spot.at.xz(), shape: Shape::Sign(spot.sign), name: spot.name() }));
    let mut far = 0;
    let known = trees(terrain, regions, chart, at, REACH).into_iter().filter(|(id, ..)| *id != first || regions.tamed.contains(&first));
    out.extend(known.filter(|(_, heart, _)| {
        let beyond = heart.distance(at) > AROUND;
        far += beyond as usize;
        !beyond || far <= FAR_TREES
    }).map(|(id, heart, known)| Mark {
        at: heart,
        shape: match known {
            Known::Afar => Shape::Sign(Sign::Afar),
            Known::Reached => Shape::Sign(Sign::Tree),
            Known::Planted(seed) => Shape::Seed(seed),
        },
        name: words::land(terrain.character(id)),
    }));
    out
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn turn(
    time: Res<Time<Real>>,
    (me, settings, menu, orbit): (Res<crate::Me>, Res<Settings>, Res<Menu>, Res<Orbit>),
    (place, regions, chart, trials): (Res<Place>, Res<Regions>, Res<Chart>, Res<Trials>),
    heroes: Query<(&Player, &Body)>,
    (projection, windows): (Single<&Projection, With<Camera3d>>, Query<&Window>),
    mut root: Single<(&mut Root, &mut Transform)>,
    mut land: Single<(&mut Mesh3d, &mut Transform), (With<Land>, Without<Root>)>,
    mut pins: Query<(&mut Pin, &mut Mesh3d, &mut Transform), (Without<Root>, Without<Land>)>,
    mut arrow: Single<(&mut Transform, &Children), (With<Arrow>, Without<Root>, Without<Land>, Without<Pin>)>,
    mut north: Single<&mut Transform, (With<North>, Without<Root>, Without<Land>, Without<Pin>, Without<Arrow>)>,
    mut name: Single<(&mut Mesh3d, &mut Transform), (With<Name>, Without<Root>, Without<Land>, Without<Pin>, Without<Arrow>, Without<North>)>,
    mut tag: Single<(&mut Tag, &mut Mesh3d, &mut Transform), (Without<Root>, Without<Land>, Without<Pin>, Without<Arrow>, Without<North>, Without<Name>)>,
    mut needles: Query<&mut Transform, (Without<Root>, Without<Land>, Without<Pin>, Without<Arrow>, Without<North>, Without<Name>, Without<Tag>, Without<Plate>)>,
    mut plate: Single<&mut Transform, (With<Plate>, Without<Root>, Without<Land>, Without<Pin>, Without<Arrow>, Without<North>, Without<Name>, Without<Tag>)>,
    mut carved: ResMut<Carved>,
    (mut meshes, mut huds): (ResMut<Assets<Mesh>>, ResMut<Assets<HudMaterial>>),
) {
    let (map, drawn_at) = &mut *root;
    let map: &mut Root = map;
    let dt = time.delta_secs().min(0.05);
    let under = heroes.iter().any(|(player, body)| *player == me.0 && crate::roots::below(body.at));
    map.fade.go(!menu.is_open() && !under, settings.lively, dt);
    // Nothing of the land above lingers over a room.
    if under {
        drawn_at.scale = Vec3::ZERO;
        return;
    }
    map.fade.paint(&map.ink, &mut huds);
    map.fade.paint(&map.land_ink, &mut huds);
    if map.fade.shown == 0.0 {
        drawn_at.scale = Vec3::ZERO;
        return;
    }
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let (terrain, at, yaw) = (place.0.terrain, body.at.xz(), orbit.yaw);
    let view = view_of(&projection);
    // In the fine points of the boards, from the top right corner, whatever the shape of the window.
    let unit = fine(windows.iter().next().map(|window| window.physical_height() as f32));
    let corner = Vec2::new(180.0 * view.x / view.y, 180.0) / unit - Vec2::new(RADIUS + MARGIN, MARGIN + 50.0);
    **drawn_at = hung_by(view, corner.round(), 1.0, unit);
    drawn_at.scale *= map.fade.size();
    let ring = if settings.map_corner { 1.0 } else { BARE };

    // The land: built when the hero has walked on, and taken when it is there.
    if settings.map_corner {
        if let Some(task) = &mut map.coming {
            if let Some(mut built) = block_on(poll_once(task)) {
                // The first one is a chip that others use.
                if map.built.is_some() {
                    meshes.remove(land.0.0.id());
                }
                land.0.0 = meshes.add(built.mesh.take().expect("built with its shape"));
                if map.built.is_none() {
                    (map.tall, map.depth) = (built.tall, built.depth);
                    map.level = column(built.at, at).map_or(body.at.y, |i| built.heights[i]);
                }
                (map.built, map.coming) = (Some(built), None);
            }
        } else {
            let under = terrain.surface(at.x, at.y);
            // Up on an island or a great cap.
            let high = (body.at.y > under + 5.0).then_some(body.at.y);
            let stale = map.built.as_ref().is_none_or(|built| {
                built.seed != terrain.seed || built.at.distance(at) > AGAIN || built.high.is_some() != high.is_some() || built.high.zip(high).is_some_and(|(was, is)| (was - is).abs() > 6.0)
            });
            if stale {
                let middle = (at / CELL).round() * CELL;
                let roofs = high.map_or_else(Vec::new, |feet| {
                    (0..4 * HALF * HALF)
                        .map(|i| {
                            let p = middle + (IVec2::new(i % (HALF * 2), i / (HALF * 2)) - IVec2::splat(HALF)).as_vec2() * CELL;
                            place.0.roof(p.x, p.y).filter(|top| *top < feet + 8.0)
                        })
                        .collect()
                });
                let grown = place.0.sites().flat_map(|site| &site.placements).filter(|plant| plant.at.xz().distance(at) < AROUND + LOST).cloned().collect();
                map.coming = Some(AsyncComputeTaskPool::get().spawn(async move { build(terrain, middle, roofs, high, grown) }));
            }
        }
    }
    let built = map.built.as_ref().filter(|built| built.seed == terrain.seed && built.at.distance(at) < LOST);
    let under = |p: Vec2| built.and_then(|built| column(built.at, p).map(|i| built.heights[i]));
    // Level with the ground under the hero, without a jolt.
    let ground = under(at).unwrap_or(body.at.y);
    if (ground - map.level).abs() > 30.0 {
        map.level = ground;
    }
    map.level += (ground - map.level) * (dt * 6.0).min(1.0);
    if let Some(built) = built {
        map.tall += (built.tall - map.tall) * (dt * 4.0).min(1.0);
        map.depth += (built.depth - map.depth) * (dt * 4.0).min(1.0);
    }
    let (level, tall) = (map.level, map.tall);
    let shows = settings.map_corner && built.is_some();
    land.1.scale = if shows { Vec3::ONE } else { Vec3::ZERO };
    if let Some(built) = built.filter(|_| shows) {
        let off = at - built.at;
        let relief = Relief {
            at: Vec4::new(off.x, off.y, AROUND, level),
            way: Vec4::new(yaw.sin(), yaw.cos(), CELL, tall),
            size: Vec4::new(SCALE, UP, DOWN, map.depth),
        };
        if huds.get(&map.land_ink).is_some_and(|ink| ink.relief != relief)
            && let Some(mut ink) = huds.get_mut(&map.land_ink)
        {
            ink.relief = relief;
        }
    }

    map.wait -= dt;
    if map.wait <= 0.0 {
        map.wait = 0.25;
        map.marks = marks(&terrain, &regions, &chart, at);
    }
    let friends = heroes.iter().filter(|(player, _)| **player != me.0).map(|(_, friend)| Mark { at: friend.at.xz(), shape: Shape::Sign(Sign::Friend), name: "Friend" });
    let all: Vec<Mark> = friends.chain(map.marks.iter().copied()).collect();

    // Where each sign stands: those that are further than the edge wait there, smaller. One that
    // would hide a more wanted one is left out.
    let mut taken: Vec<Vec2> = vec![Vec2::ZERO];
    let mut stand: Vec<(Shape, Vec2, f32)> = Vec::new();
    let mut ahead: Option<(f32, &Mark)> = None;
    for mark in &all {
        let way = mark.at - at;
        let gap = way.length();
        let off = aside(yaw, way);
        if off.abs() < 0.2 && ahead.is_none_or(|(other, _)| off.abs() < other) && gap > 6.0 {
            ahead = Some((off.abs(), mark));
        }
        let beyond = gap > AROUND - 2.0 || !settings.map_corner;
        let reach = AROUND * ring;
        let spot = if beyond { seen(yaw, way.normalize_or_zero() * reach, 0.0, tall) } else { seen(yaw, way, under(mark.at).map_or(0.0, |h| h - level), tall) };
        let heart = matches!(mark.shape, Shape::Seed(_) | Shape::Sign(Sign::Afar | Sign::Tree));
        let size = if heart && gap <= AROUND - 2.0 { 1.5 } else { 1.0 };
        let size = if matches!(mark.shape, Shape::Seed(_)) { size * 0.6 } else { size };
        // Stands on its place, its foot on the ground.
        let spot = (spot + Vec2::new(0.0, if beyond { 0.0 } else { 4.0 * size })).round();
        if stand.len() < SIGNS && taken.iter().all(|other| other.distance(spot) > if beyond { 8.0 } else { 9.0 }) {
            taken.push(spot);
            stand.push((mark.shape, spot, size));
        }
    }
    for (mut pin, mut mesh, mut shown) in &mut pins {
        let Some((shape, spot, size)) = stand.get(pin.0).copied() else {
            shown.scale = Vec3::ZERO;
            continue;
        };
        if pin.1 != Some(shape) {
            pin.1 = Some(shape);
            mesh.0 = match shape {
                Shape::Sign(sign) => carved.cut(format!("sign {sign:?}"), &mut meshes, || drawn(sign)),
                Shape::Seed(seed) => carved.cut(format!("seed {seed:?}"), &mut meshes, || seed_shape(seed, 1.0)),
            };
        }
        // Those in front stand over those behind, and seeds are round.
        let front = 2.0 - pin.0 as f32 * 0.15;
        *shown = Transform::from_translation(spot.extend(front)).with_scale(Vec3::new(size, size, 0.15));
    }

    let (arrow_at, needle) = &mut *arrow;
    **arrow_at = Transform::from_xyz(0.0, 2.0, 3.0).with_scale(Vec3::new(1.0, TIP.x, 0.15));
    if let Some(mut needle) = needle.first().and_then(|needle| needles.get_mut(*needle).ok()) {
        needle.rotation = Quat::from_rotation_z(body.yaw - yaw);
    }
    **plate = Transform::from_xyz(0.0, 0.0, -0.5).with_scale(if settings.map_corner { Vec3::ZERO } else { Vec3::new(1.0, TIP.x, 0.15) });
    // Just outside the edge, and further if a sign waits there.
    let mut n = seen(yaw, Vec2::new(0.0, -(AROUND * ring + 11.0)), 0.0, tall);
    if stand.iter().any(|(_, spot, _)| spot.distance(n) < 10.0) {
        n = seen(yaw, Vec2::new(0.0, -(AROUND * ring + 26.0)), 0.0, tall);
    }
    **north = Transform::from_translation((n - Vec2::new(2.0, 3.0)).round().extend(2.5)).with_scale(Vec3::new(1.0, 1.0, 0.15));

    // The name of the land, which changes once one is really in another.
    let id: RegionId = terrain.region(at);
    let here = words::land(terrain.character(id));
    if std::mem::replace(&mut map.was, at).distance(at) > LOST {
        map.name = "";
    }
    map.next = if map.next.0 == here { (here, map.next.1 + dt) } else { (here, 0.0) };
    let changes = here != map.name && (map.name.is_empty() || map.next.1 > SETTLED);
    map.shown_name = (map.shown_name + dt * if changes { -4.0 } else { 3.0 }).clamp(0.0, 1.0);
    if changes && (map.shown_name == 0.0 || map.name.is_empty()) {
        map.name = here;
        name.0.0 = carved.cut(format!("relief name {here}"), &mut meshes, || inked(Face::Head.line(here, Mat::Silk)));
    }
    let gone = 1.0 - map.shown_name * map.fade.shown;
    if huds.get(&map.name_ink).is_some_and(|ink| ink.gone.x != gone)
        && let Some(mut ink) = huds.get_mut(&map.name_ink)
    {
        ink.gone.x = gone;
    }
    // Centred under the block, unless that would leave the view.
    let under_block = under_block(settings.map_corner);
    *name.1 = Transform::from_xyz(centred(Face::Head.width(map.name)), under_block, 3.0).with_scale(Vec3::new(1.0, 1.0, 0.15));

    let (tag, words_mesh, words_at) = &mut *tag;
    if let Some((_, mark)) = ahead {
        let gap = mark.at.distance(at);
        let far = if gap < 100.0 { (gap / 5.0).round() * 5.0 } else { (gap / 10.0).round() * 10.0 };
        // A heart-tree of this very land would say its name twice.
        let name = if mark.name == map.name { "Heart-tree" } else { mark.name };
        let says = format!("{name}, {far:.0} m");
        if tag.says != says {
            words_mesh.0 = carved.cut(format!("relief tag {says}"), &mut meshes, || inked(letters::line(&says, Mat::Silk)));
            tag.says = says;
        }
    }
    tag.shown = (tag.shown + dt * if ahead.is_some() { 8.0 } else { -6.0 }).clamp(0.0, 1.0);
    let size = if tag.shown == 0.0 { 0.0 } else { 1.0 };
    // Under the laws of the land, where there are any.
    let low = under_block - LINE * (1 + under_name(&terrain, &trials, me.0.0, id).len()) as f32 - 2.0 * (1.0 - tag.shown);
    **words_at = Transform::from_xyz(centred(letters::width(&tag.says)), low.round(), 3.0).with_scale(Vec3::new(size, size, 0.15 * size));
}

/// How high under the block the name of the land hangs.
fn under_block(corner: bool) -> f32 {
    if corner { -68.0 } else { -48.0 }
}

/// Centred under the block, unless that would leave the view.
fn centred(wide: i32) -> f32 {
    (-wide as f32 / 2.0).min(RADIUS + MARGIN - 10.0 - wide as f32).round()
}

/// What stands under the name of the land: its laws in a few words, and while one is in a trial
/// here its score and the time left.
fn under_name(terrain: &Terrain, trials: &Trials, me: u8, id: RegionId) -> Vec<String> {
    let mut lines: Vec<String> = terrain.laws(id).iter().map(|law| words::law_name(law).into()).collect();
    if let Some(trial) = trials.running.as_ref().filter(|trial| trial.region == id && trial.heroes.contains(&me)) {
        lines.push(format!("Trial of {}", score(trial.hardships)));
        if trial.has(Hardship::Hurried) {
            let left = (HURRIED - trial.age).max(0.0) as u32;
            lines.push(format!("{}:{:02} left", left / 60, left % 60));
        }
    }
    lines
}

fn decreed(
    (me, settings, place, trials): (Res<crate::Me>, Res<Settings>, Res<Place>, Res<Trials>),
    heroes: Query<(&Player, &Body)>,
    mut lines: Query<(&mut Decree, &mut Mesh3d, &mut Transform)>,
    mut carved: ResMut<Carved>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == me.0) else { return };
    let terrain = place.0.terrain;
    let says = under_name(&terrain, &trials, me.0.0, terrain.region(body.at.xz()));
    for (mut line, mut mesh, mut shown) in &mut lines {
        let Some(says) = says.get(line.0) else {
            shown.scale = Vec3::ZERO;
            continue;
        };
        if line.1 != *says {
            line.1 = says.clone();
            mesh.0 = carved.cut(format!("relief under {says}"), &mut meshes, || inked(letters::line(says, Mat::Ochre)));
        }
        let y = under_block(settings.map_corner) - LINE * (line.0 + 1) as f32;
        *shown = Transform::from_xyz(centred(letters::width(says)), y, 3.0).with_scale(Vec3::new(1.0, 1.0, 0.15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn what_is_to_the_right_is_shown_to_the_right() {
        // Looking north, east is a quarter to the right.
        assert!((aside(0.0, Vec2::X) - FRAC_PI_2).abs() < 1e-4);
        // Turned to the left, towards the west: north is now to the right.
        assert!((aside(FRAC_PI_2, Vec2::NEG_Y) - FRAC_PI_2).abs() < 1e-4);
        assert!(aside(FRAC_PI_2, Vec2::NEG_X).abs() < 1e-4);
    }

    #[test]
    fn up_on_the_map_is_where_one_looks() {
        // Looking north, north is up and east is right.
        assert!(seen(0.0, Vec2::new(0.0, -50.0), 0.0, 2.0).y > 20.0 && seen(0.0, Vec2::X * 50.0, 0.0, 2.0).x > 20.0);
        // Turned to the west.
        let west = seen(FRAC_PI_2, Vec2::new(-50.0, 0.0), 0.0, 2.0);
        assert!(west.y > 20.0 && west.x.abs() < 0.1, "{west}");
        // What is higher stands higher, and no cliff goes further than `UP`.
        assert!(squash(5.0, 2.0) > squash(1.0, 2.0) && squash(500.0, 2.0) <= UP && squash(-500.0, 2.0) >= -DOWN);
    }

    #[test]
    fn the_land_is_cut_out_around_the_hero() {
        let built = build(Terrain { seed: 7 }, Vec2::new(300.0, -200.0), Vec::new(), None, Vec::new());
        assert!(built.at.distance(Vec2::new(300.0, -200.0)) < CELL);
        let mesh = built.mesh.unwrap();
        assert!(mesh.count_vertices() > 4000 && mesh.count_vertices() < 120_000, "{}", mesh.count_vertices());
        assert!(HALF * 2 <= 64 && column(built.at, built.at + Vec2::splat(AROUND)).is_some());
    }
}
