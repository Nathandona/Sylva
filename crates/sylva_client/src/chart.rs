//! What the player has seen of the world, and the map of the menu drawn from it. The land itself is never stored, only which part of it was seen.

use crate::{
    board::{Carved, What},
    menu::Menu,
    meshing::mesh_of,
    save,
};
use bevy::{
    mesh::VertexAttributeValues,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::PathBuf};
use sylva_sim::{Body, Place, Player, SimSystems, arms::Seed, region::Regions, risk::Remnants, wild::Lair};
use sylva_worldgen::{Assembly, FindKind, Kind, Site, Mat, Part, RegionId, Terrain, VoxelModel, noise::{hash, value}, terrain::{CLOUD_LEVEL, WATER_LEVEL}, woods::RANGE};

/// The chart is read in every game, and written only by those that are remembered.
pub struct ChartPlugin {
    /// The map of the journey that is loaded, if there is one.
    pub file: Option<PathBuf>,
    pub keeps: bool,
}

impl Plugin for ChartPlugin {
    fn build(&self, app: &mut App) {
        let mut chart = Chart { keeps: self.keeps, ..default() };
        chart.open(self.file.clone());
        app.insert_resource(chart)
            .add_systems(Update, (look_around, survey, keep).chain().after(SimSystems));
    }
}

/// Side of the squares in which the land is remembered, and how far a hero sees it, in metres.
const CELL: f32 = 24.0;
const SIGHT: f32 = 84.0;
/// Heart-trees this close are known, even if nobody has been there: they can be seen from afar.
pub const TOLD: f32 = 480.0;

/// Metres to a point of the board, from the closest to the widest.
pub const ZOOMS: [f32; 5] = [0.55, 1.1, 2.2, 4.4, 8.8];
/// Size of the map on its board, in points, and of one of its voxels.
pub const WINDOW: Vec2 = Vec2::new(594.0, 339.0);
const GRAIN: f32 = 3.0;

#[derive(Resource)]
pub struct Chart {
    seen: HashSet<IVec2>,
    /// What stands in the regions met so far. Long to find out, and always the same.
    places: HashMap<RegionId, Vec<Spot>>,
    /// The light where the hero was beaten, until they take back what it keeps.
    pub fell: Option<Vec3>,
    pub zoom: usize,
    /// What the picture on the board shows, and how many were drawn.
    drawn: Option<(IVec2, usize, usize)>,
    pub count: u32,
    last: Option<IVec2>,
    file: Option<PathBuf>,
    keeps: bool,
    saved: usize,
    wait: f32,
}

impl Default for Chart {
    fn default() -> Self {
        Self { seen: HashSet::new(), places: HashMap::new(), fell: None, zoom: 3, drawn: None, count: 0, last: None, file: None, keeps: false, saved: 0, wait: 0.0 }
    }
}

fn cell_of(p: Vec2) -> IVec2 {
    (p / CELL).floor().as_ivec2()
}

impl Chart {
    /// Forgets everything, and reads the map of another journey.
    pub fn open(&mut self, file: Option<PathBuf>) {
        let seen = file.as_deref().map(|file| save::read::<Saved>(file).cells()).unwrap_or_default();
        // The pictures go on counting, so that the board never shows one of the old world.
        *self = Chart { file: file.filter(|_| self.keeps), keeps: self.keeps, saved: seen.len(), seen, count: self.count + 1, zoom: self.zoom, ..default() };
    }

    /// Writes what was seen, if anything was.
    pub fn flush(&mut self) {
        if self.saved == self.seen.len() {
            return;
        }
        (self.saved, self.wait) = (self.seen.len(), 0.0);
        if let Some(file) = &self.file
            && let Err(error) = save::write(file, &Saved::of(&self.seen))
        {
            warn!("could not save to {}: {error}", file.display());
        }
    }

    /// Learns what can be seen from here.
    pub fn learn(&mut self, p: Vec2, sight: f32) {
        let (middle, wide) = (cell_of(p), (sight / CELL).ceil() as i32);
        for z in -wide..=wide {
            for x in -wide..=wide {
                let cell = middle + IVec2::new(x, z);
                if ((cell.as_vec2() + 0.5) * CELL).distance(p) < sight {
                    self.seen.insert(cell);
                }
            }
        }
    }

    pub fn knows(&self, p: Vec2) -> bool {
        self.seen.contains(&cell_of(p))
    }

