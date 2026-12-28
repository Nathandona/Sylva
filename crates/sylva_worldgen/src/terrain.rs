//! The ground, the regions and the roads between their heart-trees. All of it is a pure function
//! of the seed and of the place: nothing to store, nothing to save, and the same for everyone.

use crate::character::Character;
use crate::country::Lie;
use crate::first_tree::{LEAST_HIGH, Last};
use crate::hollow::Damp;
use crate::massif::Massif;
use crate::mingle::share;
use crate::noise::{fbm, hash, lerp, smoothstep, value};
use crate::voxel::Mat;
use glam::{IVec2, Vec2, ivec2, vec2};
use std::{cell::RefCell, f32::consts::{PI, TAU}, rc::Rc};

/// Size of a ground voxel in metres.
pub const VOXEL: f32 = 0.25;
pub const WATER_LEVEL: f32 = -0.3;
/// Top of the sea of clouds, and the bottom under it, which nobody ever reaches.
pub const CLOUD_LEVEL: f32 = 16.0;
/// How much of the ground is bare earth where forest and canyon are half and half: four times the
/// share of the noise that is taken.
const DRY_BELT: f32 = 1.9;
/// Around the first heart-tree, how far no character moulds the land, then how far it has come back
/// to what it is.
const FIRST_WALK: (f32, f32) = (130.0, 200.0);
const DEEP: f32 = -14.0;
/// Above the clouds, one side of each heart-tree's glade is open on the void: from this far from the
/// tree, this wide on each side of the way, and this far out, in metres and radians.
const VOID_FROM: f32 = 19.0;
const VOID_HALF: f32 = 0.66;
const VOID_TO: f32 = 130.0;
/// The terraces of the canyon, in metres: low enough to be walked up.
const TERRACE: f32 = 0.5;
/// How far on each side of a border the land keeps rising to the clouds, counted as `MINGLE` is.
const CLIMBS: f32 = 210.0;
/// Its cliffs rise in steps: how far from the middle of a gorge each begins, and how much it adds.
const TIERS: [(f32, f32); 4] = [(0.05, 3.0), (0.066, 2.5), (0.125, 5.5), (0.215, 6.0)];
/// How steep a cliff is, then where it can be climbed, in the same measure.
const SHEER: f32 = 0.006;
const STAIRS: f32 = 0.07;
/// Layers of the cliffs, from the bottom of one turn to the top: thickness and material.
const STRATA: [(f32, Mat); 10] = [(1.25, Mat::Rock), (0.25, Mat::Path), (0.75, Mat::Rock), (1.0, Mat::RockDark), (0.5, Mat::Ochre), (1.0, Mat::Rock), (1.25, Mat::Earth), (0.5, Mat::Path), (0.5, Mat::RockDark), (1.0, Mat::Rock)];

/// The layer of rock a height lies in, just under `y`: where it ends below, and what it is made of.
/// The layers of the whole canyon run at the same heights, and only wave a little.
pub fn stratum(y: f32, p: Vec2) -> (f32, Mat) {
    let wave = (value(p.x * 0.021, p.y * 0.021, 913) * 10.0).round() * 0.25;
    let turn: f32 = STRATA.iter().map(|(thick, _)| thick).sum();
    let y = y - wave - 0.01;
    let mut bottom = (y / turn).floor() * turn;
    for (thick, mat) in STRATA {
        if y < bottom + thick {
            return (bottom + wave, mat);
        }
        bottom += thick;
    }
    (bottom + wave, Mat::Rock)
}

/// What the walls of the ground are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    Earth,
    /// The layers of the red canyon.
    Strata,
    /// The fluted rock of a massif.
    Crag,
    /// Pale stone, in the terraces above the clouds.
    Stone,
}

/// From this much rock under it, a wall of the ground is that of a massif.
const FOOT_OF_CRAG: f32 = 3.0;

/// Metres between two heart-trees, and how far each may stray from its place on that grid.
pub const SPREAD: f32 = 440.0;
const STRAY: f32 = 70.0;
/// Around the first glade the land was laid by hand. It turns into the rest between these two.
const HAND_LAID: (f32, f32) = (95.0, 175.0);
pub const CENTRE: Vec2 = vec2(0.0, -24.0);
/// Where the roads that do not leave from the first heart-tree begin.
const SPAWN_END: Vec2 = vec2(0.0, 5.0);

/// A region, by its place on the grid of heart-trees. The first one is `HOME`.
pub type RegionId = IVec2;
pub const HOME: RegionId = IVec2::ZERO;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    OldForest,
    CloudSea,
    RedCanyon,
    /// The mushroom hollow, dim by day.
    Hollow,
}

#[derive(Clone, Copy)]
pub struct Terrain {
    pub seed: i32,
}

/// A heart-tree and what the land around it is.
#[derive(Clone, Copy, Debug)]
struct Heart {
    id: RegionId,
    at: Vec2,
    biome: Biome,
    character: Option<Character>,
    /// On which side of the closest river it stands.
    side: f32,
}

#[derive(Clone, Copy, Debug)]
struct Road {
    from: Vec2,
    to: Vec2,
    phase: f32,
}

impl Road {
    /// How far a road bends from the straight line, `s` of the way along it.
    fn bend(&self, s: f32) -> f32 {
        (s * PI).sin() * (s * TAU * 1.2 + self.phase).sin() * 30.0
    }

