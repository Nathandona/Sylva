//! What there is to do next, in one line. It is read from the state of the world and nothing else,
//! so whoever skips ahead is told what comes after what they did.

use crate::{Body, region::Regions, risk::Rested};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use sylva_worldgen::{Biome, HOME, RegionId, Terrain};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    /// Nobody has been to the first great tree yet.
    Road,
    /// One has, and has not rested there.
    Rest,
    /// Its guardian still stands.
    Guardian,
    /// A heart-seed waits to be planted.
    Plant,
    /// On to a great tree that is still wild, this way from the one planted last. If what its region
    /// holds was told, which one it is, and whether its wanted is still there.
    Next { biome: Biome, way: Vec2, told: Option<(RegionId, bool)> },
}

/// The goal for a hero who stands at `at` and carries `hearts` heart-seeds. None once a seed grows
/// in the First Tree.
pub fn goal(terrain: &Terrain, regions: &Regions, hearts: u32, at: Vec3) -> Option<Goal> {
    let first = terrain.first_tree();
    if regions.planted(first).is_some() {
        return None;
    }
    if hearts > 0 {
        return Some(Goal::Plant);
    }
    let here = terrain.region(at.xz());
    let wild = |id: RegionId| regions.planted(id).is_none();
    // The tree one stands by if it was reached, or else the first of all until a seed grows.
    let near = Some(here).filter(|id| *id != first && regions.reached.contains(id) && wild(*id));
    if let Some(tree) = near.or_else(|| regions.all_planted().next().is_none().then_some(HOME)) {
        let tamed = regions.tamed.contains(&tree);
        return Some(match () {
            _ if tamed => Goal::Plant,
            _ if !regions.reached.contains(&tree) => Goal::Road,
            _ if tree == HOME && !regions.rested.contains(&tree) => Goal::Rest,
            _ => Goal::Guardian,
        });
    }
    let from = regions.in_order().last().map_or(HOME, |(id, _)| id);
    let next = (1..=8).find_map(|ring: i32| {
        let around = (-ring..=ring).flat_map(|z| (-ring..=ring).map(move |x| from + RegionId::new(x, z)));
        let open = around.filter(|id| (*id - from).abs().max_element() == ring && *id != first && wild(*id));
        open.min_by(|a, b| terrain.heart(*a).distance(terrain.heart(from)).total_cmp(&terrain.heart(*b).distance(terrain.heart(from))))
    })?;
    let told = regions.tells(next).then(|| (next, !regions.hunted.contains(&next)));
    Some(Goal::Next { told, biome: terrain.biome(next), way: (terrain.heart(next) - terrain.heart(from)).normalize_or(Vec2::NEG_Y) })
}

/// Keeps in mind where heroes have rested.
pub(crate) fn remember(place: Res<crate::Place>, mut regions: ResMut<Regions>, mut rested: MessageReader<Rested>, heroes: Query<&Body>) {
    for rest in rested.read() {
        if let Ok(body) = heroes.get(rest.who) {
            let region = place.0.terrain.region(body.at.xz());
            if !regions.rested.contains(&region) {
                regions.rested.insert(region);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arms::Seed;

    #[test]
    fn each_thing_done_tells_the_next() {
        let terrain = Terrain { seed: 7 };
        let mut regions = Regions::default();
        let home = terrain.heart(HOME);
        let home = Vec3::new(home.x, 0.0, home.y);
        let ask = |regions: &Regions, hearts| goal(&terrain, regions, hearts, home);
        assert_eq!(ask(&regions, 0), Some(Goal::Road));
        regions.reached.insert(HOME);
        assert_eq!(ask(&regions, 0), Some(Goal::Rest));
        regions.rested.insert(HOME);
        assert_eq!(ask(&regions, 0), Some(Goal::Guardian));
        regions.tamed.insert(HOME);
        assert_eq!(ask(&regions, 1), Some(Goal::Plant));
        regions.plant(HOME, Seed::Frost);
        let Some(Goal::Next { way, biome, told }) = ask(&regions, 0) else { panic!("{:?}", ask(&regions, 0)) };
        assert!((way.length() - 1.0).abs() < 1e-3);
        assert!(told.is_some(), "one has rested at the first tree, beside it");
        // By a tree that was reached elsewhere, it is that one's turn.
        let east = RegionId::X;
        regions.reached.insert(east);
        let at = terrain.heart(east);
        assert_eq!(goal(&terrain, &regions, 0, Vec3::new(at.x, 0.0, at.y)), Some(Goal::Guardian));
        assert_ne!(biome, Biome::OldForest, "seed 7 has its clouds or its canyon next door: {way}");
    }

    #[test]
    fn whoever_skips_ahead_is_not_sent_back() {
        let terrain = Terrain { seed: 7 };
        let mut regions = Regions::default();
        // The guardian was beaten without the tree ever being counted as reached.
        regions.tamed.insert(HOME);
        assert_eq!(goal(&terrain, &regions, 0, Vec3::ZERO), Some(Goal::Plant));
    }
}
