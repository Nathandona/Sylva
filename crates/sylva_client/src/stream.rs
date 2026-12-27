//! Builds what is around the camera on other threads, finer the closer it is, and takes down what
//! is left behind. Each layer cuts the land in its own squares, and a square is only replaced once
//! its new version is ready, so nothing is ever missing.

use crate::{
    grown::Gourds,
    look::{Glows, Ink, MAX_GLOWS, SUN_ONLY},
    meshing::{MeshBuilder, mesh_of, placed},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    platform::collections::{HashMap, HashSet},
    prelude::*,
    tasks::{AsyncComputeTaskPool, ComputeTaskPool, Task, block_on, futures_lite::future},
};
use std::sync::Arc;
use sylva_sim::Place;
use sylva_worldgen::{
    Assembly, Kind, Placement, RegionId, Terrain, flora, props,
    woods::{PATCH, RANGE, TILE},
};

pub struct StreamPlugin;

impl Plugin for StreamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, seed_shapes).add_systems(PostStartup, first).add_systems(PostUpdate, (follow, glow));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Layer {
    /// Ground, water and clouds.
    Ground,
    /// Trees and rocks.
    Woods,
    /// Grass and ferns.
    Grass,
    Peak,
    /// A heart-tree, by its region.
    Heart,
}

const LAYERS: [Layer; 5] = [Layer::Ground, Layer::Woods, Layer::Grass, Layer::Peak, Layer::Heart];

impl Layer {
    /// Side of one square, in metres.
    fn side(self) -> f32 {
        match self {
            Layer::Ground | Layer::Woods => TILE,
            Layer::Grass => PATCH,
            Layer::Peak => RANGE,
            Layer::Heart => 1.0,
        }
    }

    /// How far each level of detail goes, the finest first.
    fn reaches(self) -> &'static [f32] {
        match self {
            Layer::Ground => &[36.0, 72.0, 130.0, 230.0, 400.0, 680.0],
            Layer::Woods => &[30.0, 60.0, 92.0, 290.0],
            Layer::Grass => &[46.0],
            Layer::Peak => &[130.0, 760.0],
            Layer::Heart => &[130.0, 700.0],
        }
    }
}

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
}

/// What a task hands over.
enum Thing {
    Mesh(Mesh),
    /// One of the shapes that many share. The last one says if only the sun sees it.
    Shared(Kind, u32, usize, Transform, bool),
    Heart { wood: Mesh, gourds: Assembly, lights: Vec<Vec3>, at: Vec3, region: RegionId },
}

/// Shapes grown once and used everywhere.
#[derive(Resource)]
pub struct Shapes {
    shared: HashMap<(Kind, u32, usize), Handle<Mesh>>,
    /// Those that are merged into the mesh of their square.
    merged: Arc<HashMap<(Kind, u32), Assembly>>,
}

/// Levels of `Shapes::shared`.
const FINE: usize = 0;
const ROUGH: usize = 1;
const SHADOW: usize = 2;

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

impl Stream {
    /// Nothing is missing.
    pub fn is_ready(&self) -> bool {
        self.waiting.is_empty() && self.squares.values().all(|square| square.coming.is_none())
    }
}

/// What a mesh costs, for those that only the graphics card knows.
#[derive(Component, Clone, Copy)]
pub struct Triangles(pub usize);

/// The lights of each heart-tree that is shown.
#[derive(Component)]
struct Lights(Vec<Vec3>);

fn grow(kind: Kind, variant: u32, level: usize) -> Assembly {
    let seed = variant * 13 + 3;
    let detail = [flora::NEAR, flora::FAR, flora::SHADOW][level];
    match kind {
        Kind::Giant => flora::giant(seed, detail),
        Kind::Crooked => flora::crooked(seed, detail),
        Kind::Pine => flora::pine(seed, detail),
        Kind::Bamboo => flora::bamboo(seed),
        Kind::Fern => flora::fern(seed),
        Kind::Tuft => flora::tuft(variant),
        Kind::Boulder => props::boulder(seed),
        Kind::ScholarRock => props::scholar_rock(seed),
        Kind::Peak => props::peak(seed, 1),
        Kind::Isle => props::isle(variant),
        Kind::Stump => props::stump(variant),
        Kind::Flowers => props::flowers(variant),
        Kind::Mushrooms => props::mushrooms(variant),
        Kind::Wayside => props::wayside(),
    }
}

/// How a tree looks from more than a hundred metres. Smaller things are not seen at all.
fn distant(kind: Kind, variant: u32) -> Option<Assembly> {
    let seed = variant * 13 + 3;
    match kind {
        Kind::Giant => Some(flora::giant(seed, flora::DISTANT)),
        Kind::Crooked => Some(flora::crooked(seed, flora::DISTANT)),
        Kind::Pine => Some(flora::pine(seed, flora::DISTANT_SMALL)),
        _ => None,
    }
}

