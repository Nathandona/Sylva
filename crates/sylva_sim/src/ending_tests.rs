use super::*;
use crate::{
    Intent, SimPlugin,
    arms::{Arms, Attack, Weapon},
    fight::{Fighter, Vitals},
    gardener::{Gardener, Hex, HexKind, PAUSE, WAKES, phases},
};
use bevy_app::App;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::{
    HOME, World,
    first_tree::{ARENA_AT, CHAMBER, WAY_IN},
};

const SPOTS: [(i32, i32); 5] = [(1, 0), (0, 1), (-1, 0), (1, 1), (0, -1)];

/// A hero so far out along the way into the last place, with nothing planted yet.
fn scene(out: f32) -> (App, Entity) {
    let mut app = App::new();
    let world = World::new(7);
    let at = ground_at(&world.terrain, world.terrain.last().at(out, 0.0));
    app.insert_resource(Place(world))
        .add_plugins((TimePlugin, SimPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
    wait(&mut app, 0.1);
    (app, hero)
}

fn wait(app: &mut App, seconds: f32) {
    (0..(seconds * 60.0).round().max(1.0) as usize).for_each(|_| app.update());
}

fn plant(app: &mut App, seeds: &[Seed]) {
    let mut regions = app.world_mut().resource_mut::<Regions>();
    for ((x, z), seed) in SPOTS.into_iter().zip(seeds) {
        regions.plant(RegionId::new(x, z), *seed);
    }
}

const OPENING: [Seed; 5] = [Seed::Frost, Seed::Frost, Seed::Ember, Seed::Gale, Seed::Ember];

fn last(app: &App) -> sylva_worldgen::Last {
    app.world().resource::<Place>().0.terrain.last()
}

fn first(app: &App) -> RegionId {
    app.world().resource::<Place>().0.terrain.first_tree()
}

fn vitals(app: &App, who: Entity) -> Vitals {
    *app.world().get::<Vitals>(who).unwrap()
}

fn put(app: &mut App, who: Entity, p: Vec2) {
    let at = ground_at(&app.world().resource::<Place>().0.terrain, p);
    *app.world_mut().get_mut::<Body>(who).unwrap() = Body::new(at);
}

fn keeper(app: &mut App) -> Option<Entity> {
    app.world_mut().query_filtered::<Entity, With<Gardener>>().iter(app.world()).next()
}

#[test]
fn the_seal_asks_for_five_regions_and_three_kinds() {
    let (mut app, _) = scene(WAY_IN);
    let gate = last(&app).gate()[2];
    let shut = |app: &App| app.world().resource::<Place>().0.blocked(gate, 0.3);
    for (seeds, broken, open) in [(&OPENING[..0], 0, false), (&OPENING[..4], 4, false), (&[Seed::Frost, Seed::Frost, Seed::Ember, Seed::Ember, Seed::Ember][..], 5, false), (&OPENING[..], 5, true)] {
        *app.world_mut().resource_mut::<Regions>() = Regions::default();
        plant(&mut app, seeds);
        let id = first(&app);
        let how = progress(app.world().resource::<Regions>(), id);
        assert_eq!((how.broken(), how.open()), (broken, open), "{seeds:?}");
        wait(&mut app, 0.1);
        assert_eq!(!shut(&app), open, "{seeds:?}");
    }
    assert_eq!([0, 1, 3, 4, 7].map(|planted| Progress { planted, kinds: 1 }.answer()), [0, 1, 2, 3, 3]);
}

#[test]
fn the_three_phases_follow_the_plantings() {
    let mut regions = Regions::default();
    let first = RegionId::new(6, 6);
    for (i, seed) in [Seed::Gale, Seed::Ember, Seed::Frost, Seed::Ember, Seed::Gale].into_iter().enumerate() {
        regions.plant(RegionId::new(i as i32, 9), seed);
    }
    // Two of gale and two of ember: the latest first, then the one planted once.
    assert_eq!(phases(&regions, Seeds::default(), first), [Seed::Gale, Seed::Ember, Seed::Frost]);
    let mut one = Regions::default();
    one.plant(RegionId::new(1, 9), Seed::Thorn);
    let mut found = Seeds::default();
    found.toggle(Seed::Bloom);
    assert_eq!(phases(&one, found, first), [Seed::Thorn, Seed::Bloom, Seed::Thorn]);
}

/// The hero in the arena, the roots open, and the Gardener awake and still.
fn fight() -> (App, Entity, Entity) {
    let (mut app, hero) = scene(ARENA_AT + 12.0);
    plant(&mut app, &OPENING);
    wait(&mut app, 0.2);
    let boss = keeper(&mut app).expect("it wakes");
    (app, hero, boss)
}

#[test]
fn it_wakes_in_the_arena_and_changes_at_each_third() {
    let (mut app, _, boss) = fight();
    let own = |app: &App| app.world().get::<Gardener>(boss).unwrap().phase;
    for phase in 0..2 {
        assert_eq!(own(&app), phase);
        let floor = vitals(&app, boss).floor;
        assert!(floor > 0.0);
        app.world_mut().get_mut::<Vitals>(boss).unwrap().health = floor;
        wait(&mut app, 0.1);
        assert_eq!(own(&app), phase + 1);
        assert!(vitals(&app, boss).arriving > 0.0, "nothing hurts it in the pause");
        wait(&mut app, PAUSE);
    }
    assert_eq!(vitals(&app, boss).floor, 0.0);
}

/// How much health a hero loses to one blow of the shears, standing so, `ahead` and `aside` of it.
fn blow(attack: Attack, ahead: f32, aside: f32, does: impl Fn(&mut Intent, f32)) -> f32 {
    let (mut app, hero, boss) = fight();
    app.world_mut().entity_mut(boss).remove::<Gardener>();
    let middle = last(&app).at(ARENA_AT, 0.0);
    put(&mut app, boss, middle);
    let way = Vec2::Y;
    app.world_mut().get_mut::<Body>(boss).unwrap().yaw = (-way.x).atan2(-way.y);
    put(&mut app, hero, middle + way * ahead + way.perp() * aside);
    wait(&mut app, 0.3);
    let before = vitals(&app, hero).health;
    let mut since = 0.0;
    for _ in 0..240 {
        let mut intent = app.world_mut().get_mut::<Intent>(boss).unwrap();
        if since == 0.0 {
            (intent.attack, intent.art) = (true, Some(attack));
        }
        does(&mut app.world_mut().get_mut::<Intent>(hero).unwrap(), since);
        app.update();
        since += 1.0 / 60.0;
    }
    before - vitals(&app, hero).health
}

#[test]
fn every_blow_of_the_shears_can_be_avoided() {
    for attack in [Attack::Snip, Attack::Sweep, Attack::Cleave] {
        let windup = attack.blow().windup;
        assert!(windup > 0.45, "{attack:?} is told early enough");
        assert!(blow(attack, 2.0, 0.0, |_, _| {}) > 0.0, "{attack:?} reaches who stands there");
        // Away from where it falls.
        assert_eq!(blow(attack, 13.0, 0.0, |_, _| {}), 0.0, "{attack:?} has an end");
        // Or out of it by a roll or a jump at the last moment.
        let escapes = [0.2, 0.1, 0.0, -0.1].into_iter().any(|early| {
            let at = |since: f32| (since - (windup - early)).abs() < 0.009;
            blow(attack, 2.0, 0.0, |i, since| (i.walk, i.roll) = (if since > windup - early - 0.01 { Vec2::X } else { Vec2::ZERO }, i.roll || at(since))) == 0.0 || blow(attack, 2.0, 0.0, |i, since| (i.jump, i.jump_held) = (at(since), since > windup - early)) == 0.0
        });
        assert!(escapes, "{attack:?} cannot be dodged");
    }
}

/// What a spell of this kind takes from a hero who walks `way` from the moment it is told.
fn spell(kind: HexKind, way: Vec2) -> f32 {
    let (mut app, hero, boss) = fight();
    app.world_mut().entity_mut(boss).remove::<Gardener>();
    let middle = last(&app).at(ARENA_AT, 0.0);
    put(&mut app, boss, middle - Vec2::X * 9.0);
    put(&mut app, hero, middle);
    wait(&mut app, 0.3);
    let before = vitals(&app, hero).health;
    let at = ground_at(&app.world().resource::<Place>().0.terrain, middle);
    app.world_mut().spawn(Hex::new(kind, boss, at, Vec2::X));
    for _ in 0..200 {
        app.world_mut().get_mut::<Intent>(hero).unwrap().walk = way;
        app.update();
    }
    before - vitals(&app, hero).health
}

#[test]
fn every_spell_of_the_garden_can_be_walked_out_of() {
    for kind in [HexKind::Prison, HexKind::Fire, HexKind::Wall, HexKind::Lotus, HexKind::Whirl] {
        assert!(spell(kind, Vec2::ZERO) > 0.0, "{kind:?} catches who stays");
        assert_eq!(spell(kind, Vec2::Y), 0.0, "{kind:?} cannot be left in time");
    }
}

#[test]
fn its_own_fire_catches_it() {
    let (mut app, hero, boss) = fight();
    let middle = last(&app).at(ARENA_AT, 0.0);
    put(&mut app, hero, middle + Vec2::X * 12.0);
    wait(&mut app, 2.0);
    let place = app.world().get::<Body>(boss).unwrap().at;
    let before = vitals(&app, boss).health;
    app.world_mut().spawn(Hex::new(HexKind::Fire, boss, place, Vec2::X));
    wait(&mut app, 1.5);
    assert!(vitals(&app, boss).health < before && app.world().get::<Fighter>(boss).unwrap().flinch > 0.0);
}

#[test]
fn the_last_seed_waits_for_its_keeper_and_gives_the_world_a_law() {
    let (mut app, hero, boss) = fight();
    let id = first(&app);
    app.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 1;
    let site = sylva_worldgen::Site::new(app.world().resource::<Place>().0.terrain, id);
    assert!(app.world().resource::<Regions>().awaits(app.world().get::<Arms>(hero).unwrap(), &site).is_none(), "not while it stands");
    {
        let mut own = app.world_mut().get_mut::<Vitals>(boss).unwrap();
        (own.floor, own.health) = (0.0, 0.0);
    }
    app.world_mut().resource_mut::<Regions>().tamed.insert(id);
    wait(&mut app, 0.2);
    assert!(app.world().resource::<Regions>().awaits(app.world().get::<Arms>(hero).unwrap(), &site).is_some());
    assert!(!app.world().resource::<Tally>().ended);
    app.world_mut().get_mut::<Arms>(hero).unwrap().found.toggle(Seed::Frost);
    let to = last(&app).at(16.0, 0.0);
    put(&mut app, hero, to);
    app.world_mut().get_mut::<Intent>(hero).unwrap().grow = Some(Seed::Frost);
    wait(&mut app, 0.3);
    assert_eq!(law(app.world().resource::<Regions>(), id), Some(Seed::Frost));
    assert!(app.world().resource::<Tally>().ended);
    assert_eq!(progress(app.world().resource::<Regions>(), id).planted, 5, "the First Tree counts for no root");
}

#[test]
fn a_death_against_the_keeper_leaves_the_light_within_reach() {
    let (mut app, hero, boss) = fight();
    let way_in = app.world().resource::<Place>().0.site(first(&app)).unwrap().spawn;
    let middle = last(&app).at(ARENA_AT, 0.0);
    put(&mut app, hero, middle);
    app.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 1;
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
    wait(&mut app, 6.0);
    assert_eq!(app.world().resource::<Tally>().deaths, 1);
    let body = app.world().get::<Body>(hero).unwrap().at;
    assert!(body.distance(way_in) < 3.0 && !vitals(&app, hero).is_down(), "up again at the way in, at {body}");
    assert!(app.world().get_entity(boss).is_err(), "the fight starts over");
    let light = app.world().resource::<Remnants>().0[&0];
    assert!(light.at.xz().distance(middle) > WAKES && light.at.xz().distance(middle) < CHAMBER * 2.0, "{}", light.at);
    assert!(!app.world().resource::<Place>().0.blocked(light.at.xz(), 0.3));
    put(&mut app, hero, light.at.xz());
    wait(&mut app, 0.5);
    assert_eq!(app.world().get::<Arms>(hero).unwrap().hearts, 1);
    assert!(keeper(&mut app).is_none(), "taking it wakes nothing");
}

#[test]
fn the_chambers_wake_and_stay_empty() {
    let (mut app, hero) = scene(WAY_IN);
    plant(&mut app, &OPENING);
    wait(&mut app, 0.2);
    let waiting = |app: &mut App| app.world_mut().query::<(Entity, &Waiting)>().iter(app.world()).map(|(who, _)| who).collect::<Vec<_>>();
    assert!(waiting(&mut app).is_empty());
    let middle = last(&app).at(CHAMBERS_AT[0], 0.0);
    put(&mut app, hero, middle);
    wait(&mut app, 0.2);
    let there = waiting(&mut app);
    assert_eq!(there.len(), WAIT[0]);
    for who in there {
        app.world_mut().get_mut::<Vitals>(who).unwrap().health = 0.0;
    }
    wait(&mut app, 0.5);
    assert!(app.world().resource::<Chambers>().cleared[0]);
}

#[test]
fn whoever_walks_out_returns_where_they_did_before() {
    let (mut app, hero) = scene(WAY_IN + 10.0);
    let before = vitals(&app, hero).returns_to();
    let way_in = app.world().resource::<Place>().0.site(first(&app)).unwrap().spawn;
    let to = last(&app).at(CHAMBERS_AT[0], 0.0);
    put(&mut app, hero, to);
    wait(&mut app, 0.1);
    assert_eq!(vitals(&app, hero).returns_to(), way_in);
    let to = last(&app).at(WAY_IN + 10.0, 0.0);
    put(&mut app, hero, to);
    wait(&mut app, 0.1);
    assert_eq!(vitals(&app, hero).returns_to(), before);
}

#[test]
fn after_a_planting_somebody_walks_the_roads() {
    let (mut app, hero) = scene(WAY_IN);
    plant(&mut app, &OPENING[..1]);
    let land = app.world().resource::<Place>().0.terrain;
    let spot = land.along_roads(HOME, 6.0).into_iter().map(|(p, _)| p).find(|p| land.heart(HOME).distance(*p) > FROM_TREE + 20.0).expect("a road far from the tree");
    put(&mut app, hero, spot);
    wait(&mut app, 0.5);
    app.world_mut().resource_mut::<Patrols>().waited = EVERY[0];
    let walking = |app: &mut App| app.world_mut().query::<&Patrol>().iter(app.world()).count();
    wait(&mut app, 0.2);
    assert_eq!(walking(&mut app), 1);
}

#[test]
fn a_frozen_enemy_stays_so_longer_under_the_law_of_frost() {
    let (mut app, _, boss) = fight();
    app.world_mut().entity_mut(boss).remove::<Gardener>();
    let id = first(&app);
    app.world_mut().resource_mut::<Regions>().plant(id, Seed::Frost);
    app.world_mut().get_mut::<Fighter>(boss).unwrap().held = 1.0;
    wait(&mut app, 0.05);
    let held = app.world().get::<Fighter>(boss).unwrap().held;
    assert!(held > 1.3, "{held}");
}
