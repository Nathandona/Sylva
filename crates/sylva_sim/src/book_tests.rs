use super::*;
use crate::{
    Body,
    fight::{Side, Vitals},
    gale::tests::friend,
    magic::Blast,
    skills::{Skill, Spell, tests::{cast, learnt, still}},
    spell::{self, FROZEN, Field, Kind, Reaction},
    testing::{arena, run, wish},
};
use bevy_app::App;
use bevy_ecs::message::Messages;
use bevy_math::{Vec2, Vec3};

fn found(app: &App, who: Entity, combo: Combo) -> Option<Vec<String>> {
    app.world().get::<Book>(who).unwrap().with(combo).map(<[String]>::to_vec)
}

/// Two heroes who have names, side by side.
fn pair() -> (App, Entity, Entity, Vec3) {
    let (mut app, hero, spawn) = arena();
    let other = friend(&mut app, spawn, 1, 1.5);
    app.world_mut().get_mut::<Book>(hero).unwrap().name = "Wren".into();
    app.world_mut().get_mut::<Book>(other).unwrap().name = "Ash".into();
    (app, hero, other, spawn)
}

fn marks(app: &mut App, who: Entity, change: impl FnOnce(&mut spell::Marks)) {
    change(&mut app.world_mut().get_mut::<Fighter>(who).unwrap().marks);
}

fn freeze(app: &mut App, by: Entity, foe: Entity) {
    let world = app.world_mut();
    let mut state = bevy_ecs::system::SystemState::<crate::newspells::Everyone>::new(world);
    let mut everyone = state.get_mut(world).unwrap();
    spell::freeze(foe, by, FROZEN, true, &mut everyone);
}

fn shove(app: &mut App, who: Entity, speed: f32) {
    app.world_mut().get_mut::<Body>(who).unwrap().shove = Vec2::NEG_Y * speed;
}

fn cast_in(app: &mut App, hero: Entity, key: u8) {
    app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = spell::SAP_MOST;
    wish(app, hero, |i| (i.cast, i.face) = (Some(key), Some(Vec2::NEG_Y)));
}

#[test]
fn told_once_to_all_who_were_there_with_their_names() {
    let (mut app, hero, other, spawn) = pair();
    let far = friend(&mut app, spawn, 2, 60.0);
    app.world_mut().write_message(Deed::new(Combo::Bomb, [hero, hero], spawn));
    app.update();
    let told: Vec<Discovered> = app.world_mut().resource_mut::<Messages<Discovered>>().drain().collect();
    assert_eq!(told.len(), 2);
    let names = vec!["Wren".to_string(), "Ash".to_string()];
    assert_eq!((found(&app, hero, Combo::Bomb), found(&app, other, Combo::Bomb)), (Some(names.clone()), Some(names)));
    assert_eq!(found(&app, far, Combo::Bomb), None);
    app.world_mut().write_message(Deed::new(Combo::Bomb, [hero, hero], spawn));
    app.update();
    assert_eq!(app.world_mut().resource_mut::<Messages<Discovered>>().drain().count(), 0);
}

#[test]
fn a_bomb_is_four_pulled_together_then_one_explosion() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[], [Some(Spell::Gale), Some(Spell::Ember), None]);
    for (x, gap) in [(0.0, 6.0), (1.2, 7.0), (-1.2, 7.0), (0.0, 8.2)] {
        still(&mut app, spawn + Vec3::X * x, gap);
    }
    cast(&mut app, hero, 60);
    cast_in(&mut app, hero, 1);
    run(&mut app, 100);
    assert!(found(&app, hero, Combo::Bomb).is_some());
}

#[test]
fn a_vampire_drinks_a_hundred_in_ten_seconds() {
    let (mut app, hero, _) = arena();
    for sip in 0..4 {
        app.world_mut().get_mut::<Fighter>(hero).unwrap().boons.leeched = 30.0;
        app.update();
        assert_eq!(found(&app, hero, Combo::Vampire).is_some(), sip == 3);
    }
    let (mut app, hero, _) = arena();
    for _ in 0..4 {
        app.world_mut().get_mut::<Fighter>(hero).unwrap().boons.leeched = 30.0;
        run(&mut app, 60 * 4);
    }
    assert_eq!(found(&app, hero, Combo::Vampire), None, "too slowly");
}

#[test]
fn an_immortal_coward_was_not_touched_before_the_fall() {
    for (calm, coward) in [(true, true), (false, false)] {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::SecondSpring], [None; 3]);
        let foe = still(&mut app, spawn, 20.0);
        let strike = |app: &mut App| {
            app.world_mut().spawn(Blast::new(foe, Side::Foes, Default::default(), spawn, 40.0));
            run(app, 60);
        };
        run(&mut app, 60 * 7);
        if !calm {
            strike(&mut app);
        }
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 10.0;
        strike(&mut app);
        assert!(!app.world().get::<Vitals>(hero).unwrap().is_down(), "raised");
        assert_eq!(found(&app, hero, Combo::Coward).is_some(), coward);
    }
}