fn seed_shapes(mut commands: Commands, place: Res<Place>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut wanted = Vec::new();
    for kind in [Kind::Giant, Kind::Crooked, Kind::Pine, Kind::Bamboo, Kind::Boulder, Kind::ScholarRock, Kind::Stump, Kind::Wayside, Kind::Peak, Kind::Isle] {
        let levels: &[usize] = if matches!(kind, Kind::Giant | Kind::Crooked | Kind::Pine) { &[FINE, ROUGH, SHADOW] } else { &[FINE] };
        wanted.extend((0..kind.variants()).flat_map(|variant| levels.iter().map(move |level| (kind, variant, *level))));
    }
    // On every core.
    let built = ComputeTaskPool::get().scope(|scope| {
        for (kind, variant, level) in &wanted {
            scope.spawn(async move { mesh_of(&grow(*kind, *variant, *level)) });
        }
    });
    let shared = wanted.into_iter().zip(built.into_iter().map(|mesh| meshes.add(mesh))).collect();
    let all = [Kind::Tuft, Kind::Fern, Kind::Flowers, Kind::Mushrooms, Kind::Giant, Kind::Crooked, Kind::Pine].into_iter().flat_map(|kind| (0..kind.variants()).map(move |variant| (kind, variant)));
    let merged = all.map(|(kind, variant)| ((kind, variant), distant(kind, variant).unwrap_or_else(|| grow(kind, variant, FINE)))).collect();
    commands.insert_resource(Shapes { shared, merged: Arc::new(merged) });
    commands.insert_resource(Stream {
        squares: HashMap::default(),
        waiting: Vec::new(),
        planned: None,
        by_hand: Arc::new(place.0.home().placements.clone()),
        terrain: place.0.terrain,
    });
}

/// Everything a task needs, so that it can run anywhere.
struct Job {
    terrain: Terrain,
    by_hand: Arc<Vec<Placement>>,
    merged: Arc<HashMap<(Kind, u32), Assembly>>,
}