    fn at(&self, s: f32) -> Vec2 {
        self.from.lerp(self.to, s) + (self.to - self.from).normalize().perp() * self.bend(s)
    }

    fn distance(&self, p: Vec2) -> f32 {
        let along = self.to - self.from;
        let length = along.length();
        let along = along / length;
        let s = (p - self.from).dot(along) / length;
        if s <= 0.0 {
            return p.distance(self.from);
        }
        if s >= 1.0 {
            return p.distance(self.to);
        }
        ((p - self.from).dot(along.perp()) - self.bend(s)).abs()
    }
}

/// Heart-trees and roads that matter in one block of land, so that each point does not look for
/// them again.
struct Around {
    key: (i32, IVec2),
    hearts: Vec<Heart>,
    roads: Vec<Road>,
    /// The last place, if this block is near it.
    last: Option<Last>,
    massifs: Vec<Massif>,
}

const BLOCK: f32 = 64.0;

thread_local! {
    /// What was worked out last, by block. It only saves time: the answer is always the same.
    static KNOWN: RefCell<[Option<Rc<Around>>; 32]> = const { RefCell::new([const { None }; 32]) };
}

/// The ground at one point.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub height: f32,
    /// Metres to the middle of the closest river and road.
    pub river: f32,
    pub road: f32,
    /// How much of the sea of clouds is here, 0 to 1.
    pub clouds: f32,
    /// 1 on a ledge, where the ground is bare.
    pub bare: f32,
    /// How much of the red canyon is here, 0 to 1, and whether this is one of its pools.
    pub canyon: f32,
    pub pool: bool,
    /// How much of the mushroom hollow is here, 0 to 1.
    pub hollow: f32,
    /// Metres of the rock of a massif under this point.
    pub crag: f32,
}

impl Terrain {
    /// Where the path of the first glade runs, as x for a given z.
    pub fn path_x(&self, z: f32) -> f32 {
        (z * 0.105).sin() * 2.6 * smoothstep(4.0, -8.0, z)
    }

    /// Middle of the first stream, as z for a given x.
    pub fn stream_z(&self, x: f32) -> f32 {
        -15.0 + (x * 0.11).sin() * 3.0 + (x * 0.05).cos() - 1.0
    }

    /// Where the heart-tree of a region stands.
    pub fn heart(&self, id: RegionId) -> Vec2 {
        if id == HOME {
            return vec2(self.path_x(-46.0), -46.0);
        }
        let stray = vec2(hash(id.x, self.seed + 501, id.y), hash(id.x, self.seed + 502, id.y)) * 2.0 - 1.0;
        id.as_vec2() * SPREAD + CENTRE + stray * STRAY
    }

    pub fn biome(&self, id: RegionId) -> Biome {
        // The First Tree stands in the oldest of them.
        if id == self.first_tree() {
            return Biome::OldForest;
        }
        // The road that leaves from behind the first heart-tree always leads to the clouds.
        if id == HOME {
            return Biome::OldForest;
        }
        if id == ivec2(0, -1) {
            return Biome::CloudSea;
        }
        // One neighbour of the start is always a canyon, whatever the seed.
        if id == self.first_canyon() {
            return Biome::RedCanyon;
        }
        // And a hollow two roads away.
        if id == self.first_hollow() {
            return Biome::Hollow;
        }
        let damp = value(id.x as f32 * 0.65 + 23.0, id.y as f32 * 0.65 + 17.0, self.seed + 513);
        let height = value(id.x as f32 * 0.7 + 3.0, id.y as f32 * 0.7, self.seed + 510);
        let dry = value(id.x as f32 * 0.6 + 11.0, id.y as f32 * 0.6 + 5.0, self.seed + 511);
        match () {
            _ if height > 0.62 => Biome::CloudSea,
            _ if dry > 0.57 => Biome::RedCanyon,
            _ if damp > 0.62 => Biome::Hollow,
            _ => Biome::OldForest,
        }
    }

