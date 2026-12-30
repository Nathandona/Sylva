//! Builds what is around the camera on other threads, finer the closer it is, and takes down what
//! is left behind. Each layer cuts the land in its own squares, and a square is only replaced once
//! its new version is ready, so nothing is ever missing.

use crate::{
    places::mine::Burning,
    fade::{self, Fades},
    grown::Gourds,
    look::{Glows, Ink, MAX_GLOWS, SUN_ONLY},
    meshing::{MeshBuilder, Strokes, mesh_of, placed, standing},
};
use bevy::{
    asset::AssetEventSystems,
    camera::{primitives::Aabb, visibility::{NoFrustumCulling, RenderLayers, VisibilityRange}},
    light::NotShadowCaster,
    platform::collections::{HashMap, HashSet},
    prelude::*,
    tasks::{AsyncComputeTaskPool, ComputeTaskPool, Task, block_on, futures_lite::future},
};
use std::sync::Arc;
use sylva_sim::Place;
use sylva_worldgen::{
    Assembly, GreatKind, Kind, Placement, RegionId, Terrain, flora, groves, isles, landmark, props, skyland,
    woods::{PATCH, RANGE, TILE},
};

pub struct StreamPlugin;

impl Plugin for StreamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Watched>().add_systems(Startup, seed_shapes).add_systems(PostStartup, first).add_systems(PostUpdate, (glow, hide_far)).add_systems(
            PostUpdate,
            // Before anything of this frame is placed, measured or sent to the card. Later, the old
            // land would be gone a frame before the new one is drawn, and the sky show through.
            (fade::end, follow, sharpen, rise).chain().after(crate::camera::follow).before(TransformSystems::Propagate).before(AssetEventSystems),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Layer {
    /// Ground, water and clouds.
    Ground,
    /// The same further away, in squares sixteen times as large: a thousand small ones cost more to
    /// go through than to draw.
    Vast,
    /// Trees and rocks.
    Woods,
    /// Grass and ferns.
    Grass,
    Peak,
    /// A heart-tree, by its region.
    Heart,
    /// An island above the clouds, by its region and its place in it (see `isle_key`).
    Isle,
    /// The landmark of a region, by it.
    Sight,
    /// A great place, by its region.
    Great,
}

const LAYERS: [Layer; 9] = [Layer::Vast, Layer::Ground, Layer::Woods, Layer::Grass, Layer::Peak, Layer::Heart, Layer::Isle, Layer::Sight, Layer::Great];
/// Room for this many islands in each column of regions, in the keys of `Layer::Isle`.
const ISLES: i32 = 64;
/// The voxels of an island, finest first.
const ISLE_VOXELS: [f32; 3] = [isles::STEP, 1.0, 2.0];

fn isle_key(region: RegionId, which: usize) -> IVec2 {
    IVec2::new(region.x * ISLES + which as i32, region.y)
}

impl Layer {
    /// Side of one square, in metres.
    fn side(self) -> f32 {
        match self {
            Layer::Ground | Layer::Woods => TILE,
            Layer::Vast => TILE * VAST as f32,
            Layer::Grass => PATCH,
            Layer::Peak => RANGE,
            Layer::Heart | Layer::Isle | Layer::Sight | Layer::Great => 1.0,
        }
    }

    /// How far a square is: from its closest edge for what lies at one's feet, or the ground would
    /// change a few steps away from whoever comes to its side.
    fn away(self, at: IVec2, eye: Vec2) -> f32 {
        let side = self.side();
        let corner = at.as_vec2() * side;
        match self {
            Layer::Ground | Layer::Grass => eye.distance(eye.clamp(corner, corner + side)),
            _ => (corner + side * 0.5).distance(eye),
        }
    }

    /// How far each level of detail goes, the finest first.
    fn reaches(self) -> &'static [f32] {
        match self {
            Layer::Ground => &[22.0, 58.0, 115.0, 215.0, 420.0],
            Layer::Vast => &[420.0, 760.0],
            // Trees of the first square choose their own detail (see `sharpen`).
            Layer::Woods => &[92.0, 160.0, 290.0],
            Layer::Grass => &[16.0, SUNK.1],
            Layer::Peak => &[130.0, 760.0],
            Layer::Heart => &[45.0, 130.0, 700.0],
            Layer::Isle => &[70.0, 190.0, 900.0],
            Layer::Sight => &[110.0, 900.0],
            Layer::Great => &[50.0, 170.0, 900.0],
        }
    }
}

/// Grass comes out of the ground between these distances, or it would appear a whole square at a
/// time, and how deep it lies before it does.
const SUNK: (f32, f32) = (26.0, 40.0);
const DEEP: f32 = 1.3;
/// Small squares along the side of a large one, and how far the middle of a large one has to be.
const VAST: i32 = 4;
const VAST_FROM: f32 = 270.0;
/// Metres one has to go further before something is replaced by a rougher version, or a walk along
/// the limit would build the same thing over and over.
const GRIP: f32 = 7.0;
/// Things built at the same time, and shown in one frame.
const AT_ONCE: usize = 16;
const SHOWN: usize = 5;
/// Metres nobody walks in a frame: whoever travels that far waits until all is there.
const JUMP: f32 = 60.0;

