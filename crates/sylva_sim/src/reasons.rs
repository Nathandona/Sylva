//! Reasons to go one way and not another: the seed a region's guardian keeps. What is where comes
//! from the seed of the world alone (`sylva_worldgen::gifts`), this gives it out.

use crate::{
    Place, Player,
    arms::{Arms, Seed},
    loot::{Fallen, Gift},
    region::Regions,
};
use bevy_ecs::prelude::*;
use sylva_worldgen::{RegionId, SeedKind, Terrain};

impl From<SeedKind> for Seed {
    fn from(kind: SeedKind) -> Self {
        match kind {
            SeedKind::Frost => Seed::Frost,
            SeedKind::Thorn => Seed::Thorn,
            SeedKind::Bloom => Seed::Bloom,
            SeedKind::Ember => Seed::Ember,
            SeedKind::Gale => Seed::Gale,
        }
    }
}

/// The seed the guardian of a region keeps.
pub fn held(terrain: &Terrain, region: RegionId) -> Option<Seed> {
    terrain.held_seed(region).map(Seed::from)
}

/// Whether some hero still misses this seed and it lies nowhere.
pub(crate) fn owed<'a, 'b>(seed: Seed, heroes: impl IntoIterator<Item = &'a Arms>, mut fallen: impl Iterator<Item = &'b Fallen>) -> bool {
    heroes.into_iter().any(|arms| !arms.found.has(seed)) && !fallen.any(|fallen| fallen.gift == Gift::Seed(seed))
}

/// The seed of a guardian that was beaten waits where it stood, for as long as a hero misses it:
/// whoever leaves without it, or quits, finds it there again.
pub(crate) fn waits(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, heroes: Query<&Arms, With<Player>>, fallen: Query<&Fallen>) {
    for site in place.0.sites() {
        let Some(seed) = held(&place.0.terrain, site.id).filter(|_| regions.tamed.contains(&site.id)) else { continue };
        let Some((_, at)) = site.lairs.iter().find(|(kind, _)| kind.guards()) else { continue };
        if owed(seed, &heroes, fallen.iter()) {
            commands.spawn(Fallen::new(Gift::Seed(seed), *at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// Five heart-trees can always be planted with three seeds or more: the two of the first region
    /// and those of the regions beside it.
    #[test]
    fn the_ending_can_always_be_reached() {
        for seed in 0..100 {
            let terrain = Terrain { seed };
            let mut found: Vec<Seed> = terrain.first_seeds().map(Seed::from).into();
            let beside = sylva_worldgen::gifts::BESIDE_HOME;
            for id in beside {
                assert_ne!(id, terrain.first_tree());
                let held = held(&terrain, id).expect("each has one");
                if !found.contains(&held) {
                    found.push(held);
                }
            }
            assert!(beside.len() + 1 >= crate::ending::TO_OPEN && found.len() >= crate::ending::KINDS, "seed {seed}: {found:?}");
        }
    }

    #[test]
    fn a_beaten_guardian_keeps_its_seed_until_it_is_taken() {
        let (mut app, hero, _) = arena();
        let east = RegionId::X;
        let at = app.world().resource::<Place>().0.terrain.heart(east);
        let seed = held(&app.world().resource::<Place>().0.terrain, east).unwrap();
        app.world_mut().resource_mut::<Place>().0.follow(&[at]);
        let lying = |app: &mut bevy_app::App| app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.gift == Gift::Seed(seed)).count();
        run(&mut app, 2);
        assert_eq!(lying(&mut app), 0, "its guardian still stands");
        app.world_mut().resource_mut::<Regions>().tamed.insert(east);
        app.world_mut().resource_mut::<Place>().0.follow(&[at]);
        run(&mut app, 3);
        assert_eq!(lying(&mut app), 1);
        app.world_mut().get_mut::<Arms>(hero).unwrap().found.toggle(seed);
        let taken: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Fallen>>().iter(app.world()).collect();
        taken.into_iter().for_each(|entity| { app.world_mut().despawn(entity); });
        run(&mut app, 3);
        assert_eq!(lying(&mut app), 0);
    }
}