    /// The red canyon that is one region from the start.
    pub fn first_canyon(&self) -> RegionId {
        [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1)][(hash(3, self.seed + 512, 7) * 3.0) as usize % 3]
    }

    /// Above the clouds: the way from a heart-tree to where the land has fallen away. It is the side
    /// its trunk leans to (see `heart_tree`), between two roads.
    pub fn void_way(&self, id: RegionId) -> Vec2 {
        let side = if (id.x * 7 + id.y * 13).unsigned_abs() % 2 == 0 { 0.8 } else { -0.8 };
        vec2(side, -0.6)
    }

    /// The region a point belongs to: the one whose heart-tree is closest.
    pub fn region(&self, p: Vec2) -> RegionId {
        let around = self.around(p);
        if around.last.is_some_and(|last| p.distance(last.tree) < crate::first_tree::PRECINCT) {
            return self.first_tree();
        }
        around.hearts.iter().min_by(|a, b| a.at.distance_squared(p).total_cmp(&b.at.distance_squared(p))).map_or(HOME, |heart| heart.id)
    }

    /// The two heart-trees closest to a bent point, with how far each is from it.
    pub(crate) fn two_closest(&self, p: Vec2, bent: Vec2) -> [(RegionId, f32); 2] {
        let around = self.around(p);
        let mut found = [(HOME, f32::MAX); 2];
        for heart in &around.hearts {
            let away = heart.at.distance(bent);
            if away < found[0].1 {
                found = [(heart.id, away), found[0]];
            } else if away < found[1].1 {
                found[1] = (heart.id, away);
            }
        }
        found
    }

    /// How many regions away from the start this one is.
    pub fn far(&self, id: RegionId) -> u32 {
        id.abs().max_element() as u32
    }

    /// Regions whose heart-tree is less than `reach` metres away, the closest first.
    pub fn regions_near(&self, p: Vec2, reach: f32) -> Vec<RegionId> {
        let middle = ((p - CENTRE) / SPREAD).round().as_ivec2();
        let wide = (reach / SPREAD).ceil() as i32 + 1;
        let mut found: Vec<_> = (-wide..=wide)
            .flat_map(|z| (-wide..=wide).map(move |x| middle + ivec2(x, z)))
            .map(|id| (id, self.heart(id).distance(p)))
            .filter(|(_, away)| *away < reach)
            .collect();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        found.into_iter().map(|(id, _)| id).collect()
    }

    /// The road from a region to the next one towards +x (`IVec2::X`) or +z (`IVec2::Y`).
    fn road(&self, id: RegionId, way: IVec2) -> Road {
        let next = id + way;
        // The first glade has its own path. Only the road to -z leaves from its heart-tree.
        let from = if id == HOME { SPAWN_END } else { self.heart(id) };
        let to = if next == HOME && way == IVec2::X { SPAWN_END } else { self.heart(next) };
        Road { from, to, phase: hash(id.x * 2 + way.x, self.seed + 520, id.y * 2 + way.y) * TAU }
    }

    /// Points along the four roads that leave a region, one every `step` metres or so, with the
    /// distance walked.
    pub fn along_roads(&self, id: RegionId, step: f32) -> Vec<(Vec2, f32)> {
        let mut points = Vec::new();
        for (road, back) in [(self.road(id, IVec2::X), false), (self.road(id, IVec2::Y), false), (self.road(id - IVec2::X, IVec2::X), true), (self.road(id - IVec2::Y, IVec2::Y), true)] {
            let length = road.from.distance(road.to);
            let count = (length / 2.0 / step) as i32;
            points.extend((1..=count).map(|i| {
                let s = i as f32 * step / length;
                (road.at(if back { 1.0 - s } else { s }), i as f32 * step)
            }));
        }
        points
    }

    fn around(&self, p: Vec2) -> Rc<Around> {
        let block = (p / BLOCK).floor().as_ivec2();
        let key = (self.seed, block);
        let slot = (block.x.rem_euclid(8) + block.y.rem_euclid(4) * 8) as usize;
        let known = KNOWN.with_borrow(|known| known[slot].clone().filter(|around| around.key == key));
        known.unwrap_or_else(|| {
            let around = Rc::new(self.look_around(key));
            KNOWN.with_borrow_mut(|known| known[slot] = Some(around.clone()));
            around
        })
    }

    fn look_around(&self, key: (i32, IVec2)) -> Around {
        let middle = (key.1.as_vec2() + 0.5) * BLOCK;
        let cell = ((middle - CENTRE) / SPREAD).round().as_ivec2();
        let cells = || (-1..=1).flat_map(|z| (-1..=1).map(move |x| cell + ivec2(x, z)));
        let mut hearts: Vec<Heart> = cells()
            .map(|id| {
                let at = self.heart(id);
                Heart { id, at, biome: self.biome(id), character: self.character(id), side: self.wild_river(at).0.signum() }
            })
            .collect();
        hearts.sort_by(|a, b| a.at.distance(middle).total_cmp(&b.at.distance(middle)));
        // Each road belongs to the region it leaves, so one row more is needed on two sides.
        let roads = (-2..=1)
            .flat_map(|z| (-2..=1).map(move |x| cell + ivec2(x, z)))
            .flat_map(|id| [self.road(id, IVec2::X), self.road(id, IVec2::Y)])
            .filter(|road| road.distance(middle) < BLOCK * 0.75 + crate::massif::CLIMB + 15.0)
            .collect();
        let last = self.last();
        let last = (last.tree.distance(middle) < 340.0).then_some(last);
        let corner = ((middle - CENTRE) / SPREAD - 0.5).round().as_ivec2();
        let massifs = (-1..=1)
            .flat_map(|z| (-1..=1).map(move |x| corner + ivec2(x, z)))
            .filter_map(|id| self.massif(id))
            .filter(|massif| massif.at.distance(middle) < massif.radius * 1.5 + BLOCK)
            .collect();
        Around { key, hearts, roads, last, massifs }
    }

    /// Signed metres to the closest river of the wild, roughly, and how steep that measure is.
    /// Rivers run where it is zero, so they never end.
    fn wild_river(&self, p: Vec2) -> (f32, f32) {
        let field = |p: Vec2| {
            // Turned off the grid of the noise, and wandering, or rivers would run straight.
            let p = vec2(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
            let p = p + (vec2(value(p.x * 0.011, p.y * 0.011, self.seed + 42), value(p.x * 0.011, p.y * 0.011, self.seed + 43)) - 0.5) * 90.0;
            let n = value(p.x * 0.0046 + 9.0, p.y * 0.0046, self.seed + 40) * 0.8 + value(p.x * 0.013, p.y * 0.013 + 5.0, self.seed + 41) * 0.2;
            (n - 0.5) * 260.0
        };
        let here = field(p);
        let slope = vec2(field(p + Vec2::X * 3.0) - here, field(p + Vec2::Y * 3.0) - here).length() / 3.0;
        (here, slope.max(0.25))
    }

    pub fn shape(&self, x: f32, z: f32) -> Shape {
        let p = vec2(x, z);
        let around = self.around(p);
        let from_middle = p.distance(CENTRE);
        let wild = smoothstep(HAND_LAID.0, HAND_LAID.1, from_middle);
        let road = around.roads.iter().map(|road| road.distance(p)).fold(f32::MAX, f32::min);

        // How much of each biome and character is here: all by the same field (see `mingle.rs`),
        // over bent distances to the heart-trees. The climb to the clouds takes longer.
        let bent = if wild > 0.0 { self.bent(p) } else { p };
        let closer = |is: &dyn Fn(&Heart) -> bool| {
            let closest = |want: bool| around.hearts.iter().filter(|heart| is(heart) == want).map(|heart| heart.at.distance(bent)).fold(900.0, f32::min);
            closest(false) - closest(true)
        };
        let weight = |is: &dyn Fn(&Heart) -> bool| if wild > 0.0 && around.hearts.iter().any(|heart| is(heart)) { share(closer(is)) * wild } else { 0.0 };
        let clouds = if wild > 0.0 { smoothstep(-CLIMBS, CLIMBS, closer(&|heart| heart.biome == Biome::CloudSea)) * wild } else { 0.0 };
        let canyon = weight(&|heart| heart.biome == Biome::RedCanyon) * smoothstep(0.5, 0.1, clouds);
        let hollow = weight(&|heart| heart.biome == Biome::Hollow) * smoothstep(0.5, 0.1, clouds);
        let of = |character: Character| weight(&|heart| heart.character == Some(character));
        let damp = if hollow > 0.0 { Damp { pools: of(Character::Pools), coral: of(Character::Coral) } } else { Damp::default() };
        let lie = if wild > 0.0 {
            Lie {
                bamboo: of(Character::BambooValley),
                lakes: of(Character::Lakes),
                marsh: of(Character::Marsh),
                salt: of(Character::SaltFlats) * smoothstep(0.5, 0.1, clouds),
                gorge: of(Character::DeepGorge) * smoothstep(0.5, 0.1, clouds),
                oasis: of(Character::Oasis) * smoothstep(0.5, 0.1, clouds),
                white: of(Character::WhiteFields),
                pillars: of(Character::Pillars) * smoothstep(0.5, 0.1, clouds),
                lift: smoothstep(0.02, 0.8, clouds) * 24.0,
            }
        } else {
            Lie::default()
        };

        // The first walk of a new hero keeps its ground, whatever grows around: no ponds, no brook.
        let mut lie = lie;
        if wild > 0.0 {
            let settled = smoothstep(FIRST_WALK.0, FIRST_WALK.1, p.distance(self.heart(HOME)));
            lie.lakes *= settled;
            lie.bamboo *= settled;
        }

        let heart = around.hearts[0];
        let from_heart = heart.at.distance(p);

        // The river: first the stream of the glade, then those of the wild.
        let own = z - self.stream_z(x);
        // How far from the water by the field of the wild alone, which changes no faster than the land:
        // what a massif keeps its distance by.
        let mut field = f32::MAX;
        let river = if wild == 0.0 {
            own.abs()
        } else {
            let (far, slope) = self.wild_river(p);
            // Heart-trees keep dry feet: the river goes round.
            let far = far + heart.side * 90.0 * (1.0 - smoothstep(20.0, 110.0, from_heart));
            field = far.abs();
            lerp(own, far, wild).abs() / lerp(1.0, slope, wild)
        };

        let hills = fbm(x * 0.024 + 40.0, z * 0.024, self.seed) * 7.0 - 2.0;
        let bumps = value(x * 0.16, z * 0.16, self.seed + 9) * 0.7;
        let mut bare = 0.0;
        let mut ground = 0.0;
        if wild < 1.0 {
            // The clearing and the heart-tree's glade are two calm places in rough ground.
            let calm = smoothstep(15.0, 34.0, x.hypot(z + 9.0)).min(smoothstep(10.0, 24.0, x.hypot(z + 46.0)));
            let valley = smoothstep(30.0, 90.0, x.hypot((z + 24.0) * 0.8)) * 11.0;
            let path = smoothstep(2.6, 0.9, (x - self.path_x(z)).abs()) * smoothstep(-62.0, -50.0, z);
            ground = lerp(0.7 + bumps * 0.5, hills + bumps + 1.0, calm) + valley - path * 0.2;
        }
        let mut pool = false;
        if wild > 0.0 {
            let (mut land, mut ledge) = self.wild_ground(p, hills + bumps, road, from_heart, heart.at, clouds);
            if canyon > 0.0 {
                let (red, steep, water) = self.canyon_ground(p, road, from_heart, heart.at);
                land = lerp(land, red + bumps * 0.12, canyon);
                ledge = lerp(ledge, steep, smoothstep(0.3, 0.7, canyon));
                pool = water && canyon > 0.9 && river > 30.0;
            }
            if hollow > 0.0 {
                let (low, steep, water) = self.hollow_ground(p, road, from_heart, heart.at, &damp);
                land = lerp(land, low + bumps * 0.12, hollow);
                ledge = lerp(ledge, steep, smoothstep(0.3, 0.7, hollow));
                pool |= water && hollow > 0.9 && river > 30.0;
            }
            ground = lerp(ground, land, wild);
            bare = ledge * wild;
        }
        let mut crag = 0.0;
        for massif in &around.massifs {
            let rise = massif.rise(self.seed, p, road, field, from_heart);
            let keep = wild * (1.0 - smoothstep(0.05, 0.4, clouds));
            crag += rise.height * keep;
            bare = bare.max(rise.bare * keep);
        }
        // The higher the land, the wider the valley that comes down to a river.
        let bank = lerp(4.2 + (x.abs() - 22.0).max(0.0) * 0.5, 20.0 + ground.max(0.0) * 2.6, wild);
        // A massif takes the place of the small cliffs and gorges under it, or their faces would stack
        // into one that nobody could climb.
        if crag > 0.0 {
            ground = lerp(ground, self.swell(p) + 1.2, smoothstep(0.0, 6.0, crag));
        }
        let dry = smoothstep(lerp(1.3, 3.2, wild), bank, river).max(smoothstep(0.1, 0.5, clouds));
        // The rock is nothing beside water and roads, so it goes on top of everything else.
        let mut height = lerp(-0.7, ground, dry) + crag;
        let cut = canyon.max(hollow);
        if cut > 0.3 && height > 0.0 {
            // Slopes are cut in terraces, down to the river.
            let terrace = (height / TERRACE).round() * TERRACE - if pool { TERRACE } else { 0.0 };
            height = lerp(height, terrace, smoothstep(0.3, 0.75, cut));
        }
        let mut river = river;
        if wild > 0.0 {
            // The rock of a massif stands out of whatever lies around it.
            height = self.mould(&lie, p, height - crag, road, from_heart) + crag;
            // Level lands have no ledges.
            bare *= 1.0 - smoothstep(0.1, 0.6, lie.white.max(lie.pillars));
            // Flats and wide waters have no river of their own.
            river = lerp(river, river.max(40.0), lie.salt.max(lie.oasis));
        }
        if clouds > 0.55 {
            // Land stands in the clouds like pieces of a broken plateau, with roads between them.
            let n = fbm(x * 0.0125 + 7.0, z * 0.0125, self.seed + 60);
            let edge = smoothstep(0.505, 0.53, n).max(smoothstep(5.2, 3.4, road)).max(smoothstep(33.0, 30.0, from_heart));
            // The sea opens well inside, so that no white strip runs along the border.
            let gap = (1.0 - edge) * smoothstep(0.72, 0.9, clouds) * (1.0 - lie.white);
            height = lerp(height, DEEP, gap);
            let brink = smoothstep(0.555, 0.53, n) * smoothstep(3.0, 4.0, road) * smoothstep(28.0, 31.0, from_heart);
            bare = bare.max(brink * smoothstep(0.75, 0.9, clouds) * (1.0 - lie.white)).max(gap);
        }
        if clouds > 0.55 {
            // Stone terraces, low enough to walk up.
            height = lerp(height, (height / TERRACE).round() * TERRACE, smoothstep(0.55, 0.65, clouds) * smoothstep(DEEP, 0.0, height));
            if heart.biome == Biome::CloudSea && from_heart < VOID_TO && clouds > 0.7 {
                // How far inside the open side, in metres: less than nothing outside of it.
                let off = (p - heart.at).angle_to(self.void_way(heart.id)).abs();
                let ragged = (value(x * 0.11, z * 0.11, self.seed + 61) - 0.5) * 5.0;
                let inside = (from_heart * (VOID_HALF - off)).min(from_heart - VOID_FROM).min(road - 5.5).min(VOID_TO - from_heart) + ragged;
                if inside > 0.0 {
                    (height, bare) = (DEEP, 1.0);
                } else if inside > -2.0 {
                    bare = bare.max(0.6);
                }
            }
        }
        // The First Tree has ground of its own.
        let (mut clouds, mut canyon, mut hollow) = (clouds, canyon, hollow);
        let own = around.last.map_or(0.0, |last| last.hallowed(p));
        if own > 0.0 {
            height = lerp(height, around.last.map_or(height, |last| self.level_of(last) + last.lie(p, bumps * 0.1)), own);
            clouds *= smoothstep(0.6, 0.0, own);
            canyon *= smoothstep(0.6, 0.0, own);
            hollow *= smoothstep(0.6, 0.0, own);
            // Nothing grows of itself in the garden of the First Tree.
            bare = if around.last.is_some_and(|last| last.in_bowl(p)) { 1.0 } else { bare * (1.0 - own) };
            river = lerp(river, 1000.0, smoothstep(0.0, 0.3, own));
            pool &= own < 0.1;
        }
        Shape { height, river, road, clouds, bare, canyon, pool, hollow, crag: crag * (1.0 - own) }
    }

    /// How high the ground of the First Tree stands.
    fn level_of(&self, last: Last) -> f32 {
        (self.swell(last.tree) + 6.0).max(LEAST_HIGH)
    }

    /// Points along the roads from the first heart-tree to another, one every `step` metres or so:
    /// east or west first, then north or south.
    pub fn way_to(&self, id: RegionId, step: f32) -> Vec<Vec2> {
        let mut points = Vec::new();
        let mut at = HOME;
        while at != id {
            let way = if at.x != id.x { ivec2((id.x - at.x).signum(), 0) } else { ivec2(0, (id.y - at.y).signum()) };
            let (road, back) = if way.min_element() < 0 { (self.road(at + way, -way), true) } else { (self.road(at, way), false) };
            let count = (road.from.distance(road.to) / step).ceil() as i32;
            points.extend((0..=count).map(|i| {
                let s = i as f32 / count as f32;
                road.at(if back { 1.0 - s } else { s })
            }));
            at += way;
        }
        points
    }

    /// The slow swell of the land. Roads follow it, and so are never steep.
    pub(crate) fn swell(&self, p: Vec2) -> f32 {
        11.0 + (value(p.x * 0.0062, p.y * 0.0062 + 31.0, self.seed + 70) - 0.5) * 24.0 + (value(p.x * 0.017, p.y * 0.017, self.seed + 71) - 0.5) * 6.0
    }

    /// Ground of the red canyon: gorges that wind between mesas, whether this is the face of a
    /// cliff, and whether a pool lies here. Some stretches of each cliff are stairs one can climb.
    fn canyon_ground(&self, p: Vec2, road: f32, from_heart: f32, heart: Vec2) -> (f32, f32, bool) {
        let base = self.swell(p);
        // Gorges follow the lines where this noise is at its middle, so they never end.
        let from_gorge = (fbm(p.x * 0.0085 + 20.0, p.y * 0.0085, self.seed + 75) - 0.5).abs();
        let stairs = smoothstep(0.44, 0.6, value(p.x * 0.017, p.y * 0.017 + 3.0, self.seed + 76));
        let wide = lerp(SHEER, STAIRS, stairs);
        let (mut rise, mut steep) = (0.0, 0.0f32);
        for (at, high) in TIERS {
            rise += smoothstep(at, at + wide, from_gorge) * high;
            if (at - 0.003..at + wide + 0.003).contains(&from_gorge) {
                steep = 1.0;
            }
        }
        // Roads run along the floor of their own gorge.
        let open = smoothstep(3.0, 13.0, road);
        let calm = smoothstep(19.0, 46.0, from_heart);
        let land = lerp(base + 0.8, base + rise, open);
        let glade = self.swell(heart) + 1.5;
        let water = rise < 0.1 && road > 6.0 && calm == 1.0 && value(p.x * 0.05, p.y * 0.05, self.seed + 77) > 0.73;
        (lerp(glade, land, calm).max(-0.6), steep * open * calm, water)
    }

    /// Ground of the wild, and whether it is a bare ledge.
    fn wild_ground(&self, p: Vec2, rough: f32, road: f32, from_heart: f32, heart: Vec2, clouds: f32) -> (f32, f32) {
        let swell = |p: Vec2| self.swell(p);
        let base = swell(p) + smoothstep(0.02, 0.8, clouds) * 24.0;
        let cliffs = fbm(p.x * 0.0105 + 60.0, p.y * 0.0105, self.seed + 72);
        let mut land = base + rough + smoothstep(0.55, 0.585, cliffs) * 7.5 + smoothstep(0.66, 0.69, cliffs) * 6.0;
        let ledge = |a: f32, b: f32| smoothstep(a - 0.004, a + 0.004, cliffs) * smoothstep(b + 0.012, b, cliffs);
        let mut bare = ledge(0.55, 0.585).max(ledge(0.66, 0.69));
        let open = smoothstep(2.0, 11.0, road);
        land = lerp(base + 1.2 + rough * 0.12, land, open);
        bare *= open;
        // A calm glade around the heart-tree.
        let calm = smoothstep(17.0, 42.0, from_heart);
        let glade = swell(heart) + smoothstep(0.02, 0.8, clouds) * 24.0 + 1.5 + rough * 0.07;
        (lerp(glade, land, calm).max(-0.6), bare * calm)
    }

    /// Smooth ground height in metres.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.shape(x, z).height
    }

    /// Top of the ground voxel under a point, which is what the player stands on.
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        let centre = |v: f32| ((v / VOXEL).floor() + 0.5) * VOXEL;
        self.quantised(centre(x), centre(z), VOXEL)
    }

    pub fn quantised(&self, x: f32, z: f32, step: f32) -> f32 {
        (self.height(x, z) / step).round() * step
    }

    /// Height, rounded to `rise`, material of the ground at a point, and what its walls are made of.
    pub fn column(&self, x: f32, z: f32, rise: f32) -> (f32, Mat, Wall) {
        let shape = self.shape(x, z);
        let grain = self.grain(vec2(x, z));
        let wall = match () {
            _ if shape.canyon > grain => Wall::Strata,
            _ if self.around(vec2(x, z)).last.is_some_and(|last| last.in_bowl(vec2(x, z))) => Wall::Stone,
            _ if shape.crag > FOOT_OF_CRAG => Wall::Crag,
            _ if shape.clouds > 0.3 + grain * 0.5 => Wall::Stone,
            _ => Wall::Earth,
        };
        ((shape.height / rise).round() * rise, self.material(x, z, &shape), wall)
    }

    fn material(&self, x: f32, z: f32, shape: &Shape) -> Mat {
        let around = self.around(vec2(x, z));
        if let Some(mat) = around.last.and_then(|last| last.paved(vec2(x, z))) {
            return mat;
        }
        let ragged = value(x * 1.4, z * 1.4, self.seed + 20) * 1.3 - 0.65;
        let hand_laid = vec2(x, z).distance(CENTRE) < HAND_LAID.0;
        if shape.river < if hand_laid { 2.3 } else { 4.6 } + ragged && shape.clouds < 0.3 {
            return Mat::Path;
        }
        let on_path = hand_laid && (x - self.path_x(z)).abs() + ragged < 1.25 && (-60.0..12.0).contains(&z);
        let avenue = around.last.is_some_and(|last| last.avenue(vec2(x, z), ragged * 0.6));
        if on_path || avenue || shape.road + ragged < 1.5 {
            Mat::Path
        } else if value(x * 0.055, z * 0.055, self.seed + 33) * 0.75 + value(x * 0.45, z * 0.45, self.seed + 34) * 0.25 < shape.canyon * (1.0 - shape.canyon) * DRY_BELT {
            // Between the forest and the canyon the ground dries out: ochre earth shows through.
            Mat::Path
        } else if self.character_at(vec2(x, z)) == Character::SaltFlats && shape.canyon > 0.3 {
            self.salt_crust(vec2(x, z))
        } else if shape.canyon > self.grain(vec2(x, z)) {
            let patch = fbm(x * 0.07, z * 0.07, self.seed + 30);
            match () {
                _ if shape.pool => Mat::Water,
                _ if shape.bare > 0.35 => stratum(shape.height, vec2(x, z)).1,
                _ if patch > 0.57 => Mat::MossDark,
                _ => Mat::Moss,
            }
        } else if shape.hollow > self.grain(vec2(x, z)) {
            self.damp_ground(x, z, shape)
        } else if self.character_at(vec2(x, z)) == Character::Ruins && shape.road < 9.0 + ragged * 6.0 && value(x * 0.09, z * 0.09, self.seed + 32) > 0.45 {
            paving(x, z)
        } else if shape.bare > 0.35 + ragged * 0.3 {
            if hash((x * 1.3) as i32, 3, (z * 1.3) as i32) > 0.6 { Mat::RockDark } else { Mat::Rock }
        } else if shape.clouds > self.grain(vec2(x, z)) && fbm(x * 0.075, z * 0.075, self.seed + 31) + ragged * 0.04 > 0.6 {
            // Flat slabs of stone that come out of the moss.
            if hash((x * 0.9).floor() as i32, 5, (z * 0.9).floor() as i32) > 0.75 { Mat::RockDark } else { Mat::Rock }
        } else if fbm(x * 0.12, z * 0.12, self.seed + 30) > 0.52 {
            Mat::MossDark
        } else {
            Mat::Moss
        }
    }
}

