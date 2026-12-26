//! What a region becomes. A guardian leaves a heart-seed, a hero plants it in the heart-tree, and
//! the seed chosen for it changes the ground, the enemies and the heroes, for good.
//!
//! To let another seed grow: `GROWS`, its rules below, a biome file and what stands on the ground
//! (`grown.rs` in the client).

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Seed},
    fight::{Struck, Vitals},
    foe::Foe,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;

/// Seeds that a heart-tree takes for now.
pub const GROWS: [Seed; 2] = [Seed::Frost, Seed::Bloom];
pub const TREE_REACH: f32 = 4.5;

/// Where bloom grows, an enemy that hurts a hero gives this much health to all those around it.
const MENDS: f32 = 14.0;
const MENDS_WITHIN: f32 = 8.0;

/// How close to its middle a great lotus heals, how fast, how much it holds, and how long it takes
/// to fill again.
pub const LOTUS_REACH: f32 = 1.3;
const LOTUS_HEALS: f32 = 12.0;
const LOTUS_HOLDS: f32 = 36.0;
const LOTUS_FILLS: f32 = 25.0;

/// The region everyone is in. Wild until something is planted.
#[derive(Resource, Default, Debug)]
pub struct Region {
    pub planted: Option<Seed>,
}

impl Region {
    /// The heart-tree, if this hero has something to plant there.
    pub fn awaits(&self, arms: &Arms, place: &Place) -> Option<Vec3> {
        (self.planted.is_none() && arms.heart).then_some(place.0.heart_tree)
    }
}

/// A heart-seed was just planted.
#[derive(Message, Clone, Copy, Debug)]
pub struct Planted {
    pub by: Entity,
    pub seed: Seed,
}

/// Heals whoever stands in it, friend or foe, until it is empty. Then it closes for a while.
#[derive(Component, Debug)]
pub struct Lotus {
    pub at: Vec3,
    left: f32,
    pub open: bool,
}

impl Lotus {
    /// How full it is, 0 to 1.
    pub fn full(&self) -> f32 {
        self.left / LOTUS_HOLDS
    }
}

pub fn plant(place: Res<Place>, mut region: ResMut<Region>, mut heroes: Query<(Entity, &Body, &mut Intent, &mut Arms, &Vitals), With<Player>>, mut news: MessageWriter<Planted>) {
    for (by, body, mut intent, mut arms, vitals) in &mut heroes {
        if intent.grow.is_none() {
            continue;
        }
        let Some(seed) = intent.grow.take() else { continue };
        let there = region.awaits(&arms, &place).is_some_and(|tree| tree.distance(body.at) < TREE_REACH);
        if there && !vitals.is_down() && GROWS.contains(&seed) && arms.found.has(seed) {
            arms.heart = false;
            region.planted = Some(seed);
            news.write(Planted { by, seed });
        }
    }
}

/// Everything follows the region, whether it was just planted or comes from an earlier game.
pub fn adapt(
    mut commands: Commands,
    region: Res<Region>,
    mut place: ResMut<Place>,
    mut everyone: Query<(&mut Arms, Has<Foe>)>,
    lotuses: Query<(), With<Lotus>>,
) {
    let Some(seed) = region.planted else { return };
    for (mut arms, foe) in everyone.iter_mut().filter(|(arms, _)| region.is_changed() || arms.is_added()) {
        if !foe {
            // Everyone gains from it, not only whoever planted it.
            arms.seeds.deepen(seed);
        } else if seed == Seed::Frost && !arms.seeds.has(seed) {
            arms.seeds.toggle(seed);
        }
    }
    if !region.is_changed() {
        return;
    }
    match seed {
        Seed::Frost => place.0.freeze(),
        Seed::Bloom if lotuses.is_empty() => {
            for at in &place.0.lotuses {
                commands.spawn(Lotus { at: *at, left: LOTUS_HOLDS, open: true });
            }
        }
        _ => {}
    }
}

/// Where bloom grows, blood feeds the enemies around whoever drew it.
pub fn mend(region: Res<Region>, mut news: MessageReader<Struck>, heroes: Query<(), With<Player>>, mut foes: Query<(&Body, &mut Vitals), With<Foe>>) {
    for hit in news.read() {
        if region.planted != Some(Seed::Bloom) || !heroes.contains(hit.victim) || !foes.contains(hit.by) {
            continue;
        }
        for (body, mut vitals) in &mut foes {
            if !vitals.is_down() && body.at.distance(hit.at) < MENDS_WITHIN {
                vitals.heal(MENDS);
            }
        }
    }
}

