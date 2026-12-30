//! The laws of the far lands, and those a trial adds. Which region has which comes from the seed
//! (`sylva_worldgen/src/laws.rs`). Here everyone is told what they stand under (`Under`), and each
//! law does what it says.

use crate::{
    Body, Place, Player,
    arms::{Arms, Seed, Seeds},
    fight::{Fighter, Side, Struck, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    group::NEAR,
    magic::Blast,
    spell::{Dodged, Reacted},
    trials::Trials,
    wild::{Lair, Quiet},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::HashMap;
pub use sylva_worldgen::{Law, Laws};

/// The place of the second guardian among the enemies of a region, apart from all others.
pub const TWIN: usize = 201;
/// How close a hero comes before the second guardian is there, how far from the first it stands, and
/// the share of its health.
const WAKES: f32 = 88.0;
const APART: f32 = 6.0;
const TWIN_HEALTH: f32 = 0.4;
/// Seconds a fallen enemy lies before it gets up, and the share of health it gets back.
const LIES: f32 = 4.0;
const GETS_UP: f32 = 0.4;
/// Share of all its health that a perfect dodge gives back where nothing else heals.
pub const DODGE_HEALS: f32 = 0.2;
/// A fallen enemy bursts this long after, and this hard, before the might of its blows.
const BURSTS: f32 = 1.2;
const BURST_HURTS: f32 = 16.0;
/// The ground rises under whoever has not moved this far in this long while fighting, and how hard.
const STAYS: f32 = 2.0;
const STIRS: f32 = 1.2;
const WARNS: f32 = 1.2;
const RISE_HURTS: f32 = 10.0;
/// Stamina that comes back each second to who stands still, on top of the usual: stopping is worth it.
const RESTS: f32 = 18.0;
/// Faster than this on the ground is not standing still.
const MOVES: f32 = 0.6;

/// Laws that hold everywhere, to measure them (`bout.rs`) and to try them.
#[derive(Resource, Default, Debug)]
pub struct Decreed(pub Laws);

/// What the one who has it stands under.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Under(pub Laws);

/// The second guardian.
#[derive(Component, Debug)]
pub struct Twin;

/// A fallen one that will get up, in this long. One that did never does again.
#[derive(Component, Debug)]
pub struct Rises(f32);

#[derive(Component, Debug)]
pub struct Risen;

/// The laws that hold at a place: those of its region, and of a trial that is fought there.
pub fn in_force(place: &Place, trials: &Trials, at: Vec3) -> Laws {
    // The rooms of the Roots have laws of their own.
    if let Some(room) = place.0.room().filter(|_| sylva_worldgen::roots::within(at.xz())) {
        return room.laws;
    }
    let region = place.0.terrain.region(at.xz());
    let trial = trials.running.as_ref().filter(|trial| trial.region == region).map_or_else(Laws::default, |trial| trial.laws());
    place.0.terrain.laws(region).and(trial)
}

/// Tells everyone who fights what they stand under.
pub(crate) fn mark(
    mut commands: Commands,
    place: Res<Place>,
    trials: Res<Trials>,
    decreed: Option<Res<Decreed>>,
    shrines: Query<&crate::shrine::Shrine>,
    mut everyone: Query<(Entity, &Body, Option<&mut Under>, Has<Player>, Has<crate::shrine::Cursed>), With<Fighter>>,
) {
    let decreed = decreed.map_or_else(Laws::default, |decreed| decreed.0);
    for (who, body, under, hero, cursed) in &mut everyone {
        let mut laws = in_force(&place, &trials, body.at).and(decreed);
        // The curses of a shrine hold in its ring, for heroes and for those it called.
        if hero || cursed {
            laws = laws.and(crate::shrine::laws(&shrines, &place, body.at));
        }
        match under {
            Some(mut under) => {
                if under.0 != laws {
                    under.0 = laws;
                }
            }
            None if !laws.is_empty() => {
                commands.entity(who).insert(Under(laws));
            }
            None => {}
        }
    }
}

/// Blows of enemies carry the seed of the law, and breath only comes back to who stands still.
pub(crate) fn weigh_down(time: Res<Time>, mut foes: Query<(&Under, &mut Arms), With<Foe>>, mut heroes: Query<(&Under, &Body, &mut Vitals), With<Player>>) {
    for (under, mut arms) in &mut foes {
        for (law, seed) in [(Law::Chill, Seed::Frost), (Law::Briar, Seed::Thorn), (Law::Squall, Seed::Gale)] {
            if under.0.has(law) && !arms.seeds.has(seed) {
                arms.seeds.toggle(seed);
            }
        }
    }
    for (under, body, mut vitals) in &mut heroes {
        if under.0.has(Law::Still) && (body.velocity.xz().length() > MOVES || body.roll > 0.0) {
            vitals.winded();
        } else if under.0.has(Law::Still) && !vitals.is_down() {
            vitals.stamina = (vitals.stamina + RESTS * time.delta_secs()).min(vitals.stamina_most);
        }
    }
}

/// Where nothing else heals, a perfect dodge does.
pub(crate) fn dodges(mut dodged: MessageReader<Dodged>, mut heroes: Query<(&Under, &mut Vitals), With<Player>>) {
    for dodge in dodged.read() {
        if let Ok((under, mut vitals)) = heroes.get_mut(dodge.by)
            && under.0.has(Law::Thirst)
        {
            let heals = vitals.health_most * DODGE_HEALS;
            vitals.heal(heals);
        }
    }
}

/// The fallen burst, or get up again. Neither happens to a guardian.
pub(crate) fn fallen(
    mut commands: Commands,
    time: Res<Time>,
    mut struck: MessageReader<Struck>,
    mut reacted: MessageReader<Reacted>,
    mut foes: Query<(Entity, &Foe, &Under, &Body, &Arms, &mut Vitals, Option<&mut Rises>, Has<Risen>)>,
) {
    let felled: Vec<Entity> = reacted.read().filter_map(|told| told.victim).collect();
    for hit in struck.read().filter(|hit| hit.deadly) {
        let Ok((who, foe, under, body, arms, _, rises, risen)) = foes.get_mut(hit.victim) else { continue };
        if foe.0.guards() {
            continue;
        }
        if under.0.has(Law::Burst) {
            commands.spawn(Blast::warned(who, Side::Foes, Seeds::default(), body.at, BURST_HURTS * arms.might(), BURSTS));
        }
        if under.0.has(Law::Rising) && !risen && rises.is_none() && !felled.contains(&who) {
            commands.entity(who).insert(Rises(LIES));
        }
    }
    for (who, _, _, _, _, mut vitals, rises, _) in &mut foes {
        let Some(mut rises) = rises else { continue };
        rises.0 -= time.delta_secs();
        if !vitals.is_down() {
            commands.entity(who).remove::<Rises>();
        } else if rises.0 <= 0.0 {
            vitals.health = vitals.health_most * GETS_UP;
            (vitals.down, vitals.calm) = (0.0, 0.0);
            commands.entity(who).remove::<Rises>().insert(Risen);
        }
    }
}

/// The ground rises under a hero who stays put while something hunts near.
pub(crate) fn restless(
    mut commands: Commands,
    time: Res<Time>,
    hunters: Query<(&Body, &Brain, &Vitals), Without<Player>>,
    heroes: Query<(Entity, &Body, &Under, &Vitals), With<Player>>,
    mut stayed: Local<HashMap<Entity, (Vec2, f32)>>,
) {
    for (who, body, under, vitals) in &heroes {
        let at = body.at.xz();
        let fought = hunters.iter().any(|(foe, brain, alive)| !alive.is_down() && brain.mood != Mood::Rest && foe.at.distance(body.at) < NEAR);
        let held = stayed.entry(who).or_insert((at, 0.0));
        if !under.0.has(Law::Restless) || !fought || vitals.is_down() || at.distance(held.0) > STIRS {
            *held = (at, 0.0);
            continue;
        }
        held.1 += time.delta_secs();
        if held.1 >= STAYS {
            *held = (at, 0.0);
            commands.spawn(Blast::warned(who, Side::Foes, Seeds::default(), body.at, RISE_HURTS, WARNS));
        }
    }
}

/// Where two guardians keep a heart-tree, the second stands beside the first.
pub(crate) fn twins(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    trials: Res<Trials>,
    decreed: Option<Res<Decreed>>,
    heroes: Query<&Body, With<Player>>,
    there: Query<&Lair, With<Twin>>,
    beaten: Res<crate::risk::Beaten>,
    quiet: Option<Res<Quiet>>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || quiet.is_some() && trials.running.is_none() {
        return;
    }
    *wait = 0.4;
    let decreed = decreed.map_or_else(Laws::default, |decreed| decreed.0);
    for site in place.0.sites() {
        let lair = Lair { region: site.id, which: TWIN };
        let Some((kind, home)) = site.lairs.iter().find(|(kind, _)| kind.guards()).copied() else { continue };
        let laws = in_force(&place, &trials, home).and(decreed);
        if !laws.has(Law::Twins) || there.iter().any(|other| *other == lair) || beaten.resting.contains_key(&lair) || !heroes.iter().any(|hero| hero.at.xz().distance(home.xz()) < WAKES) {
            continue;
        }
        let mut at = home + Vec3::X * APART;
        if place.0.blocked(at.xz(), 0.9) {
            at = home + Vec3::Z * APART;
        }
        at.y = place.0.floor(at.x, at.z, home.y + 0.5);
        let dice = 7919 * TWIN as u32 + (site.id.x * 31 + site.id.y * 1009).unsigned_abs();
        let mut new = commands.spawn((foe(kind, at, dice), lair, Twin));
        if trials.running.as_ref().is_some_and(|trial| trial.region == site.id) {
            let mut brain = Brain::new(at, dice);
            brain.mood = Mood::Hunt;
            new.insert((crate::trials::Tried, brain));
        }
        strengthen(&mut new, kind, at, place.0.terrain.far(site.id));
        // After what the distance gives it.
        new.queue(|mut twin: bevy_ecs::world::EntityWorldMut| {
            if let Some(mut vitals) = twin.get_mut::<Vitals>() {
                (vitals.health_most, vitals.health) = ((vitals.health_most * TWIN_HEALTH).round(), (vitals.health_most * TWIN_HEALTH).round());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Intent, arms::Attack, risk::Flasks, testing::*};
    use bevy_app::App;
    use sylva_worldgen::Dweller;

    fn under(law: Law) -> (App, Entity, Vec3) {
        let (mut app, hero, at) = arena();
        app.insert_resource(Decreed(Laws::default().with(law)));
        run(&mut app, 2);
        (app, hero, at)
    }

    fn fell(app: &mut App, by: Entity, victim: Entity) {
        app.world_mut().get_mut::<Vitals>(victim).unwrap().health = 0.0;
        app.world_mut().write_message(Struck { by, victim, at: Vec3::ZERO, towards: Vec2::Y, attack: Attack::Bolt, seeds: Default::default(), deadly: true, behind: false });
        run(app, 2);
    }

    #[test]
    fn the_fallen_get_up_once() {
        let (mut app, hero, at) = under(Law::Rising);
        let hollow = dummy(&mut app, at, Dweller::Hollow, 8.0);
        run(&mut app, 2);
        fell(&mut app, hero, hollow);
        run(&mut app, 60 * 5);
        assert!(!vitals(&app, hollow).is_down());
        fell(&mut app, hero, hollow);
        run(&mut app, 60 * 5);
        assert!(vitals(&app, hollow).is_down());
    }

    #[test]
    fn a_fallen_one_bursts_after_a_moment() {
        let (mut app, hero, at) = under(Law::Burst);
        let hollow = dummy(&mut app, at, Dweller::Hollow, 8.0);
        run(&mut app, 2);
        fell(&mut app, hero, hollow);
        assert!(app.world_mut().query::<&Blast>().iter(app.world()).any(Blast::warns));
    }

    #[test]
    fn where_thirst_is_the_law_a_flask_stays_full() {
        let (mut app, hero, _) = under(Law::Thirst);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 40.0;
        wish(&mut app, hero, |i: &mut Intent| i.drink = true);
        run(&mut app, 90);
        assert_eq!(vitals(&app, hero).health, 40.0);
        assert_eq!(app.world().get::<Flasks>(hero).unwrap().used, 0);
    }

    #[test]
    fn a_law_puts_a_seed_on_blows() {
        let (mut app, _, at) = under(Law::Chill);
        let hollow = dummy(&mut app, at, Dweller::Hollow, 8.0);
        run(&mut app, 2);
        assert!(app.world().get::<Arms>(hollow).unwrap().seeds.has(Seed::Frost));
    }

    #[test]
    fn the_ground_rises_under_who_stands_still_in_a_fight() {
        let (mut app, _, at) = under(Law::Restless);
        let thistle = facing(&mut app, at, Dweller::Thistle, 8.0);
        app.world_mut().get_mut::<Brain>(thistle).unwrap().mood = Mood::Hunt;
        let rose = (0..60 * 4).any(|_| {
            app.update();
            app.world_mut().query::<&Blast>().iter(app.world()).any(Blast::warns)
        });
        assert!(rose);
    }
}
