//! Everything that grows or stands in the wild. Each square of land finds its own plants from the
//! seed alone, so neighbours agree without asking each other.

use crate::character::Character;
use crate::landmark::CLEAR;
use crate::noise::{Rng, fbm, hash, smoothstep};
use crate::groves;
use crate::props;
use crate::site::{GROVE, LAWN};
use crate::terrain::{CENTRE, CLOUD_LEVEL, SPREAD, Shape, Terrain, WATER_LEVEL};
use glam::{IVec2, Vec2, Vec3, ivec2, vec2};

/// Open ground around the chest on a massif: it is there to be seen, and to look out from.
const CROWN: f32 = 22.0;
/// Side of a square of land, of a patch of grass, and of a square with at most one peak.
pub const TILE: f32 = 32.0;
pub const PATCH: f32 = 16.0;
pub const RANGE: f32 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Giant,
    Crooked,
    /// Holds on to the cliffs over the clouds.
    Pine,
    Bamboo,
    Fern,
    Tuft,
    Boulder,
    ScholarRock,
    Peak,
    /// What is left of a giant, standing or lying.
    Stump,
    Flowers,
    Mushrooms,
    /// A gourd light beside a road.
    Wayside,
    /// Of the red canyon: a twisted pine that is half dead, a stack of striped rock, a slab that
    /// fell from a cliff, a dry bush, a tower of rock, and an arch of rock over a road.
    Snag,
    Hoodoo,
    Slab,
    Sage,
    Butte,
    Arch,
    /// Above the clouds (see `skyland.rs`): a pine blown flat over the void, bare silver wood, a
    /// stack of stones, ribbons on poles, a cushion of cloud flowers, and a stream that falls off.
    Cliffpine,
    Deadwood,
    Cairn,
    Ribbons,
    Cloudbloom,
    Fall,
    /// Of the regions with a character (see `groves.rs`): a patch of tall bamboo and a stone
    /// lantern, willows and what floats on water, a colossus and roots over the road, a dead tree,
    /// giant mushrooms and planks, walls, columns and round gates of ruins.
    Culms,
    Lantern,
    Willow,
    Reeds,
    Pads,
    Stepping,
    Colossus,
    RootArch,
    DeadTree,
    Toadstool,
    Planks,
    Wall,
    Column,
    Gate,
    /// Above the clouds: needles and arches of rock, the roofs of a drowned temple, white flowers.
    Needle,
    SkyArch,
    Roof,
    Drift,
    /// Of the canyon: stones cut by the wind, pillars and palms.
    Ventifact,
    Spire,
    Palm,
    /// Of the mushroom hollow (see `fungi.rs`): a great cap one can stand on, a parasol, coral of
    /// shelf fungus, a dead trunk with hanging roots and small lights on the ground.
    Shroom,
    Parasol,
    Shelf,
    Tangle,
    Glowcaps,
}