    /// The edge of what is known wanders, like the edge of a stain.
    fn shows(&self, p: Vec2) -> bool {
        let at = (p / 5.0).floor().as_ivec2();
        let stray = Vec2::new(hash(at.x, 71, at.y), hash(at.x, 72, at.y)) - 0.5;
        self.knows(p + stray * 15.0)
    }

    /// Draws the map again if it is not of here any more. Says which picture is right.
    pub fn draw(&mut self, terrain: Terrain, at: Vec2, carved: &mut Carved, meshes: &mut Assets<Mesh>) -> u32 {
        let wanted = (at.round().as_ivec2(), self.zoom, self.seen.len());
        if self.drawn != Some(wanted) {
            self.drawn = Some(wanted);
            self.count += 1;
            let step = ZOOMS[self.zoom] * GRAIN;
            let size = (WINDOW / GRAIN).as_ivec2();
            let (seen, unseen) = picture(terrain, at, step, size, |p, _| if self.shows(p) { Sight::Seen } else { Sight::Told });
            let mut map = mesh_of(&seen);
            map.merge(&dimmed(mesh_of(&unseen))).expect("both are made alike");
            carved.put(What::MAP, meshes.add(map));
        }
        self.count
    }
}

/// The middle of one voxel of a picture, as a place in the world.
fn spot(at: Vec2, step: f32, size: IVec2, x: i32, y: i32) -> Vec2 {
    at + (Vec2::new(x as f32, (size.y - 1 - y) as f32) - (size - 1).as_vec2() / 2.0) * step
}

const LAYERS: i32 = 6;

/// How much light is taken from land that nobody has seen.
const DIMMED: f32 = 2.5;

/// What is drawn of a point of the land.
#[derive(Clone, Copy, PartialEq)]
enum Sight {
    Nothing,
    /// Never seen: its shape and its biome, but no road and no peak.
    Told,
    Seen,
}

/// The same drawing in the dark: as if it lay at the bottom of a deep corner.
fn dimmed(mut mesh: Mesh) -> Mesh {
    if let Some(VertexAttributeValues::Float32x2(surface)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        surface.iter_mut().for_each(|[_, open]| *open -= DIMMED);
    }
    mesh
}

/// How much a point lies between two lands: 0 well inside one of them, 1 half way.
fn fades(share: f32) -> f32 {
    1.0 - (share * 2.0 - 1.0).abs()
}

/// What the land is at a point, as the maps paint it: how high on the big one, and of what. `cell`
/// is the voxel it is painted on, for the grain, and `road` how far from a road still shows one.
pub(crate) fn ground_of(terrain: Terrain, shape: &sylva_worldgen::terrain::Shape, p: Vec2, cell: IVec2, road: Option<f32>) -> (i32, Mat) {
    let (x, y, height) = (cell.x, cell.y, shape.height);
    let high = ((height + 2.0) / 7.0) as i32;
    // Large strokes, as a painter would: the ground itself is too speckled for a map.
    let woods = value(p.x * 0.022, p.y * 0.022, terrain.seed + 90);
    // One land fades into the next in patches, then grains. No line says where a region ends.
    let mixed = (value(p.x * 0.03, p.y * 0.03, terrain.seed + 91) - 0.5) * 0.9 + (hash(x, 6, y) - 0.5) * 0.5;
    let (clouds, canyon) = (shape.clouds + mixed * fades(shape.clouds), shape.canyon + mixed * fades(shape.canyon));
    match () {
        _ if shape.clouds > 0.5 && height < CLOUD_LEVEL => (0, if hash(x / 5, 4, y / 2) > 0.8 { Mat::Flower } else { Mat::Cloud }),
        _ if height < WATER_LEVEL => (0, Mat::Water),
        // A road is thinner than a voxel of the widest maps, and still has to be found.
        _ if road.is_some_and(|road| shape.road < road) => (high, Mat::Earth),
        // Gorges: brown lines for the cliffs, then sand and pale stone from one terrace to the next.
        _ if canyon > 0.5 => (high, if shape.bare > 0.6 { Mat::Earth } else if (height / 6.0) as i32 % 2 == 1 { Mat::Path } else { Mat::Ochre }),
        // Dark ground under the caps, with their lights in patches.
        _ if shape.hollow + mixed * fades(shape.hollow) > 0.5 => (high, if woods > 0.76 { Mat::Sprout } else if woods > 0.42 { Mat::RockDark } else { Mat::BarkDark }),
        _ if shape.bare > 0.6 => (high, Mat::Rock),
        _ if clouds > 0.5 => (high, if woods > 0.55 { Mat::LeafLight } else { Mat::Moss }),
        _ if woods > 0.5 => (high, Mat::LeafMid),
        _ => (high, Mat::MossDark),
    }
}

