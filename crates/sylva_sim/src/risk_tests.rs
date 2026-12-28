use super::*;
use crate::{
    SimPlugin,
    arms::{Arms, Attack, Seeds, Weapon},
    fight::Side,
    foe::{Brain, Mood, foe},
    spell::DODGE_SAP,
};
use bevy_app::App;
use bevy_math::Vec2;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::{Dweller, HOME, World};

/// A hero on the open ground of the first clearing, with nobody around.
fn scene() -> (App, Entity, Vec3) {
    let mut app = App::new();
    let mut world = World::new(7);
    world.home_mut().lairs.clear();
    let at = world.home().spawn + Vec3::Z * 3.0;
    let at = at.with_y(world.terrain.surface(at.x, at.z));
    app.insert_resource(Place(world))
        .add_plugins((TimePlugin, SimPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let hero = spawn(&mut app, 0, at);
    app.update();
    (app, hero, at)
}

fn spawn(app: &mut App, player: u8, at: Vec3) -> Entity {
    app.world_mut().spawn((Player(player), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
}

fn vitals(app: &App, who: Entity) -> Vitals {
    *app.world().get::<Vitals>(who).unwrap()
}

fn flasks(app: &App, who: Entity) -> Flasks {
    *app.world().get::<Flasks>(who).unwrap()
}

fn wait(app: &mut App, seconds: f32) {
    (0..(seconds * 60.0).round() as usize).for_each(|_| app.update());
}

fn hurt(app: &mut App, who: Entity, health: f32) {
    app.world_mut().get_mut::<Vitals>(who).unwrap().health = health;
}

fn ask(app: &mut App, who: Entity, f: fn(&mut Intent)) {
    f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
}

fn blow(app: &mut App, victim: Entity) {
    let at = Vec3::ZERO;
    app.world_mut().write_message(Struck { by: victim, victim, at, towards: Vec2::Y, attack: Attack::Claw, seeds: Seeds::default(), deadly: false, behind: false });
}

#[test]
fn health_never_comes_back_by_itself() {
    let (mut app, hero, _) = scene();
    hurt(&mut app, hero, 30.0);
    wait(&mut app, 30.0);
    assert_eq!(vitals(&app, hero).health, 30.0);
}

#[test]
fn a_flask_is_spent_only_when_it_works() {
    let (mut app, hero, _) = scene();
    ask(&mut app, hero, |i| i.drink = true);
    wait(&mut app, 2.0);
    assert_eq!(flasks(&app, hero).left(), 3, "nothing to heal");
    hurt(&mut app, hero, 10.0);
    ask(&mut app, hero, |i| i.drink = true);
    wait(&mut app, DRINK * 0.6);
    assert!(flasks(&app, hero).drinking.is_some() && app.world().get::<Body>(hero).unwrap().pace < 0.5);
    blow(&mut app, hero);
    wait(&mut app, DRINK);
    assert_eq!((vitals(&app, hero).health, flasks(&app, hero).left()), (10.0, 3), "spilt");
    ask(&mut app, hero, |i| i.drink = true);
    wait(&mut app, 0.3);
    ask(&mut app, hero, |i| (i.roll, i.walk) = (true, Vec2::X));
    wait(&mut app, DRINK * 1.5);
    assert_eq!((vitals(&app, hero).health, flasks(&app, hero).left()), (10.0, 3), "put away");
    ask(&mut app, hero, |i| (i.drink, i.walk) = (true, Vec2::ZERO));
    wait(&mut app, DRINK * 1.1);
    assert_eq!((vitals(&app, hero).health, flasks(&app, hero).left()), (50.0, 2));
}

#[test]
fn freeing_regions_gives_more_flasks() {
    let (mut app, hero, _) = scene();
    app.world_mut().get_mut::<Flasks>(hero).unwrap().used = 2;
    for (x, most) in [(1, 3), (2, 4), (3, 4), (4, 5)] {
        app.world_mut().resource_mut::<Regions>().tamed.insert(sylva_worldgen::RegionId::new(x, 0));
        app.update();
        assert_eq!((flasks(&app, hero).most, flasks(&app, hero).left()), (most, most - 2));
    }
}

#[test]
fn resting_fills_and_brings_the_enemies_back() {
    let (mut app, hero, _) = scene();
    let (rest, home) = {
        let site = app.world().resource::<Place>().0.home();
        (site.rest, site.spawn + Vec3::X * 40.0)
    };
    let lair = Lair { region: HOME, which: 0 };
    let dead = app.world_mut().spawn((foe(Dweller::Hollow, home, 3), lair)).remove::<Brain>().id();
    let elder = app.world_mut().spawn((foe(Dweller::Elder, home, 3), Lair { region: HOME, which: 1 })).remove::<Brain>().id();
    hurt(&mut app, dead, 0.0);
    wait(&mut app, 40.0);
    assert!(vitals(&app, dead).is_down(), "it came back by itself");
    assert!(app.world().resource::<Beaten>().down.contains(&lair));
    hurt(&mut app, elder, 0.0);
    app.world_mut().get_mut::<Body>(hero).unwrap().at = rest;
    let mut wounded = app.world_mut().get_mut::<Vitals>(hero).unwrap();
    (wounded.health, wounded.calm) = (20.0, 0.0);
    app.world_mut().get_mut::<Flasks>(hero).unwrap().used = 3;
    ask(&mut app, hero, |i| i.reach_out = true);
    wait(&mut app, 0.1);
    assert_eq!(vitals(&app, hero).health, 20.0, "not in a fight");
    wait(&mut app, SETTLED);
    ask(&mut app, hero, |i| i.reach_out = true);
    wait(&mut app, 0.1);
    assert_eq!((vitals(&app, hero).health, flasks(&app, hero).left()), (100.0, 3));
    assert!(app.world().resource::<Beaten>().down.is_empty() && app.world().get_entity(dead).is_err());
    assert!(app.world().get_entity(elder).is_ok(), "guardians are as before");
}

#[test]
fn bloom_only_gives_back_what_was_just_lost() {
    let (mut app, hero, _) = scene();
    hurt(&mut app, hero, 60.0);
    app.update();
    assert_eq!(vitals(&app, hero).winnable(), 40.0);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().win_back(15.0);
    assert_eq!((vitals(&app, hero).health, vitals(&app, hero).winnable()), (75.0, 25.0));
    app.world_mut().get_mut::<Vitals>(hero).unwrap().win_back(100.0);
    assert_eq!(vitals(&app, hero).health, 100.0);
    hurt(&mut app, hero, 70.0);
    wait(&mut app, 3.0);
    hurt(&mut app, hero, 60.0);
    wait(&mut app, 2.5);
    assert_eq!(vitals(&app, hero).winnable(), 10.0, "the older wound is too old");
    wait(&mut app, 3.0);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().win_back(50.0);
    assert_eq!(vitals(&app, hero).health, 60.0);
}

#[test]
fn a_death_leaves_sap_and_heart_seed_under_a_light() {
    let (mut app, hero, at) = scene();
    let spawn_at = app.world().get::<Vitals>(hero).unwrap().returns_to();
    let die = |app: &mut App, at: Vec3, sap: f32| {
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(at);
        let mut vitals = app.world_mut().get_mut::<Vitals>(hero).unwrap();
        (vitals.health, vitals.sap) = (0.0, sap);
        vitals.return_to(spawn_at + Vec3::X * 20.0);
        wait(app, ALONE + 2.0);
    };
    let light = |app: &App| app.world().resource::<Remnants>().0.get(&0).copied();
    app.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 1;
    app.world_mut().get_mut::<Flasks>(hero).unwrap().used = 2;
    die(&mut app, at, DODGE_SAP);
    let first = light(&app).unwrap();
    assert!(first.at.distance(at) < 0.5 && first.sap == DODGE_SAP && first.hearts == 1, "{first:?}");
    assert_eq!((vitals(&app, hero).sap, app.world().get::<Arms>(hero).unwrap().hearts, flasks(&app, hero).left()), (0.0, 0, 3));
    // Dying with nothing: the sap is lost, the heart-seed stays where it was.
    die(&mut app, at + Vec3::X * 6.0, 0.0);
    assert_eq!(light(&app), Some(Remnant { sap: 0.0, ..first }));
    // With sap again, the light moves, heart-seed and all.
    die(&mut app, at - Vec3::X * 6.0, 8.0);
    let moved = light(&app).unwrap();
    assert!(moved.at.distance(at - Vec3::X * 6.0) < 0.5 && moved.sap == 8.0 && moved.hearts == 1);
    *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(moved.at);
    wait(&mut app, 0.1);
    assert_eq!((light(&app), vitals(&app, hero).sap, app.world().get::<Arms>(hero).unwrap().hearts), (None, 8.0, 1));
}

#[test]
fn a_friend_helps_up() {
    let (mut app, hero, at) = scene();
    let friend = spawn(&mut app, 1, at + Vec3::X * 1.2);
    let mut down = app.world_mut().get_mut::<Vitals>(hero).unwrap();
    (down.health, down.sap) = (0.0, 30.0);
    wait(&mut app, ALONE + 2.0);
    assert!(vitals(&app, hero).is_down(), "a friend still stands");
    ask(&mut app, friend, |i| i.reach_out = true);
    wait(&mut app, HELPS * 0.5);
    blow(&mut app, friend);
    wait(&mut app, HELPS);
    assert!(vitals(&app, hero).is_down(), "the blow stops it");
    ask(&mut app, friend, |i| i.reach_out = true);
    wait(&mut app, HELPS * 1.1);
    assert_eq!((vitals(&app, hero).health, vitals(&app, hero).sap), (100.0 * REVIVED, 30.0));
    assert!(app.world().resource::<Remnants>().0.is_empty());
    // Both down: nobody to wait for.
    hurt(&mut app, hero, 0.0);
    hurt(&mut app, friend, 0.0);
    wait(&mut app, ALONE + 1.0);
    assert!(!vitals(&app, hero).is_down() && !vitals(&app, friend).is_down());
}

#[test]
fn distant_friends_do_not_hold_a_fallen_hero_here() {
    let (mut app, hero, at) = scene();
    let friend = spawn(&mut app, 1, at + Vec3::X);
    for id in [2, 3] {
        spawn(&mut app, id, at + Vec3::Z * (crate::group::NEAR + id as f32 * 5.0));
    }
    // A hunter the friend outlasts: the fallen are not sent away while it lasts.
    let mut hunter = Brain::new(at, 1);
    hunter.mood = Mood::Hunt;
    let hunter = app.world_mut().spawn((Body::new(at + Vec3::X * 8.0), Vitals::foe(at, 10.0, 60.0), hunter)).id();
    hurt(&mut app, hero, 0.0);
    wait(&mut app, WAITS * 2.0);
    assert!(vitals(&app, hero).is_down(), "the fight goes on");
    app.world_mut().despawn(hunter);
    wait(&mut app, WAITS - 1.0);
    assert!(vitals(&app, hero).is_down(), "there is still time to help");
    wait(&mut app, 2.0);
    assert!(!vitals(&app, hero).is_down(), "nobody came");
    hurt(&mut app, hero, 0.0);
    wait(&mut app, ALONE);
    hurt(&mut app, friend, 0.0);
    wait(&mut app, ALONE + 1.0);
    assert!(!vitals(&app, hero).is_down() && !vitals(&app, friend).is_down());
}
