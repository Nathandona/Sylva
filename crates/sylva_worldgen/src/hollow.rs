//! The ground of the mushroom hollow: a land sunk below the others, of wide bowls with still pools
//! at their bottom and terraces of half a metre that climb their sides. Roads run along the floor.

use crate::noise::{lerp, smoothstep, value};
use crate::terrain::{RegionId, Terrain, VOXEL};
use glam::{IVec2, Vec2, ivec2};

/// How far under the swell of the land the floor lies, in metres.
const SUNK: f32 = 2.5;
/// How high the sides of the bowls rise above their floor.
const SIDES: f32 = 9.0;
/// Where the noise that makes them is lowest, then where the rim is reached.
const BOWL: (f32, f32) = (0.36, 0.72);
/// Pools lie under this much of that noise, and where a second one is over this.
const POOL_LOW: f32 = 0.44;
const POOL: f32 = 0.56;

/// How much of each character of the hollow that moves the land is at a point, 0 to 1.
#[derive(Clone, Copy, Default)]
pub(crate) struct Damp {
    /// Lantern pools: wider and flatter, with more water.
    pub pools: f32,
    /// Coral terraces: the sides are steeper, cut in ledges.
    pub coral: f32,
}

impl Terrain {
    /// The mushroom hollow that is two roads from the start, never the first region walked into.
    pub fn first_hollow(&self) -> RegionId {
        [ivec2(1, 1), ivec2(-1, 1)][(crate::noise::hash(5, self.seed + 514, 3) * 2.0) as usize % 2]
    }

    /// Height of the ground of the hollow, whether this is the face of a ledge, and whether a pool
    /// lies here.
    pub(crate) fn hollow_ground(&self, p: Vec2, road: f32, from_heart: f32, heart: Vec2, damp: &Damp) -> (f32, f32, bool) {
        let floor = self.swell(p) - SUNK;
        let n = value(p.x / 64.0, p.y / 64.0, self.seed + 140) * 0.72 + value(p.x / 23.0, p.y / 23.0, self.seed + 141) * 0.28;
        let mut rise = smoothstep(BOWL.0, BOWL.1, n) * SIDES * (1.0 - damp.pools * 0.6);
        // Ledges of the coral terraces: flat shelves with a short face between them.
        let shelf = rise / 2.0;
        let cut = (shelf.floor() + smoothstep(0.7, 0.9, shelf.fract())) * 2.0;
        rise = lerp(rise, cut, damp.coral);
        let steep = damp.coral * if (0.68..0.92).contains(&shelf.fract()) && shelf > 0.3 { 1.0 } else { 0.0 };
        let open = smoothstep(3.0, 14.0, road);
        let calm = smoothstep(20.0, 46.0, from_heart);
        let land = lerp(floor + 0.3, floor + rise, open);
        let glade = self.swell(heart) - SUNK + 1.0;
        let pool = road > 6.0 && calm == 1.0 && n < POOL_LOW + damp.pools * 0.12 && value(p.x * 0.06, p.y * 0.06, self.seed + 142) > POOL - damp.pools * 0.2;
        let height = lerp(glade, land, calm).max(0.6);
        // Cut in terraces low enough to walk up.
        let height = (height / (VOXEL * 2.0)).round() * VOXEL * 2.0;
        (height, steep * open * calm, pool)
    }

    /// The regions of the hollow that are closest to the start, for tests and views.
    pub fn hollows_near(&self, reach: i32) -> impl Iterator<Item = IVec2> + '_ {
        (-reach..=reach)
            .flat_map(move |y| (-reach..=reach).map(move |x| RegionId::new(x, y)))
            .filter(|id| self.biome(*id) == crate::terrain::Biome::Hollow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{Biome, HOME};

    #[test]
    fn a_hollow_is_near_every_start() {
        for seed in 0..200 {
            let land = Terrain { seed };
            let id = land.first_hollow();
            assert!(land.far(id) <= 2 && id.abs().element_sum() == 2, "seed {seed}");
            assert_eq!(land.biome(id), Biome::Hollow, "seed {seed}");
            assert_ne!(id, land.first_tree());
            assert_ne!(id, HOME);
            assert_eq!(land.biome(land.first_canyon()), Biome::RedCanyon, "seed {seed}");
            let heart = land.heart(id);
            assert!(land.shape(heart.x, heart.y).hollow > 0.95, "seed {seed}: the hollow is not there");
        }
    }
}