/// The land from above, as a low relief: north is up. `sight` is asked for each voxel. What was
/// seen comes first, then what was not.
fn picture(terrain: Terrain, at: Vec2, step: f32, size: IVec2, sight: impl Fn(Vec2, IVec2) -> Sight + Sync) -> (Assembly, Assembly) {
    let rows: Vec<i32> = (0..size.y).collect();
    let share = rows.len().div_ceil(8).max(1);
    let one = |x: i32, y: i32| {
        let p = spot(at, step, size, x, y);
        let sight = sight(p, IVec2::new(x, y));
        (sight != Sight::Nothing).then(|| {
            let shape = terrain.shape(p.x, p.y);
            let (high, mat) = ground_of(terrain, &shape, p, IVec2::new(x, y), (sight == Sight::Seen).then_some((step * 0.6).max(2.4)));
            // Flat where nobody has been, which is also much less to build.
            (sight, if sight == Sight::Seen { high } else { 0 }, mat)
        })
    };
    let ground: Vec<Option<(Sight, i32, Mat)>> = std::thread::scope(|scope| {
        let parts: Vec<_> = rows.chunks(share).map(|rows| scope.spawn(|| rows.iter().flat_map(|y| (0..size.x).map(|x| one(x, *y))).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|part| part.join().expect("land can always be drawn")).collect()
    });
    let [mut model, mut unseen] = [(); 2].map(|_| VoxelModel::new(size.x, size.y, LAYERS));
    for (i, ground) in ground.iter().enumerate() {
        let Some((sight, high, mat)) = ground else { continue };
        let (x, y) = (i as i32 % size.x, i as i32 / size.x);
        for z in 0..=(*high).clamp(0, LAYERS - 2) {
            if *sight == Sight::Seen { &mut model } else { &mut unseen }.set(IVec3::new(x, y, z), *mat);
        }
    }
    // The great peaks stand on it.
    let reach = size.as_vec2() * step / 2.0 + RANGE;
    let (least, most) = (((at - reach) / RANGE).floor().as_ivec2(), ((at + reach) / RANGE).ceil().as_ivec2());
    for cell in (least.y..=most.y).flat_map(|z| (least.x..=most.x).map(move |x| IVec2::new(x, z))) {
        let Some(peak) = terrain.peak(cell) else { continue };
        let Some(solid) = peak.solid() else { continue };
        let middle = (peak.at.xz() - at) / step * Vec2::new(1.0, -1.0) + (size - 1).as_vec2() / 2.0;
        let wide = solid.radius / step;
        for y in (middle.y - wide) as i32..=(middle.y + wide) as i32 + 1 {
            for x in (middle.x - wide) as i32..=(middle.x + wide) as i32 + 1 {
                let away = Vec2::new(x as f32, y as f32).distance(middle);
                if away < wide.max(0.7) && model.get(IVec3::new(x, y, 0)) != 0 {
                    let mat = if peak.kind != Kind::Peak { if away < wide * 0.6 { Mat::Path } else { Mat::BarkDark } } else if away < wide * 0.55 { Mat::LeafMid } else if hash(x, 5, y) > 0.5 { Mat::Rock } else { Mat::RockDark };
                    (0..LAYERS).for_each(|z| model.set(IVec3::new(x, y, z), mat));
                }
            }
        }
    }
    let board = |model| {
        let mut out = Assembly::default();
        out.push(Part::new(model, (size.as_vec2() / 2.0).extend(0.0), Vec3::ZERO, Quat::IDENTITY, GRAIN));
        out
    };
    (board(model), board(unseen))
}

/// What is known of a heart-tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Known {
    /// Seen from afar only.
    Afar,
    Reached,
    Planted(Seed),
}

/// Heart-trees that the player knows of within `reach` metres, the closest first.
pub fn trees(terrain: &Terrain, regions: &Regions, chart: &Chart, at: Vec2, reach: f32) -> Vec<(RegionId, Vec2, Known)> {
    let near = terrain.regions_near(at, reach).into_iter().filter_map(|id| {
        let heart = terrain.heart(id);
        let known = match regions.planted(id) {
            Some(seed) => Known::Planted(seed),
            None if regions.reached.contains(&id) => Known::Reached,
            None if heart.distance(at) < TOLD || chart.knows(heart) || regions.tells(id) => Known::Afar,
            None => return None,
        };
        Some((id, heart, known))
    });
    near.collect()
}