type Key = (Layer, IVec2);

#[derive(Default)]
struct Square {
    level: Option<usize>,
    shown: Vec<Entity>,
    coming: Option<(usize, Task<Vec<Thing>>)>,
    /// Nothing asks for it any more.
    leaves: bool,
}

/// What a task hands over.
enum Thing {
    Mesh(Mesh),
    /// What only the sun sees.
    Shade(Mesh),
    /// One of the shapes that many share.
    Shared(Kind, u32, Transform),
    /// A landmark, which is seen from any distance.
    Sight(Mesh, Vec3, f32),
    Heart { wood: Mesh, shade: Option<Mesh>, gourds: Assembly, lights: Vec<Vec3>, at: Vec3, region: RegionId },
}

/// Shapes grown once and used everywhere.
#[derive(Resource)]
pub struct Shapes {
    shared: HashMap<(Kind, u32, usize), (Handle<Mesh>, Triangles)>,
    /// Those that are merged into the mesh of their square.
    merged: Arc<HashMap<(Kind, u32, usize), MeshBuilder>>,
}

/// Levels of `Shapes`.
const FINE: usize = 0;
const MIDDLE: usize = 1;
const FAR: usize = 2;
const DISTANT: usize = 3;
const HAZY: usize = 4;
/// Trees that only the sun sees.
const SHADOW: usize = 5;
/// How far the first of them go, one tree at a time.
const SHARP: [f32; 3] = [20.0, 42.0, 72.0];

fn is_tree(kind: Kind) -> bool {
    matches!(kind, Kind::Giant | Kind::Crooked | Kind::Pine | Kind::Snag | Kind::Cliffpine | Kind::Deadwood | Kind::Culms | Kind::Willow | Kind::Colossus | Kind::DeadTree | Kind::Palm | Kind::Parasol | Kind::Tangle)
}

/// What stands or is built and is seen from far like a tree, but casts its own shadow up close.
fn is_tall(kind: Kind) -> bool {
    matches!(kind, Kind::RootArch | Kind::Toadstool | Kind::Wall | Kind::Column | Kind::Gate | Kind::Needle | Kind::SkyArch | Kind::Roof | Kind::Ventifact | Kind::Spire | Kind::Shroom | Kind::Shelf)
}

/// Seen from far: merged into the mesh of its square, rougher.
fn is_far(kind: Kind) -> bool {
    is_tree(kind) || is_tall(kind)
}

/// What stands on its own, each at the detail its distance asks for.
#[derive(Component)]
struct Grown {
    kind: Kind,
    variant: u32,
    level: usize,
}

/// The detail of something this far away.
fn sharp(kind: Kind, away: f32) -> usize {
    match kind {
        _ if is_far(kind) => SHARP.iter().position(|reach| away < *reach).unwrap_or(DISTANT),
        Kind::Bamboo if away > SHARP[0] => MIDDLE,
        _ => FINE,
    }
}

#[derive(Resource)]
pub struct Stream {
    squares: HashMap<Key, Square>,
    /// The closest last.
    waiting: Vec<(Key, usize)>,
    planned: Option<Vec2>,
    /// What was planted by hand in the first glade.
    by_hand: Arc<Vec<Placement>>,
    terrain: Terrain,
}

#[cfg(test)]
impl Stream {
    /// With nothing built, for tests of what throws the land away.
    pub(crate) fn bare() -> Self {
        Self { squares: default(), waiting: Vec::new(), planned: None, by_hand: default(), terrain: Terrain { seed: 7 } }
    }
}

/// Where the land is built from, when that is not the camera: `flash.rs` looks at what changes on
/// the screen as one walks, and at nothing else.
#[derive(Resource, Default)]
pub struct Watched(pub Option<Vec2>);

impl Stream {
    /// Nothing is missing.
    pub fn is_ready(&self) -> bool {
        self.waiting.is_empty() && self.squares.values().all(|square| square.coming.is_none())
    }
}

/// What a mesh costs, for those that only the graphics card knows.
#[derive(Component, Clone, Copy, Debug)]
pub struct Triangles(pub usize);

/// Counted before it goes: from then on only the graphics card knows it.
pub(crate) fn sent(meshes: &mut Assets<Mesh>, mesh: Mesh) -> (Handle<Mesh>, Triangles) {
    let count = Triangles(mesh.indices().map_or(0, |indices| indices.len() / 3));
    (meshes.add(mesh), count)
}

/// The lights of each heart-tree that is shown, or of a room.
#[derive(Component)]
pub(crate) struct Lights(pub Vec<Vec3>);

