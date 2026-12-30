//! The endless world, as much of it as is needed right now. What is kept here only saves time:
//! all of it can be found again from the seed, except for what heroes planted.

use crate::fungi::Cap;
use crate::roots::{self, Room};
use crate::site::Site;
use crate::terrain::{HOME, RegionId, Terrain, WATER_LEVEL};
use crate::woods::{RANGE, Solid, TILE};
use glam::{IVec2, Vec2, Vec3, Vec3Swizzles, ivec2, vec2};
use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::BuildHasherDefault,
    thread::JoinHandle,
};

/// How much wider than its square a list of solids looks, so that one list is enough for anyone
/// who stands in the square.
const MARGIN: f32 = 2.5;
/// How tall a body is, for what hangs over it.
pub const HEADROOM: f32 = 1.8;
/// A site is known as soon as its heart-tree is this close. It is laid out on another thread, which
/// starts well before.
const SITE_REACH: f32 = 420.0;
const SITE_AHEAD: f32 = 520.0;

/// Walked in the same order by every run: what is spawned from the sites then has the same ids, and
/// a fight plays out the same way twice.
type Sites = HashMap<RegionId, Site, BuildHasherDefault<DefaultHasher>>;

pub struct World {
    pub terrain: Terrain,
    sites: Sites,
    coming: HashMap<RegionId, JoinHandle<Site>>,
    tiles: HashMap<IVec2, Vec<Solid>>,
    /// What floats on the water of a great place and is stood on: two corners and its top. The
    /// rules of the game move these (`sylva_sim/src/places/temple.rs`).
    floats: Vec<(Vec2, Vec2, f32)>,
    /// The regions whose broken bridge has its rope bridge let down (`bridge.rs`).
    ropes: Vec<RegionId>,
    /// The beasts that lie on the ground and stop whoever walks into them. The rules of the game
    /// move these (`sylva_sim/src/tracks.rs`).
    beasts: Vec<Solid>,
    /// The great caps over each of those squares, to stand on and to walk under.
    caps: HashMap<IVec2, Vec<Cap>>,
    /// The room of the Roots that is laid out, on its own patch far from everything (`roots.rs`).
    /// Set through `lay_room`.
    room: Option<Room>,
}

fn tile_of(p: Vec2) -> IVec2 {
    (p / TILE).floor().as_ivec2()
}

impl World {
    /// The world around the first glade.
    pub fn new(seed: i32) -> Self {
        let terrain = Terrain { seed };
        let mut world = Self { terrain, sites: Sites::from_iter([(HOME, Site::new(terrain, HOME))]), coming: HashMap::new(), tiles: HashMap::new(), caps: HashMap::new(), floats: Vec::new(), ropes: Vec::new(), beasts: Vec::new(), room: None };
        let middle = tile_of(crate::terrain::CENTRE);
        for z in -2..=2 {
            for x in -2..=2 {
                world.fill(middle + ivec2(x, z));
            }
        }
        world
    }

    pub fn floats(&self) -> &[(Vec2, Vec2, f32)] {
        &self.floats
    }

    pub fn set_floats(&mut self, floats: Vec<(Vec2, Vec2, f32)>) {
        self.floats = floats;
    }

    pub fn ropes(&self) -> &[RegionId] {
        &self.ropes
    }

    pub fn set_ropes(&mut self, ropes: Vec<RegionId>) {
        self.ropes = ropes;
    }

    pub fn beasts(&self) -> &[Solid] {
        &self.beasts
    }

    pub fn set_beasts(&mut self, beasts: Vec<Solid>) {
        self.beasts = beasts;
    }

    /// Lays a room of the Roots on their patch, or takes it away.
    pub fn lay_room(&mut self, room: Option<Room>) {
        self.room = room;
    }

    pub fn room(&self) -> Option<&Room> {
        self.room.as_ref()
    }

    pub fn home(&self) -> &Site {
        &self.sites[&HOME]
    }

    /// For tests that lay the first glade out in their own way. Call `settle` afterwards.
    pub fn home_mut(&mut self) -> &mut Site {
        self.sites.get_mut(&HOME).expect("the first site is always there")
    }

    pub fn sites(&self) -> impl Iterator<Item = &Site> {
        self.sites.values()
    }

    pub fn site(&self, id: RegionId) -> Option<&Site> {
        self.sites.get(&id)
    }

    /// The site of the region a point is in, or the closest one that is known.
    pub fn around(&self, p: Vec3) -> &Site {
        let p = vec2(p.x, p.z);
        self.sites.get(&self.terrain.region(p)).unwrap_or_else(|| self.home())
    }

