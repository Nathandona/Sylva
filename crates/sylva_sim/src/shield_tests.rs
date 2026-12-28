use super::*;
use crate::{
    Intent,
    arms::{Arms, Seed, Weapon},
    fight::Fighter,
    testing::*,
};
use bevy_app::App;
use bevy_math::Vec2;
use sylva_worldgen::Dweller;

/// A knight and a hollow within reach of each other, which swipes when asked. Its blow reaches
/// after `LANDS` ticks.
const LANDS: usize = 46;

fn duel() -> (App, Entity, Entity) {
    let (mut app, hero, spawn) = arena();
    app.world_mut().entity_mut(hero).insert(Arms::new(Weapon::Sword));
    let foe = dummy(&mut app, spawn, Dweller::Hollow, 1.5);
    (app, hero, foe)
}

fn swipe(app: &mut App, foe: Entity) {
    wish(app, foe, |intent| *intent = Intent { attack: true, face: Some(Vec2::Y), ..Default::default() });
}

fn guard(app: &mut App, hero: Entity) {
    wish(app, hero, |intent| (intent.heavy, intent.heavy_held, intent.look) = (true, true, Some(Vec2::NEG_Y)));
}

#[test]
fn a_raised_shield_stops_what_comes_from_the_front() {
    let (mut app, hero, foe) = duel();
    guard(&mut app, hero);
    run(&mut app, 30);
    swipe(&mut app, foe);
    run(&mut app, LANDS + 20);
    let after = vitals(&app, hero);
    assert_eq!(after.health, after.health_most, "stopped");
    assert!(after.stamina < 90.0 && after.sap == BLOCK_SAP, "{after:?}");
    assert!(app.world().get::<Fighter>(hero).unwrap().shield.earned.is_some_and(|(attack, ..)| attack == Attack::Bash));
}

#[test]
fn a_shield_covers_no_back() {
    let (mut app, hero, foe) = duel();
    guard(&mut app, hero);
    run(&mut app, 30);
    wish(&mut app, hero, |intent| intent.look = Some(Vec2::Y));
    run(&mut app, 30);
    swipe(&mut app, foe);
    run(&mut app, LANDS + 20);
    assert!(vitals(&app, hero).health < 100.0);
}

#[test]
fn raised_at_the_last_moment_it_parries_and_letting_go_strikes_back() {
    let (mut app, hero, foe) = duel();
    let whole = vitals(&app, foe).health;
    swipe(&mut app, foe);
    run(&mut app, LANDS - 6);
    guard(&mut app, hero);
    run(&mut app, 10);
    let after = vitals(&app, hero);
    assert_eq!((after.health, after.stamina), (100.0, 100.0), "a parry costs nothing");
    assert_eq!(after.sap, PARRY_SAP);
    assert!(fighter(&app, foe).marks.open > 0.0 && fighter(&app, foe).flinch > 0.0);
    wish(&mut app, hero, |intent| intent.heavy_held = false);
    run(&mut app, 60);
    let lost = whole - vitals(&app, foe).health;
    assert!(lost > Attack::Riposte.blow().damage, "a riposte on an open one: {lost}");
}

#[test]
fn tapping_the_key_does_not_parry() {
    let (mut app, hero, foe) = duel();
    swipe(&mut app, foe);
    // Up and down all along the windup, the last raise just before the blow.
    run(&mut app, LANDS - 46 + 2);
    for _ in 0..2 {
        guard(&mut app, hero);
        wish(&mut app, hero, |intent| intent.heavy_held = false);
        run(&mut app, 17);
    }
    guard(&mut app, hero);
    run(&mut app, 30);
    let after = vitals(&app, hero);
    assert!(after.health == 100.0 && after.stamina < 100.0, "blocked, not parried: {after:?}");
}

#[test]
fn a_tired_guard_breaks() {
    let (mut app, hero, foe) = duel();
    guard(&mut app, hero);
    run(&mut app, 30);
    swipe(&mut app, foe);
    run(&mut app, LANDS - 8);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 1.0;
    run(&mut app, 16);
    let lost = 100.0 - vitals(&app, hero).health;
    let whole = Attack::Claw.blow().damage;
    assert!(lost > 0.0 && lost < whole * 0.8, "half of it: {lost} of {whole}");
    assert!(!fighter(&app, hero).shield.up && fighter(&app, hero).flinch > 0.0);
}

#[test]
fn what_cannot_be_stopped_goes_through() {
    assert!(!blockable(Attack::Quake) && !blockable(Attack::Pounce) && !blockable(Attack::Tumble));
    assert!(blockable(Attack::Claw) && blockable(Attack::Spit) && blockable(Attack::GreatClaw));
    let (mut app, hero, foe) = duel();
    guard(&mut app, hero);
    run(&mut app, 30);
    wish(&mut app, foe, |intent| *intent = Intent { attack: true, art: Some(Attack::Stomp), face: Some(Vec2::Y), ..Default::default() });
    run(&mut app, 100);
    assert!(vitals(&app, hero).health < 100.0);
}

#[test]
fn the_seeds_of_a_shield_answer_the_one_it_stops() {
    let (mut app, hero, foe) = duel();
    {
        let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
        arms.gear.slots = 2;
        for seed in [Seed::Frost, Seed::Thorn] {
            arms.found.toggle(seed);
            arms.plant(seed);
        }
    }
    let whole = vitals(&app, foe).health;
    swipe(&mut app, foe);
    run(&mut app, LANDS - 6);
    guard(&mut app, hero);
    run(&mut app, 8);
    let marks = fighter(&app, foe).marks;
    assert!(marks.frozen > 0.0, "a parry freezes");
    assert!(marks.bleeding > 0.0 && vitals(&app, foe).health < whole, "thorns bite back");
}

#[test]
fn the_five_spells_of_a_knight_do_something() {
    for seed in Seed::ALL {
        let (mut app, hero, foe) = duel();
        {
            let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
            arms.found.toggle(seed);
            arms.plant(seed);
        }
        app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 100.0;
        let whole = vitals(&app, foe).health;
        wish(&mut app, hero, |intent| (intent.cast, intent.look) = (Some(0), Some(Vec2::NEG_Y)));
        run(&mut app, 100);
        assert!(vitals(&app, hero).sap < 100.0, "{seed:?} cast");
        let ward = fighter(&app, hero).shield.ward;
        assert!(if seed == Seed::Bloom { ward > 0.0 } else { vitals(&app, foe).health < whole }, "{seed:?}");
    }
}

#[test]
fn letting_go_after_a_block_bashes() {
    let (mut app, hero, foe) = duel();
    let whole = vitals(&app, foe).health;
    swipe(&mut app, foe);
    guard(&mut app, hero);
    run(&mut app, 72);
    wish(&mut app, hero, |intent| intent.heavy_held = false);
    run(&mut app, 2);
    assert_eq!(fighter(&app, hero).swing, Some(Attack::Bash), "{:?}", fighter(&app, hero).shield);
    run(&mut app, 40);
    assert!(vitals(&app, foe).health < whole);
}