/// Small drawings for the maps, dark around so that they show on any land.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    /// A heart-tree nobody has reached, and one that was.
    Afar,
    Tree,
    Friend,
    Fell,
    /// A larger bag.
    Bag,
    /// The mask of a guardian that has changed.
    Mask,
    /// What stands between two heart-trees.
    Camp,
    Lanterns,
    Spring,
    Waystone,
    Chest,
    /// Where the one who is wanted lives.
    Wanted,
    /// The hero, seen from above, and how many eighths of a turn they made to the left.
    Hero(u8),
}

const TREE: [&str; 10] = [
    "....###....",
    "...#####...",
    ".##..o.....",
    "####.o..##.",
    "###o.o.####",
    "..oooooo##.",
    "....oo.....",
    "....oo.....",
    "...oooo....",
    ".ooo..ooo..",
];
const BAG: [&str; 9] = ["..ooo..", ".o...o.", "#######", "##ooo##", "#######", "###o###", "#######", "#######", ".#####."];
const MASK: [&str; 9] = ["#.....#", "##...##", "#######", "o##o##o", "#oo#oo#", "###o###", "#######", ".#ooo#.", "..###.."];
const CAMP: [&str; 9] = ["...o...", "...##..", "..###..", "..####.", ".#####.", ".##o##.", "..ooo..", "o..o..o", ".ooooo."];
const GOURD: [&str; 9] = ["...o...", "..###..", "..###..", "...o...", ".#####.", "#######", "#######", ".#####.", "..ooo.."];
const DROP: [&str; 9] = ["...#...", "...#...", "..###..", "..###..", ".#####.", ".#####.", ".#o###.", ".##o##.", "..###.."];
const STONE: [&str; 9] = ["...##..", "..####.", ".#####.", ".#ooo#.", ".#o###.", ".#o#o#.", ".#ooo#.", "######.", "#######"];
const CROWN: [&str; 9] = ["#..#..#", "#..#..#", "##.#.##", "#######", "#o#o#o#", "#######", ".ooooo.", ".......", "......."];
const BOX: [&str; 7] = [".#####.", "#######", "#######", "ooo#ooo", "#######", "#######", "#######"];
const FRIEND: [&str; 7] = ["...#...", ".#####.", "#######", "..ooo..", ".ooooo.", ".ooooo.", "......."];
const FELL: [&str; 7] = ["##...##", "###.###", ".#####.", "..###..", ".#####.", "###.###", "##...##"];
const HEROES: [[&str; 9]; 2] = [
    ["....#....", "...###...", "...###...", "..#####..", "..#####..", ".#######.", ".###.###.", "##.....##", "........."],
    ["#######..", "######...", "#####....", "######...", "#######..", "##.####..", "#...##...", ".........", "........."],
];

pub fn drawn(sign: Sign) -> Assembly {
    let (rows, mats, turns): (&[&str], [Mat; 2], u8) = match sign {
        Sign::Afar => (&TREE, [Mat::Flower, Mat::RockDark], 0),
        Sign::Tree => (&TREE, [Mat::LeafLight, Mat::Bark], 0),
        Sign::Friend => (&FRIEND, [Mat::ClothLight, Mat::Cloth], 0),
        Sign::Fell => (&FELL, [Mat::CinnabarDark, Mat::CinnabarDark], 0),
        Sign::Camp => (&CAMP, [Mat::Cinnabar, Mat::BarkDark], 0),
        Sign::Lanterns => (&GOURD, [Mat::Glow, Mat::BarkDark], 0),
        Sign::Spring => (&DROP, [Mat::Ice, Mat::Flower], 0),
        Sign::Waystone => (&STONE, [Mat::Rock, Mat::Sprout], 0),
        Sign::Chest => (&BOX, [Mat::Ochre, Mat::BarkDark], 0),
        Sign::Wanted => (&CROWN, [Mat::Cinnabar, Mat::Ochre], 0),
        Sign::Bag => (&BAG, [Mat::Ochre, Mat::BarkDark], 0),
        Sign::Mask => (&MASK, [Mat::Flower, Mat::Cinnabar], 0),
        Sign::Hero(way) => (&HEROES[way as usize % 2], [Mat::Cinnabar, Mat::CinnabarDark], way / 2),
    };
    let (wide, high) = (rows[0].len() as i32, rows.len() as i32);
    let at = |x: i32, y: i32| rows.get((high - 1 - y) as usize).filter(|_| y >= 0 && y < high).and_then(|row| row.as_bytes().get(x as usize)).map_or(b'.', |dot| *dot);
    let model = VoxelModel::from_fn(IVec3::new(wide + 2, high + 2, 2), |p| {
        let (x, y) = (p.x - 1, p.y - 1);
        match at(x, y) {
            b'#' => Some(mats[0]),
            b'o' => Some(mats[1]),
            _ => (p.z == 0 && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(i, j)| at(x + i, y + j) != b'.')).then_some(Mat::Ink),
        }
    });
    let mut out = Assembly::default();
    let turn = Quat::from_rotation_z(turns as f32 * std::f32::consts::FRAC_PI_2);
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0 + 1.0, high as f32 / 2.0 + 1.0, 0.0), Vec3::ZERO, turn, 1.0));
    out
}