fn grow(kind: Kind, variant: u32, level: usize) -> Assembly {
    let seed = variant * 13 + 3;
    let detail = [flora::NEAR, flora::MIDDLE, flora::FAR, flora::DISTANT, flora::HAZY, flora::SHADOW][level];
    let small = [flora::NEAR, flora::MIDDLE, flora::FAR, flora::DISTANT_SMALL, flora::HAZY_SMALL, flora::SHADOW][level];
    let afar = level > FINE;
    match kind {
        Kind::Giant => flora::giant(seed, if level == FINE { flora::NEAR_GIANT } else { detail }),
        Kind::Crooked => flora::crooked(seed, detail),
        Kind::Pine => flora::pine(seed, small),
        Kind::Bamboo => flora::bamboo(seed, afar),
        Kind::Fern => flora::fern(seed, afar),
        Kind::Tuft => flora::tuft(variant, afar),
        Kind::Boulder => props::boulder(seed),
        Kind::ScholarRock => props::scholar_rock(seed),
        Kind::Peak => props::peak(seed, 1),
        Kind::Stump => props::stump(variant),
        Kind::Flowers => props::flowers(variant, afar),
        Kind::Mushrooms => props::mushrooms(variant, afar),
        Kind::Wayside => props::wayside(),
        Kind::Snag => flora::snag(seed, detail),
        Kind::Hoodoo => props::hoodoo(seed),
        Kind::Slab => props::slab(seed),
        Kind::Sage => props::sage(seed, afar),
        Kind::Butte => props::butte(seed, 1),
        Kind::Arch => props::arch(seed, 1),
        Kind::Cliffpine => skyland::cliffpine(seed, small),
        Kind::Deadwood => skyland::deadwood(seed, small),
        Kind::Cairn => skyland::cairn(variant),
        Kind::Ribbons => skyland::ribbons(variant),
        Kind::Cloudbloom => skyland::cloudbloom(variant, afar),
        Kind::Fall => skyland::fall(variant),
        _ => groves::shape(kind, variant, detail),
    }
}

fn faces(kind: Kind, variant: u32, level: usize) -> MeshBuilder {
    let strokes = match level {
        FINE => Strokes::Short,
        SHADOW => Strokes::None,
        _ => Strokes::Long,
    };
    standing(&grow(kind, variant, level), strokes)
}

fn seed_shapes(mut commands: Commands, place: Res<Place>, mut meshes: ResMut<Assets<Mesh>>) {
    let all = |kinds: &[Kind], levels: &[usize]| -> Vec<(Kind, u32, usize)> {
        kinds.iter().flat_map(|kind| (0..kind.variants()).flat_map(move |variant| levels.iter().map(move |level| (*kind, variant, *level)))).collect()
    };
    let trees = [Kind::Giant, Kind::Crooked, Kind::Pine, Kind::Snag, Kind::Cliffpine, Kind::Deadwood, Kind::Culms, Kind::Willow, Kind::Colossus, Kind::DeadTree, Kind::Palm, Kind::Parasol, Kind::Tangle];
    let tall = [Kind::RootArch, Kind::Toadstool, Kind::Wall, Kind::Column, Kind::Gate, Kind::Needle, Kind::SkyArch, Kind::Roof, Kind::Ventifact, Kind::Spire, Kind::Shroom, Kind::Shelf];
    let mut wanted = all(&trees, &[FINE, MIDDLE, FAR, DISTANT, SHADOW]);
    wanted.extend(all(&tall, &[FINE, MIDDLE, FAR, DISTANT]));
    wanted.extend(all(&[Kind::Lantern, Kind::Stepping, Kind::Planks], &[FINE]));
    wanted.extend(all(&[Kind::Bamboo], &[FINE, MIDDLE]));
    wanted.extend(all(&[Kind::Boulder, Kind::ScholarRock, Kind::Stump, Kind::Wayside, Kind::Peak, Kind::Hoodoo, Kind::Slab, Kind::Butte, Kind::Arch, Kind::Cairn, Kind::Ribbons, Kind::Fall], &[FINE]));
    let mut joined = all(&trees, &[DISTANT, HAZY]);
    joined.extend(all(&tall, &[DISTANT, HAZY]));
    joined.extend(all(&[Kind::Reeds, Kind::Pads, Kind::Drift, Kind::Glowcaps], &[MIDDLE]));
    joined.extend(all(&[Kind::Tuft, Kind::Fern, Kind::Flowers, Kind::Mushrooms, Kind::Sage, Kind::Cloudbloom], &[FINE, MIDDLE]));
    // On every core.
    let build = |wanted: Vec<(Kind, u32, usize)>| {
        let built = ComputeTaskPool::get().scope(|scope| {
            for (kind, variant, level) in &wanted {
                scope.spawn(async move { faces(*kind, *variant, *level) });
            }
        });
        wanted.into_iter().zip(built)
    };
    let shared = build(wanted).map(|(shape, faces)| (shape, sent(&mut meshes, faces.packed()))).collect();
    let merged = build(joined).collect();
    commands.insert_resource(Shapes { shared, merged: Arc::new(merged) });
    commands.insert_resource(Stream {
        squares: HashMap::default(),
        waiting: Vec::new(),
        planned: None,
        by_hand: Arc::new(place.0.home().placements.clone()),
        terrain: place.0.terrain,
    });
}

