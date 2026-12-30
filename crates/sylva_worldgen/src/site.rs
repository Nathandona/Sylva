//! What stands around a heart-tree: chests, enemies, a root for weapons. The first site was laid
//! by hand, the others follow the seed.

use crate::drafts::Draft;
use crate::finds::{Find, FindKind};
use crate::first_steps::{self, Lesson, Step};
use crate::places::Great;
use crate::flora::GATE;
use crate::isles::Isle;
use crate::landmark::CLEAR;
use crate::noise::{Rng, fbm, hash};
use crate::props::{BRIDGE_HALF_LENGTH, BRIDGE_HALF_WIDTH, bridge_deck};
use crate::terrain::{Biome, CENTRE, CLOUD_LEVEL, HOME, RegionId, Terrain, WATER_LEVEL};
use crate::woods::{Kind, Placement, RANGE, Solid, TILE};
use glam::{IVec2, Vec2, Vec3, Vec3Swizzles, vec2, vec3};

/// Enemies pass for things of the forest until someone comes close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Dweller {
    /// A dead stump. Hunts, and strikes with its claws.
    Hollow,
    /// Spits thorns, and runs from who comes near.
    Thistle,
    /// Rolls over whoever wakes it.
    Boulder,
    /// The oldest stump. Guards the heart-tree.
    Elder,
    /// A rare hollow, larger and burning inside. Pounces from afar.
    Stalker,
    /// Of the clouds: folded paper that hangs in the wind, then darts beak first.
    Crane,
    /// A ram of cloud. Whoever it hits had better not stand near the edge.
    Ram,
    /// A bronze bell that floats, and rings gusts of wind.
    Bell,
    /// Stone, as old as the peaks. Guards the heart-trees above the clouds.
    Lion,
    /// Of the red canyon: roots and stone, with pincers and a sting that comes late.
    Scorpion,
    /// A lizard of slate that goes under the ground and comes out under its prey.
    Lizard,
    /// A brazier carried by a whirl of dust: it throws coals, and scours who comes close.
    Whirl,
    /// The great mantis of petrified wood. Guards the heart-trees of the canyon.
    Mantis,
    /// The keeper of the First Tree, at the end of the game.
    Gardener,
    /// Comes out only at night, on long legs, with a lantern under it.
    Strider,
    /// Of the mushroom hollow: a fungus that swells and bursts in spores, and throws pods of them.
    Puffball,
    /// A walking cap, shut like a shield until it strikes.
    Shellcap,
    /// Drifting lights that are no lantern: whoever comes to look is struck.
    Glimmer,
    /// The moth queen. Guards the heart-trees of the hollow, and puts its light out when wounded.
    Moth,
}

/// A heart-tree and what belongs to it.
pub struct Site {
    pub id: RegionId,
    pub biome: Biome,
    pub terrain: Terrain,
    /// What was planted by hand. The rest grows in `woods.rs`.
    pub placements: Vec<Placement>,
    pub solids: Vec<Solid>,
    /// Where heroes arrive when they travel here, and wake again once they have reached the tree.
    pub spawn: Vec3,
    /// Where a new hero begins. Only the first region has a start of its own.
    pub start: Vec3,
    /// What is met on the way from there to the tree, in order. Only in the first region.
    pub steps: Vec<Step>,
    pub bridge: Option<Vec3>,
    pub heart_tree: Vec3,
    /// A root of the heart-tree that keeps the weapon one does not carry.
    pub rest: Vec3,
    /// Chests, and where they face.
    pub chests: Vec<(Vec3, f32)>,
    /// The one that is worth a climb: on the highest island above the clouds, or on the crown of the
    /// massif of this region.
    pub high: Option<(Vec3, f32)>,
    /// The chest beside the landmark of this region.
    pub sight: Option<(Vec3, f32)>,
    /// Where the one who is wanted lives, away from the roads (who it is, `Terrain::wanted`).
    pub wanted: Option<Vec3>,
    /// Islands to stand on, above the clouds.
    pub isles: Vec<Isle>,
    /// The columns of rising air of this region.
    pub drafts: Vec<Draft>,
    /// Where enemies live.
    pub lairs: Vec<(Dweller, Vec3)>,
    /// Those of `lairs` that live together, camps aside (those are in `finds`).
    pub bands: Vec<std::ops::Range<usize>>,
    /// Places worth a detour.
    pub finds: Vec<Find>,
    /// The old tower of this region, if it has one (`detours.rs`).
    pub tower: Option<crate::tower::Tower>,
    /// The prints that lead to a beast, if this region has them (`tracks.rs`).
    pub tracks: Option<crate::tracks::Tracks>,
    /// Where ice breaks out of the ground, and how large, if this place is planted with frost.
    pub crystals: Vec<(Vec3, f32)>,
    /// Where great lotuses open if it is planted with bloom.
    pub lotuses: Vec<Vec3>,
    /// Where brambles, fire pods or columns of wind come out if it is planted with something else.
    pub sprouts: Vec<Vec3>,
    pub frozen: bool,
    /// Roots that close the way in to the First Tree, until the seal is broken.
    pub gate: Vec<Solid>,
    pub open: bool,
    /// The fort or other great place of this region (`places.rs`).
    pub great: Option<std::sync::Arc<Great>>,
}

