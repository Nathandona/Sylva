//! Columns of rising air, which carry whoever glides into them. They stand where the land falls
//! away, so a cliff is a way up as well as a way down: beside the chains of islands, in the void by
//! each heart-tree above the clouds, at the foot of massifs and of tall cliffs.

use crate::isles::REACH;
use crate::noise::{Rng, hash};
use crate::terrain::{Biome, CLOUD_LEVEL, RegionId, Terrain, WATER_LEVEL};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How many a region has, at most. Regions have at least three where the land allows it.
const MOST: usize = 6;
const WANTED: usize = 3;
/// Its radius, and how far above what it serves it lets go.
const RADIUS: f32 = 6.0;
const OVER: f32 = 14.0;
/// A drop this high is a cliff worth a way up.
const CLIFF: f32 = 5.0;
/// Where no cliff is found, one rises this high above open ground.
const ALONE: f32 = 20.0;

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
        if id == self.first_tree() {
            return Vec::new();
        }
        let mut drafts = Vec::new();
        if self.biome(id) == Biome::CloudSea {
            self.cloud_drafts(id, &mut drafts);
        } else {
            self.massif_drafts(id, &mut drafts);
            self.cliff_drafts(id, &mut drafts);
        }
        drafts.truncate(MOST);
        drafts
    }

    fn draft(&self, at: Vec2, top: f32) -> Option<Draft> {
        let shape = self.shape(at.x, at.y);
        let foot = if shape.clouds > 0.55 { shape.height.max(CLOUD_LEVEL) } else { self.surface(at.x, at.y).max(WATER_LEVEL) };
        (shape.road > RADIUS + 3.0).then_some(Draft { at: Vec3::new(at.x, foot, at.y), radius: RADIUS, top: top.max(foot + ALONE) })
    }

    fn cloud_drafts(&self, id: RegionId, drafts: &mut Vec<Draft>) {
        // One in the void beside the heart-tree.
        let at = self.heart(id) + self.void_way(id).normalize() * 42.0;
        drafts.push(Draft { at: Vec3::new(at.x, CLOUD_LEVEL, at.y), radius: 7.0, top: CLOUD_LEVEL + 60.0 });
        let isles = self.isles(id);
        // Beside an island, where none of them is overhead.
        let beside = |isle: &crate::Isle, drafts: &mut Vec<Draft>| {
            let spot = (0..24).map(|i| isle.at + Vec2::from_angle(i as f32 * 2.4) * (isle.radius + RADIUS + 4.0 + (i / 8) as f32 * 6.0)).find_map(|p| {
                let clear = isles.iter().all(|other| {
                    let (middle, reach) = other.bounds();
                    middle.distance(p) > reach + RADIUS + 1.0
                });
                self.draft(p, isle.top + OVER).filter(|_| clear)
            });
            drafts.extend(spot);
        };
        for chain in [0, 1] {
            if let Some(isle) = isles.iter().find(|isle| isle.chain == (chain, 0)) {
                beside(isle, drafts);
            }
        }
        if drafts.len() < WANTED {
            if let Some(isle) = isles.iter().filter(|isle| isle.chain.0 == 0).next_back() {
                beside(isle, drafts);
            }
        }
    }

    /// Around the foot of the massif of this region, high enough to glide onto its crown.
    fn massif_drafts(&self, id: RegionId, drafts: &mut Vec<Draft>) {
        let Some(massif) = self.massif(id) else { return };
        let Some(summit) = self.summit(&massif) else { return };
        let high = self.surface(summit.x, summit.y);
        let start = hash(id.x, self.seed + 630, id.y) * std::f32::consts::TAU;
        for side in 0..WANTED {
            // Three sides of it, each looked at further and further round until a place is found.
            let found = (0..24).find_map(|turn| {
                let way = Vec2::from_angle(start + side as f32 * 2.1 + turn as f32 * 0.27);
                let out = (2..80).map(|i| i as f32 * 4.0).find(|out| {
                    let p = summit + way * *out;
                    self.shape(p.x, p.y).crag < 3.0
                })?;
                let at = summit + way * (out + RADIUS);
                let top = high + (at.distance(summit) / REACH).max(OVER);
                self.draft(at, top).filter(|draft| draft.at.y < high - 15.0 && drafts.iter().all(|other| other.at.xz().distance(at) > 30.0))
            });
            drafts.extend(found);
        }
    }

    /// At the foot of the tallest cliffs around, or else over open ground.
    fn cliff_drafts(&self, id: RegionId, drafts: &mut Vec<Draft>) {
        let mut rng = Rng::new((hash(id.x, self.seed + 631, id.y) * 16_000_000.0) as u32 + 1);
        let heart = self.heart(id);
        let apart = |drafts: &[Draft], p: Vec2| drafts.iter().all(|draft| draft.at.xz().distance(p) > 45.0);
        for least in [CLIFF, 0.0] {
            for _ in 0..90 {
                if drafts.len() >= WANTED {
                    return;
                }
                let p = heart + Vec2::from_angle(rng.angle()) * rng.range(55.0, 190.0);
                if !apart(drafts, p) || self.region(p) != id {
                    continue;
                }
                let here = self.height(p.x, p.y);
                let over = (0..8).map(|i| p + Vec2::from_angle(i as f32 * 0.7854) * (RADIUS + 4.0)).map(|q| self.height(q.x, q.y)).fold(here, f32::max);
                if over - here < least || here < WATER_LEVEL {
                    continue;
                }
                let top = if least > 0.0 { over + OVER } else { here + ALONE };
                drafts.extend(self.draft(p, top));
            }
        }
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

    #[test]
    fn regions_have_a_few_and_none_on_a_road() {
        for seed in 0..6 {
            let land = Terrain { seed };
            for id in [ivec2(0, -1), ivec2(1, 0), ivec2(-1, 0), ivec2(1, 1), ivec2(0, 0)] {
                let drafts = land.drafts(id);
                assert!((WANTED..=MOST).contains(&drafts.len()), "seed {seed}, {id}: {}", drafts.len());
                for draft in &drafts {
                    assert!((5.0..=8.0).contains(&draft.radius) && draft.top > draft.at.y + 8.0);
                    assert!(land.shape(draft.at.x, draft.at.z).road > draft.radius, "seed {seed}, {id}: on a road");
                }
                for isle in land.isles(id) {
                    let (middle, reach) = isle.bounds();
                    assert!(drafts.iter().all(|draft| draft.at.xz().distance(middle) > reach * 0.9 + draft.radius), "seed {seed}, {id}: one would rise into an island");
                }
            }
        }
    }

    /// Each island, and each chest up high, is a glide away from a draft or from a higher one.
    #[test]
    fn everything_high_can_be_reached() {
        const MARGIN: f32 = 4.5;
        for seed in 0..20 {
            let land = Terrain { seed };
            for id in [ivec2(0, -1), ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(2, 1)] {
                let (drafts, isles) = (land.drafts(id), land.isles(id));
                let from_draft = |at: Vec2, high: f32| drafts.iter().any(|draft| draft.top - high > 1.0 && (draft.at.xz().distance(at) - draft.radius).max(0.0) < (draft.top - high) * MARGIN);
                let mut reached: Vec<&crate::Isle> = Vec::new();
                // The highest first.
                let mut order: Vec<&crate::Isle> = isles.iter().filter(|isle| isle.span.is_none()).collect();
                order.sort_by(|a, b| b.top.total_cmp(&a.top));
                for isle in order {
                    let from_higher = reached.iter().any(|high| high.at.distance(isle.at) - high.radius - isle.radius < (high.top - isle.top) * MARGIN);
                    // Over an arch, from the one it leads to.
                    let walked = isles.iter().filter_map(|arch| arch.span.map(|end| (arch.at, end, arch.top))).any(|(a, b, top)| top == isle.top && (a.distance(isle.at) < isle.radius || b.distance(isle.at) < isle.radius) && !reached.is_empty());
                    assert!(from_higher || walked || from_draft(isle.at + Vec2::ZERO, isle.top), "seed {seed}, {id}: the island at {} at {} is out of reach", isle.at, isle.top);
                    reached.push(isle);
                }
                if isles.is_empty()
                    && let Some(summit) = land.massif(id).and_then(|massif| land.summit(&massif))
                {
                    assert!(from_draft(summit, land.surface(summit.x, summit.y)), "seed {seed}, {id}: the crown is out of reach");
                }
            }
        }
    }
}