/// Throws away all the land, for another world.
pub fn restart(world: &mut World, terrain: Terrain) {
    let mut stream = world.resource_mut::<Stream>();
    let shown: Vec<Entity> = stream.squares.drain().flat_map(|(_, square)| square.shown).collect();
    (stream.terrain, stream.planned) = (terrain, None);
    stream.waiting.clear();
    for entity in shown {
        let _ = world.try_despawn(entity);
    }
}

/// What was planted by hand in the new one.
pub fn plant(world: &mut World, by_hand: Vec<Placement>) {
    world.resource_mut::<Stream>().by_hand = Arc::new(by_hand);
}

/// Everything a task needs, so that it can run anywhere.
struct Job {
    terrain: Terrain,
    by_hand: Arc<Vec<Placement>>,
    merged: Arc<HashMap<(Kind, u32, usize), MeshBuilder>>,
}

impl Job {
    fn by_hand(&self, corner: Vec2, side: f32) -> impl Iterator<Item = Placement> + '_ {
        self.by_hand.iter().copied().filter(move |plant| {
            let at = plant.at.xz() - corner;
            at.min_element() >= 0.0 && at.max_element() < side
        })
    }

    /// Nothing grows where a great place stands.
    fn clear_of_places(&self, plant: &Placement) -> bool {
        !self.terrain.on_great(plant.at.xz())
    }

    /// What is low lies flat where the beast of the tracks went.
    fn standing(&self, corner: Vec2, side: f32) -> impl Fn(&Placement) -> bool + use<> {
        let trodden = self.terrain.trodden(corner, side);
        move |plant| {
            let low = matches!(plant.kind, Kind::Tuft | Kind::Fern | Kind::Sage | Kind::Cloudbloom | Kind::Drift | Kind::Reeds | Kind::Flowers | Kind::Mushrooms);
            !low || trodden.iter().all(|(at, radius)| plant.at.xz().distance(*at) > *radius)
        }
    }

    fn merge(&self, plants: impl Iterator<Item = Placement>, level: usize) -> Vec<Thing> {
        let mut builder = MeshBuilder::default();
        for plant in plants {
            builder.stamp(&self.merged[&(plant.kind, plant.variant, level)], placed(plant.at, plant.yaw, plant.scale));
        }
        if builder.is_empty() { Vec::new() } else { vec![Thing::Mesh(builder.packed())] }
    }

    fn build(&self, (layer, at): Key, level: usize) -> Vec<Thing> {
        let corner = at.as_vec2() * layer.side();
        let stands = |plant: &Placement| Transform::from_translation(plant.at).with_rotation(Quat::from_rotation_y(plant.yaw)).with_scale(Vec3::splat(plant.scale));
        match layer {
            Layer::Ground => {
                let step = [0.25, 0.5, 1.0, 2.0, 4.0][level];
                let mut builder = MeshBuilder::default();
                builder.ground(&self.terrain, corner, (TILE / step) as i32, step);
                builder.clouds(&self.terrain, corner, TILE, [2.0, 2.0, 4.0, 4.0, 8.0][level]);
                vec![Thing::Mesh(builder.packed())]
            }
            Layer::Vast => {
                let step = [4.0, 8.0][level];
                let mut builder = MeshBuilder::default();
                builder.ground(&self.terrain, corner, (layer.side() / step) as i32, step);
                builder.clouds(&self.terrain, corner, layer.side(), 8.0);
                vec![Thing::Mesh(builder.packed())]
            }
            Layer::Woods => {
                let small = |kind: &Kind| matches!(kind, Kind::Tuft | Kind::Fern | Kind::Sage | Kind::Cloudbloom | Kind::Peak);
                let plants = self.terrain.trees(at).into_iter().chain(self.by_hand(corner, TILE).filter(|plant| !small(&plant.kind))).filter(|plant| self.clear_of_places(plant)).filter(self.standing(corner, TILE));
                if level > 0 {
                    return self.merge(plants.filter(|plant| is_far(plant.kind)), [DISTANT, HAZY][level - 1]);
                }
                // Reeds, lotus leaves and flowers are part of the woods here, one mesh for the square.
                let (low, rest): (Vec<Placement>, Vec<Placement>) = plants.chain(self.terrain.litter(at).into_iter().filter(|plant| self.clear_of_places(plant)).filter(self.standing(corner, TILE))).partition(|plant| matches!(plant.kind, Kind::Reeds | Kind::Pads | Kind::Drift | Kind::Glowcaps));
                rest.into_iter().map(|plant| Thing::Shared(plant.kind, plant.variant, stands(&plant))).chain(self.merge(low.into_iter(), MIDDLE)).collect()
            }
            Layer::Grass => {
                let small = |kind: &Kind| matches!(kind, Kind::Tuft | Kind::Fern | Kind::Sage | Kind::Cloudbloom);
                self.merge(self.terrain.undergrowth(at).into_iter().chain(self.by_hand(corner, PATCH).filter(|plant| small(&plant.kind))).filter(|plant| self.clear_of_places(plant)).filter(self.standing(corner, PATCH)), [FINE, MIDDLE][level])
            }
            Layer::Peak => {
                let peaks = self.terrain.peak(at).into_iter().chain(self.by_hand(corner, RANGE).filter(|plant| plant.kind == Kind::Peak));
                let peak = |plant: Placement| {
                    if level > 0 {
                        return Thing::Shared(plant.kind, plant.variant, stands(&plant));
                    }
                    let mut builder = MeshBuilder::default();
                    let close = match plant.kind {
                        Kind::Butte => props::butte(plant.seed(), 2),
                        Kind::Arch => props::arch(plant.seed(), 2),
                        _ => props::peak(plant.seed(), 4),
                    };
                    close.transformed(placed(plant.at, plant.yaw, plant.scale)).for_each(|part| builder.part(&part));
                    Thing::Mesh(builder.packed())
                };
                peaks.map(peak).collect()
            }
            Layer::Isle => {
                let region = RegionId::new(at.x.div_euclid(ISLES), at.y);
                let all = self.terrain.isles(region);
                let Some(isle) = all.get(at.x.rem_euclid(ISLES) as usize) else { return Vec::new() };
                let rock = isle.assembly(ISLE_VOXELS[level]);
                let strokes = if level == 0 { Strokes::Short } else { Strokes::Long };
                let mut things = vec![Thing::Mesh(standing(&rock, strokes).packed())];
                if level < 2 {
                    things.push(Thing::Shade(standing(&isle.assembly(2.0), Strokes::None).packed()));
                }
                let small = |kind: &Kind| matches!(kind, Kind::Tuft | Kind::Cloudbloom);
                let (grass, rest): (Vec<Placement>, Vec<Placement>) = isle.plants().into_iter().partition(|plant| small(&plant.kind));
                if level < 2 {
                    things.extend(self.merge(grass.into_iter(), [FINE, MIDDLE][level]));
                }
                things.extend(rest.into_iter().map(|plant| Thing::Shared(plant.kind, plant.variant, stands(&plant))));
                things
            }
            Layer::Sight => {
                let Some(sight) = self.terrain.landmark(at) else { return Vec::new() };
                let shape = landmark::shape(sight.character, [flora::NEAR, flora::DISTANT][level]);
                let strokes = if level == 0 { Strokes::Short } else { Strokes::Long };
                vec![Thing::Sight(standing(&shape, strokes).packed(), sight.at, sight.yaw)]
            }
            Layer::Great => {
                let Some(great) = self.terrain.great(at) else { return Vec::new() };
                let shape = great.assembly([0.25, 0.5, 1.0][level]);
                let mut things = vec![Thing::Mesh(standing(&shape, if level == 0 { Strokes::Short } else { Strokes::Long }).packed())];
                if level < 2 {
                    things.push(Thing::Shade(standing(&great.assembly(1.0), Strokes::None).packed()));
                }
                things
            }
            // The First Tree is another thing altogether: `firsttree.rs`.
            Layer::Heart if at == self.terrain.first_tree() => Vec::new(),
            Layer::Heart => {
                let heart = self.terrain.heart(at);
                let foot = Vec3::new(heart.x, self.terrain.surface(heart.x, heart.y), heart.y);
                let grown = |detail| flora::heart_tree(self.terrain.biome(at), at, detail);
                let tree = grown([flora::HEART, flora::HEART_MIDDLE, flora::HEART_FAR][level]);
                vec![Thing::Heart { wood: standing(&tree.wood, if level == 0 { Strokes::Short } else { Strokes::Long }).packed(), shade: (level < 2).then(|| standing(&grown(flora::HEART_SHADOW).wood, Strokes::None).packed()), gourds: tree.gourds, lights: tree.lights.iter().map(|light| *light + foot).collect(), at: foot, region: at }]
            }
        }
    }
}

