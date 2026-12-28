//! What each region holds, by the seed of the world alone: the seed its guardian keeps, and the one
//! who is wanted there. The rules give them out (`sylva_sim`), the map tells of them.

use crate::noise::hash;
use crate::site::Dweller;
use crate::terrain::{Biome, HOME, RegionId, Terrain};
use glam::{IVec2, ivec2};

/// A seed, as the world knows of it. The rules have their own of the same names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeedKind {
    Frost,
    Thorn,
    Bloom,
    Ember,
    Gale,
}

impl SeedKind {
    pub const ALL: [SeedKind; 5] = [SeedKind::Frost, SeedKind::Thorn, SeedKind::Bloom, SeedKind::Ember, SeedKind::Gale];
}

/// The one rule of someone wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Odd {
    Bursts,
    Plated,
    Twins,
    Thief,
    Venom,
    Gusty,
    Shield,
    Caller,
}

impl Odd {
    pub const ALL: [Odd; 8] = [Odd::Bursts, Odd::Plated, Odd::Twins, Odd::Thief, Odd::Venom, Odd::Gusty, Odd::Shield, Odd::Caller];
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub name: String,
    pub kind: Dweller,
    pub odd: Odd,
}

/// The regions the roads of the first one lead to.
pub const BESIDE_HOME: [IVec2; 4] = [ivec2(0, -1), ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1)];

const NAMES: [&str; 16] = ["Ash", "Bram", "Cinder", "Dusk", "Fern", "Gall", "Hazel", "Iron", "Moss", "Rook", "Sorrel", "Tansy", "Vetch", "Wick", "Yarrow", "Burr"];
const ENDS: [&str; 10] = ["jaw", "back", "eye", "tooth", "hide", "claw", "horn", "knot", "foot", "root"];

/// How well a seed goes with a land, to choose which of the neighbours holds it.
fn suits(seed: SeedKind, biome: Biome) -> u32 {
    use SeedKind::*;
    match (seed, biome) {
        (Gale, Biome::CloudSea) => 8,
        (Gale, _) => 0,
        (Ember, Biome::RedCanyon) | (Bloom, Biome::Hollow) => 4,
        (Thorn, Biome::OldForest | Biome::RedCanyon) | (Bloom, Biome::OldForest) | (Frost, Biome::OldForest | Biome::CloudSea) => 3,
        _ => 1,
    }
}

impl Terrain {
    /// The two seeds the chests of the first region hold: the one on the way of a new hero, then
    /// the one in a chest of the glade.
    pub fn first_seeds(&self) -> [SeedKind; 2] {
        let mut seeds = [SeedKind::Ember, SeedKind::Frost, SeedKind::Thorn];
        seeds.rotate_left(crate::first_seed(self.seed));
        [seeds[0], seeds[1]]
    }

    /// What the four regions beside the first hold: all different, with every seed the first one
    /// does not give among them, each where it suits the land as far as that goes.
    fn beside_home(&self) -> [SeedKind; 4] {
        let first = self.first_seeds();
        let missing = SeedKind::ALL.into_iter().filter(|seed| !first.contains(seed));
        let biomes = BESIDE_HOME.map(|id| self.biome(id));
        let mut best = ([SeedKind::Frost; 4], 0.0);
        for pick in 0..SeedKind::ALL.len().pow(4) {
            let seeds = [0, 1, 2, 3].map(|i| SeedKind::ALL[pick / SeedKind::ALL.len().pow(i) % SeedKind::ALL.len()]);
            let different = (0..4).all(|i| !seeds[..i].contains(&seeds[i]));
            if !different || missing.clone().any(|seed| !seeds.contains(&seed)) {
                continue;
            }
            // Of two lands of clouds, the one behind the heart-tree: it is the first one sees.
            let behind = if seeds[0] == SeedKind::Gale { 1.0 } else { 0.0 };
            let score = behind + (0..4).map(|i| suits(seeds[i], biomes[i]) as f32).sum::<f32>() + hash(pick as i32, self.seed + 930, 1) * 0.5;
            if score > best.1 {
                best = (seeds, score);
            }
        }
        best.0
    }

    /// The seed the guardian of a region keeps. None in the first region, whose seeds lie in chests,
    /// nor at the First Tree.
    pub fn held_seed(&self, id: RegionId) -> Option<SeedKind> {
        use SeedKind::*;
        if id == HOME || id == self.first_tree() {
            return None;
        }
        if let Some(i) = BESIDE_HOME.iter().position(|beside| *beside == id) {
            return Some(self.beside_home()[i]);
        }
        let among: [SeedKind; 4] = match self.biome(id) {
            Biome::CloudSea => [Gale, Gale, Frost, Bloom],
            Biome::RedCanyon => [Ember, Ember, Thorn, Gale],
            Biome::Hollow => [Bloom, Bloom, Frost, Thorn],
            _ => [Thorn, Bloom, Frost, Ember],
        };
        Some(among[(hash(id.x, self.seed + 931, id.y) * 4.0) as usize % 4])
    }

    /// Who is wanted in a region: nobody in the first one, nor at the First Tree.
    pub fn wanted(&self, id: RegionId) -> Option<Wanted> {
        if id == HOME {
            return None;
        }
        // Never a whirl: it feeds on fire and sweeps shots aside, and a staff alone cannot win.
        let folk: Vec<Dweller> = self.character(id)?.folk().iter().copied().filter(|kind| *kind != Dweller::Whirl).collect();
        let roll = |salt: i32, among: usize| (hash(id.x, self.seed + 940 + salt, id.y) * among as f32) as usize % among;
        let kind = folk[roll(2, folk.len())];
        let odd = match Odd::ALL[roll(3, Odd::ALL.len())] {
            // A whirl about them would be too much for a staff: these two fly or burrow already.
            Odd::Gusty if matches!(kind, Dweller::Crane | Dweller::Lizard) => Odd::Thief,
            odd => odd,
        };
        Some(Wanted { name: format!("{}{}", NAMES[roll(0, NAMES.len())], ENDS[roll(1, ENDS.len())]), kind, odd })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seed_is_near_the_start() {
        for seed in 0..200 {
            let land = Terrain { seed };
            let first = land.first_seeds();
            assert_ne!(first[0], first[1], "seed {seed}");
            let beside = BESIDE_HOME.map(|id| land.held_seed(id).unwrap());
            assert!((0..4).all(|i| !beside[..i].contains(&beside[i])), "seed {seed}: {beside:?}");
            assert!(SeedKind::ALL.iter().all(|kind| first.contains(kind) || beside.contains(kind)), "seed {seed}: {first:?} {beside:?}");
            // Above the clouds, the wind.
            assert_eq!(land.held_seed(ivec2(0, -1)), Some(SeedKind::Gale), "seed {seed}");
        }
    }

    #[test]
    fn who_is_wanted_follows_from_the_seed() {
        let land = Terrain { seed: 7 };
        assert!(land.wanted(HOME).is_none() && land.wanted(land.first_tree()).is_none());
        assert!(land.held_seed(HOME).is_none() && land.held_seed(land.first_tree()).is_none());
        let mut rules = Vec::new();
        for y in -3..=3 {
            for x in -3..=3 {
                let id = ivec2(x, y);
                let Some(wanted) = land.wanted(id) else { continue };
                assert_eq!(Some(&wanted), land.wanted(id).as_ref());
                assert!(land.character(id).unwrap().folk().contains(&wanted.kind));
                if !rules.contains(&wanted.odd) {
                    rules.push(wanted.odd);
                }
            }
        }
        assert!(rules.len() >= 6, "{rules:?}");
    }
}
