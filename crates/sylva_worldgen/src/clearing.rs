use crate::flora::GATE;
use crate::noise::{Rng, fbm};
use crate::props::{BRIDGE_HALF_LENGTH, BRIDGE_HALF_WIDTH, bridge_deck};
use crate::terrain::{Terrain, WATER_LEVEL};
use glam::{Vec2, Vec3, vec2, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Giant,
    GiantFar,
    Crooked,
    CrookedFar,
    Bamboo,
    Fern,
    Tuft,
    Boulder,
    ScholarRock,
    Peak,
}

impl Kind {
    /// How many different shapes are grown for each kind.
    pub fn variants(self) -> u32 {
        match self {
            Kind::Giant | Kind::GiantFar => 5,
            Kind::Crooked | Kind::CrookedFar => 5,
            Kind::Bamboo => 3,
            Kind::Fern => 4,
            Kind::Tuft => 12,
            Kind::Boulder => 6,
            Kind::ScholarRock => 2,
            Kind::Peak => 6,
        }
    }
}

pub struct Placement {
    pub kind: Kind,
    pub variant: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

/// Something solid, seen from above.
#[derive(Clone, Copy)]
pub struct Circle {
    pub at: Vec2,
    pub radius: f32,
}

/// Enemies pass for things of the forest until someone comes close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

/// The first playable place: a clearing in the old forest, a stream, and the heart-tree.
pub struct Clearing {
    pub terrain: Terrain,
    pub placements: Vec<Placement>,
    pub solids: Vec<Circle>,
    pub spawn: Vec3,
    pub bridge: Vec3,
    pub heart_tree: Vec3,
    /// A root of the heart-tree that keeps the weapon one does not carry.
    pub rest: Vec3,
    /// Chests, and where they face.
    pub chests: Vec<(Vec3, f32)>,
    /// Where enemies live.
    pub lairs: Vec<(Dweller, Vec3)>,
    /// Where ice breaks out of the ground, and how large, if this place is planted with frost.
    pub crystals: Vec<(Vec3, f32)>,
    /// Where great lotuses open if it is planted with bloom.
    pub lotuses: Vec<Vec3>,
    /// The stream carries whoever walks on it.
    pub frozen: bool,
}

/// How far the player may walk from the middle, until the world streams in.
pub const EDGE: f32 = 58.0;
pub const CENTRE: Vec2 = vec2(0.0, -24.0);

impl Clearing {
    pub fn new(seed: i32) -> Self {
        let terrain = Terrain { seed };
        let ground = |x: f32, z: f32| terrain.surface(x, z);
        let bridge_x = terrain.path_x(-15.0);
        let bridge_z = terrain.stream_z(bridge_x);
        let tree_z = -46.0;
        let tree_x = terrain.path_x(tree_z);
        let mut clearing = Self {
            terrain,
            placements: Vec::new(),
            solids: Vec::new(),
            spawn: vec3(0.0, ground(0.0, 0.0), 0.0),
            bridge: vec3(bridge_x, 0.45, bridge_z),
            heart_tree: vec3(tree_x, ground(tree_x, tree_z), tree_z),
            rest: Vec3::ZERO,
            chests: Vec::new(),
            lairs: Vec::new(),
            crystals: Vec::new(),
            lotuses: Vec::new(),
            frozen: false,
        };
        for side in [-1.0, 1.0] {
            clearing.solids.push(Circle {
                at: vec2(tree_x + side * (GATE.0 + 1.1), tree_z),
                radius: 1.45,
            });
        }
        clearing.plant(&mut Rng::new(seed as u32 + 5));
        // Beside the spawn while the clearing is a test zone. It belongs in front of the heart-tree.
        clearing.rest = clearing.free_spot(vec2(2.6, -1.8), 0.8);
        clearing.solids.push(Circle { at: vec2(clearing.rest.x, clearing.rest.z), radius: 0.35 });
        // One beside the spawn, for tests, then one behind each half of the glade.
        for (x, z, yaw) in [(-2.7, -1.6, -2.2f32), (-17.0, -18.0, -1.9), (17.5, -36.0, 2.4)] {
            let at = clearing.free_spot(vec2(x, z), 1.0);
            clearing.solids.push(Circle { at: vec2(at.x, at.z), radius: 0.5 });
            clearing.chests.push((at, yaw));
        }
        clearing.lairs = [
            (Dweller::Hollow, 9.5, -8.0),
            (Dweller::Boulder, -10.5, -7.0),
            (Dweller::Thistle, -5.0, -25.0),
            (Dweller::Hollow, -9.0, -29.0),
            (Dweller::Boulder, 13.0, -26.0),
            (Dweller::Thistle, 15.0, -30.0),
            (Dweller::Elder, 2.0, -39.0),
            // Beside the second chest, well off the path: nobody meets it without wanting to.
            (Dweller::Stalker, -15.0, -16.5),
            // One more in each half of the glade, to make a pack with the two who live there.
            (Dweller::Hollow, -10.5, -24.5),
            (Dweller::Hollow, 16.5, -24.5),
        ]
        .map(|(who, x, z)| (who, clearing.free_spot(vec2(x, z), if who == Dweller::Elder { 1.3 } else { 0.8 })))
        .into();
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
        clearing
    }

    /// Frost takes this place: the stream carries, and ice stands in the way.
    pub fn freeze(&mut self) {
        if !std::mem::replace(&mut self.frozen, true) {
            self.solids.extend(self.crystals.iter().map(|(at, size)| Circle { at: vec2(at.x, at.z), radius: 0.55 * size }));
        }
    }

