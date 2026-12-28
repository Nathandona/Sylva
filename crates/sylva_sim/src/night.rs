//! What only comes out in the dark: the strider, far from roads and heart-trees, at most one per
//! region and night. It leaves a piece of clothing that nothing of the day does. It is gone at dawn.
//! The clock is part of the rules for this only.

use crate::{
    Body, Intent, Place, Player,
    arms::Attack,
    fight::{Struck, Vitals},
    foe::{Brain, Foe, Mood, foe},
    hours::Clock,
    loot::{Fallen, Gift, Luck},
    movement::heading,
    wild::Quiet,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use std::collections::HashSet;
use sylva_worldgen::{Law, Dweller, RegionId, World, noise::hash, terrain::{CLOUD_LEVEL, WATER_LEVEL}};

/// How dark it must be for it to come, and how light for it to go.
pub const COMES: f32 = 1.6;
pub const GOES: f32 = 1.0;
/// How far from its heart-tree and from any road it keeps, and how close a hero must come.
pub const FROM_TREE: f32 = 90.0;
const TO_TREE: f32 = 190.0;
pub const FROM_ROAD: f32 = 22.0;
const WAKES: f32 = 85.0;
/// Nearer than this it claws, further it throws coals.
pub const THROWS: f32 = 3.4;
/// Seconds its body lies before it is gone.
const LIES: f32 = 5.0;

/// The strider of one region.
#[derive(Component, Clone, Copy)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Prowls(pub RegionId);

/// Regions and nights whose strider was beaten.
#[derive(Resource, Default)]
pub struct Beaten(HashSet<(RegionId, u32)>);

/// Where the strider of a region prowls on a night. The same for everyone in a world.
pub fn haunt(world: &World, region: RegionId, night: u32) -> Option<Vec3> {
    let land = world.terrain;
    // Nothing prowls the garden of the First Tree.
    if region == land.first_tree() {
        return None;
    }
    let heart = land.heart(region);
    let roll = |i: i32, what: i32| hash(region.x * 613 + i, land.seed.wrapping_add(8800 + what + night as i32 * 17), region.y * 331);
    (0..200).find_map(|i| {
        let p = heart + Vec2::from_angle(roll(i, 1) * std::f32::consts::TAU) * (FROM_TREE + roll(i, 2) * (TO_TREE - FROM_TREE));
        let height = land.surface(p.x, p.y);
        let shape = land.shape(p.x, p.y);
        let dry = height > WATER_LEVEL + 0.2 && (shape.clouds < 0.5 || height > CLOUD_LEVEL + 1.0) && shape.river > 3.0;
        let flat = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().all(|way| (land.surface(p.x + way.x * 2.0, p.y + way.y * 2.0) - height).abs() < 0.8);
        (land.region(p) == region && shape.road > FROM_ROAD && dry && flat && !world.blocked(p, 1.5)).then(|| Vec3::new(p.x, height, p.y))
    })
}

#[allow(clippy::too_many_arguments)]
pub fn stir(
    mut commands: Commands,
    place: Res<Place>,
    clock: Res<Clock>,
    mut beaten: ResMut<Beaten>,
    heroes: Query<&Body, With<Player>>,
    mut prowling: Query<(Entity, &Prowls, &Body, &mut Vitals, Option<&Brain>)>,
    quiet: Option<Res<Quiet>>,
) {
    let night = clock.night();
    for (entity, Prowls(region), body, mut vitals, brain) in &mut prowling {
        vitals.never_returns();
        let far = heroes.iter().all(|hero| hero.at.distance(body.at) > 120.0);
        let resting = brain.is_none_or(|brain| brain.mood == Mood::Rest);
        if vitals.is_down() {
            beaten.0.insert((*region, night));
        }
        let lit = clock.dark() < GOES && !place.0.terrain.laws(*region).has(Law::Night);
        if vitals.down > LIES || !vitals.is_down() && (lit || far && resting) {
            commands.entity(entity).despawn();
        }
    }
    if quiet.is_some() {
        return;
    }
    // Looked for from the regions the heroes are in, not from all those around.
    let mut regions: Vec<RegionId> = heroes.iter().filter(|hero| !sylva_worldgen::roots::within(hero.at.xz())).map(|hero| place.0.terrain.region(hero.at.xz())).collect();
    regions.sort_by_key(|region| (region.x, region.y));
    regions.dedup();
    for region in regions {
        if clock.dark() < COMES && !place.0.terrain.laws(region).has(Law::Night) {
            continue;
        }
        if beaten.0.contains(&(region, night)) || prowling.iter().any(|(_, prowls, ..)| prowls.0 == region) {
            continue;
        }
        let Some(at) = haunt(&place.0, region, night) else { continue };
        // Only once somebody is close, or it would stand in ground that is not there yet.
        if heroes.iter().all(|hero| hero.at.xz().distance(at.xz()) > WAKES) {
            continue;
        }
        let dice = 6007 + night * 31 + (region.x * 31 + region.y * 1009).unsigned_abs();
        let mut strider = commands.spawn((foe(Dweller::Strider, at, dice), Prowls(region)));
        strider.insert(Body { yaw: heading((place.0.terrain.heart(region) - at.xz()).normalize_or(Vec2::Y)), ..Body::new(at) });
    }
}

/// From afar it throws what burns in its lantern.
pub fn lob(mut striders: Query<(&Body, &mut Intent), With<Prowls>>, heroes: Query<&Body, With<Player>>) {
    for (body, mut intent) in &mut striders {
        let near = heroes.iter().map(|hero| hero.at.distance(body.at)).fold(f32::MAX, f32::min);
        if intent.attack && near > THROWS {
            intent.art = Some(Attack::Coals);
        } else if intent.attack {
            intent.art = None;
        }
    }
}

/// What it leaves: a piece of clothing with the moon's charm.
pub fn leave(mut commands: Commands, mut struck: MessageReader<Struck>, mut luck: ResMut<Luck>, strider: Query<(&Body, &Foe)>) {
    for hit in struck.read().filter(|hit| hit.deadly) {
        if let Ok((body, Foe(Dweller::Strider))) = strider.get(hit.victim) {
            commands.spawn(Fallen::new(Gift::Wear(luck.moonlit()), body.at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arms::Seeds, loot::Fallen, testing::*, wear::Charm};
    use bevy_app::App;
    use sylva_worldgen::HOME;

    /// An arena at night, with the hero beside the haunt of the first region.
    fn night() -> (App, Entity, Vec3) {
        let (mut app, hero, _) = arena();
        app.world_mut().remove_resource::<Quiet>();
        app.insert_resource(Clock::at(0.0));
        let night = app.world().resource::<Clock>().night();
        let at = haunt(&app.world().resource::<Place>().0, HOME, night).expect("a haunt");
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(at + Vec3::X * 40.0);
        run(&mut app, 2);
        (app, hero, at)
    }

    fn striders(app: &mut App) -> Vec<Entity> {
        app.world_mut().query_filtered::<Entity, With<Prowls>>().iter(app.world()).collect()
    }

    #[test]
    fn it_keeps_far_from_trees_and_roads() {
        let world = World::new(7);
        let at = haunt(&world, HOME, 1).unwrap();
        assert_eq!(haunt(&world, HOME, 1), Some(at));
        assert!(at.xz().distance(world.terrain.heart(HOME)) >= FROM_TREE - 1.0);
        assert!(world.terrain.shape(at.x, at.z).road > FROM_ROAD);
    }

    #[test]
    fn it_comes_in_the_dark_and_goes_at_dawn() {
        let (mut app, _, _) = night();
        assert_eq!(striders(&mut app).len(), 1);
        app.insert_resource(Clock::at(0.5));
        run(&mut app, 2);
        assert!(striders(&mut app).is_empty());
    }

    #[test]
    fn beaten_it_leaves_the_moon_and_does_not_come_back_that_night() {
        let (mut app, hero, _) = night();
        let strider = striders(&mut app)[0];
        app.world_mut().get_mut::<Vitals>(strider).unwrap().health = 0.0;
        app.world_mut().write_message(Struck { by: hero, victim: strider, at: Vec3::ZERO, towards: Vec2::Y, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
        run(&mut app, (LIES * 60.0) as usize + 60);
        assert!(striders(&mut app).is_empty());
        let moon = app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| matches!(fallen.gift, Gift::Wear(piece) if piece.charm == Some(Charm::Moon))).count();
        assert_eq!(moon, 1);
    }

    #[test]
    fn one_night_holds_its_midnight() {
        let at = |played: f64| Clock { played, held: None }.night();
        let midnight = Clock::at(0.0).played;
        assert_eq!(at(midnight - 200.0), at(midnight + 200.0));
        assert_eq!(at(midnight + crate::hours::DAY), at(midnight) + 1);
    }
}