/// The level of detail for something at this distance, if it is worth showing at all.
fn level(layer: Layer, away: f32, now: Option<usize>) -> Option<usize> {
    let reaches = layer.reaches();
    let at = |away: f32| reaches.iter().position(|reach| away < *reach);
    match now {
        Some(now) if at(away - GRIP) == Some(now) || at(away + GRIP) == Some(now) => Some(now),
        _ => at(away),
    }
}

impl Stream {
    /// Decides what should be there, and drops what should not.
    fn plan(&mut self, commands: &mut Commands, eye: Vec2) {
        self.planned = Some(eye);
        self.waiting.clear();
        let mut wanted: HashSet<Key> = HashSet::default();
        let mut found: Vec<(f32, Key, usize)> = Vec::new();
        for layer in LAYERS {
            let most = layer.reaches()[layer.reaches().len() - 1];
            let mut look = |key: Key, away: f32| {
                let square = self.squares.get(&key);
                let Some(level) = level(layer, away, square.and_then(|square| square.level)) else { return };
                wanted.insert(key);
                let has = square.is_some_and(|square| square.level == Some(level) && square.coming.is_none() || square.coming.as_ref().is_some_and(|(coming, _)| *coming == level));
                if !has {
                    // What is missing comes before what is only rough.
                    found.push((away + if square.is_some_and(|square| square.level.is_some()) { 60.0 } else { 0.0 }, key, level));
                }
            };
            if layer == Layer::Heart {
                for id in self.terrain.regions_near(eye, most + GRIP) {
                    look((layer, id), self.terrain.heart(id).distance(eye));
                }
                continue;
            }
            if layer == Layer::Sight {
                for id in self.terrain.regions_near(eye, most + 300.0) {
                    if let Some(sight) = self.terrain.landmark(id) {
                        look((layer, id), sight.at.xz().distance(eye));
                    }
                }
                continue;
            }
            if layer == Layer::Great {
                for id in self.terrain.regions_near(eye, most + 300.0) {
                    if self.terrain.character(id).and_then(GreatKind::of).is_none() {
                        continue;
                    }
                    // Until its site is laid out, on another thread, it is somewhere near the heart.
                    match self.terrain.known_great(id) {
                        Some(None) => {}
                        Some(Some(great)) => look((layer, id), great.at.xz().distance(eye)),
                        None => look((layer, id), self.terrain.heart(id).distance(eye)),
                    }
                }
                continue;
            }
            if layer == Layer::Isle {
                for id in self.terrain.regions_near(eye, most + isles::STEP * 400.0) {
                    for (which, isle) in self.terrain.isles(id).iter().enumerate() {
                        let (middle, reach) = isle.bounds();
                        // From the rim, not from the middle.
                        look((layer, isle_key(id, which)), (middle.distance(eye) - reach).max(0.0));
                    }
                }
                continue;
            }
            // Whether the large square around a place is far enough to be drawn as one.
            let is_vast = |at: IVec2| {
                let side = Layer::Vast.side();
                let shown = self.squares.contains_key(&(Layer::Vast, at));
                ((at.as_vec2() + 0.5) * side).distance(eye) > VAST_FROM + if shown { -GRIP } else { GRIP }
            };
            let side = layer.side();
            let middle = (eye / side).floor().as_ivec2();
            let count = (most / side).ceil() as i32 + 1;
            for z in -count..=count {
                for x in -count..=count {
                    let at = middle + IVec2::new(x, z);
                    if layer == Layer::Vast && !is_vast(at) || layer == Layer::Ground && is_vast(at.div_euclid(IVec2::splat(VAST))) {
                        continue;
                    }
                    look((layer, at), layer.away(at, eye));
                }
            }
        }
        self.squares.retain(|key, square| {
            // Large squares and small ones take each other's place, and leave once the others stand.
            square.leaves = !wanted.contains(key) && matches!(key.0, Layer::Ground | Layer::Vast) && !square.shown.is_empty();
            let keep = wanted.contains(key) || square.leaves;
            if !keep {
                square.shown.drain(..).for_each(|entity| commands.entity(entity).despawn());
            }
            keep
        });
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.waiting = found.into_iter().map(|(_, key, level)| (key, level)).collect();
    }