#[test]
fn ice_billiards_is_three_set_off_by_one() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::IceBilliards], [None; 3]);
    let row: Vec<Entity> = (0..4).map(|i| still(&mut app, spawn, 3.0 + i as f32 * 1.6)).collect();
    freeze(&mut app, hero, row[0]);
    shove(&mut app, row[0], 8.0);
    run(&mut app, 150);
    assert!(found(&app, hero, Combo::Billiards).is_some());
}

#[test]
fn a_punching_bag_of_three_hundred() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::PunchingBag], [None; 3]);
    still(&mut app, spawn, 2.0);
    let boons = &mut app.world_mut().get_mut::<Fighter>(hero).unwrap().boons;
    (boons.stored, boons.punch) = (110.0, true);
    run(&mut app, 3);
    assert!(found(&app, hero, Combo::PunchingBag).is_some());
}

#[test]
fn a_meteor_shower_takes_two_heroes() {
    let (mut app, hero, other, spawn) = pair();
    for who in [hero, other] {
        learnt(&mut app, who, &[Skill::Meteor], [Some(Spell::Meteor), None, None]);
    }
    still(&mut app, spawn, 9.0);
    cast_in(&mut app, hero, 0);
    cast_in(&mut app, other, 0);
    run(&mut app, 60 * 3);
    assert!(found(&app, hero, Combo::MeteorShower).is_some() && found(&app, other, Combo::MeteorShower).is_some());
}

#[test]
fn a_winter_garden_shatters_what_anothers_thorns_cut() {
    let (mut app, hero, other, spawn) = pair();
    let foe = still(&mut app, spawn, 5.0);
    freeze(&mut app, hero, foe);
    marks(&mut app, foe, |marks| {
        marks.gashed(other, 5.0);
        marks.struck(hero, true, false, false);
    });
    run(&mut app, 2);
    assert!(found(&app, hero, Combo::WinterGarden).is_some() && found(&app, other, Combo::WinterGarden).is_some());
}

#[test]
fn an_avalanche_is_ice_thrown_by_anothers_wind() {
    let (mut app, hero, other, spawn) = pair();
    let (one, _) = (still(&mut app, spawn, 4.0), still(&mut app, spawn, 5.3));
    freeze(&mut app, hero, one);
    marks(&mut app, one, |marks| marks.throw(other));
    shove(&mut app, one, 12.0);
    run(&mut app, 4);
    assert!(found(&app, other, Combo::Avalanche).is_some());
}

#[test]
fn a_thorn_storm_holds_three_that_another_cut() {
    let (mut app, hero, other, spawn) = pair();
    learnt(&mut app, hero, &[], [Some(Spell::Gale), None, None]);
    let foes: Vec<Entity> = [-1.0, 0.0, 1.0].into_iter().map(|x| still(&mut app, spawn + Vec3::X * x, 7.0)).collect();
    for foe in foes {
        marks(&mut app, foe, |marks| marks.gashed(other, 1.0));
    }
    cast(&mut app, hero, 60);
    assert!(found(&app, hero, Combo::Thornstorm).is_some() && found(&app, other, Combo::Thornstorm).is_some());
}

#[test]
fn a_snow_globe_is_hail_on_anothers_column() {
    let (mut app, hero, other, spawn) = pair();
    learnt(&mut app, hero, &[Skill::Hail], [Some(Spell::Hail), None, None]);
    let foe = still(&mut app, spawn, 7.0);
    let at = app.world().get::<Body>(foe).unwrap().at;
    cast_in(&mut app, hero, 0);
    run(&mut app, 40);
    app.world_mut().spawn(Field { half: 1.5, ..Field::new(Kind::Updraft, other, at, 5.0, 1.0) });
    run(&mut app, 60);
    assert!(found(&app, other, Combo::Snowglobe).is_some());
}

#[test]
fn borrowed_wings_are_anothers_column() {
    let (mut app, hero, other, _) = pair();
    let at = app.world().get::<Body>(other).unwrap().at;
    for who in [hero, other] {
        app.world_mut().spawn(Field { half: 1.5, ..Field::new(Kind::Updraft, who, at, 5.0, 1.0) });
        if who == hero {
            // One's own does not count.
            let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
            (body.at, body.gliding, body.grounded) = (at + Vec3::Y * 4.0, true, false);
            run(&mut app, 2);
            assert_eq!(found(&app, hero, Combo::BorrowedWings), None);
        }
    }
    let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
    (body.at, body.gliding, body.grounded) = (at + Vec3::Y * 4.0, true, false);
    run(&mut app, 2);
    assert!(found(&app, hero, Combo::BorrowedWings).is_some());
}

#[test]
fn the_gardeners_nightmare_is_a_reaction_that_breaks_its_balance() {
    let (mut app, hero, spawn) = arena();
    let keeper = still(&mut app, spawn, 9.0);
    app.world_mut().entity_mut(keeper).insert(Gardener::idle());
    run(&mut app, 2);
    {
        let mut fighter = app.world_mut().get_mut::<Fighter>(keeper).unwrap();
        fighter.tough = true;
        fighter.balance.fill = crate::balance::FULL - 0.5;
    }
    app.world_mut().write_message(Reacted { kind: Reaction::Shatter, at: spawn, by: hero, victim: Some(keeper) });
    run(&mut app, 2);
    assert!(found(&app, hero, Combo::Nightmare).is_some());
}
