//! Columns of rising air, which carry whoever glides into them. They stand where the land falls
//! away, so a cliff is a way up as well as a way down.

use crate::terrain::{Biome, CLOUD_LEVEL, RegionId, Terrain};
use glam::{Vec2, Vec3, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    /// The middle of its foot.
    pub at: Vec3,
    pub radius: f32,
    /// The height at which it lets go.
    pub top: f32,
}

impl Draft {
    pub fn holds(&self, p: Vec3) -> bool {
        (self.at.y..self.top).contains(&p.y) && self.at.xz().distance_squared(p.xz()) < self.radius * self.radius
    }
}

impl Terrain {
    /// The drafts of a region.
    pub fn drafts(&self, id: RegionId) -> Vec<Draft> {
        if self.biome(id) != Biome::CloudSea {
            return Vec::new();
        }
        // One in the void beside the heart-tree.
        let at: Vec2 = self.heart(id) + self.void_way(id).normalize() * 42.0;
        vec![Draft { at: Vec3::new(at.x, CLOUD_LEVEL, at.y), radius: 7.0, top: CLOUD_LEVEL + 60.0 }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::ivec2;

    #[test]
    fn every_void_has_a_draft() {
        for seed in 0..20 {
            let land = Terrain { seed };
            let draft = land.drafts(ivec2(0, -1))[0];
            assert!(land.surface(draft.at.x, draft.at.z) < CLOUD_LEVEL, "seed {seed}: it stands on the ground");
            assert!(draft.holds(draft.at + Vec3::Y) && !draft.holds(draft.at + Vec3::X * 8.0));
        }
    }
}