    /// Whether something is missing around one of these points. Asked at every tick.
    pub fn lacks(&self, points: &[Vec2]) -> bool {
        points.iter().filter(|p| !roots::within(**p)).any(|p| {
            let middle = tile_of(*p);
            (-1..=1).any(|z| (-1..=1).any(|x| !self.tiles.contains_key(&(middle + ivec2(x, z)))))
        })
    }

    /// Learns what is around these points and forgets what is far from all of them.
    pub fn follow(&mut self, points: &[Vec2]) {
        // Nothing of the land is built for those who are in the Roots.
        let points: Vec<Vec2> = points.iter().copied().filter(|p| !roots::within(*p)).collect();
        if points.is_empty() {
            return;
        }
        let near = |p: Vec2, reach: f32| points.iter().any(|q| q.distance(p) < reach);
        self.tiles.retain(|tile, _| near((tile.as_vec2() + 0.5) * TILE, TILE * 5.0));
        self.caps.retain(|tile, _| self.tiles.contains_key(tile));
        self.sites.retain(|id, site| *id == HOME || near(vec2(site.heart_tree.x, site.heart_tree.z), SITE_REACH * 1.5));
        for p in &points {
            let terrain = self.terrain;
            for id in terrain.regions_near(*p, SITE_AHEAD) {
                if !self.sites.contains_key(&id) {
                    self.coming.entry(id).or_insert_with(|| std::thread::spawn(move || Site::new(terrain, id)));
                }
            }
            // Taken at a given distance, not when it happens to be ready: every machine agrees.
            for id in terrain.regions_near(*p, SITE_REACH) {
                if let Some(site) = self.coming.remove(&id) {
                    let site = site.join().expect("a site can always be laid out");
                    terrain.keep_great(id, site.great.clone());
                    terrain.keep_tracks(id, site.tracks.as_ref());
                    self.sites.insert(id, site);
                }
            }
            let middle = tile_of(*p);
            for z in -1..=1 {
                for x in -1..=1 {
                    self.fill(middle + ivec2(x, z));
                }
            }
        }
    }

    fn fill(&mut self, tile: IVec2) {
        if self.tiles.contains_key(&tile) {
            return;
        }
        let middle = (tile.as_vec2() + 0.5) * TILE;
        let inside = |solid: &Solid| (solid.at - middle).abs().max_element() < TILE / 2.0 + solid.radius + MARGIN;
        let mut trees: Vec<_> = (-1..=1).flat_map(|z| (-1..=1).map(move |x| tile + ivec2(x, z))).flat_map(|tile| self.terrain.trees(tile)).collect();
        // Nothing grows where a great place stands.
        let places: Vec<_> = self.sites.values().filter_map(|site| site.great.as_deref()).collect();
        trees.retain(|plant| !places.iter().any(|great| great.clears(plant.at.xz())));
        let over = |cap: &Cap| (cap.at - middle).abs().max_element() < TILE / 2.0 + cap.radius() + MARGIN;
        self.caps.insert(tile, trees.iter().filter_map(Cap::of).filter(over).collect());
        let range = (middle / RANGE).floor().as_ivec2();
        let peaks = (-1..=1).flat_map(|z| (-1..=1).map(move |x| range + ivec2(x, z))).filter_map(|cell| self.terrain.peak(cell));
        let own = self.sites.values().flat_map(|site| {
            // The three peaks of the first site were set by hand.
            let peaks = site.placements.iter().filter(|plant| plant.kind == crate::Kind::Peak).filter_map(|peak| peak.solid());
            let gate = site.gate.iter().copied().filter(|_| !site.open);
            site.solids.iter().copied().chain(gate).chain(peaks)
        });
        let solids = trees.into_iter().chain(peaks).flat_map(|plant| [plant.solid(), plant.other_solid(), plant.third_solid()]).flatten().chain(own).filter(inside).collect();
        self.tiles.insert(tile, solids);
    }

    /// Everything solid that someone at this point could touch.
    pub fn solids(&self, p: Vec2) -> &[Solid] {
        if roots::within(p) {
            return self.room.as_ref().map_or(&[], |room| &room.solids);
        }
        self.tiles.get(&tile_of(p)).map_or(&[], Vec::as_slice)
    }

    /// Whether something this wide would touch a trunk or a rock.
    pub fn blocked(&self, p: Vec2, room: f32) -> bool {
        self.solids(p).iter().any(|solid| solid.touches(p, room))
    }