    /// Builds all that is missing before it returns.
    fn finish(&mut self, commands: &mut Commands, shapes: &Shapes, ink: &Ink, meshes: &mut Assets<Mesh>, eye: Vec2) {
        self.plan(commands, eye);
        // Nobody is there to see the old place go.
        self.squares.values_mut().filter(|square| square.leaves).for_each(|square| square.shown.drain(..).for_each(|entity| commands.entity(entity).despawn()));
        self.squares.retain(|_, square| !square.leaves);
        while !self.is_ready() {
            self.start(shapes, 64);
            self.show(commands, shapes, ink, meshes, eye, usize::MAX, None);
            std::thread::sleep(std::time::Duration::from_micros(300));
        }
        self.clear(commands);
    }

    /// Takes down the ground that something else has replaced.
    fn clear(&mut self, commands: &mut Commands) {
        if !self.squares.values().any(|square| square.leaves) || self.waiting.iter().any(|(key, _)| matches!(key.0, Layer::Ground | Layer::Vast)) || self.squares.values().any(|square| !square.leaves && square.level.is_none()) {
            return;
        }
        self.squares.retain(|_, square| {
            if square.leaves {
                square.shown.drain(..).for_each(|entity| commands.entity(entity).despawn());
            }
            !square.leaves
        });
    }

    fn start(&mut self, shapes: &Shapes, at_once: usize) {
        let mut busy = self.squares.values().filter(|square| square.coming.is_some()).count();
        while busy < at_once && let Some((key, level)) = self.waiting.pop() {
            let job = Job { terrain: self.terrain, by_hand: self.by_hand.clone(), merged: shapes.merged.clone() };
            let task = AsyncComputeTaskPool::get().spawn(async move { job.build(key, level) });
            self.squares.entry(key).or_default().coming = Some((level, task));
            busy += 1;
        }
    }

