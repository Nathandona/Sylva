//! Everything that grows or stands in the wild. Each square of land finds its own plants from the
//! seed alone, so neighbours agree without asking each other.

use crate::noise::{Rng, fbm, hash, smoothstep};
use crate::props;
use crate::site::{GROVE, LAWN};
use crate::terrain::{CENTRE, CLOUD_LEVEL, Shape, Terrain, WATER_LEVEL};
use glam::{IVec2, Vec2, Vec3, ivec2, vec2};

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
    /// Floats over the clouds, out of reach.
    Isle,
    /// What is left of a giant, standing or lying.
    Stump,
    Flowers,
    Mushrooms,
    /// A gourd light beside a road.
    Wayside,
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
            Kind::Isle => 3,
            Kind::Stump => 5,
            Kind::Flowers => 6,
            Kind::Mushrooms => 3,
            Kind::Wayside => 1,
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
            Kind::Wayside => 0.28,
            Kind::Peak => return Some(props::pillar(self.seed()).foot(at, self.yaw, self.scale)),
            _ => return None,
        };
        Some(Solid::round(at, radius * self.scale))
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
}

impl Solid {
    pub fn round(at: Vec2, radius: f32) -> Self {
        Self { at, radius, lobes: (0.0, 0.0) }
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
const BUSHES: f32 = TILE / 4.0;

fn cells(square: IVec2, side: f32, cell: f32) -> impl Iterator<Item = IVec2> {
    let count = (side / cell).round() as i32;
    (0..count).flat_map(move |z| (0..count).map(move |x| square * count + ivec2(x, z)))
}

impl Terrain {
    fn dice(&self, cell: IVec2, salt: i32) -> Rng {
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
    fn roots(&self, p: Vec2, off_road: f32, glade: f32) -> Option<Shape> {
        if p.distance(CENTRE) < GROVE {
            return None;
        }
        let shape = self.shape(p.x, p.y);
        let fits = shape.road > off_road && (shape.river > 5.5 || shape.clouds > 0.5) && Self::dry(&shape) && self.heart(self.region(p)).distance(p) > glade;
        let flat = || [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|way| (self.height(p.x + way.x * 1.4, p.y + way.y * 1.4) - shape.height).abs() < 1.6);
        (fits && flat()).then_some(shape)
    }

    fn giant(&self, cell: IVec2) -> Option<Vec2> {
        let mut dice = self.dice(cell, 11);
        // Rows stand between one another.
        let row = if cell.y & 1 == 0 { 0.25 } else { 0.75 };
        let p = (cell.as_vec2() + vec2(row + dice.range(-0.25, 0.25), 0.5 + dice.range(-0.3, 0.3))) * GIANTS;
        let shape = (dice.unit() < self.thick(p) * 0.8).then(|| self.roots(p, 4.5, 18.0))??;
        (shape.bare < 0.2 && shape.clouds < 0.45).then_some(p)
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
            let scale = dice.range(0.85, 1.2);
            if shape.clouds > 0.45 {
                if chance < 0.42 {
                    let scale = scale * dice.range(0.9, 1.4);
                    found.push(self.stand(&mut dice, Kind::Pine, p, scale));
                } else if chance < 0.58 {
                    let scale = dice.range(0.7, 2.2);
                    found.push(self.stand(&mut dice, Kind::Boulder, p, scale));
                } else if chance < 0.6 {
                    found.push(self.stand(&mut dice, Kind::ScholarRock, p, scale * 1.2));
                }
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
            if Self::dry(&shape) && shape.road > 2.0 && shape.bare < 0.3 && shape.river > 4.8 {
                let scale = dice.range(0.7, 1.35);
                found.push(self.stand(&mut dice, if fern { Kind::Fern } else { Kind::Tuft }, p, scale));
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
            if !Self::dry(&shape) || shape.road < 2.2 || shape.bare > 0.3 || shape.river < 5.0 {
                continue;
            }
            let mut plant = self.stand(&mut dice, if meadow { Kind::Flowers } else { Kind::Mushrooms }, p, scale);
            if meadow {
                // Each meadow has its own colour, with some of another one in between.
                let own = (fbm(p.x * 0.012, p.y * 0.012 + 9.0, self.seed + 83) * 17.0) as u32;
                plant.variant = if luck < 0.8 { own % 6 } else { (own + 1) % 6 };
            }
            found.push(plant);
        }
        found
    }

    /// The island that floats over one square of `RANGE` metres, if there is one.
    pub fn isle(&self, cell: IVec2) -> Option<Placement> {
        let mut dice = self.dice(cell, 16);
        let p = (cell.as_vec2() + vec2(dice.range(0.1, 0.9), dice.range(0.1, 0.9))) * RANGE;
        let shape = self.shape(p.x, p.y);
        if dice.unit() > 0.75 || shape.clouds < 0.7 || shape.road < 22.0 || self.heart(self.region(p)).distance(p) < 55.0 {
            return None;
        }
        let scale = dice.range(0.7, 1.5);
        let mut isle = self.stand(&mut dice, Kind::Isle, p, scale);
        isle.at.y = CLOUD_LEVEL + dice.range(34.0, 62.0);
        Some(isle)
    }

    /// The peak of one square of `RANGE` metres, if there is one.
    pub fn peak(&self, cell: IVec2) -> Option<Placement> {
        let mut dice = self.dice(cell, 15);
        let p = (cell.as_vec2() + vec2(dice.range(0.25, 0.75), dice.range(0.25, 0.75))) * RANGE;
        let scale = dice.range(0.6, 1.25);
        let wide = 26.0 * scale;
        // The view from the first glade was composed by hand.
        let ahead = p.y < CENTRE.y && p.y > -420.0 && (p.x + 90.0).abs() < 130.0;
        if p.distance(CENTRE) < 190.0 || ahead {
            return None;
        }
        let shape = self.shape(p.x, p.y);
        let clouds = shape.clouds > 0.6;
        if dice.unit() > if clouds { 0.8 } else { 0.5 } || shape.road < wide + 10.0 || (!clouds && shape.river < wide + 8.0) || self.heart(self.region(p)).distance(p) < wide + 45.0 {
            return None;
        }
        let mut peak = self.stand(&mut dice, Kind::Peak, p, scale);
        peak.at.y = self.footing(p, wide * 0.8);
        Some(peak)
    }
}