    /// Frost takes a region: its water carries, and ice stands in the way.
    pub fn freeze(&mut self, id: RegionId) {
        if let Some(site) = self.sites.get_mut(&id).filter(|site| !site.frozen) {
            site.freeze();
            self.settle();
        }
    }

    /// The roots that close the way in draw back.
    pub fn open_gate(&mut self, id: RegionId) {
        if let Some(site) = self.sites.get_mut(&id).filter(|site| !site.open) {
            site.open = true;
            self.settle();
        }
    }

    /// Looks at everything solid again.
    pub fn settle(&mut self) {
        let known: Vec<IVec2> = self.tiles.drain().map(|(tile, _)| tile).collect();
        known.into_iter().for_each(|tile| self.fill(tile));
    }

    fn frozen(&self, x: f32, z: f32) -> bool {
        self.sites.values().any(|site| site.frozen) && self.around(Vec3::new(x, 0.0, z)).frozen
    }

    /// Whether someone whose feet are at `feet` stands on frozen water.
    pub fn on_ice(&self, x: f32, z: f32, feet: f32) -> bool {
        (feet - WATER_LEVEL).abs() < 0.1 && self.terrain.surface(x, z) < WATER_LEVEL && self.frozen(x, z)
    }

    /// The rock of islands over a point, bottom and top.
    fn isle_columns(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, f32)> + '_ {
        let caps = self.caps.get(&tile_of(vec2(x, z))).into_iter().flatten().filter_map(move |cap| cap.column(x, z));
        let towers = self.sites.values().filter_map(|site| site.tower.as_ref()).flat_map(move |tower| tower.columns(x, z));
        let places = self.sites.values().filter_map(|site| site.great.as_deref()).flat_map(move |great| great.columns(x, z));
        let p = vec2(x, z);
        let ropes = self.ropes.iter().filter_map(|id| self.sites.get(id)?.great.as_deref()).filter_map(move |great| crate::bridge::rope(great, x, z));
        let afloat = self.floats.iter().filter(move |(min, max, _)| p.cmpge(*min).all() && p.cmple(*max).all()).map(|(_, _, top)| (top - 0.5, *top));
        self.sites.values().flat_map(|site| &site.isles).filter_map(move |isle| isle.stands(x, z)).chain(caps).chain(towers).chain(places).chain(ropes).chain(afloat)
    }

    /// Whether an eye at this point would be inside something: in the ground, or in the rock of an
    /// island, a great cap, a tower or a great place. It passes under what hangs, where someone
    /// standing that high would not.
    pub fn buries(&self, p: Vec3) -> bool {
        // The ground without anything that hangs over it, and the deck of a bridge.
        let ground = self.floor(p.x, p.z, f32::NEG_INFINITY);
        let deck = self.home().deck(p.x, p.z, p.y).unwrap_or(ground);
        ground.max(deck) + 0.3 > p.y || self.isle_columns(p.x, p.z).any(|(bottom, top)| p.y > bottom - 0.1 && p.y < top + 0.15)
    }

    /// Whether no hand finds a hold on what stands here: in a temple, on anything higher than the
    /// floor one comes in on, or on its balcony, so that its water is not gone round by climbing.
    /// It comes from the seed alone: a guest says the same as the host.
    pub fn sheer(&self, p: Vec2) -> bool {
        let places = self.sites.values().filter_map(|site| site.great.as_deref());
        places.filter(|great| great.covers(p, 0.0)).any(|great| great.sheer(p))
    }

    /// The soft cap whose top these feet are on, if any (`mushroom.rs`).
    pub fn soft(&self, at: Vec3) -> Option<crate::places::Soft> {
        let places = self.sites.values().filter_map(|site| site.great.as_deref());
        places.flat_map(|great| &great.softs).copied().find(|soft| (at.y - soft.at.y).abs() < 0.15 && Vec2::new(at.x - soft.at.x, at.z - soft.at.z).length() < soft.radius)
    }

    /// The top of the highest island or great cap over a point, if one is there.
    pub fn roof(&self, x: f32, z: f32) -> Option<f32> {
        self.isle_columns(x, z).map(|(_, top)| top).max_by(f32::total_cmp)
    }

    /// The underside of the closest island over someone whose feet are at `feet`.
    pub fn ceiling(&self, x: f32, z: f32, feet: f32) -> Option<f32> {
        self.isle_columns(x, z).map(|(bottom, _)| bottom).filter(|bottom| feet + HEADROOM <= *bottom).min_by(f32::total_cmp)
    }

    /// Height of the ground for someone whose feet are at `feet`. An island counts from where their
    /// head would be in its rock: from the side it is a wall, from above it is the ground.
    pub fn floor(&self, x: f32, z: f32, feet: f32) -> f32 {
        if let Some(room) = self.room.as_ref().filter(|_| roots::within(vec2(x, z))) {
            return roots::BASE + room.floor(vec2(x, z) - roots::ORIGIN);
        }
        let mut ground = self.terrain.surface(x, z);
        if ground < WATER_LEVEL && ground > WATER_LEVEL - 2.0 && self.frozen(x, z) {
            ground = WATER_LEVEL;
        }
        let ground = self.isle_columns(x, z).filter(|(bottom, _)| feet + HEADROOM > *bottom).fold(ground, |ground, (_, top)| ground.max(top));
        self.home().deck(x, z, feet).map_or(ground, |deck| ground.max(deck))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_grows_the_same_place() {
        let far = [vec2(300.0, -700.0)];
        let (mut a, mut b) = (World::new(7), World::new(7));
        // Whatever way they came.
        b.follow(&[vec2(-900.0, 40.0)]);
        a.follow(&far);
        b.follow(&far);
        assert_eq!(a.home().placements.len(), b.home().placements.len());
        for (p, q) in a.home().placements.iter().zip(&b.home().placements) {
            assert_eq!((p.kind, p.variant, p.at), (q.kind, q.variant, q.at));
        }
        let at = |world: &World| world.solids(far[0]).iter().map(|solid| solid.at.to_array()).collect::<Vec<_>>();
        assert_eq!(at(&a), at(&b));
        let lairs = |world: &World| world.around(Vec3::new(300.0, 0.0, -700.0)).lairs.clone();
        assert_eq!(lairs(&a), lairs(&b));
    }

    #[test]
    fn the_path_to_the_heart_tree_is_open() {
        let world = World::new(7);
        let mut feet = world.home().spawn.y;
        for i in 0..470 {
            let z = -i as f32 * 0.1;
            let x = world.terrain.path_x(z);
            let floor = world.floor(x, z, feet);
            assert!((floor - feet).abs() <= 0.5, "step of {} at z = {z}", floor - feet);
            feet = floor;
            assert!(!world.blocked(vec2(x, z), 0.4), "blocked at z = {z}");
        }
    }

    #[test]
    fn an_island_is_ground_from_above_and_a_wall_from_the_side() {
        let mut world = World::new(7);
        let region = ivec2(0, -1);
        world.follow(&[world.terrain.heart(region)]);
        let isle = world.terrain.isles(region)[0];
        let (p, under) = (isle.at, world.terrain.surface(isle.at.x, isle.at.y));
        assert_eq!(world.floor(p.x, p.y, isle.top + 3.0), isle.top);
        // Just under the rim one is stopped or set on top, never let in.
        assert_eq!(world.floor(p.x, p.y, isle.top - 1.0), isle.top);
        // Far below, the island is only something overhead.
        assert_eq!(world.floor(p.x, p.y, under), under);
        let (bottom, _) = isle.column(p.x, p.y).expect("its middle is rock");
        assert_eq!(world.ceiling(p.x, p.y, under), Some(bottom));
        assert!(world.site(region).is_some_and(|site| site.high.is_some_and(|(chest, _)| chest.y == isle.top)));
    }

    /// Every region has what a region needs, on dry land that nothing covers.
    #[test]
    fn wild_sites_are_complete() {
        let mut world = World::new(7);
        for id in [ivec2(0, -1), ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(1, 1)] {
            let heart = world.terrain.heart(id);
            world.follow(&[heart]);
            let site = world.site(id).expect("a site that is close is known");
            assert!(site.chests.len() >= 2 && site.lairs.len() > 14, "{id}: {} chests, {} enemies", site.chests.len(), site.lairs.len());
            for at in site.lairs.iter().map(|(_, at)| *at).chain([site.spawn, site.rest]) {
                let shape = world.terrain.shape(at.x, at.z);
                assert!(at.y > WATER_LEVEL && (shape.clouds < 0.5 || at.y > crate::terrain::CLOUD_LEVEL), "{id}: something is under water or clouds at {at}");
            }
            assert!(site.finds.len() >= 4, "{id}: only {:?}", site.finds.iter().map(|find| find.kind).collect::<Vec<_>>());
            assert!(!world.blocked(vec2(site.spawn.x, site.spawn.z), 0.3));
        }
    }
}