    /// Whether someone whose feet are at `feet` stands on the frozen stream.
    pub fn on_ice(&self, x: f32, z: f32, feet: f32) -> bool {
        self.frozen && self.terrain.surface(x, z) < WATER_LEVEL && (feet - WATER_LEVEL).abs() < 0.1
    }

    /// Closest place to `p`, roughly, with nothing solid within `room` metres.
    fn free_spot(&self, mut p: Vec2, room: f32) -> Vec3 {
        for _ in 0..20 {
            let Some(solid) = self.solids.iter().find(|s| s.at.distance(p) < s.radius + room) else { break };
            p = solid.at + (p - solid.at).normalize_or(Vec2::X) * (solid.radius + room + 0.1);
        }
        vec3(p.x, self.terrain.surface(p.x, p.y), p.y)
    }

    fn plant(&mut self, rng: &mut Rng) {
        let mut trunks: Vec<(Vec2, f32)> = Vec::new();
        self.scatter_trees(rng, &mut trunks, 150, 6.4, 0.0, |near| if near { Kind::Giant } else { Kind::GiantFar });
        self.scatter_trees(rng, &mut trunks, 130, 3.6, -2.5, |near| if near { Kind::Crooked } else { Kind::CrookedFar });
        self.scatter_trees(rng, &mut trunks, 26, 4.0, -3.0, |_| Kind::Bamboo);

        for _ in 0..46 {
            let p = vec2(rng.range(-26.0, 26.0), rng.range(-54.0, 8.0));
            if self.off_path(p) > 2.2 && p.length() > 3.0 && !self.on_bridge(p, 1.5) {
                let scale = rng.range(0.6, 1.5);
                self.put(rng, Kind::Boulder, p, scale);
                if scale > 0.8 {
                    self.solids.push(Circle { at: p, radius: 0.72 * scale });
                }
            }
        }
        for (x, z) in [(-5.2, -8.5), (6.8, -23.5)] {
            self.put(rng, Kind::ScholarRock, vec2(x, z), 1.0);
            self.solids.push(Circle { at: vec2(x, z), radius: 0.8 });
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
        // Three peaks stand at the end of the open view, the others surround the forest.
        for (variant, x, z, scale) in [
            (0, -80.0, -225.0, 1.0),
            (3, -150.0, -290.0, 1.35),
            (4, -84.0, -390.0, 1.75),
        ] {
            self.placements.push(Placement {
                kind: Kind::Peak,
                variant,
                at: vec3(x, -4.0, z),
                yaw: rng.angle(),
                scale,
            });
        }
        for i in 0..34 {
            let angle = i as f32 / 34.0 * std::f32::consts::TAU + rng.range(-0.08, 0.08);
            let far = if i % 2 == 0 { rng.range(230.0, 330.0) } else { rng.range(360.0, 620.0) };
            let p = CENTRE + Vec2::from_angle(angle) * far;
            self.placements.push(Placement {
                kind: Kind::Peak,
                variant: rng.index(Kind::Peak.variants() as usize) as u32,
                at: vec3(p.x, -4.0, p.y),
                yaw: rng.angle(),
                scale: rng.range(0.8, 1.25) * far / 330.0,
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
        kind: impl Fn(bool) -> Kind,
    ) {
        let mut planted = 0;
        for _ in 0..count * 60 {
            if planted == count {
                break;
            }
            let p = CENTRE + Vec2::from_angle(rng.angle()) * rng.unit().sqrt() * 105.0;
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
            // Fine trees along the walk from the spawn to the heart-tree, rough ones beyond.
            let near = p.distance(vec2(0.0, p.y.clamp(-44.0, 2.0))) < 25.0;
            let kind = kind(near);
            let scale = rng.range(0.85, 1.2);
            self.put(rng, kind, p, scale);
            let radius = match kind {
                Kind::Giant | Kind::GiantFar => 1.35,
                Kind::Bamboo => 0.9,
                _ => 0.4,
            };
            self.solids.push(Circle { at: p, radius: radius * scale });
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
        (p.x - self.bridge.x).abs() < BRIDGE_HALF_WIDTH + margin
            && (p.y - self.bridge.z).abs() < BRIDGE_HALF_LENGTH + margin
    }

    /// Height of the ground for someone whose feet are at `feet`: the bridge counts
    /// only if they are on it, not under it.
    pub fn floor(&self, x: f32, z: f32, feet: f32) -> f32 {
        let ground = self.terrain.surface(x, z);
        let ground = if self.frozen { ground.max(WATER_LEVEL) } else { ground };
        if self.on_bridge(vec2(x, z), 0.0) {
            let deck = self.bridge.y + bridge_deck(z - self.bridge.z);
            if feet > deck - 0.6 {
                return ground.max(deck);
            }
        }
        ground
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_grows_the_same_place() {
        let (a, b) = (Clearing::new(7), Clearing::new(7));
        assert_eq!(a.placements.len(), b.placements.len());
        for (p, q) in a.placements.iter().zip(&b.placements) {
            assert_eq!((p.kind, p.variant, p.at), (q.kind, q.variant, q.at));
        }
    }

    #[test]
    fn the_path_to_the_heart_tree_is_open() {
        let clearing = Clearing::new(7);
        let mut feet = clearing.spawn.y;
        for i in 0..470 {
            let z = -i as f32 * 0.1;
            let x = clearing.terrain.path_x(z);
            let floor = clearing.floor(x, z, feet);
            assert!((floor - feet).abs() <= 0.5, "step of {} at z = {z}", floor - feet);
            feet = floor;
            for solid in &clearing.solids {
                let gap = solid.at.distance(vec2(x, z)) - solid.radius;
                assert!(gap > 0.4, "blocked at z = {z}");
            }
        }
    }
}
