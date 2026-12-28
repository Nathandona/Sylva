use super::*;
use crate::{
    Intent, SimPlugin,
    arms::{Arms, Weapon},
    fight::{Fighter, Vitals},
    gardener::{APART, Gardener, HEALTH, Hex, HexKind, INTRO, KNEELS, PAUSE, PER_HERO, Stroke, WAKES, Weak, Work, phases},
};
use bevy_app::App;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::{
    HOME, World,
    first_tree::{ARENA_AT, BED, CHAMBER, DOOR_AT, GARDEN, STAIR, WAY_IN},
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
fn it_wakes_in_the_garden_and_changes_at_each_third() {
    let (mut app, _, boss) = fight();
    let own = |app: &App| app.world().get::<Gardener>(boss).unwrap().phase;
    assert!(vitals(&app, boss).arriving > 0.0, "nothing hurts it while it wakes");
    wait(&mut app, INTRO);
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
    // Rooted in the middle for the last phase.
    let middle = last(&app).at(ARENA_AT, 0.0);
    assert!(app.world().get::<Body>(boss).unwrap().at.xz().distance(middle) < 0.5);
}

/// The garden with the Gardener struck dumb in its middle, and the hero `far` metres from it.
fn silent(far: f32) -> (App, Entity, Entity, Vec2) {
    let (mut app, hero, boss) = fight();
    app.world_mut().entity_mut(boss).remove::<Gardener>();
    let middle = last(&app).at(ARENA_AT, 0.0);
    put(&mut app, boss, middle);
    put(&mut app, hero, middle + Vec2::X * far);
    {
        let mut own = app.world_mut().get_mut::<Vitals>(hero).unwrap();
        (own.health_most, own.health) = (160.0, 160.0);
    }
    wait(&mut app, 0.3);
    (app, hero, boss, middle)
}

/// Plays one stroke of the Gardener, aimed at a hero `far` metres away who does `does`, and says
/// how much health they lose.
fn stroke(work: Work, far: f32, does: impl Fn(&mut Intent, f32)) -> f32 {
    let (mut app, hero, boss, middle) = silent(far);
    let land = app.world().resource::<Place>().0.terrain;
    let from = ground_at(&land, middle);
    let prey = app.world().get::<Body>(hero).unwrap().at;
    let at = match work {
        Work::Shear | Work::Flare | Work::Stamp | Work::Lamp => from,
        Work::Topiary => ground_at(&land, middle + Vec2::X * 3.5),
        _ => prey,
    };
    app.world_mut().spawn(Stroke::new(work, boss, from, at, Vec2::X));
    let before = vitals(&app, hero).health;
    let mut since = 0.0;
    for _ in 0..240 {
        does(&mut app.world_mut().get_mut::<Intent>(hero).unwrap(), since);
        app.update();
        since += 1.0 / 60.0;
    }
    before - vitals(&app, hero).health
}

/// Jumps at this moment, and holds the key.
fn jumps(at: f32) -> impl Fn(&mut Intent, f32) {
    move |i, since| (i.jump, i.jump_held) = ((since - at).abs() < 0.009, since > at - 0.01 && since < at + 0.5)
}

/// Runs this way between these two moments.
fn runs(way: Vec2, from: f32, to: f32) -> impl Fn(&mut Intent, f32) {
    move |i, since| (i.walk, i.run) = (if since >= from && since < to { way } else { Vec2::ZERO }, true)
}

#[test]
fn every_stroke_catches_who_stands_and_has_its_answer() {
    let still = |_: &mut Intent, _: f32| {};
    let answers: [(Work, f32, Box<dyn Fn(&mut Intent, f32)>); 9] = [
        // Jump over what is low.
        (Work::Shear, 6.0, Box::new(jumps(1.0))),
        (Work::Stamp, 6.0, Box::new(jumps(1.06))),
        // Out from between the blades before they shut.
        (Work::Snap, 8.0, Box::new(runs(Vec2::Y, 0.3, 1.5))),
        // Wait, then roll.
        (Work::Stab, 8.0, Box::new(|i: &mut Intent, since: f32| (i.walk, i.roll) = (if since > 1.3 { Vec2::Y } else { Vec2::ZERO }, i.roll || (since - 1.3).abs() < 0.009))),
        // Away from its feet.
        (Work::Flare, 3.0, Box::new(runs(Vec2::X, 0.25, 2.0))),
        // Into a gap between two furrows.
        (Work::Rake, 8.0, Box::new(runs(Vec2::Y, 0.3, 0.6))),
        (Work::Grab, 13.0, Box::new(runs(Vec2::Y, 0.3, 1.2))),
        (Work::Topiary, 10.0, Box::new(runs(Vec2::Y, 0.3, 1.2))),
        // Into the dark under the lamp.
        (Work::Lamp, 9.0, Box::new(runs(Vec2::NEG_X, 0.3, 0.85))),
    ];
    for (work, far, answer) in answers {
        let (warns, ..) = work.times();
        assert!(warns >= 0.9, "{work:?} is told early enough");
        assert!(work.damage() <= 0.45 * 160.0, "{work:?}");
        assert_eq!(stroke(work, far, still), work.damage(), "{work:?} reaches who stands there");
        assert_eq!(stroke(work, far, answer), 0.0, "{work:?} has its answer");
    }
    // A stab follows whoever moves too soon.
    let early = |i: &mut Intent, since: f32| (i.walk, i.roll) = (if (0.2..0.3).contains(&since) { Vec2::Y } else { Vec2::ZERO }, i.roll || (since - 0.2).abs() < 0.009);
    assert!(stroke(Work::Stab, 8.0, early) > 0.0, "it has to be waited for");
    // Out of reach of the ring of the lamp on the far side too.
    assert_eq!(stroke(Work::Lamp, 16.0, still), 0.0);
}

#[test]
fn a_bowled_pad_can_be_sent_back_into_it() {
    let (mut app, hero, boss) = fight();
    wait(&mut app, INTRO);
    let middle = last(&app).at(ARENA_AT, 0.0);
    app.world_mut().entity_mut(boss).get_mut::<Gardener>().unwrap().rest = 100.0;
    app.world_mut().entity_mut(boss).get_mut::<Gardener>().unwrap().spell = 100.0;
    put(&mut app, boss, middle);
    put(&mut app, hero, middle + Vec2::X * 10.0);
    let land = app.world().resource::<Place>().0.terrain;
    let from = ground_at(&land, middle);
    app.world_mut().spawn(Stroke::new(Work::Topiary, boss, from, ground_at(&land, middle + Vec2::X * 3.5), Vec2::X));
    let before = (vitals(&app, hero).health, vitals(&app, boss).health);
    for tick in 0..240 {
        let ball = app.world_mut().query::<&Stroke>().iter(app.world()).next().map(|stroke| stroke.ball());
        let at = app.world().get::<Body>(hero).unwrap().at.xz();
        let mut intent = app.world_mut().get_mut::<Intent>(hero).unwrap();
        intent.face = Some(Vec2::NEG_X);
        intent.attack |= tick > 30 && ball.is_some_and(|ball| (3.0..3.9).contains(&ball.distance(at)));
        app.update();
    }
    assert_eq!(vitals(&app, hero).health, before.0, "it never arrived");
    assert!(before.1 - vitals(&app, boss).health >= crate::gardener::BOWLED - 1.0, "it came home");
    assert!(app.world().get::<Fighter>(boss).unwrap().flinch > 0.0);
}

fn weak(app: &mut App) -> Vec<(Entity, bool)> {
    app.world_mut().query::<(Entity, &Weak)>().iter(app.world()).map(|(who, weak)| (who, weak.mask)).collect()
}

#[test]
fn a_stuck_arm_and_a_fallen_mask_can_be_struck() {
    let (mut app, hero, boss) = fight();
    wait(&mut app, INTRO);
    {
        let mut own = app.world_mut().get_mut::<Gardener>(boss).unwrap();
        (own.rest, own.spell) = (100.0, 100.0);
    }
    let middle = last(&app).at(ARENA_AT, 0.0);
    let land = app.world().resource::<Place>().0.terrain;
    put(&mut app, hero, middle + Vec2::X * 14.0);
    app.world_mut().spawn(Stroke::new(Work::Stab, boss, ground_at(&land, middle), ground_at(&land, middle + Vec2::Y * 9.0), Vec2::Y));
    wait(&mut app, 1.9);
    let arm = weak(&mut app);
    assert!(arm.len() == 1 && !arm[0].1, "{arm:?}");
    let before = vitals(&app, boss).health;
    app.world_mut().get_mut::<Vitals>(arm[0].0).unwrap().health -= 100.0;
    wait(&mut app, 0.05);
    assert!(before - vitals(&app, boss).health >= 149.0, "a blow on the arm counts for more");
    wait(&mut app, 3.0);
    assert!(weak(&mut app).is_empty(), "it pulls it out again");

    app.world_mut().get_mut::<Fighter>(boss).unwrap().balance.add(100.0);
    wait(&mut app, 0.2);
    let mask = weak(&mut app);
    assert!(mask.len() == 1 && mask[0].1, "{mask:?}");
    let down = app.world().get::<Fighter>(boss).unwrap().balance.down;
    assert!(down > KNEELS - 0.4, "{down}");
    let before = vitals(&app, boss).health;
    app.world_mut().get_mut::<Vitals>(mask[0].0).unwrap().health -= 50.0;
    wait(&mut app, 0.05);
    assert!(before - vitals(&app, boss).health > 100.0);
    wait(&mut app, KNEELS);
    assert!(weak(&mut app).is_empty());
}

/// Lets it work on a hero who does nothing and cannot die, and gives each stroke it tells with the
/// seconds from the start until it could first hurt, and the longest it can.
fn watch(app: &mut App, hero: Entity, start: f32, seconds: f32, told: &mut Vec<(Work, f32, f32)>) {
    let mut known = std::collections::HashSet::new();
    known.extend(app.world_mut().query_filtered::<Entity, With<Stroke>>().iter(app.world()));
    for tick in 0..(seconds * 60.0) as usize {
        let mut own = app.world_mut().get_mut::<Vitals>(hero).unwrap();
        own.health = own.health_most;
        app.update();
        let now = start + tick as f32 / 60.0;
        for (entity, stroke) in app.world_mut().query::<(Entity, &Stroke)>().iter(app.world()) {
            if !known.insert(entity) {
                continue;
            }
            let (warns, lasts, _) = stroke.work.times();
            told.push((stroke.work, now + warns - stroke.age, now + warns + lasts - stroke.age));
        }
    }
}

#[test]
fn its_work_never_lands_twice_at_once_and_each_stroke_comes() {
    let (mut app, hero, boss) = fight();
    wait(&mut app, INTRO);
    let mut seen = Vec::new();
    for phase in 0..3 {
        let mut told = Vec::new();
        watch(&mut app, hero, 0.0, 60.0, &mut told);
        let middle = last(&app).at(ARENA_AT, 0.0);
        put(&mut app, hero, middle + Vec2::X * 15.0);
        watch(&mut app, hero, 60.0, 30.0, &mut told);
        assert!(told.len() > 15, "phase {phase}: only {} strokes", told.len());
        told.sort_by(|a, b| a.1.total_cmp(&b.1));
        // A bowled pad is out of the way of what follows: it rolls on for a long while.
        for pair in told.windows(2).filter(|pair| pair[0].0 != Work::Topiary) {
            assert!(pair[1].1 - pair[0].1 >= APART - 0.05, "phase {phase}: {pair:?}");
        }
        seen.extend(told.iter().map(|(work, ..)| *work));
        let floor = vitals(&app, boss).floor;
        app.world_mut().get_mut::<Vitals>(boss).unwrap().health = floor;
        app.world_mut().get_mut::<Fighter>(boss).unwrap().balance = Default::default();
        wait(&mut app, PAUSE + 0.2);
    }
    for work in Work::ALL {
        assert!(seen.contains(&work), "{work:?} never came");
    }
}

#[test]
fn two_heroes_are_fought_in_turn() {
    let (mut app, one) = scene(ARENA_AT + 12.0);
    let at = ground_at(&app.world().resource::<Place>().0.terrain, last(&app).at(ARENA_AT + 8.0, 6.0));
    let two = app.world_mut().spawn((Player(1), Arms::new(Weapon::Daggers), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
    plant(&mut app, &OPENING);
    wait(&mut app, 0.2);
    let boss = keeper(&mut app).expect("it wakes");
    assert_eq!(vitals(&app, boss).health_most, HEALTH + PER_HERO);
    wait(&mut app, INTRO);
    let mut hurt = [false; 2];
    for _ in 0..1800 {
        for (i, hero) in [one, two].into_iter().enumerate() {
            let mut own = app.world_mut().get_mut::<Vitals>(hero).unwrap();
            hurt[i] |= own.health < own.health_most;
            own.health = own.health_most;
        }
        app.update();
    }
    assert_eq!(hurt, [true, true]);
}

#[test]
fn the_roots_close_behind_but_never_keep_anyone_out() {
    let (mut app, hero, boss) = fight();
    wait(&mut app, 0.2);
    let way_out = last(&app).axis;
    let out = |app: &App, who: Entity| last(app).measure(app.world().get::<Body>(who).unwrap().at.xz()).0;
    let walk = |app: &mut App, who: Entity, way: Vec2, seconds: f32| {
        for _ in 0..(seconds * 60.0) as usize {
            (app.world_mut().get_mut::<Intent>(who).unwrap().walk, app.world_mut().get_mut::<Vitals>(who).unwrap().health) = (way, 100.0);
            app.update();
        }
    };
    let to = last(&app).at(ARENA_AT + 10.0, 0.0);
    put(&mut app, hero, to);
    walk(&mut app, hero, way_out, 5.0);
    assert!(out(&app, hero) <= DOOR_AT, "{} out of the garden", out(&app, hero));
    // A friend who comes back walks in from the top of the stair.
    let at = ground_at(&app.world().resource::<Place>().0.terrain, last(&app).at(STAIR.1 + 2.0, 1.0));
    let friend = app.world_mut().spawn((Player(1), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
    walk(&mut app, friend, -way_out, 5.0);
    assert!(out(&app, friend) < ARENA_AT + GARDEN, "{} stayed out", out(&app, friend));
    // Once it is beaten, the way is open again.
    {
        let mut own = app.world_mut().get_mut::<Vitals>(boss).unwrap();
        (own.floor, own.health, own.arriving) = (0.0, 0.0, 0.0);
    }
    walk(&mut app, hero, way_out, 6.0);
    assert!(out(&app, hero) > DOOR_AT + 1.0, "{} kept in", out(&app, hero));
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
    wait(&mut app, INTRO);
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
    let to = last(&app).at(BED + 1.0, 0.0);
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

#[test]
fn the_garden_counts_late_arrivals_but_not_distant_friends() {
    let (mut app, one, boss) = fight();
    let at = app.world().get::<Body>(one).unwrap().at;
    let far = ground_at(&app.world().resource::<Place>().0.terrain, last(&app).at(WAY_IN, 0.0));
    let friends: Vec<_> = (1..4).map(|id| {
        app.world_mut().spawn((Player(id), Arms::hero(), Body::new(far), Fighter::new(Side::Heroes), Vitals::hero(far))).id()
    }).collect();
    wait(&mut app, 0.1);
    assert_eq!(vitals(&app, boss).health_most, HEALTH);
    for (i, friend) in friends.iter().enumerate() {
        *app.world_mut().get_mut::<Body>(*friend).unwrap() = Body::new(at);
        wait(&mut app, 0.1);
        assert_eq!(vitals(&app, boss).health_most, HEALTH + (i + 1) as f32 * PER_HERO);
    }
    app.world_mut().get_mut::<Vitals>(one).unwrap().health = 0.0;
    wait(&mut app, 2.6);
    assert_eq!(keeper(&mut app), Some(boss));
    assert!(vitals(&app, one).is_down());
}