    fn show(&mut self, commands: &mut Commands, shapes: &Shapes, ink: &Ink, meshes: &mut Assets<Mesh>, eye: Vec2, most: usize, fades: Option<(&Old, &Fades)>) {
        let mut shown = 0;
        for (key, square) in &mut self.squares {
            if shown == most {
                break;
            }
            let Some((level, task)) = &mut square.coming else { continue };
            let level = *level;
            let Some(things) = block_on(future::poll_once(task)) else { continue };
            shown += 1;
            square.coming = None;
            square.level = Some(level);
            // What stood here goes point by point, as fast as the new comes.
            let replaces = fades.is_some() && !square.shown.is_empty();
            for entity in square.shown.drain(..) {
                if let Some((old, fades)) = &fades && let Ok((mesh, count, at)) = old.get(entity) {
                    fades.go(commands, mesh.clone(), *count, *at);
                }
                commands.entity(entity).despawn();
            }
            let ink = || MeshMaterial3d(ink.0.clone());
            let mut sent = |mesh: Mesh| {
                let (mesh, count) = sent(meshes, mesh);
                (Mesh3d(mesh), count)
            };
            let shared = |kind, variant, level| {
                let (mesh, count) = shapes.shared[&(kind, variant, level)].clone();
                (Mesh3d(mesh), count)
            };
            // What only the sun sees, and what has a skin of its own, changes at once.
            let mut whole = Vec::new();
            for thing in things {
                match thing {
                    Thing::Mesh(mesh) if key.0 == Layer::Grass => {
                        let at = Transform::from_xyz(0.0, sunk(Layer::Grass.away(key.1, eye)), 0.0);
                        square.shown.push(commands.spawn((sent(mesh), ink(), NotShadowCaster, at, Rises(key.1))).id());
                    }
                    Thing::Mesh(mesh) => square.shown.push(commands.spawn((sent(mesh), ink(), NotShadowCaster)).id()),
                    Thing::Shade(mesh) => whole.push(commands.spawn((sent(mesh), ink(), RenderLayers::layer(SUN_ONLY))).id()),
                    Thing::Shared(kind, variant, at) => {
                        let level = sharp(kind, at.translation.xz().distance(eye));
                        let mut entity = commands.spawn((Grown { kind, variant, level }, shared(kind, variant, level), ink(), at));
                        if !(is_tall(kind) && kind != Kind::Roof || matches!(kind, Kind::Boulder | Kind::ScholarRock | Kind::Stump | Kind::Wayside | Kind::Hoodoo | Kind::Slab | Kind::Lantern)) {
                            entity.insert(NotShadowCaster);
                        }
                        square.shown.push(entity.id());
                        // Detailed trees are far too heavy to draw again for shadows, so rough copies
                        // that only the sun can see cast them.
                        if is_tree(kind) {
                            whole.push(commands.spawn((shared(kind, variant, SHADOW), ink(), at, RenderLayers::layer(SUN_ONLY))).id());
                        }
                    }
                    Thing::Sight(mesh, at, yaw) => {
                        let at = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
                        square.shown.push(commands.spawn((sent(mesh), ink(), at, Landmark)).id());
                    }
                    Thing::Heart { wood, shade, gourds, lights, at, region } => {
                        square.shown.push(commands.spawn((sent(wood), ink(), Transform::from_translation(at), NotShadowCaster)).id());
                        if let Some(shade) = shade {
                            whole.push(commands.spawn((sent(shade), ink(), Transform::from_translation(at), RenderLayers::layer(SUN_ONLY))).id());
                        }
                        whole.push(commands.spawn((sent(mesh_of(&gourds)), Gourds(gourds, region), ink(), Transform::from_translation(at), Lights(lights))).id());
                    }
                }
            }
            if let Some((_, fades)) = fades.as_ref().filter(|_| replaces) {
                square.shown.iter().for_each(|entity| fades.come(&mut commands.entity(*entity)));
            }
            square.shown.append(&mut whole);
        }
    }
}

/// Nobody should see the world being put together, so the first time everything is waited for.
fn first(mut commands: Commands, place: Res<Place>, mut stream: ResMut<Stream>, shapes: Res<Shapes>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, bodies: Query<&sylva_sim::Body, With<sylva_sim::Player>>) {
    let eye = bodies.iter().next().map_or(place.0.home().spawn, |body| body.at).xz();
    stream.finish(&mut commands, &shapes, &ink, &mut meshes, eye);
    fade::learn(&mut commands, &ink, shapes.shared[&(Kind::Lantern, 0, FINE)].clone());
}

