//! What kind of region each one is. Two regions of one biome do not look alike: each has a
//! character, chosen by the seed, with its own trees, ground, light, enemies and one landmark.

use crate::noise::hash;
use crate::site::Dweller;
use crate::terrain::{Biome, HOME, RegionId, Terrain};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Character {
    // Of the old forest.
    OldWood,
    BambooValley,
    Lakes,
    GiantRoots,
    Marsh,
    Ruins,
    // Above the clouds.
    WindyIsles,
    StoneArches,
    DrownedTemple,
    WhiteFields,
    // Of the red canyon.
    Mesas,
    DeepGorge,
    SaltFlats,
    Pillars,
    Oasis,
    // Of the mushroom hollow.
    Caps,
    Pools,
    Coral,
}

use Character::*;

const FOREST: [Character; 6] = [OldWood, BambooValley, Lakes, GiantRoots, Marsh, Ruins];
const CLOUDS: [Character; 4] = [WindyIsles, StoneArches, DrownedTemple, WhiteFields];
const CANYON: [Character; 5] = [Mesas, DeepGorge, SaltFlats, Pillars, Oasis];
const HOLLOW: [Character; 3] = [Caps, Pools, Coral];
/// Those of the forest where a journey may begin.
const CALM: [Character; 3] = [OldWood, BambooValley, Lakes];

impl Character {
    /// In this order, which is also the order of their looks in the client.
    pub const ALL: [Character; 18] = [OldWood, BambooValley, Lakes, GiantRoots, Marsh, Ruins, WindyIsles, StoneArches, DrownedTemple, WhiteFields, Mesas, DeepGorge, SaltFlats, Pillars, Oasis, Caps, Pools, Coral];

    pub fn biome(self) -> Biome {
        match self {
            OldWood | BambooValley | Lakes | GiantRoots | Marsh | Ruins => Biome::OldForest,
            WindyIsles | StoneArches | DrownedTemple | WhiteFields => Biome::CloudSea,
            Mesas | DeepGorge | SaltFlats | Pillars | Oasis => Biome::RedCanyon,
            Caps | Pools | Coral => Biome::Hollow,
        }
    }

    /// The one a biome had before there were others.
    pub fn plain(biome: Biome) -> Self {
        match biome {
            Biome::OldForest => OldWood,
            Biome::CloudSea => WindyIsles,
            Biome::RedCanyon => Mesas,
            Biome::Hollow => Caps,
        }
    }

    /// Who is met there, as often as written: only the kinds of its biome, in other shares.
    pub fn folk(self) -> &'static [Dweller] {
        use Dweller::{Bell as E, Boulder as B, Crane as C, Hollow as H, Glimmer as G, Lizard as L, Puffball as P, Ram as R, Shellcap as M, Scorpion as S, Thistle as T, Whirl as W};
        match self {
            OldWood => &[H, H, T, B],
            BambooValley => &[H, T, T, T],
            Lakes => &[T, T, H, B],
            GiantRoots => &[B, B, H, H],
            Marsh => &[H, H, H, T],
            Ruins => &[B, H, H, T],
            WindyIsles => &[C, C, E, R],
            StoneArches => &[R, R, C, E],
            DrownedTemple => &[E, E, C, R],
            WhiteFields => &[R, C, C, C],
            Mesas => &[S, S, L, W],
            DeepGorge => &[S, L, L, W],
            SaltFlats => &[L, L, S, W],
            Pillars => &[W, W, S, L],
            Oasis => &[S, S, S, L],
            Caps => &[M, M, P, G],
            Pools => &[G, P, G, M],
            Coral => &[P, M, P, G],
        }
    }
}

impl Terrain {
    /// The character of a region. The First Tree has none. Neighbours of one biome never share one:
    /// each biome walks its own list along the grid, in steps that no two neighbours can match.
    pub fn character(&self, id: RegionId) -> Option<Character> {
        if id == self.first_tree() {
            return None;
        }
        let biome = self.biome(id);
        Some(match biome {
            Biome::OldForest => {
                let list = self.shuffled(FOREST, 1);
                // The first glade is calm: whatever stood in its place takes the other's.
                let calm = CALM[(hash(5, self.seed + 901, 1) * 3.0) as usize % 3];
                let home = list[0];
                let chosen = list[(id.x + 2 * id.y).rem_euclid(6) as usize];
                match () {
                    _ if chosen == home => calm,
                    _ if chosen == calm => home,
                    _ => chosen,
                }
            }
            Biome::CloudSea => self.shuffled(CLOUDS, 2)[(id.x.rem_euclid(2) + 2 * id.y.rem_euclid(2)) as usize],
            Biome::RedCanyon => self.shuffled(CANYON, 3)[(id.x + 2 * id.y).rem_euclid(5) as usize],
            // Three kinds only: two neighbours on one diagonal may be alike.
            Biome::Hollow => self.shuffled(HOLLOW, 4)[(id.x + 2 * id.y).rem_euclid(3) as usize],
        })
    }

    /// A list in the order of this world.
    fn shuffled<const N: usize>(&self, mut list: [Character; N], salt: i32) -> [Character; N] {
        for i in (1..N).rev() {
            list.swap(i, (hash(i as i32, self.seed + 900, salt) * (i + 1) as f32) as usize % (i + 1));
        }
        list
    }

    /// The closest region of this character, going round the start in wider and wider squares.
    pub fn first_of(&self, character: Character) -> Option<RegionId> {
        (0..12i32)
            .flat_map(|ring| (-ring..=ring).flat_map(move |y| (-ring..=ring).map(move |x| RegionId::new(x, y))).filter(move |id| id.abs().max_element() == ring))
            .find(|id| *id != HOME && self.character(*id) == Some(character))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::ivec2;

    #[test]
    fn neighbours_of_one_biome_never_look_alike() {
        for seed in 0..60 {
            let land = Terrain { seed };
            for y in -6..6 {
                for x in -6..6 {
                    let id = ivec2(x, y);
                    for way in [ivec2(1, 0), ivec2(0, 1), ivec2(1, 1), ivec2(1, -1)] {
                        let (a, b) = (land.character(id), land.character(id + way));
                        let diagonal = way == ivec2(1, 1) && a.is_some_and(|a| a.biome() == Biome::Hollow);
                        assert!(a.is_none() || a != b || diagonal, "seed {seed}: {id} and {} are both {a:?}", id + way);
                    }
                }
            }
            assert!(CALM.contains(&land.character(HOME).unwrap()), "seed {seed}");
            assert_eq!(land.character(land.first_tree()), None);
            for character in Character::ALL {
                let id = land.first_of(character).unwrap_or_else(|| panic!("seed {seed}: no {character:?}"));
                assert_eq!(land.biome(id), character.biome());
            }
        }
    }
}