/// Moss, black mud and pale stone under the great mushrooms, with still water in the bowls.
impl Terrain {
    fn damp_ground(&self, x: f32, z: f32, shape: &Shape) -> Mat {
        let patch = fbm(x * 0.09, z * 0.09, self.seed + 35);
        let banded = self.character_at(vec2(x, z)) == Character::Coral && ((shape.height + patch * 1.6) / 1.0).floor() as i32 % 2 == 0;
        match () {
            _ if shape.pool => Mat::Water,
            _ if shape.bare > 0.35 => Mat::Earth,
            _ if banded && patch > 0.46 => Mat::Rock,
            _ if patch > 0.55 => Mat::MossDark,
            _ => Mat::Moss,
        }
    }
}

/// What is left of a paved street: square flags with moss in the joints.
fn paving(x: f32, z: f32) -> Mat {
    let (u, v) = (x / 1.5, z / 1.5);
    let flag = hash(u.floor() as i32, 7, v.floor() as i32);
    if u.rem_euclid(1.0) < 0.17 || v.rem_euclid(1.0) < 0.17 || flag > 0.88 { Mat::MossDark } else if flag > 0.6 { Mat::RockDark } else { Mat::Rock }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    const LAND: Terrain = Terrain { seed: 7 };

    /// Wherever the roads lead can be walked to, without a jump, and most of the land besides.
    #[test]
    fn every_neighbour_can_be_walked_to() {
        // One step of 1 m, checked at every ground voxel on the way.
        let walks = |a: IVec2, b: IVec2| {
            let (a, b) = (a.as_vec2() + 0.5, b.as_vec2() + 0.5);
            let mut feet = LAND.surface(a.x, a.y);
            (1..=8).all(|i| {
                let p = a.lerp(b, i as f32 / 8.0);
                let next = LAND.surface(p.x, p.y);
                let fits = next - feet <= 0.55 && next > CLOUD_LEVEL.min(WATER_LEVEL) - 1.0;
                feet = next;
                fits
            })
        };
        let reach = 560;
        let (mut seen, mut next) = (HashSet::from([IVec2::ZERO]), VecDeque::from([IVec2::ZERO]));
        while let Some(at) = next.pop_front() {
            for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let to = at + way;
                if to.abs().max_element() < reach && !seen.contains(&to) && walks(at, to) {
                    seen.insert(to);
                    next.push_back(to);
                }
            }
        }
        for id in [ivec2(0, -1), ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1)] {
            let heart = LAND.heart(id);
            assert!(seen.contains(&heart.floor().as_ivec2()), "{:?} region {id} at {heart} is out of reach", LAND.biome(id));
        }
        let share = seen.len() as f32 / (4 * reach * reach) as f32;
        assert!(share > 0.7, "only {share} of the land can be walked to");
    }

    /// Where one gets to on foot from a point, at most `reach` metres away.
    fn walk_from(land: Terrain, from: Vec2, reach: i32) -> HashSet<IVec2> {
        let start = from.floor().as_ivec2();
        let walks = |a: IVec2, b: IVec2| {
            let (a, b) = (a.as_vec2() + 0.5, b.as_vec2() + 0.5);
            let mut feet = land.surface(a.x, a.y);
            (1..=8).all(|i| {
                let p = a.lerp(b, i as f32 / 8.0);
                let next = land.surface(p.x, p.y);
                let fits = next - feet <= 0.55 && next > WATER_LEVEL - 1.0;
                feet = next;
                fits
            })
        };
        let (mut seen, mut next) = (HashSet::from([start]), VecDeque::from([start]));
        while let Some(at) = next.pop_front() {
            for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let to = at + way;
                if (to - start).abs().max_element() < reach && !seen.contains(&to) && walks(at, to) {
                    seen.insert(to);
                    next.push_back(to);
                }
            }
        }
        seen
    }

    #[test]
    fn a_canyon_is_near_every_start() {
        for seed in 0..200 {
            let land = Terrain { seed };
            let id = land.first_canyon();
            assert!(land.far(id) <= 2 && land.biome(id) == Biome::RedCanyon, "seed {seed}");
            assert_eq!(land.biome(ivec2(0, -1)), Biome::CloudSea, "seed {seed}");
            let heart = land.heart(id);
            assert!(land.shape(heart.x, heart.y).canyon > 0.95, "seed {seed}: the canyon is not there");
        }
    }

    /// Gorges, mesas and terraces, and all that is worth having there can be walked to.
    #[test]
    fn the_canyon_can_be_walked() {
        for seed in [3, 7] {
            let land = Terrain { seed };
            let id = land.first_canyon();
            let site = crate::Site::new(land, id);
            let seen = walk_from(land, land.heart(id), 240);
            let reached = |at: glam::Vec3| [IVec2::ZERO, IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y, IVec2::ONE, IVec2::NEG_ONE].iter().any(|way| seen.contains(&(vec2(at.x, at.z).floor().as_ivec2() + *way)));
            for at in site.chests.iter().map(|(at, _)| *at).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]) {
                assert!(reached(at), "seed {seed}: {at} is out of reach");
            }
            let share = seen.len() as f32 / (4.0 * 240.0 * 240.0);
            assert!(share > 0.6, "seed {seed}: only {share} of the canyon can be walked to");
        }
    }

    /// Bowls and terraces under the great mushrooms, and all that is worth having there can be
    /// walked to.
    #[test]
    fn the_hollow_can_be_walked() {
        for seed in [3, 7] {
            let land = Terrain { seed };
            let id = land.first_hollow();
            let site = crate::Site::new(land, id);
            let seen = walk_from(land, land.heart(id), 240);
            let reached = |at: glam::Vec3| [IVec2::ZERO, IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y, IVec2::ONE, IVec2::NEG_ONE].iter().any(|way| seen.contains(&(vec2(at.x, at.z).floor().as_ivec2() + *way)));
            for at in site.chests.iter().map(|(at, _)| *at).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]) {
                assert!(reached(at), "seed {seed}: {at} is out of reach");
            }
            let share = seen.len() as f32 / (4.0 * 240.0 * 240.0);
            assert!(share > 0.6, "seed {seed}: only {share} of the hollow can be walked to");
        }
    }

    /// Roads go through passes and valleys: never a jump, and never steep for long.
    #[test]
    fn roads_stay_gentle() {
        for seed in [3, 7, 48213, 90001] {
            let land = Terrain { seed };
            let (mut climbed, mut walked, mut steps) = (0.0, 0.0, Vec::new());
            for id in [ivec2(0, 0), ivec2(1, 0), ivec2(-1, 1), ivec2(1, -1), ivec2(2, 2)] {
                for pair in land.along_roads(id, VOXEL).windows(2) {
                    let [a, b] = [pair[0].0, pair[1].0];
                    // Not from the end of one road to the start of the next, nor above the clouds.
                    let (from, to) = (land.shape(a.x, a.y), land.shape(b.x, b.y));
                    if a.distance(b) > 1.0 || from.clouds > 0.3 || a.distance(CENTRE) < 200.0 {
                        continue;
                    }
                    let rise = (land.surface(b.x, b.y) - land.surface(a.x, a.y)).abs();
                    climbed += (to.height - from.height).abs();
                    walked += a.distance(b);
                    // Banks of rivers can ask for a hop, as they did before: the massifs never do.
                    if rise > 0.55 && to.crag > 0.5 {
                        steps.push((id, a, rise));
                    }
                }
            }
            assert!(climbed / walked < 0.2, "seed {seed}: roads climb {}", climbed / walked);
            assert!(steps.is_empty(), "seed {seed}: {} jumps, such as {:?}", steps.len(), &steps[..steps.len().min(4)]);
        }
    }

    #[test]
    fn rivers_do_not_cross_glades() {
        for id in [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(2, 1), ivec2(-2, -1)] {
            let heart = LAND.heart(id);
            for i in 0..24 {
                let p = heart + Vec2::from_angle(i as f32 / 24.0 * TAU) * 16.0;
                assert!(LAND.surface(p.x, p.y) > WATER_LEVEL, "{id} is wet at {p}");
            }
        }
    }
}