/// What is drawn of a square, which can be replaced little by little. Not what only the sun sees, nor
/// gourds, which are not packed.
type Old<'w, 's> = Query<'w, 's, (&'static Mesh3d, &'static Triangles, &'static Transform), (Without<RenderLayers>, Without<Gourds>)>;

fn follow(mut commands: Commands, mut stream: ResMut<Stream>, shapes: Res<Shapes>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, camera: Single<&Transform, With<Camera3d>>, watched: Res<Watched>, old: Old, fades: Fades) {
    let eye = watched.0.unwrap_or(camera.translation.xz());
    // Down in the Roots nothing of the land is seen: it is let go, and built again on the way back.
    if sylva_worldgen::roots::within(eye) {
        stream.planned = None;
        stream.waiting.clear();
        for entity in stream.squares.drain().flat_map(|(_, square)| square.shown) {
            commands.entity(entity).despawn();
        }
        return;
    }
    let moved = stream.planned.map_or(f32::MAX, |planned| planned.distance(eye));
    if moved > JUMP {
        let begun = std::time::Instant::now();
        stream.finish(&mut commands, &shapes, &ink, &mut meshes, eye);
        info!("everything around was built in {:?}", begun.elapsed());
        return;
    }
    if moved > 5.0 {
        stream.plan(&mut commands, eye);
    }
    stream.show(&mut commands, &shapes, &ink, &mut meshes, eye, SHOWN, Some((&old, &fades)));
    stream.start(&shapes, AT_ONCE);
    stream.clear(&mut commands);
}

/// Gives each tree the detail its distance asks for.
fn sharpen(mut commands: Commands, fades: Fades, camera: Single<&Transform, With<Camera3d>>, watched: Res<Watched>, shapes: Res<Shapes>, mut from: Local<Vec2>, mut trees: Query<(Entity, &mut Grown, &Transform, &mut Mesh3d, &mut Triangles)>) {
    let eye = watched.0.unwrap_or(camera.translation.xz());
    if from.distance(eye) < 1.0 {
        return;
    }
    *from = eye;
    for (entity, mut grown, at, mut mesh, mut count) in &mut trees {
        let away = at.translation.xz().distance(eye);
        let level = sharp(grown.kind, away);
        // A little further than the limit before it changes back, or it would flicker.
        if level < grown.level || level > grown.level && sharp(grown.kind, away - 2.0) > grown.level {
            grown.level = level;
            fades.go(&mut commands, mesh.clone(), *count, *at);
            fades.come(&mut commands.entity(entity));
            (mesh.0, *count) = shapes.shared[&(grown.kind, grown.variant, level)].clone();
        }
    }
}

/// A square of grass, which comes out of the ground as one gets closer.
#[derive(Component)]
struct Rises(IVec2);

fn sunk(away: f32) -> f32 {
    let out = ((SUNK.1 - away) / (SUNK.1 - SUNK.0)).clamp(0.0, 1.0);
    -DEEP * (1.0 - out) * (1.0 - out)
}

fn rise(camera: Single<&Transform, (With<Camera3d>, Without<Rises>)>, watched: Res<Watched>, mut grass: Query<(&Rises, &mut Transform)>) {
    let eye = watched.0.unwrap_or(camera.translation.xz());
    for (at, mut place) in &mut grass {
        let deep = sunk(Layer::Grass.away(at.0, eye));
        // Each change is sent to the graphics card.
        if (place.translation.y - deep).abs() > 0.01 || deep == 0.0 && place.translation.y != 0.0 {
            place.translation.y = deep;
        }
    }
}

/// For what must be seen from any distance.
#[derive(Component)]
pub struct Landmark;

/// Camps, animals and enemies come with their region, and most of them are hundreds of metres away.
/// They are not drawn before they are large enough to be noticed.
#[allow(clippy::type_complexity)]
fn hide_far(mut commands: Commands, new: Query<(Entity, &Aabb), (Added<Aabb>, Without<Triangles>, Without<Landmark>, Without<NoFrustumCulling>)>) {
    for (entity, aabb) in &new {
        // Few different values, because each takes its place on the graphics card.
        let reach = ((aabb.half_extents.length() * 28.0 / 40.0).ceil() * 40.0).clamp(120.0, 240.0);
        commands.entity(entity).try_insert(VisibilityRange::abrupt(0.0, reach));
    }
}

/// The lamps of the closest heart-tree.
fn glow(camera: Single<&Transform, With<Camera3d>>, trees: Query<&Lights>, burning: Res<Burning>, mut glows: ResMut<Glows>) {
    let away = |lights: &&Lights| lights.0.first().map_or(f32::MAX, |light| light.distance_squared(camera.translation));
    // The lit lamps of a mine close by come first, the heart-tree takes what is left.
    let mut mine: Vec<Vec3> = burning.0.iter().copied().filter(|lamp| lamp.distance(camera.translation) < 48.0).collect();
    mine.sort_by(|a, b| a.distance_squared(camera.translation).total_cmp(&b.distance_squared(camera.translation)));
    let tree = trees.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
    if tree.is_none() && mine.is_empty() && glows.0.is_empty() {
        return;
    }
    let tree = tree.into_iter().flat_map(|lights| lights.0.iter().copied());
    // The lamps of a mine light a flat circle, the one of the rules (`pool` in `ink.wesl`).
    let mine = mine.into_iter().map(|light| light.extend(64.0 + sylva_sim::places::mine::LIT));
    let lamps: Vec<Vec4> = mine.chain(tree.map(|light| light.extend(8.0))).take(MAX_GLOWS).collect();
    if glows.0 != lamps {
        glows.0 = lamps;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_does_not_flicker_at_the_limit() {
        let near = Layer::Ground.reaches()[0];
        assert_eq!(level(Layer::Ground, near - 1.0, None), Some(0));
        assert_eq!(level(Layer::Ground, near + 1.0, Some(0)), Some(0));
        assert_eq!(level(Layer::Ground, near - 1.0, Some(1)), Some(1));
        assert_eq!(level(Layer::Ground, near + GRIP + 1.0, Some(0)), Some(1));
        assert_eq!(level(Layer::Grass, 200.0, Some(0)), None);
    }
}