pub fn nectar(time: Res<Time>, mut lotuses: Query<&mut Lotus>, mut everyone: Query<(&Body, &mut Vitals)>) {
    let dt = time.delta_secs();
    for mut lotus in &mut lotuses {
        let mut drunk = false;
        if lotus.open {
            for (body, mut vitals) in &mut everyone {
                let gap = body.at - lotus.at;
                let hurt = !vitals.is_down() && vitals.arriving == 0.0 && vitals.health < vitals.health_most;
                if hurt && gap.xz().length() < LOTUS_REACH && gap.y.abs() < 1.5 && lotus.left > 0.0 {
                    vitals.heal(LOTUS_HEALS * dt);
                    lotus.left = (lotus.left - LOTUS_HEALS * dt).max(0.0);
                    drunk = true;
                }
            }
            lotus.open = lotus.left > 0.0;
        }
        if !drunk && lotus.left < LOTUS_HOLDS {
            lotus.left = (lotus.left + LOTUS_HOLDS / LOTUS_FILLS * dt).min(LOTUS_HOLDS);
            lotus.open |= lotus.left == LOTUS_HOLDS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SimPlugin,
        arms::{DEEPER, Weapon},
        fight::{Fighter, Side},
        foe::{Brain, foe},
        loot::{Fallen, Gift},
        wear::Wear,
    };
    use bevy_app::App;
    use bevy_math::Vec2;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Clearing, Dweller};

    /// A hero in front of the heart-tree, and an enemy that does not think, 3 m further back.
    fn scene(kind: Dweller) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = Clearing::new(7);
        world.lairs.clear();
        let on_ground = |p: Vec3| p.with_y(world.terrain.surface(p.x, p.z));
        let (at, home) = (on_ground(world.heart_tree + Vec3::Z * 3.0), on_ground(world.heart_tree + Vec3::Z * 6.0));
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        let foe = app.world_mut().spawn(foe(kind, home, 3)).remove::<Brain>().id();
        app.update();
        (app, hero, foe)
    }

    fn grow(app: &mut App, hero: Entity, seed: Seed) -> Option<Seed> {
        app.world_mut().get_mut::<Intent>(hero).unwrap().grow = Some(seed);
        app.update();
        app.world().resource::<Region>().planted
    }

    fn planted(kind: Dweller, seed: Seed) -> (App, Entity, Entity) {
        let (mut app, hero, foe) = scene(kind);
        let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
        arms.heart = true;
        arms.found.toggle(seed);
        assert_eq!(grow(&mut app, hero, seed), Some(seed));
        (app, hero, foe)
    }

    #[test]
    fn a_heart_seed_becomes_a_seed_already_found_once() {
        let (mut app, hero, _) = scene(Dweller::Hollow);
        let arms = |app: &mut App, f: &dyn Fn(&mut Arms)| f(&mut app.world_mut().get_mut::<Arms>(hero).unwrap());
        arms(&mut app, &|arms| arms.found.toggle(Seed::Frost));
        assert_eq!(grow(&mut app, hero, Seed::Frost), None, "nothing to plant");
        arms(&mut app, &|arms| arms.heart = true);
        assert_eq!(grow(&mut app, hero, Seed::Bloom), None, "not found yet");
        let tree = app.world().get::<Body>(hero).unwrap().at;
        app.world_mut().get_mut::<Body>(hero).unwrap().at.z += 12.0;
        assert_eq!(grow(&mut app, hero, Seed::Frost), None, "too far");
        app.world_mut().get_mut::<Body>(hero).unwrap().at = tree;
        assert_eq!(grow(&mut app, hero, Seed::Frost), Some(Seed::Frost));
        let after = app.world().get::<Arms>(hero).unwrap().clone();
        assert!(!after.heart && after.found.has(Seed::Frost), "the seed itself is kept");
        assert_eq!((after.seeds.depth(Seed::Frost), after.seeds.depth(Seed::Bloom)), (DEEPER, 1.0));
        // For good.
        arms(&mut app, &|arms| {
            arms.heart = true;
            arms.found.toggle(Seed::Bloom);
        });
        assert_eq!(grow(&mut app, hero, Seed::Bloom), Some(Seed::Frost));
    }

    #[test]
    fn the_elder_leaves_one_heart_seed_while_the_region_is_wild() {
        let (mut app, hero, elder) = scene(Dweller::Elder);
        let beat = |app: &mut App| {
            let blow = Struck {
                by: hero,
                victim: elder,
                at: Vec3::ZERO,
                towards: Vec2::Y,
                attack: crate::arms::Attack::Bolt,
                seeds: Default::default(),
                deadly: true,
                behind: false,
            };
            app.world_mut().write_message(blow);
            app.update();
            app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.gift == Gift::HeartSeed).count()
        };
        assert_eq!((beat(&mut app), beat(&mut app)), (1, 1));
        // Never gone, however long it waits, and taken like everything else.
        (0..60 * 200).for_each(|_| app.update());
        let at = app.world_mut().query::<&Fallen>().iter(app.world()).find(|fallen| fallen.gift == Gift::HeartSeed).unwrap().at;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
        app.world_mut().get_mut::<Intent>(hero).unwrap().reach_out = true;
        (0..60).for_each(|_| app.update());
        assert!(app.world().get::<Arms>(hero).unwrap().heart);
        assert_eq!(beat(&mut app), 0, "one is enough");
        app.world_mut().get_mut::<Arms>(hero).unwrap().heart = false;
        app.world_mut().resource_mut::<Region>().planted = Some(Seed::Bloom);
        assert_eq!(beat(&mut app), 0, "it is planted");
        let hats = |app: &mut App| app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| matches!(fallen.gift, Gift::Wear(piece) if piece.wear == Wear::LotusHat)).count();
        assert_eq!(hats(&mut app), 1, "what only a planted region gives, once");
    }

    #[test]
    fn frost_freezes_the_stream_and_the_blows_of_enemies() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Frost);
        assert!(app.world().resource::<Place>().0.frozen);
        let (at, prey) = (app.world().get::<Body>(foe).unwrap().at, app.world().get::<Body>(hero).unwrap().at);
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + (prey - at).normalize() * 1.4;
        app.world_mut().get_mut::<Intent>(foe).unwrap().attack = true;
        app.world_mut().get_mut::<Intent>(foe).unwrap().face = Some((prey - at).xz().normalize());
        let slowed = (0..90).any(|_| {
            app.update();
            app.world().get::<Fighter>(hero).unwrap().chill > 0.0
        });
        assert!(slowed);
        // Those who come later are no different.
        let late = app.world_mut().spawn(crate::foe::foe(Dweller::Thistle, at, 5)).id();
        app.update();
        assert!(app.world().get::<Arms>(late).unwrap().seeds.has(Seed::Frost));
    }

    #[test]
    fn a_lotus_heals_anyone_until_it_is_empty() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Bloom);
        app.update();
        let at = app.world_mut().query::<&Lotus>().iter(app.world()).next().unwrap().at;
        let drink = |app: &mut App, who: Entity| {
            app.world_mut().get_mut::<Body>(who).unwrap().at = at;
            let mut vitals = app.world_mut().get_mut::<Vitals>(who).unwrap();
            vitals.health = 20.0;
            for _ in 0..60 * 5 {
                // Not the peace that closes wounds by itself.
                app.world_mut().get_mut::<Vitals>(who).unwrap().calm = 0.0;
                app.update();
            }
            app.world().get::<Vitals>(who).unwrap().health - 20.0
        };
        let first = drink(&mut app, foe);
        assert!((first - LOTUS_HOLDS).abs() < 1.0, "healed {first}");
        assert_eq!(drink(&mut app, hero), 0.0, "closed");
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + Vec3::Z * 5.0;
        (0..60 * 26).for_each(|_| app.update());
        assert!(drink(&mut app, hero) > 30.0);
    }

    #[test]
    fn where_bloom_grows_a_wound_heals_the_enemies_around() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Bloom);
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 30.0;
        app.world_mut().get_mut::<Vitals>(foe).unwrap().calm = 0.0;
        let at = app.world().get::<Body>(hero).unwrap().at;
        let hit = |by, victim| Struck { by, victim, at, towards: Vec2::Y, attack: crate::arms::Attack::Claw, seeds: Default::default(), deadly: false, behind: false };
        app.world_mut().write_message(hit(hero, foe));
        app.update();
        assert_eq!(app.world().get::<Vitals>(foe).unwrap().health, 30.0);
        app.world_mut().write_message(hit(foe, hero));
        app.update();
        assert_eq!(app.world().get::<Vitals>(foe).unwrap().health, 30.0 + MENDS);
    }
}