/// The arrow that looks the way of a heading in radians.
pub fn facing(yaw: f32) -> Sign {
    Sign::Hero((yaw / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as u8)
}

/// A place, or a chest that nobody keeps.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub sign: Sign,
    pub at: Vec3,
    /// The chest that goes with it, by its number in the region.
    chest: Option<usize>,
}

impl Spot {
    pub fn name(&self) -> &'static str {
        match self.sign {
            Sign::Camp => "Camp",
            Sign::Lanterns => "Gourd lights",
            Sign::Spring => "Healing spring",
            Sign::Waystone => "Waystone",
            Sign::Wanted => "Wanted",
            _ => "Chest",
        }
    }
}

fn spots(site: &Site) -> Vec<Spot> {
    let finds = site.finds.iter().map(|find| Spot {
        sign: match find.kind {
            FindKind::Camp => Sign::Camp,
            FindKind::Lanterns => Sign::Lanterns,
            FindKind::Spring => Sign::Spring,
            FindKind::Waystone => Sign::Waystone,
        },
        at: find.at,
        chest: find.chest,
    });
    let hidden = site.chests.iter().enumerate().filter(|(which, _)| site.keeper(*which).is_none());
    let wanted = site.wanted.map(|at| Spot { sign: Sign::Wanted, at, chest: None });
    finds.chain(hidden.map(|(which, (at, _))| Spot { sign: Sign::Chest, at: *at, chest: Some(which) })).chain(wanted).collect()
}

/// Learns what stands in the regions around, and one by one in those the hero knew before.
#[allow(clippy::type_complexity)]
fn survey(mut chart: ResMut<Chart>, place: Res<Place>, regions: Res<Regions>, mut task: Local<Option<Task<(RegionId, Vec<Spot>)>>>) {
    if place.is_changed() {
        for site in place.0.sites() {
            if !chart.places.contains_key(&site.id) {
                chart.places.insert(site.id, spots(site));
            }
        }
    }
    if let Some(running) = &mut *task {
        if let Some((id, found)) = block_on(poll_once(running)) {
            chart.places.insert(id, found);
            *task = None;
        }
    } else {
        // Those that were reached or read, then those around the ones that tell of their neighbours.
        let around = regions.rested.iter().chain(&regions.read).flat_map(|id| (-1..=1).flat_map(move |x| (-1..=1).map(move |y| *id + RegionId::new(x, y))));
        let Some(id) = regions.reached.iter().chain(&regions.read).copied().chain(around).find(|id| !chart.places.contains_key(id)) else { return };
        let terrain = place.0.terrain;
        *task = Some(AsyncComputeTaskPool::get().spawn(async move { (id, spots(&Site::new(terrain, id))) }));
    }
}