impl Kind {
    /// How many different shapes are grown for each kind.
    pub fn variants(self) -> u32 {
        match self {
            Kind::Giant | Kind::Crooked => 5,
            Kind::Pine => 5,
            Kind::Bamboo => 3,
            Kind::Fern => 4,
            Kind::Tuft => 12,
            Kind::Boulder => 6,
            Kind::ScholarRock => 2,
            Kind::Peak => 6,
            Kind::Stump => 5,
            Kind::Flowers => 6,
            Kind::Mushrooms => 3,
            Kind::Wayside => 1,
            Kind::Snag => 5,
            Kind::Hoodoo => 4,
            Kind::Slab => 5,
            Kind::Sage => 3,
            Kind::Butte => 4,
            Kind::Arch => 3,
            Kind::Cliffpine => 5,
            Kind::Deadwood => 4,
            Kind::Cairn => 8,
            Kind::Ribbons => 4,
            Kind::Cloudbloom => 6,
            Kind::Fall => 2,
            Kind::Culms => 4,
            Kind::Lantern => 1,
            Kind::Willow | Kind::DeadTree => 4,
            Kind::Reeds | Kind::Pads | Kind::Drift => 4,
            Kind::Stepping | Kind::Planks => 2,
            Kind::Colossus | Kind::RootArch => 3,
            Kind::Toadstool | Kind::Roof | Kind::SkyArch => 3,
            Kind::Wall | Kind::Column => 4,
            Kind::Gate => 2,
            Kind::Needle | Kind::Spire | Kind::Palm => 4,
            Kind::Ventifact => 4,
            Kind::Shroom | Kind::Glowcaps => 6,
            Kind::Parasol | Kind::Shelf | Kind::Tangle => 4,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub kind: Kind,
    pub variant: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

impl Placement {
    /// What it stops, if anything.
    pub fn solid(&self) -> Option<Solid> {
        let at = vec2(self.at.x, self.at.z);
        let radius = match self.kind {
            Kind::Giant => 1.35,
            Kind::Crooked => 0.4,
            Kind::Pine => 0.5,
            Kind::Bamboo => 0.9,
            Kind::Boulder if self.scale > 0.8 => 0.72,
            Kind::ScholarRock => 0.8,
            Kind::Stump => 0.7,
            Kind::Cliffpine => 0.6,
            Kind::Deadwood => 0.36,
            Kind::Cairn => 0.42,
            Kind::Wayside => 0.28,
            Kind::Snag => 0.45,
            Kind::Hoodoo => 0.95,
            Kind::Slab if self.scale > 0.8 => 0.85,
            Kind::Butte => props::BUTTE,
            // One leg here, the other in `other_solid`.
            Kind::Arch => return Some(Solid::round(self.leg(-1.0), props::LEG * self.scale)),
            Kind::Willow => 0.55,
            Kind::Colossus => 2.9,
            Kind::DeadTree => 0.42,
            Kind::Lantern => 0.3,
            Kind::Toadstool => 0.35,
            Kind::Culms => 1.9,
            Kind::Column => 0.62,
            Kind::Needle => 1.3,
            Kind::Spire => 1.5,
            Kind::Palm => 0.35,
            Kind::Ventifact => 0.9,
            // A wall is long: three rounds in a row (see `other_solids`).
            Kind::Wall => 0.6,
            Kind::Shroom | Kind::Parasol | Kind::Shelf | Kind::Tangle => return crate::fungi::foot(self),
            Kind::Gate | Kind::RootArch | Kind::SkyArch => {
                let (span, foot) = self.legs();
                return Some(Solid::round(self.leg_at(-span), foot * self.scale));
            }
            Kind::Peak => return Some(props::pillar(self.seed()).foot(at, self.yaw, self.scale)),
            _ => return None,
        };
        Some(Solid::round(at, radius * self.scale))
    }

    /// Where one leg of an arch stands, -1 or 1.
    fn leg(&self, side: f32) -> Vec2 {
        vec2(self.at.x, self.at.z) + vec2(self.yaw.cos(), -self.yaw.sin()) * props::SPAN * self.scale * side
    }

    /// Half the span and the width of the legs of what stands across a road.
    fn legs(&self) -> (f32, f32) {
        match self.kind {
            Kind::Gate => (groves::GATE_SPAN, groves::GATE_FOOT),
            Kind::RootArch => (groves::ROOT_SPAN, groves::ROOT_FOOT),
            _ => (groves::SKY_SPAN, groves::SKY_FOOT),
        }
    }

    /// So many metres to one side.
    fn leg_at(&self, side: f32) -> Vec2 {
        vec2(self.at.x, self.at.z) + vec2(self.yaw.cos(), -self.yaw.sin()) * side * self.scale
    }

    /// The second solid part of what has two.
    pub fn other_solid(&self) -> Option<Solid> {
        match self.kind {
            Kind::Arch => Some(Solid::round(self.leg(1.0), props::LEG * self.scale)),
            Kind::Gate | Kind::RootArch | Kind::SkyArch => {
                let (span, foot) = self.legs();
                Some(Solid::round(self.leg_at(span), foot * self.scale))
            }
            Kind::Wall => Some(Solid::round(self.leg_at(-1.7), 0.6 * self.scale)),
            _ => None,
        }
    }

    /// And the third, of what has three.
    pub fn third_solid(&self) -> Option<Solid> {
        (self.kind == Kind::Wall).then(|| Solid::round(self.leg_at(1.7), 0.6 * self.scale))
    }

    /// What its shape grows from.
    pub fn seed(&self) -> u32 {
        self.variant * 13 + 3
    }
}

/// Something solid, seen from above: round, or with three lobes like the foot of a peak.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub at: Vec2,
    pub radius: f32,
    /// Share of the radius that comes and goes, and where.
    pub(crate) lobes: (f32, f32),
    /// How high it stands: feet at this height or above pass over it. Most go up for ever.
    pub top: f32,
}

impl Solid {
    pub fn round(at: Vec2, radius: f32) -> Self {
        Self { at, radius, lobes: (0.0, 0.0), top: f32::INFINITY }
    }

    /// How far it reaches towards a point.
    pub fn reach(&self, towards: Vec2) -> f32 {
        let (much, phase) = self.lobes;
        if much == 0.0 {
            return self.radius;
        }
        let way = towards - self.at;
        self.radius * (1.0 - much + much * (way.y.atan2(way.x) * 3.0 + phase).sin())
    }

    /// Whether something this wide touches it.
    pub fn touches(&self, p: Vec2, room: f32) -> bool {
        let far = self.radius + room;
        self.at.distance_squared(p) < far * far && self.at.distance(p) < self.reach(p) + room
    }
}

/// Grids on which trees may stand. Few places are taken, and none is where it would be expected.
const GIANTS: f32 = TILE / 3.0;
pub(crate) const BUSHES: f32 = TILE / 4.0;
/// And places along the edges of the land above the clouds: how far apart, how close to the void
/// the edge must be, and the share of them with a pine, stones or a stream.
const BRINKS: f32 = TILE / 6.0;
const BRINK: f32 = 2.6;
const BRINK_PINES: f32 = 0.34;
const BRINK_STONES: f32 = 0.46;
const BRINK_FALLS: f32 = 0.54;

pub(crate) fn cells(square: IVec2, side: f32, cell: f32) -> impl Iterator<Item = IVec2> {
    let count = (side / cell).round() as i32;
    (0..count).flat_map(move |z| (0..count).map(move |x| square * count + ivec2(x, z)))
}

/// An arch is a landmark: much larger than a tower of rock drawn with the same throw.
fn arched(scale: f32) -> f32 {
    0.8 + scale * 0.65
}

impl Terrain {
    pub(crate) fn dice(&self, cell: IVec2, salt: i32) -> Rng {
        Rng::new((hash(cell.x, self.seed * 31 + salt, cell.y) * 16_000_000.0) as u32 + salt as u32)
    }

    /// Lowest ground around a point, so that something wide has no foot in the air.
    pub(crate) fn footing(&self, p: Vec2, wide: f32) -> f32 {
        (0..12).map(|i| p + Vec2::from_angle(i as f32 * 0.5236) * wide).map(|p| self.surface(p.x, p.y)).fold(f32::MAX, f32::min) - 1.0
    }

    /// How thick the forest is, 0 to 1: woods and meadows.
    fn thick(&self, p: Vec2) -> f32 {
        smoothstep(0.36, 0.56, fbm(p.x * 0.0135, p.y * 0.0135 + 80.0, self.seed + 80))
    }

    fn dry(shape: &Shape) -> bool {
        shape.height > if shape.clouds > 0.5 { CLOUD_LEVEL + 1.0 } else { WATER_LEVEL + 0.3 }
    }

    /// Room for a trunk this far from roads, rivers and heart-trees, on ground that is not too steep.
    pub(crate) fn roots(&self, p: Vec2, off_road: f32, glade: f32) -> Option<Shape> {
        if p.distance(CENTRE) < GROVE || self.last().hallowed(p) > 0.4 || self.near_crown(p, CROWN) || self.near_landmark(p, CLEAR) {
            return None;
        }
        let shape = self.shape(p.x, p.y);
        let fits = shape.road > off_road && (shape.river > 5.5 || shape.clouds > 0.5) && Self::dry(&shape) && self.heart(self.region(p)).distance(p) > glade;
        let flat = || [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|way| (self.height(p.x + way.x * 1.4, p.y + way.y * 1.4) - shape.height).abs() < 1.6);
        (fits && flat()).then_some(shape)
    }

    /// The way to the void, where this place is on the edge of the land above the clouds.
    fn brink(&self, p: Vec2) -> Option<Vec2> {
        let shape = self.shape(p.x, p.y);
        if shape.clouds < 0.6 || !Self::dry(&shape) || shape.road < 3.5 {
            return None;
        }
        (0..8).map(|i| Vec2::from_angle(i as f32 * 0.7854)).find(|way| {
            let out = p + *way * BRINK;
            self.height(out.x, out.y) < -5.0
        })
    }

    /// Pines, stacks of stones and falls along the edges, turned towards the void.
    fn brinks(&self, tile: IVec2, found: &mut Vec<Placement>) {
        let middle = (tile.as_vec2() + 0.5) * TILE;
        if self.shape(middle.x, middle.y).clouds < 0.3 {
            return;
        }
        for cell in cells(tile, TILE, BRINKS) {
            let mut dice = self.dice(cell, 18);
            let spot = (0..3).map(|_| (cell.as_vec2() + vec2(dice.unit(), dice.unit())) * BRINKS).find_map(|p| Some((p, self.brink(p)?)));
            let Some((p, way)) = spot else { continue };
            if self.heart(self.region(p)).distance(p) < 11.0 {
                continue;
            }
            let (luck, scale) = (dice.unit(), dice.range(0.85, 1.3));
            let kind = match () {
                _ if luck < BRINK_PINES => Kind::Cliffpine,
                _ if luck < BRINK_STONES => Kind::Cairn,
                _ if luck < BRINK_FALLS => Kind::Fall,
                _ => continue,
            };
            // A stream starts right at the edge.
            let at = if kind == Kind::Fall { (1..=10).map(|i| p + way * (i as f32 * 0.3)).take_while(|at| Self::dry(&self.shape(at.x, at.y))).last().unwrap_or(p) } else { p };
            let mut plant = self.stand(&mut dice, kind, at, if kind == Kind::Fall { 1.0 } else { scale });
            if kind != Kind::Cairn {
                plant.yaw = (-way.y).atan2(way.x);
            }
            found.push(plant);
        }
    }

    fn giant(&self, cell: IVec2) -> Option<Vec2> {
        let mut dice = self.dice(cell, 11);
        // Rows stand between one another.
        let row = if cell.y & 1 == 0 { 0.25 } else { 0.75 };
        let p = (cell.as_vec2() + vec2(row + dice.range(-0.25, 0.25), 0.5 + dice.range(-0.3, 0.3))) * GIANTS;
        let shape = (dice.unit() < self.thick(p) * 0.8).then(|| self.roots(p, 4.5, 18.0))??;
        let grain = self.grain(p);
        if shape.bare >= 0.2 || shape.clouds > grain * 0.8 + 0.1 || shape.canyon > grain * 0.8 + 0.1 || shape.hollow > grain * 0.8 + 0.1 {
            return None;
        }
        // Bamboo, water and ruins leave less room for giants.
        let kept = match self.character_at(p) {
            Character::OldWood => 1.0,
            Character::Ruins => 0.14,
            Character::BambooValley => 0.1,
            _ => 0.0,
        };
        (dice.unit() < kept).then_some(p)
    }

    fn stand(&self, dice: &mut Rng, kind: Kind, p: Vec2, scale: f32) -> Placement {
        Placement { kind, variant: dice.index(kind.variants() as usize) as u32, at: Vec3::new(p.x, self.surface(p.x, p.y), p.y), yaw: dice.angle(), scale }
    }

    /// Trees, bamboo and rocks of one square of `TILE` metres in the wild.
    pub fn trees(&self, tile: IVec2) -> Vec<Placement> {
        let mut found = Vec::new();
        for cell in cells(tile, TILE, GIANTS) {
            if let Some(p) = self.giant(cell) {
                let mut dice = self.dice(cell, 12);
                let scale = dice.range(0.85, 1.25);
                found.push(self.stand(&mut dice, Kind::Giant, p, scale));
            }
        }
        for cell in cells(tile, TILE, BUSHES) {
            let mut dice = self.dice(cell, 13);
            let p = (cell.as_vec2() + 0.5 + vec2(dice.range(-0.42, 0.42), dice.range(-0.42, 0.42))) * BUSHES;
            let chance = dice.unit();
            let grove = fbm(p.x * 0.021 + 5.0, p.y * 0.021, self.seed + 81) > 0.66;
            let limit = 0.1 + self.thick(p) * 0.26 + if grove { 0.4 } else { 0.0 };
            if chance > limit.max(0.67) {
                continue;
            }
            let Some(shape) = self.roots(p, 3.2, 15.0) else { continue };
            let near = (p / GIANTS).floor().as_ivec2();
            let crowded = || (-1..=1).any(|z| (-1..=1).any(|x| self.giant(near + ivec2(x, z)).is_some_and(|giant| giant.distance(p) < 3.8)));
            let grain = self.grain(p);
            // Of the biome that has this place, the character that has it.
            let character = self.character_at(p);
            if shape.hollow > grain {
                if !crowded() {
                    found.extend(self.damp_grove(character, &mut dice, chance, p, &shape));
                }
                continue;
            }
            if !crowded()
                && let Some(planted) = self.grove(character, &mut dice, chance, p, &shape)
            {
                found.extend(planted);
                continue;
            }
            let scale = dice.range(0.85, 1.2);
            if shape.canyon > grain {
                let (kind, scale) = match () {
                    _ if chance < 0.17 => (Kind::Snag, scale * dice.range(0.8, 1.35)),
                    _ if chance < 0.22 => (Kind::Hoodoo, scale * dice.range(0.7, 1.4)),
                    _ if chance < 0.36 => (Kind::Slab, dice.range(0.5, 1.6)),
                    _ => continue,
                };
                found.push(self.stand(&mut dice, kind, p, scale));
            } else if shape.clouds > grain * 0.8 + 0.1 {
                // Few and apart, so that the void and the far peaks are seen between them.
                let (kind, scale) = match () {
                    _ if chance < 0.16 => (Kind::Pine, scale * dice.range(0.8, 1.2)),
                    _ if chance < 0.27 => (Kind::Deadwood, scale * dice.range(0.8, 1.3)),
                    _ if chance < 0.37 => (Kind::Boulder, dice.range(0.7, 2.0)),
                    _ if chance < 0.39 => (Kind::ScholarRock, scale * 1.2),
                    _ if chance < 0.47 => (Kind::Cairn, scale * dice.range(0.8, 1.5)),
                    _ if chance < 0.53 && shape.road < 10.0 => (Kind::Ribbons, 1.0),
                    _ => continue,
                };
                found.push(self.stand(&mut dice, kind, p, scale));
            } else if chance < limit && !crowded() {
                let kind = if grove { Kind::Bamboo } else { Kind::Crooked };
                found.push(self.stand(&mut dice, kind, p, scale));
            } else if (0.5..0.62).contains(&chance) && !crowded() {
                let scale = dice.range(0.6, 1.9);
                let kind = if chance > 0.612 { Kind::ScholarRock } else { Kind::Boulder };
                found.push(self.stand(&mut dice, kind, p, if kind == Kind::Boulder { scale } else { 1.0 }));
            } else if (0.62..0.67).contains(&chance) && !crowded() {
                found.push(self.stand(&mut dice, Kind::Stump, p, scale));
            }
        }
        self.features(tile, &mut found);
        self.caps(tile, &mut found);
        self.brinks(tile, &mut found);
        self.lamps(tile, &mut found);
        for cell in cells(tile, TILE, BUSHES) {
            let mut dice = self.dice(cell, 17);
            // Beside a road, never on it, and not where a heart-tree gives light already.
            let spot = (0..2).map(|_| (cell.as_vec2() + vec2(dice.unit(), dice.unit())) * BUSHES).find(|p| p.distance(CENTRE) > GROVE && (2.5..3.7).contains(&self.shape(p.x, p.y).road) && self.roots(*p, 2.4, 24.0).is_some());
            if let Some(p) = spot {
                found.push(self.stand(&mut dice, Kind::Wayside, p, 1.0));
            }
        }
        found
    }

    /// Grass and ferns of one patch of `PATCH` metres in the wild.
    pub fn undergrowth(&self, patch: IVec2) -> Vec<Placement> {
        let mut dice = self.dice(patch, 14);
        let corner = patch.as_vec2() * PATCH;
        let mut found = Vec::new();
        for i in 0..430 {
            let p = corner + vec2(dice.unit(), dice.unit()) * PATCH;
            let fern = i % 14 == 0;
            let grows = if fern { fbm(p.x * 0.1 + 3.0, p.y * 0.1, 77) > 0.47 } else { fbm(p.x * 0.22, p.y * 0.22, 91) > 0.44 };
            let by_hand = p.cmpgt(LAWN.0).all() && p.cmplt(LAWN.1).all();
            if !grows || by_hand {
                continue;
            }
            let shape = self.shape(p.x, p.y);
            if Self::dry(&shape) && shape.road > 2.0 && shape.bare < 0.3 && shape.river > 4.8 && !shape.pool {
                let scale = dice.range(0.7, 1.35);
                // The canyon is dry: a few clumps of straw, and grey bushes.
                let grain = self.grain(p);
                let character = self.character_at(p);
                let red = shape.canyon > grain && character != Character::Oasis;
                if red && i % 4 != 0 && !fern {
                    continue;
                }
                // Little grass grows in the dark.
                let damp = shape.hollow > grain;
                if damp && (shape.pool || i % 3 != 0) {
                    continue;
                }
                // Stone and moss show between the tufts above the clouds.
                let high = shape.clouds > grain;
                // Salt grows nothing, marsh and pillars little.
                if match character {
                    Character::SaltFlats => i % 23 != 0,
                    Character::Marsh | Character::Pillars => i % 2 == 0,
                    Character::Lakes => i % 3 == 0,
                    _ => false,
                } {
                    continue;
                }
                if high && i % 3 == 1 {
                    continue;
                }
                let kind = match () {
                    _ if fern && high => Kind::Cloudbloom,
                    _ if red && fern => Kind::Sage,
                    _ if fern => Kind::Fern,
                    _ => Kind::Tuft,
                };
                found.push(self.stand(&mut dice, kind, p, scale));
            }
        }
        // Meadows of one or two colours, and mushrooms under the trees.
        for _ in 0..34 {
            let p = corner + vec2(dice.unit(), dice.unit()) * PATCH;
            let (luck, scale) = (dice.unit(), dice.range(0.8, 1.3));
            let by_hand = p.cmpgt(LAWN.0).all() && p.cmplt(LAWN.1).all();
            let meadow = fbm(p.x * 0.055 + 40.0, p.y * 0.055, self.seed + 82) > 0.56;
            let shade = self.thick(p) > 0.75;
            if by_hand || !meadow && !(shade && luck < 0.12) {
                continue;
            }
            let shape = self.shape(p.x, p.y);
            if !Self::dry(&shape) || shape.road < 2.2 || shape.bare > 0.3 || shape.river < 5.0 || shape.canyon > self.grain(p) || shape.hollow > self.grain(p) {
                continue;
            }
            if matches!(self.character_at(p), Character::SaltFlats | Character::Marsh | Character::BambooValley) {
                continue;
            }
            // Cloud flowers grow in smaller drifts than the meadows below.
            if shape.clouds > 0.5 && luck > 0.45 {
                continue;
            }
            let kind = match () {
                _ if shape.clouds > 0.5 => Kind::Cloudbloom,
                _ if meadow => Kind::Flowers,
                _ => Kind::Mushrooms,
            };
            let mut plant = self.stand(&mut dice, kind, p, scale);
            if kind == Kind::Flowers {
                // Each meadow has its own colour, with some of another one in between.
                let own = (fbm(p.x * 0.012, p.y * 0.012 + 9.0, self.seed + 83) * 17.0) as u32;
                plant.variant = if luck < 0.8 { own % 6 } else { (own + 1) % 6 };
            }
            found.push(plant);
        }
        found
    }

    /// The massifs a point could be on: those of the four corners around it.
    fn massifs_around(&self, p: Vec2) -> impl Iterator<Item = crate::Massif> + '_ {
        let cell = ((p - CENTRE) / SPREAD - 0.5).floor().as_ivec2();
        (0..4).filter_map(move |i| self.massif(cell + ivec2(i % 2, i / 2)))
    }

    /// Whether this is within so many metres of the chest on a crown.
    fn near_crown(&self, p: Vec2, wide: f32) -> bool {
        self.massifs_around(p).any(|massif| massif.at.distance(p) < massif.radius && self.summit(&massif).is_some_and(|top| top.distance(p) < wide))
    }

    /// A gourd light on each crown, at the side of the heart-tree, to be seen from below.
    fn lamps(&self, tile: IVec2, found: &mut Vec<Placement>) {
        let middle = (tile.as_vec2() + 0.5) * TILE;
        for massif in self.massifs_around(middle).filter(|massif| massif.at.distance(middle) < massif.radius + TILE) {
            let Some(top) = self.summit(&massif) else { continue };
            let at = top + (self.heart(massif.owner) - top).normalize_or(Vec2::Y) * 2.6;
            if (at / TILE).floor().as_ivec2() == tile {
                found.push(self.stand(&mut self.dice(massif.owner, 19), Kind::Wayside, at, 2.2));
            }
        }
    }

    /// The peak of one square of `RANGE` metres, if there is one.
    pub fn peak(&self, cell: IVec2) -> Option<Placement> {
        let mut dice = self.dice(cell, 15);
        let p = (cell.as_vec2() + vec2(dice.range(0.25, 0.75), dice.range(0.25, 0.75))) * RANGE;
        let scale = dice.range(0.6, 1.25);
        let wide = 26.0 * scale;
        // The view from the first glade was composed by hand.
        let ahead = p.y < CENTRE.y && p.y > -420.0 && (p.x + 90.0).abs() < 130.0;
        if p.distance(CENTRE) < 190.0 || ahead || self.last().hallowed(p) > 0.0 || self.on_massif(p, wide) {
            return None;
        }
        let shape = self.shape(p.x, p.y);
        if shape.canyon > 0.6 {
            return self.tower(&mut dice, cell, p);
        }
        let clouds = shape.clouds > 0.6;
        if dice.unit() > if clouds { 0.8 } else { 0.5 } || shape.road < wide + 10.0 || (!clouds && shape.river < wide + 8.0) || self.heart(self.region(p)).distance(p) < wide + 45.0 {
            return None;
        }
        let mut peak = self.stand(&mut dice, Kind::Peak, p, scale);
        peak.at.y = self.footing(p, wide * 0.8);
        Some(peak)
    }

    /// What stands out in one square of the canyon: an arch over a road that crosses it, or else a
    /// tower of rock away from all roads.
    fn tower(&self, dice: &mut Rng, cell: IVec2, p: Vec2) -> Option<Placement> {
        let scale = dice.range(0.75, 1.25);
        if dice.unit() < 0.7 {
            let corner = cell.as_vec2() * RANGE;
            let points = self.along_roads(self.region(p), 9.0);
            let fits = |at: Vec2| {
                let shape = self.shape(at.x, at.y);
                let inside = (at - corner).min_element() >= 0.0 && (at - corner).max_element() < RANGE;
                inside && !self.on_massif(at, 30.0) && shape.canyon > 0.8 && shape.river > 26.0 && at.distance(CENTRE) > 200.0 && self.heart(self.region(at)).distance(at) > 45.0
            };
            // Where walls close in on the road, the arch would be lost in them: it needs open ground
            // where its legs stand.
            let open = |at: Vec2, way: Vec2| {
                let across = way.normalize_or_zero().perp() * props::SPAN * arched(scale);
                let road = self.surface(at.x, at.y);
                let low = |p: Vec2, over: f32| self.surface(p.x, p.y) < road + over;
                // And sky behind, to be seen through it, whichever side one comes from.
                let along = way.normalize_or_zero();
                [-1.0, 1.0].into_iter().all(|side| low(at + across * side, 2.5) && [(14.0, 3.0), (28.0, 4.0), (50.0, 9.0)].into_iter().all(|(far, over)| low(at + along * far * side, over)))
            };
            // Points that follow one another are of the same road.
            let spots: Vec<(Vec2, Vec2)> = points.windows(2).filter(|pair| pair[0].0.distance(pair[1].0) < 12.0 && fits(pair[0].0) && open(pair[0].0, pair[1].0 - pair[0].0)).map(|pair| (pair[0].0, pair[1].0 - pair[0].0)).collect();
            if !spots.is_empty() {
                let (at, way) = spots[dice.index(spots.len())];
                let mut arch = self.stand(dice, Kind::Arch, at, arched(scale));
                // Across the road.
                let across = way.normalize().perp();
                arch.yaw = (-across.y).atan2(across.x);
                arch.at.y = self.footing(at, 2.0) + 1.0;
                return Some(arch);
            }
        }
        let shape = self.shape(p.x, p.y);
        let wide = props::BUTTE * scale;
        if dice.unit() > 0.8 || shape.road < wide + 9.0 || shape.river < wide + 10.0 || self.heart(self.region(p)).distance(p) < wide + 40.0 || p.distance(CENTRE) < 200.0 {
            return None;
        }
        let mut butte = self.stand(dice, Kind::Butte, p, scale);
        butte.at.y = self.footing(p, wide * 0.9);
        Some(butte)
    }
}