/// The place among the chests of a region of the one that waits high up: apart from the others, so
/// that the chests an older game opened keep their places.
pub const HIGH_CHEST: usize = 100;
/// And the one beside the landmark.
pub const SIGHT_CHEST: usize = 101;
/// Metres the lair of the wanted keeps from a road.
const WANTED_OFF_ROAD: f32 = 30.0;
/// Half of the first glade's grass: the wild takes over outside of it.
pub(crate) const LAWN: (Vec2, Vec2) = (vec2(-28.0, -58.0), vec2(28.0, 14.0));
/// Trees were set by hand up to here from its middle.
pub(crate) const GROVE: f32 = 105.0;

impl Dweller {
    pub fn guards(self) -> bool {
        matches!(self, Dweller::Elder | Dweller::Lion | Dweller::Mantis | Dweller::Moth | Dweller::Gardener)
    }

    /// Rare, dangerous, and worth it.
    pub fn hunts_alone(self) -> bool {
        self == Dweller::Stalker
    }
}

impl Biome {
    /// Who lives there, who hunts alone, and who guards the heart-tree.
    pub fn folk(self) -> &'static [Dweller] {
        match self {
            Biome::OldForest => &[Dweller::Hollow, Dweller::Hollow, Dweller::Thistle, Dweller::Boulder],
            Biome::CloudSea => &[Dweller::Crane, Dweller::Crane, Dweller::Bell, Dweller::Ram],
            Biome::RedCanyon => &[Dweller::Scorpion, Dweller::Scorpion, Dweller::Lizard, Dweller::Whirl],
            Biome::Hollow => &[Dweller::Puffball, Dweller::Shellcap, Dweller::Shellcap, Dweller::Glimmer],
        }
    }

    pub fn hunter(self) -> Dweller {
        Dweller::Stalker
    }

    pub fn guardian(self) -> Dweller {
        match self {
            Biome::OldForest => Dweller::Elder,
            Biome::CloudSea => Dweller::Lion,
            Biome::RedCanyon => Dweller::Mantis,
            Biome::Hollow => Dweller::Moth,
        }
    }
}

/// Where one gets to on foot from a heart-tree: nothing worth having waits on a rock in the clouds.
pub(crate) struct Walked {
    corner: Vec2,
    cells: Vec<bool>,
}

impl Walked {
    const CELL: f32 = 3.0;
    const SIDE: i32 = 142;

    pub(crate) fn from(terrain: &Terrain, heart: Vec2) -> Self {
        let mut walked = Self { corner: heart - Self::SIDE as f32 / 2.0 * Self::CELL, cells: vec![false; (Self::SIDE * Self::SIDE) as usize] };
        // The gate of the heart-tree is always open ground.
        let start = IVec2::splat(Self::SIDE / 2);
        walked.cells[Self::index(start)] = true;
        let mut next = vec![(start, terrain.surface(heart.x, heart.y))];
        while let Some((at, height)) = next.pop() {
            for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let to = at + way;
                if to.min_element() < 0 || to.max_element() >= Self::SIDE || walked.cells[Self::index(to)] {
                    continue;
                }
                let from = walked.corner + (at.as_vec2() + 0.5) * Self::CELL;
                let mut feet = height;
                let fits = (1..=4).all(|i| {
                    let p = from + way.as_vec2() * Self::CELL * i as f32 / 4.0;
                    let ground = terrain.surface(p.x, p.y);
                    let fits = (ground - feet).abs() <= 1.1 && ground > WATER_LEVEL - 1.0;
                    feet = ground;
                    fits
                });
                if fits {
                    walked.cells[Self::index(to)] = true;
                    next.push((to, feet));
                }
            }
        }
        walked
    }

    fn index(at: IVec2) -> usize {
        (at.y * Self::SIDE + at.x) as usize
    }

    pub(crate) fn reaches(&self, p: Vec2) -> bool {
        let at = ((p - self.corner) / Self::CELL).floor().as_ivec2();
        at.min_element() >= 0 && at.max_element() < Self::SIDE && self.cells[Self::index(at)]
    }
}

/// Whatever is solid in the woods around a point.
fn trees_around(terrain: &Terrain, heart: Vec2, reach: f32) -> Vec<Solid> {
    let tiles = ((reach + 20.0) / TILE) as i32;
    let middle = (heart / TILE).floor().as_ivec2();
    (-tiles..=tiles).flat_map(|z| (-tiles..=tiles).map(move |x| middle + glam::ivec2(x, z)))
        .filter(|tile| ((tile.as_vec2() + 0.5) * TILE).distance(heart) < reach)
        .flat_map(|tile| terrain.trees(tile))
        .flat_map(|tree| [tree.solid(), tree.other_solid(), tree.third_solid()])
        .flatten()
        .collect()
}