impl Job {
    fn by_hand(&self, corner: Vec2, side: f32) -> impl Iterator<Item = Placement> + '_ {
        self.by_hand.iter().copied().filter(move |plant| {
            let at = plant.at.xz() - corner;
            at.min_element() >= 0.0 && at.max_element() < side
        })
    }

    fn merge(&self, plants: impl Iterator<Item = Placement>) -> Vec<Thing> {
        let mut builder = MeshBuilder::default();
        for plant in plants {
            for part in self.merged[&(plant.kind, plant.variant)].transformed(placed(plant.at, plant.yaw, plant.scale)) {
                builder.part(&part);
            }
        }
        if builder.is_empty() { Vec::new() } else { vec![Thing::Mesh(builder.build())] }
    }

    fn build(&self, (layer, at): Key, level: usize) -> Vec<Thing> {
        let corner = at.as_vec2() * layer.side();
        let stands = |plant: &Placement| Transform::from_translation(plant.at).with_rotation(Quat::from_rotation_y(plant.yaw)).with_scale(Vec3::splat(plant.scale));
        match layer {
            Layer::Ground => {
                let step = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0][level];
                let mut builder = MeshBuilder::default();
                builder.ground(&self.terrain, corner, (TILE / step) as i32, step);
                builder.clouds(&self.terrain, corner, TILE, [2.0, 2.0, 4.0, 4.0, 8.0, 8.0][level]);
                vec![Thing::Mesh(builder.build())]
            }
            Layer::Woods => {
                let small = |kind: &Kind| matches!(kind, Kind::Tuft | Kind::Fern | Kind::Peak);
                let plants = self.terrain.trees(at).into_iter().chain(self.by_hand(corner, TILE).filter(|plant| !small(&plant.kind)));
                if level == 3 {
                    return self.merge(plants.filter(|plant| matches!(plant.kind, Kind::Giant | Kind::Crooked | Kind::Pine)));
                }
                let mut things = Vec::new();
                for plant in plants {
                    let is_tree = matches!(plant.kind, Kind::Giant | Kind::Crooked | Kind::Pine);
                    things.push(Thing::Shared(plant.kind, plant.variant, if is_tree { level.min(ROUGH) } else { FINE }, stands(&plant), false));
                    // Detailed trees are far too heavy to draw again for shadows, so rough copies
                    // that only the sun can see cast them.
                    if is_tree && level < 2 {
                        things.push(Thing::Shared(plant.kind, plant.variant, SHADOW, stands(&plant), true));
                    }
                }
                things
            }
            Layer::Grass => {
                let small = |kind: &Kind| matches!(kind, Kind::Tuft | Kind::Fern);
                self.merge(self.terrain.undergrowth(at).into_iter().chain(self.by_hand(corner, PATCH).filter(|plant| small(&plant.kind))))
            }
            Layer::Peak => {
                let peaks = self.terrain.peak(at).into_iter().chain(self.by_hand(corner, RANGE).filter(|plant| plant.kind == Kind::Peak));
                let peak = |plant: Placement| {
                    if level > 0 {
                        return Thing::Shared(plant.kind, plant.variant, FINE, stands(&plant), false);
                    }
                    let mut builder = MeshBuilder::default();
                    props::peak(plant.seed(), 4).transformed(placed(plant.at, plant.yaw, plant.scale)).for_each(|part| builder.part(&part));
                    Thing::Mesh(builder.build())
                };
                let isles = self.terrain.isle(at).map(|isle| Thing::Shared(isle.kind, isle.variant, FINE, stands(&isle), false));
                peaks.map(peak).chain(isles).collect()
            }
            Layer::Heart => {
                let heart = self.terrain.heart(at);
                let foot = Vec3::new(heart.x, self.terrain.surface(heart.x, heart.y), heart.y);
                let tree = flora::heart_tree(self.terrain.biome(at), at, if level == 0 { flora::HEART } else { flora::HEART_FAR });
                vec![Thing::Heart { wood: mesh_of(&tree.wood), gourds: tree.gourds, lights: tree.lights.iter().map(|light| *light + foot).collect(), at: foot, region: at }]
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
            let side = layer.side();
            let middle = (eye / side).floor().as_ivec2();
            let count = (most / side).ceil() as i32 + 1;
            for z in -count..=count {
                for x in -count..=count {
                    let at = middle + IVec2::new(x, z);
                    look((layer, at), ((at.as_vec2() + 0.5) * side).distance(eye));
                }
            }
        }
        self.squares.retain(|key, square| {
            let keep = wanted.contains(key);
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
        while !self.is_ready() {
            self.start(shapes, 64);
            self.show(commands, shapes, ink, meshes, usize::MAX);
            std::thread::sleep(std::time::Duration::from_micros(300));
        }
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

    fn show(&mut self, commands: &mut Commands, shapes: &Shapes, ink: &Ink, meshes: &mut Assets<Mesh>, most: usize) {
        let mut shown = 0;
        for square in self.squares.values_mut() {
            if shown == most {
                break;
            }
            let Some((level, task)) = &mut square.coming else { continue };
            let level = *level;
            let Some(things) = block_on(future::poll_once(task)) else { continue };
            shown += 1;
            square.coming = None;
            square.level = Some(level);
            square.shown.drain(..).for_each(|entity| commands.entity(entity).despawn());
            let ink = || MeshMaterial3d(ink.0.clone());
            // Only the graphics card keeps it: there are hundreds of megabytes of ground.
            let mut sent = |mut mesh: Mesh| {
                let count = Triangles(mesh.indices().map_or(0, |indices| indices.len() / 3));
                mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
                (Mesh3d(meshes.add(mesh)), count)
            };
            for thing in things {
                match thing {
                    Thing::Mesh(mesh) => square.shown.push(commands.spawn((sent(mesh), ink(), NotShadowCaster)).id()),
                    Thing::Shared(kind, variant, level, at, for_sun) => {
                        let mut entity = commands.spawn((Mesh3d(shapes.shared[&(kind, variant, level)].clone()), ink(), at));
                        if for_sun {
                            entity.insert(RenderLayers::layer(SUN_ONLY));
                        } else if !matches!(kind, Kind::Boulder | Kind::ScholarRock | Kind::Stump | Kind::Wayside) {
                            entity.insert(NotShadowCaster);
                        }
                        square.shown.push(entity.id());
                    }
                    Thing::Heart { wood, gourds, lights, at, region } => {
                        let near = level == 0;
                        let mut wood = commands.spawn((sent(wood), ink(), Transform::from_translation(at)));
                        if !near {
                            wood.insert(NotShadowCaster);
                        }
                        square.shown.push(wood.id());
                        square.shown.push(commands.spawn((sent(mesh_of(&gourds)), Gourds(gourds, region), ink(), Transform::from_translation(at), Lights(lights))).id());
                    }
                }
            }
        }
    }
}

/// Nobody should see the world being put together, so the first time everything is waited for.
fn first(mut commands: Commands, place: Res<Place>, mut stream: ResMut<Stream>, shapes: Res<Shapes>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, bodies: Query<&sylva_sim::Body, With<sylva_sim::Player>>) {
    let eye = bodies.iter().next().map_or(place.0.home().spawn, |body| body.at).xz();
    stream.finish(&mut commands, &shapes, &ink, &mut meshes, eye);
}

fn follow(mut commands: Commands, mut stream: ResMut<Stream>, shapes: Res<Shapes>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, camera: Single<&Transform, With<Camera3d>>) {
    let eye = camera.translation.xz();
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
    stream.show(&mut commands, &shapes, &ink, &mut meshes, SHOWN);
    stream.start(&shapes, AT_ONCE);
}

/// The lamps of the closest heart-tree.
fn glow(camera: Single<&Transform, With<Camera3d>>, trees: Query<&Lights>, mut glows: ResMut<Glows>) {
    let away = |lights: &&Lights| lights.0.first().map_or(f32::MAX, |light| light.distance_squared(camera.translation));
    let Some(lights) = trees.iter().min_by(|a, b| away(a).total_cmp(&away(b))) else { return };
    let lamps: Vec<Vec4> = lights.0.iter().take(MAX_GLOWS).map(|light| light.extend(8.0)).collect();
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
