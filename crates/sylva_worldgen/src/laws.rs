//! Beyond the First Tree every region has a law of its own, then two, then three, by the seed of
//! the world alone. A law changes what one does there, not a number. The rules are in
//! `sylva_sim/src/laws.rs`, the words in the client.

use crate::noise::hash;
use crate::terrain::{RegionId, Terrain};

/// One law. The three that make blows carry a seed are one kind: a region has at most one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Law {
    /// Two guardians keep the heart-tree.
    Twins,
    /// The fallen get up again, unless a reaction felled them.
    Rising,
    /// It is always night.
    Night,
    /// Flasks and springs heal nothing, a perfect dodge does.
    Thirst,
    /// Blows carry a seed: frost, thorns or gales.
    Chill,
    Briar,
    Squall,
    /// The fallen burst a moment later.
    Burst,
    /// Breath comes back only to who stands still.
    Still,
    /// The ground rises under whoever stays in one place while fighting.
    Restless,
}

impl Law {
    pub const ALL: [Law; 10] = [Law::Twins, Law::Rising, Law::Night, Law::Thirst, Law::Chill, Law::Briar, Law::Squall, Law::Burst, Law::Still, Law::Restless];

    /// Those with a seed on the blows of enemies.
    const BLOWS: [Law; 3] = [Law::Chill, Law::Briar, Law::Squall];

    /// Whether they cannot hold together: they would ask the opposite of each other.
    pub(crate) fn clashes(self, other: Law) -> bool {
        self == other
            || Law::BLOWS.contains(&self) && Law::BLOWS.contains(&other)
            || matches!((self, other), (Law::Still, Law::Restless) | (Law::Restless, Law::Still))
    }
}

/// The laws of one place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Laws(u16);

impl Laws {
    pub fn has(self, law: Law) -> bool {
        self.0 & 1 << law as u16 != 0
    }

    pub fn with(mut self, law: Law) -> Self {
        self.0 |= 1 << law as u16;
        self
    }

    pub fn and(self, other: Laws) -> Self {
        Self(self.0 | other.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn iter(self) -> impl Iterator<Item = Law> {
        Law::ALL.into_iter().filter(move |law| self.has(*law))
    }
}

/// The last distance from the start without a law: that of the First Tree. Then one law, two from
/// this distance, and three from this one.
pub const LAWLESS: u32 = crate::first_tree::FAR_AWAY as u32;
const TWO: u32 = LAWLESS + 3;
const THREE: u32 = LAWLESS + 5;

/// How many laws a region this far from the start has.
pub fn count(far: u32) -> usize {
    match far {
        far if far <= LAWLESS => 0,
        far if far < TWO => 1,
        far if far < THREE => 2,
        _ => 3,
    }
}

impl Terrain {
    /// The laws of a region.
    pub fn laws(&self, region: RegionId) -> Laws {
        let wanted = count(self.far(region));
        let mut laws = Laws::default();
        let mut tries = 0;
        while laws.len() < wanted && tries < 64 {
            // Each family as likely as any other: the three blows share one place.
            let family = (hash(region.x, region.y, self.seed.wrapping_add(1300 + tries)) * 8.0) as usize;
            let law = match family {
                0 => Law::Twins,
                1 => Law::Rising,
                2 => Law::Night,
                3 => Law::Thirst,
                4 => Law::BLOWS[(hash(region.x, region.y, self.seed.wrapping_add(1399)) * 3.0) as usize % 3],
                5 => Law::Burst,
                6 => Law::Still,
                _ => Law::Restless,
            };
            if !laws.iter().any(|other| other.clashes(law)) {
                laws = laws.with(law);
            }
            tries += 1;
        }
        laws
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laws_start_beyond_the_first_tree_and_come_from_the_seed_only() {
        let land = Terrain { seed: 7 };
        assert!(land.laws(RegionId::new(6, -6)).is_empty());
        assert_eq!(land.laws(RegionId::new(7, 0)).len(), 1);
        assert_eq!(land.laws(RegionId::new(-9, 3)).len(), 2);
        assert_eq!(land.laws(RegionId::new(2, 15)).len(), 3);
        for x in 7..40 {
            for y in [-3, 0, 8] {
                let id = RegionId::new(x, y);
                let laws = land.laws(id);
                assert_eq!(laws, Terrain { seed: 7 }.laws(id));
                assert_eq!(laws.len(), count(land.far(id)));
                assert!(laws.iter().filter(|law| Law::BLOWS.contains(law)).count() <= 1);
                assert!(!(laws.has(Law::Still) && laws.has(Law::Restless)));
            }
        }
        // All of them are met somewhere.
        let met = (7..80).flat_map(|x| (-4..4).map(move |y| RegionId::new(x, y))).fold(Laws::default(), |all, id| all.and(land.laws(id)));
        assert_eq!(met.len(), Law::ALL.len());
    }
}