fn peaks_around(terrain: &Terrain, heart: Vec2) -> Vec<Solid> {
    let around = (heart / RANGE).floor().as_ivec2();
    (-2..=2).flat_map(|z| (-2..=2).map(move |x| around + glam::ivec2(x, z))).filter_map(|cell| terrain.peak(cell)).flat_map(|peak| [peak.solid(), peak.other_solid(), peak.third_solid()]).flatten().collect()
}

/// Dry, neither in a cliff nor in a peak, and out of the river.
fn open_ground(terrain: &Terrain, peaks: &[Solid], p: Vec2) -> bool {
    if peaks.iter().any(|peak| peak.touches(p, 4.0)) || terrain.near_landmark(p, CLEAR - 3.0) {
        return false;
    }
    let shape = terrain.shape(p.x, p.y);
    // Nothing is set down with its feet in a pool of the canyon.
    if shape.canyon > 0.5 && [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].into_iter().any(|side| terrain.shape(p.x + side.x * 5.0, p.y + side.y * 5.0).pool) {
        return false;
    }
    // Nor right against a cliff of a massif.
    let against = || [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().any(|way| (terrain.height(p.x + way.x * 2.0, p.y + way.y * 2.0) - shape.height).abs() > 2.0);
    if shape.crag > 0.5 && against() {
        return false;
    }
    shape.bare < 0.15 && shape.river > 7.0 && shape.height > if shape.clouds > 0.5 { CLOUD_LEVEL + 1.0 } else { WATER_LEVEL + 0.3 }
}

impl Site {
    pub fn new(terrain: Terrain, id: RegionId) -> Self {
        if id == HOME {
            return Self::home(terrain);
        }
        let mut site = if id == terrain.first_tree() { Self::first(Self::empty(terrain, id)) } else { Self::wild(terrain, id) };
        site.start = site.spawn;
        site
    }

    fn empty(terrain: Terrain, id: RegionId) -> Self {
        let heart = terrain.heart(id);
        let mut site = Self {
            id,
            biome: terrain.biome(id),
            terrain,
            placements: Vec::new(),
            solids: Vec::new(),
            spawn: Vec3::ZERO,
            start: Vec3::ZERO,
            steps: Vec::new(),
            bridge: None,
            heart_tree: vec3(heart.x, terrain.surface(heart.x, heart.y), heart.y),
            rest: Vec3::ZERO,
            chests: Vec::new(),
            high: None,
            sight: None,
            wanted: None,
            isles: terrain.isles(id),
            drafts: terrain.drafts(id),
            lairs: Vec::new(),
            bands: Vec::new(),
            finds: Vec::new(),
            tower: None,
            tracks: None,
            crystals: Vec::new(),
            lotuses: Vec::new(),
            sprouts: Vec::new(),
            frozen: false,
            gate: Vec::new(),
            open: false,
            great: None,
        };
        for side in [-1.0, 1.0] {
            site.solids.push(Solid::round(heart + Vec2::X * side * (GATE.0 + 1.1), 1.45));
        }
        site
    }

    /// The same everywhere: a glade with its guardian, chests far from the roads with a stalker
    /// close by, and packs, most of them near the roads.
    fn wild(terrain: Terrain, id: RegionId) -> Self {
        let mut site = Self::empty(terrain, id);
        let heart = vec2(site.heart_tree.x, site.heart_tree.z);
        let mut rng = Rng::new((hash(id.x, terrain.seed + 600, id.y) * 16_000_000.0) as u32 + 1);
        let trees = trees_around(&terrain, heart, 300.0);
        site.solids.extend(trees.iter().copied());
        let peaks = peaks_around(&terrain, heart);
        let walked = Walked::from(&terrain, heart);
        let good = |p: Vec2| walked.reaches(p) && open_ground(&terrain, &peaks, p);
        site.rest = site.free_spot(heart + vec2(-4.4, 7.0), 0.8);
        site.spawn = site.free_spot(heart + vec2(0.4, 11.0), 0.6);
        let guards = site.free_spot(heart + vec2(1.5, -8.0), 1.6);
        site.lairs.push((site.biome.guardian(), guards));
        for i in 0..3 {
            for _ in 0..40 {
                let p = heart + Vec2::from_angle(rng.angle()) * rng.range(45.0, 165.0);
                let road = terrain.shape(p.x, p.y).road;
                if !good(p) || road < 14.0 || site.chests.iter().any(|(at, _)| vec2(at.x, at.z).distance(p) < 60.0) || terrain.region(p) != id {
                    continue;
                }
                let at = site.free_spot(p, 1.0);
                let around = site.firm_spot(p + Vec2::from_angle(rng.angle()) * 4.5, 1.0, at);
                site.chests.push((at, rng.angle()));
                // The third one is only hidden.
                if i < 2 {
                    site.lairs.push((site.biome.hunter(), around));
                }
                break;
            }
        }
        site.packs(&mut rng, &good, 50.0, 200.0, 11);
        for i in 0..11 {
            let p = heart + Vec2::from_angle(i as f32 * 2.4 + 0.5) * if i < 6 { rng.range(6.5, 9.5) } else { rng.range(14.0, 27.0) };
            let size = if i < 6 { rng.range(0.9, 1.6) } else { rng.range(0.8, 1.1) };
            // Never on the way through the gate.
            if (p.x - heart.x).abs() > 3.0 && good(p) {
                let at = site.free_spot(p, 0.6 * size);
                site.crystals.push((at, size));
            }
        }
        for i in 0..9 {
            let p = heart + Vec2::from_angle(i as f32 * 2.4 + 1.6) * rng.range(8.0, 34.0);
            if good(p) {
                let at = site.free_spot(p, 1.0);
                site.lotuses.push(at);
            }
        }
        // After all the rest, so that what was there before places were added has not moved.
        let own = site.lay_finds(&mut Rng::new((hash(id.x, terrain.seed + 601, id.y) * 16_000_000.0) as u32 + 1), &trees, &good, 52.0, 210.0);
        site.lay_sprouts(&trees, &good);
        // Trees are in the woods already: only what was added here is this site's own.
        site.solids.truncate(2);
        site.solids.push(Solid::round(vec2(site.rest.x, site.rest.z), 0.35));
        let chests: Vec<_> = site.chests.iter().map(|(at, _)| Solid::round(vec2(at.x, at.z), 0.5)).collect();
        site.solids.extend(chests);
        site.solids.extend(own);
        site.lay_sight(&|p| walked.reaches(p) && terrain.surface(p.x, p.y) > WATER_LEVEL - 0.3);
        site.lay_high();
        site.lay_wanted(&good);
        // After all the rest, so that nothing the region had has moved or changed its place. The
        // great place first: a caravan or a tower keeps clear of it.
        site.lay_great(&walked);
        site.lay_detour(&good, &trees);
        // Those with neither have tracks to follow.
        site.lay_tracks(&|p| walked.reaches(p), &good, &trees, &peaks);
        site.lay_shrine(&good, &walked, &trees);
        site
    }

    /// The landmark stops whoever walks into it, and keeps a chest on the side of the heart-tree.
    fn lay_sight(&mut self, good: &dyn Fn(Vec2) -> bool) {
        let Some(sight) = self.terrain.landmark(self.id) else { return };
        self.solids.extend(sight.solids());
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        let middle = sight.at.xz();
        let back = (heart - middle).to_angle();
        let free = |p: Vec2| sight.solids().all(|solid| solid.at.distance(p) > solid.radius + 1.0);
        let spot = [6.0, 8.0, 10.0, 12.0].into_iter().flat_map(|away| (0..16).map(move |i| middle + Vec2::from_angle(back + (i + 1) as f32 / 2.0 * if i % 2 == 0 { -0.4 } else { 0.4 }) * away)).find(|p| free(*p) && good(*p));
        self.sight = spot.map(|at| {
            self.solids.push(Solid::round(at, 0.5));
            // It looks at whoever comes from the heart-tree.
            let out = at - middle;
            (vec3(at.x, self.terrain.surface(at.x, at.y), at.y), (-out.x).atan2(-out.y))
        });
    }

    /// The chest that asks for a climb or a glide.
    fn lay_high(&mut self) {
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        let highest = self.isles.iter().find(|isle| isle.chain == (0, 0) && isle.span.is_none());
        let spot = match highest {
            Some(isle) => {
                let at = isle.at * 2.0 - isle.pine.unwrap_or(isle.at - Vec2::X * isle.radius * 0.45);
                Some(vec3(at.x, isle.top, at.y))
            }
            None => self.terrain.massif(self.id).and_then(|massif| self.terrain.summit(&massif)).map(|at| {
                // What stands on an island has no other ground under it: only this one is solid.
                self.solids.push(Solid::round(at, 0.5));
                vec3(at.x, self.terrain.surface(at.x, at.y), at.y)
            }),
        };
        self.high = spot.map(|at| {
            let back = vec2(at.x, at.z) - heart;
            (at, back.x.atan2(back.y))
        });
    }

    /// A lair of its own, far from the roads and from all else. It is laid last and draws from
    /// dice of its own, so that nothing else has moved. Less is asked where a land is crowded.
    fn lay_wanted(&mut self, good: &dyn Fn(Vec2) -> bool) {
        let (terrain, id) = (self.terrain, self.id);
        if terrain.wanted(id).is_none() {
            return;
        }
        let heart = vec2(self.heart_tree.x, self.heart_tree.z);
        let mut rng = Rng::new((hash(id.x, terrain.seed + 602, id.y) * 16_000_000.0) as u32 + 1);
        let others: Vec<Vec2> = self.chests.iter().map(|(at, _)| at.xz()).chain(self.finds.iter().map(|find| find.at.xz())).chain(self.lairs.iter().map(|(_, at)| at.xz())).chain(self.sight.iter().map(|(at, _)| at.xz())).collect();
        for (road, apart) in [(WANTED_OFF_ROAD, 24.0), (18.0, 12.0), (8.0, 4.0), (0.0, 0.0)] {
            for _ in 0..300 {
                let p = heart + Vec2::from_angle(rng.angle()) * rng.range(70.0, 190.0);
                if good(p) && terrain.region(p) == id && terrain.shape(p.x, p.y).road >= road && others.iter().all(|other| other.distance(p) >= apart) {
                    self.wanted = Some(self.firm_spot(p, 1.2, vec3(p.x, terrain.surface(p.x, p.y), p.y)));
                    return;
                }
            }
        }
    }

    /// Enemies in small groups, most of them near the roads.
    fn packs(&mut self, rng: &mut Rng, good: &dyn Fn(Vec2) -> bool, least: f32, most: f32, count: usize) {
        let (terrain, id, heart) = (self.terrain, self.id, vec2(self.heart_tree.x, self.heart_tree.z));
        let mut camps: Vec<Vec2> = Vec::new();
        for (p, walked) in terrain.along_roads(id, 34.0) {
            if walked > least - 10.0 && rng.unit() < 0.45 {
                camps.push(p + Vec2::from_angle(rng.angle()) * rng.range(7.0, 13.0));
            }
        }
        for _ in 0..60 {
            camps.push(heart + Vec2::from_angle(rng.angle()) * rng.range(least, most));
        }
        let mut taken: Vec<Vec2> = Vec::new();
        for camp in camps {
            if taken.len() == count {
                break;
            }
            // Nobody lies in wait right by a place that is there already (in the first region they are).
            if self.finds.iter().any(|find| vec2(find.at.x, find.at.z).distance(camp) < 22.0) {
                continue;
            }
            if !good(camp) || camp.distance(heart) < least - 14.0 || terrain.region(camp) != id || taken.iter().any(|other| other.distance(camp) < 26.0) {
                continue;
            }
            taken.push(camp);
            let first = self.lairs.len();
            for _ in 0..2 + rng.index(2) {
                let folk = self.terrain.character_at(camp).folk();
                let who = folk[rng.index(folk.len())];
                let p = camp + Vec2::from_angle(rng.angle()) * rng.range(1.5, 4.5);
                if good(p) {
                    let at = self.firm_spot(p, 0.8, vec3(p.x, terrain.surface(p.x, p.y), p.y));
                    self.lairs.push((who, at));
                }
            }
            self.bands.push(first..self.lairs.len());
        }
    }

    fn home(terrain: Terrain) -> Self {
        let ground = |x: f32, z: f32| terrain.surface(x, z);
        let bridge_x = terrain.path_x(-15.0);
        let bridge_z = terrain.stream_z(bridge_x);
        let mut clearing = Self::empty(terrain, HOME);
        clearing.spawn = vec3(0.0, ground(0.0, 0.0), 0.0);
        clearing.bridge = Some(vec3(bridge_x, 0.45, bridge_z));
        let (tree_x, tree_z) = (clearing.heart_tree.x, clearing.heart_tree.z);
        clearing.plant(&mut Rng::new(terrain.seed as u32 + 5));
        let heart = vec2(tree_x, tree_z);
        clearing.rest = clearing.free_spot(heart + vec2(-4.4, 7.0), 0.8);
        clearing.solids.push(Solid::round(vec2(clearing.rest.x, clearing.rest.z), 0.35));
        // The way of a new hero, before anything else takes its place.
        let mut trees = trees_around(&terrain, heart, 250.0);
        trees.extend(clearing.solids.iter().copied());
        let peaks = peaks_around(&terrain, heart);
        let walked = Walked::from(&terrain, heart);
        let way = first_steps::find(&terrain, heart, &trees, &peaks, &walked);
        let spot = |p: Vec2| vec3(p.x, terrain.surface(p.x, p.y), p.y);
        clearing.start = spot(way.start);
        clearing.steps = way.steps.iter().map(|(lesson, at)| Step { lesson: *lesson, at: spot(*at) }).collect();
        let step = |lesson: Lesson| way.steps.iter().find(|step| step.0 == lesson).map(|step| step.1);
        clearing.put(&mut Rng::new(terrain.seed as u32 + 906), Kind::Boulder, way.rock, 1.5);
        clearing.solids.push(Solid::round(way.rock, 1.1));
        // The first one is on the way, then one behind each half of the glade.
        let first = step(Lesson::Chest).unwrap_or(way.start + Vec2::X * 3.0);
        for (p, yaw) in [(first, way.chest_yaw), (vec2(-17.0, -18.0), -1.9), (vec2(17.5, -36.0), 2.4)] {
            let at = clearing.free_spot(p, if p == first { 0.0 } else { 1.0 });
            clearing.solids.push(Solid::round(vec2(at.x, at.z), 0.5));
            clearing.chests.push((at, yaw));
        }
        // Packs of one or two. The elder waits beside the tree, so that one can rest before it.
        clearing.lairs = [
            (Dweller::Boulder, -10.5, -7.0),
            (Dweller::Hollow, -10.5, -24.5),
            (Dweller::Thistle, -13.0, -28.5),
            (Dweller::Boulder, 13.0, -26.0),
            (Dweller::Hollow, 16.5, -24.5),
            (Dweller::Elder, 9.5, -43.0),
        ]
        .map(|(who, x, z)| (who, clearing.free_spot(vec2(x, z), if who == Dweller::Elder { 1.3 } else { 0.8 })))
        .into();
        let good = |p: Vec2| p.distance(CENTRE) > GROVE + 4.0 && walked.reaches(p) && open_ground(&terrain, &peaks, p) && trees.iter().all(|tree| tree.at.distance(p) > tree.reach(p) + 1.2);
        let stalker = first_steps::lair_of_the_stalker(&terrain, heart, &way.line, &good);
        clearing.lairs.push((Dweller::Stalker, spot(stalker)));
        let two = step(Lesson::Pair).map(|_| way.pair);
        let alone = [(Dweller::Hollow, step(Lesson::Hollow)), (Dweller::Boulder, step(Lesson::Boulder)), (Dweller::Thistle, step(Lesson::Thistle))];
        for (who, p) in alone.into_iter().chain(two.into_iter().flatten().map(|p| (Dweller::Hollow, Some(p)))) {
            clearing.lairs.extend(p.map(|p| (who, spot(p))));
        }
        // Around the feet of the heart-tree, a few on the way to it, and one near the spawn.
        clearing.crystals = [
            (tree_x - 6.4, tree_z + 1.0, 1.5),
            (tree_x - 8.0, tree_z - 1.8, 1.1),
            (tree_x + 6.5, tree_z + 1.2, 1.35),
            (tree_x + 8.2, tree_z - 1.0, 1.6),
            (tree_x - 5.2, tree_z + 4.2, 0.8),
            (tree_x + 5.6, tree_z + 4.6, 0.9),
            (7.5, -11.0, 1.0),
            (-7.5, -12.0, 0.9),
        ]
        .map(|(x, z, size)| (clearing.free_spot(vec2(x, z), 0.6 * size), size))
        .into();
        clearing.lotuses = [(-4.6, -37.5), (8.0, -40.0), (-3.0, -31.0), (6.6, -31.5), (4.6, -8.0), (-5.6, -4.0), (5.5, terrain.stream_z(5.5)), (-9.0, terrain.stream_z(-9.0))]
            .map(|(x, z)| clearing.free_spot(vec2(x, z), 1.0))
            // Two of them float.
            .map(|at| at.with_y(at.y.max(WATER_LEVEL)))
            .into();
        // Out of the glade, the first region is like the others, only calmer, and nothing comes
        // close to the way of a new hero.
        trees.extend(clearing.solids.iter().copied());
        let good = |p: Vec2| p.distance(CENTRE) > GROVE + 4.0 && walked.reaches(p) && open_ground(&terrain, &peaks, p) && way.line.off(p) > 26.0 && p.distance(way.start) > 45.0;
        let mut rng = Rng::new(terrain.seed as u32 + 601);
        let own = clearing.lay_finds(&mut rng, &trees, &good, 100.0, 205.0);
        clearing.solids.extend(own);
        clearing.packs(&mut rng, &good, 100.0, 205.0, 6);
        // Last, so that the places of the region keep their numbers.
        if let Some(at) = step(Lesson::Spring).map(spot) {
            let lairs = clearing.lairs.len();
            clearing.finds.push(Find { kind: FindKind::Spring, at, yaw: 0.0, marks: Vec::new(), chest: None, lairs: lairs..lairs });
        }
        let glade = |p: Vec2| {
            let shape = terrain.shape(p.x, p.y);
            shape.river > 3.5 && shape.height > WATER_LEVEL + 0.3 && (p.y - terrain.stream_z(p.x)).abs() > 4.0
        };
        let path = |p: Vec2| (-60.0..12.0).contains(&p.y) && (p.x - terrain.path_x(p.y)).abs() < 3.0;
        clearing.lay_sprouts(&trees, &|p| if p.distance(CENTRE) < GROVE { glade(p) && !path(p) } else { good(p) });
        clearing.lay_sight(&|p| walked.reaches(p) && terrain.surface(p.x, p.y) > WATER_LEVEL - 0.3);
        clearing.lay_high();
        clearing
    }

    /// Frost takes this place: the stream carries, and ice stands in the way.
    pub fn freeze(&mut self) {
        if !std::mem::replace(&mut self.frozen, true) {
            self.solids.extend(self.crystals.iter().map(|(at, size)| Solid::round(vec2(at.x, at.z), 0.55 * size)));
        }
    }

    /// Closest place to `p`, roughly, with nothing solid within `room` metres.
    fn free_spot(&self, mut p: Vec2, room: f32) -> Vec3 {
        for _ in 0..20 {
            let Some(solid) = self.solids.iter().find(|s| s.at.distance(p) < s.reach(p) + room) else { break };
            p = solid.at + (p - solid.at).normalize_or(Vec2::X) * (solid.reach(p) + room + 0.1);
        }
        vec3(p.x, self.terrain.surface(p.x, p.y), p.y)
    }

    /// The same, unless that is over the edge of the land above the clouds.
    fn firm_spot(&self, p: Vec2, room: f32, or: Vec3) -> Vec3 {
        let at = self.free_spot(p, room);
        if at.y <= CLOUD_LEVEL && self.terrain.shape(at.x, at.z).clouds > 0.5 { or } else { at }
    }

    fn plant(&mut self, rng: &mut Rng) {
        let mut trunks: Vec<(Vec2, f32)> = Vec::new();
        self.scatter_trees(rng, &mut trunks, 150, 6.4, 0.0, Kind::Giant);
        self.scatter_trees(rng, &mut trunks, 130, 3.6, -2.5, Kind::Crooked);
        self.scatter_trees(rng, &mut trunks, 26, 4.0, -3.0, Kind::Bamboo);

        for _ in 0..46 {
            let p = vec2(rng.range(-26.0, 26.0), rng.range(-54.0, 8.0));
            if self.off_path(p) > 2.2 && p.length() > 3.0 && !self.on_bridge(p, 1.5) {
                let scale = rng.range(0.6, 1.5);
                self.put(rng, Kind::Boulder, p, scale);
                if scale > 0.8 {
                    self.solids.push(Solid::round(p, 0.72 * scale));
                }
            }
        }
        for (x, z) in [(-5.2, -8.5), (6.8, -23.5)] {
            self.put(rng, Kind::ScholarRock, vec2(x, z), 1.0);
            self.solids.push(Solid::round(vec2(x, z), 0.8));
        }
        for _ in 0..620 {
            let p = vec2(rng.range(-34.0, 34.0), rng.range(-62.0, 14.0));
            let shade = fbm(p.x * 0.1 + 3.0, p.y * 0.1, 77);
            let middle = p.distance(vec2(0.0, -8.0));
            if self.plantable(p, 1.9) && shade + middle * 0.012 > 0.62 {
                let scale = rng.range(0.7, 1.35);
                self.put(rng, Kind::Fern, p, scale);
            }
        }
        for _ in 0..6500 {
            let p = vec2(rng.range(-28.0, 28.0), rng.range(-58.0, 14.0));
            if self.plantable(p, 1.35) && fbm(p.x * 0.22, p.y * 0.22, 91) > 0.44 {
                let scale = rng.range(0.7, 1.3);
                self.put(rng, Kind::Tuft, p, scale);
            }
        }
        // Roads out of the glade were drawn later: what stood in the way is gone.
        let terrain = self.terrain;
        let clear = |p: Vec2, room: f32| terrain.shape(p.x, p.y).road > room;
        self.placements.retain(|plant| clear(vec2(plant.at.x, plant.at.z), if plant.kind == Kind::Tuft { 1.6 } else { 3.2 }));
        self.solids.retain(|solid| solid.radius < 0.3 || solid.radius > 1.44 && solid.radius < 1.46 || clear(solid.at, 3.0));
        // Three peaks stand at the end of the open view.
        for (variant, x, z, scale) in [
            (0, -80.0, -225.0, 1.0),
            (3, -150.0, -290.0, 1.35),
            (4, -84.0, -390.0, 1.75),
        ] {
            self.placements.push(Placement {
                kind: Kind::Peak,
                variant,
                at: vec3(x, self.terrain.footing(vec2(x, z), 30.0), z),
                yaw: rng.angle(),
                scale,
            });
        }
    }

    fn scatter_trees(
        &mut self,
        rng: &mut Rng,
        trunks: &mut Vec<(Vec2, f32)>,
        count: usize,
        spacing: f32,
        closer: f32,
        kind: Kind,
    ) {
        let mut planted = 0;
        for _ in 0..count * 60 {
            if planted == count {
                break;
            }
            let p = CENTRE + Vec2::from_angle(rng.angle()) * rng.unit().sqrt() * GROVE;
            let in_clearing = (p - vec2(1.0, -5.0)).length() < 17.5 + closer;
            let in_glade = (p - vec2(self.heart_tree.x, self.heart_tree.z)).length() < 13.5 + closer;
            let stream = (p.y - self.terrain.stream_z(p.x)).abs() < 3.4;
            // Keep one long view open, over the stream and out to the peaks.
            let view = p.y < -10.0 && (p.x + 7.0 - (p.y + 10.0) * 0.36).abs() < 7.5 + closer * 0.5;
            let crowded = trunks.iter().any(|(q, s)| q.distance(p) < s.min(spacing));
            if in_clearing || in_glade || stream || view || crowded || self.off_path(p) < 4.0 + closer * 0.5 {
                continue;
            }
            planted += 1;
            trunks.push((p, spacing));
            let scale = rng.range(0.85, 1.2);
            self.put(rng, kind, p, scale);
            self.solids.extend(self.placements.last().and_then(Placement::solid));
        }
    }

    fn put(&mut self, rng: &mut Rng, kind: Kind, p: Vec2, scale: f32) {
        self.placements.push(Placement {
            kind,
            variant: rng.index(kind.variants() as usize) as u32,
            at: vec3(p.x, self.terrain.surface(p.x, p.y), p.y),
            yaw: rng.angle(),
            scale,
        });
    }

    fn off_path(&self, p: Vec2) -> f32 {
        if (-60.0..12.0).contains(&p.y) {
            (p.x - self.terrain.path_x(p.y)).abs()
        } else {
            f32::MAX
        }
    }

    fn plantable(&self, p: Vec2, off_path: f32) -> bool {
        self.off_path(p) > off_path
            && self.terrain.surface(p.x, p.y) > WATER_LEVEL + 0.1
            && !self.on_bridge(p, 0.3)
    }

    fn on_bridge(&self, p: Vec2, margin: f32) -> bool {
        self.bridge.is_some_and(|bridge| (p.x - bridge.x).abs() < BRIDGE_HALF_WIDTH + margin && (p.y - bridge.z).abs() < BRIDGE_HALF_LENGTH + margin)
    }

    /// Height of the bridge's deck for someone whose feet are at `feet`: it counts only if they
    /// are on it, not under it.
    pub fn deck(&self, x: f32, z: f32, feet: f32) -> Option<f32> {
        let bridge = self.bridge.filter(|_| self.on_bridge(vec2(x, z), 0.0))?;
        let deck = bridge.y + bridge_deck(z - bridge.z);
        (feet > deck - 0.6).then_some(deck)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Height is for those who want it: all that was there before stands on firm ground that is
    /// reached on foot, and nobody wakes on the face of a cliff. Only the chest up high asks for more.
    #[test]
    fn all_but_what_is_high_is_reached_on_foot() {
        for seed in 0..20 {
            let terrain = Terrain { seed };
            for id in [IVec2::ZERO, IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let site = Site::new(terrain, id);
                let walked = Walked::from(&terrain, vec2(site.heart_tree.x, site.heart_tree.z));
                // What is solid stands on the spot itself: from beside it will do.
                let reached = |p: Vec2| (-1..=1).any(|x| (-1..=1).any(|z| walked.reaches(p + vec2(x as f32, z as f32) * Walked::CELL)));
                let all = [("spawn", site.spawn), ("rest", site.rest)].into_iter()
                    .chain(site.chests.iter().map(|(at, _)| ("chest", *at)))
                    .chain(site.lairs.iter().enumerate().filter(|(i, _)| !site.great.as_ref().is_some_and(|great| great.aloft(*i))).map(|(_, (_, at))| ("lair", *at)))
                    .chain(site.sight.iter().map(|(at, _)| ("sight", *at)))
                    .chain(site.finds.iter().flat_map(|find| find.marks.iter().copied().chain([find.at])).map(|at| ("find", at)));
                for (what, at) in all {
                    let p = vec2(at.x, at.z);
                    // The first region was laid out by hand, around its glade.
                    if p.distance(heart_of(&site)) > 205.0 {
                        continue;
                    }
                    assert!(reached(p), "seed {seed}, {id}: {what} at {at} is out of reach");
                    let flat = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().all(|way| (terrain.height(p.x + way.x, p.y + way.y) - terrain.height(p.x, p.y)).abs() < 1.6);
                    // Banks of rivers and walls of gorges were there before: this is about the massifs.
                    assert!(what != "lair" || flat || terrain.shape(p.x, p.y).crag < 6.0, "seed {seed}, {id}: an enemy on a cliff at {at}");
                }
            }
        }
    }

    /// Whatever its character, a region has a landmark with a chest beside it, reached on foot.
    #[test]
    fn whoever_is_wanted_has_a_lair() {
        for seed in [7, 2024, 91] {
            let terrain = Terrain { seed };
            for y in -1..=1 {
                for x in -1..=1 {
                    let id = IVec2::new(x, y);
                    let site = Site::new(terrain, id);
                    assert_eq!(site.wanted.is_some(), id != HOME, "seed {seed}, {id}");
                    if let Some(at) = site.wanted {
                        assert!(terrain.region(at.xz()) == id && terrain.shape(at.x, at.z).road > 6.0, "seed {seed}, {id}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_character_has_its_landmark_and_its_chest() {
        for seed in [3, 7, 48213] {
            let terrain = Terrain { seed };
            for character in crate::Character::ALL {
                let id = terrain.first_of(character).expect("every character is somewhere");
                let site = Site::new(terrain, id);
                assert!(terrain.landmark(id).is_some(), "seed {seed}: no landmark in {id}, {character:?}");
                assert!(site.sight.is_some(), "seed {seed}: no chest by the landmark of {id}, {character:?}");
                assert!(site.chests.len() >= 2 && site.lairs.len() > 8 && site.finds.len() >= 3, "seed {seed}, {character:?}: {} chests, {} enemies, {} places", site.chests.len(), site.lairs.len(), site.finds.len());
            }
        }
    }

    fn heart_of(site: &Site) -> Vec2 {
        vec2(site.heart_tree.x, site.heart_tree.z)
    }
}