/// Places the player knows of that still have something to give, within `reach` metres, the
/// closest first.
pub fn places(terrain: &Terrain, regions: &Regions, chart: &Chart, at: Vec2, reach: f32) -> Vec<Spot> {
    let mut near: Vec<(f32, Spot)> = Vec::new();
    for id in terrain.regions_near(at, reach + 400.0) {
        let read = regions.read.contains(&id);
        for spot in chart.places.get(&id).into_iter().flatten() {
            let far = spot.at.xz().distance(at);
            let empty = spot.chest.is_some_and(|which| regions.opened.contains(&Lair { region: id, which }));
            // Chests that nobody keeps are hidden: only the stone tells where.
            // Who is wanted is told of from the regions around.
            let wanted = spot.sign == Sign::Wanted;
            let known = read || wanted && regions.tells(id) || spot.sign != Sign::Chest && chart.knows(spot.at.xz());
            if far < reach && !empty && known && !(wanted && regions.hunted.contains(&id)) {
                near.push((far, *spot));
            }
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().map(|(_, spot)| spot).collect()
}

fn look_around(me: Res<crate::Me>, mut chart: ResMut<Chart>, heroes: Query<(&Player, &Body)>, remnants: Res<Remnants>) {
    let Some((_, body)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    let here = cell_of(body.at.xz());
    if chart.last != Some(here) {
        chart.last = Some(here);
        // Further from above.
        let sight = SIGHT + (body.at.y * 1.2).clamp(0.0, 40.0);
        chart.learn(body.at.xz(), sight);
    }
    let fell = remnants.0.get(&me.0.0).map(|light| light.at);
    if chart.fell != fell {
        chart.fell = fell;
    }
}

/// Runs of squares, row by row: a long journey stays a small file.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    rows: Vec<(i32, Vec<(i32, i32)>)>,
}

impl Saved {
    fn of(seen: &HashSet<IVec2>) -> Self {
        let mut cells: Vec<(i32, i32)> = seen.iter().map(|cell| (cell.y, cell.x)).collect();
        cells.sort_unstable();
        let mut rows: Vec<(i32, Vec<(i32, i32)>)> = Vec::new();
        for (z, x) in cells {
            if rows.last().is_none_or(|(row, _)| *row != z) {
                rows.push((z, Vec::new()));
            }
            let runs = &mut rows.last_mut().unwrap().1;
            match runs.last_mut() {
                Some((from, long)) if *from + *long == x => *long += 1,
                _ => runs.push((x, 1)),
            }
        }
        Self { rows }
    }

    fn cells(self) -> HashSet<IVec2> {
        // A broken file must not fill the memory.
        self.rows.into_iter().flat_map(|(z, runs)| runs.into_iter().flat_map(move |(from, long)| (0..long.min(4096)).map(move |i| IVec2::new(from.saturating_add(i), z)))).take(4_000_000).collect()
    }
}

/// Not at every step: every few seconds, and when a menu opens.
fn keep(mut chart: ResMut<Chart>, time: Res<Time<Real>>, menu: Res<Menu>, title: Option<Res<crate::journey::AtTitle>>) {
    chart.wait += time.delta_secs();
    if chart.saved == chart.seen.len() || chart.file.is_none() || title.is_some() || (chart.wait < 8.0 && !menu.is_open()) {
        return;
    }
    chart.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_is_remembered() {
        let mut chart = Chart::default();
        chart.learn(Vec2::new(100.0, -300.0), SIGHT);
        chart.learn(Vec2::new(-900.0, 40.0), SIGHT);
        assert!(chart.knows(Vec2::new(150.0, -300.0)) && !chart.knows(Vec2::new(300.0, -300.0)));
        let text = ron::to_string(&Saved::of(&chart.seen)).unwrap();
        assert_eq!(ron::from_str::<Saved>(&text).unwrap().cells(), chart.seen);
    }

    #[test]
    fn what_was_not_seen_is_told_apart() {
        let terrain = Terrain { seed: 7 };
        let count = |sight: Sight| {
            let (seen, unseen) = picture(terrain, Vec2::ZERO, 30.0, IVec2::splat(40), |_, _| sight);
            [seen, unseen].map(|shape| mesh_of(&shape).count_vertices() > 0)
        };
        assert_eq!((count(Sight::Seen), count(Sight::Told), count(Sight::Nothing)), ([true, false], [false, true], [false, false]));
    }

    #[test]
    fn north_is_up() {
        let (at, size) = (Vec2::new(10.0, 20.0), IVec2::new(5, 5));
        assert_eq!(spot(at, 2.0, size, 2, 2), at);
        // North is -z, east is +x.
        assert_eq!(spot(at, 2.0, size, 4, 4), at + Vec2::new(4.0, -4.0));
        assert_eq!((facing(0.0), facing(-0.1), facing(std::f32::consts::FRAC_PI_2)), (Sign::Hero(0), Sign::Hero(0), Sign::Hero(2)));
    }
}
