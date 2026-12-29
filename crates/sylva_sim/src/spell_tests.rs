use super::*;
use crate::{
    Body, Intent, Place, Player, SimPlugin,
    arms::Own,
    foe::{Brain, foe},
    magic::Shot,
    movement::ROLL_TIME,
};
use bevy_app::App;
use bevy_ecs::message::Message;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::{Dweller, World};

/// A hero with these seeds planted, in this order, and one hollow that does nothing `gap` metres
/// in front of them.
fn scene(weapon: Weapon, seeds: &[Seed], gap: f32) -> (App, Entity, Entity) {
    let mut app = App::new();
    let mut world = World::new(7);
    world.home_mut().lairs.clear();
    let spawn = world.home().spawn;
    app.insert_resource(Place(world))
        .add_plugins((TimePlugin, SimPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let hero = join(&mut app, weapon, seeds, spawn);
    let foe = enemy(&mut app, Dweller::Hollow, hero, Vec3::NEG_Z * gap);
    app.update();
    (app, hero, foe)
}

fn join(app: &mut App, weapon: Weapon, seeds: &[Seed], at: Vec3) -> Entity {
    let mut arms = Arms::new(weapon);
    arms.gear.slots = 3;
    for seed in seeds {
        arms.found.toggle(*seed);
        arms.plant(*seed);
    }
    app.world_mut().spawn((Player(0), arms, Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
}

/// An enemy that never thinks, placed from the hero.
fn enemy(app: &mut App, kind: Dweller, hero: Entity, gap: Vec3) -> Entity {
    let at = body(app, hero).at + gap;
    app.world_mut().spawn(foe(kind, at, 3)).remove::<Brain>().id()
}

fn body(app: &App, who: Entity) -> Body {
    *app.world().get::<Body>(who).unwrap()
}

fn vitals(app: &App, who: Entity) -> Vitals {
    *app.world().get::<Vitals>(who).unwrap()
}

fn fighter(app: &App, who: Entity) -> &Fighter {
    app.world().get::<Fighter>(who).unwrap()
}

fn lost(app: &App, who: Entity) -> f32 {
    vitals(app, who).health_most - vitals(app, who).health
}

fn wish(app: &mut App, who: Entity, f: impl FnOnce(&mut Intent)) {
    f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
}

fn run(app: &mut App, ticks: usize) {
    (0..ticks).for_each(|_| app.update());
}

/// What was told during these ticks.
fn hear<M: Message + Copy>(app: &mut App, ticks: usize) -> Vec<M> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        app.update();
        all.extend(app.world_mut().resource_mut::<Messages<M>>().drain());
    }
    all
}

fn sap(app: &mut App, hero: Entity, sap: f32) {
    app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = sap;
}

/// Fills the bar and casts the spell of this slot, straight ahead.
fn spell(app: &mut App, hero: Entity, slot: u8) {
    sap(app, hero, SAP_MOST);
    wish(app, hero, |i| (i.cast, i.face) = (Some(slot), Some(Vec2::NEG_Y)));
}

fn attack(app: &mut App, hero: Entity, heavy: bool) {
    wish(app, hero, |i| (i.attack, i.heavy, i.face) = (!heavy, heavy, Some(Vec2::NEG_Y)));
}

fn sturdy(app: &mut App, who: Entity) {
    let mut vitals = app.world_mut().get_mut::<Vitals>(who).unwrap();
    (vitals.health_most, vitals.health) = (1000.0, 1000.0);
}

fn fields(app: &mut App) -> Vec<Field> {
    app.world_mut().query::<&Field>().iter(app.world()).copied().collect()
}

#[test]
fn hits_draw_sap() {
    let (mut app, hero, _) = scene(Weapon::Staff, &[], 4.0);
    run(&mut app, 300);
    assert_eq!(vitals(&app, hero).sap, 0.0, "it never fills by itself");
    attack(&mut app, hero, false);
    run(&mut app, 60);
    assert_eq!(vitals(&app, hero).sap, LIGHT_SAP);
    attack(&mut app, hero, true);
    run(&mut app, 90);
    assert_eq!(vitals(&app, hero).sap, LIGHT_SAP + HEAVY_SAP);
    // Kept after the fight. Death leaves it under a light.
    run(&mut app, 60 * 20);
    assert_eq!(vitals(&app, hero).sap, LIGHT_SAP + HEAVY_SAP);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
    run(&mut app, 60 * 4);
    assert_eq!(vitals(&app, hero).sap, 0.0);
    assert_eq!(app.world().resource::<crate::risk::Remnants>().0[&0].sap, LIGHT_SAP + HEAVY_SAP);
}

#[test]
fn one_attack_draws_from_two_enemies_at_most() {
    let (mut app, hero, _) = scene(Weapon::Staff, &[], 1.4);
    enemy(&mut app, Dweller::Hollow, hero, Vec3::new(1.0, 0.0, -1.2));
    enemy(&mut app, Dweller::Hollow, hero, Vec3::new(-1.0, 0.0, -1.2));
    attack(&mut app, hero, false);
    let hits = hear::<Struck>(&mut app, 40).len();
    assert_eq!((hits, vitals(&app, hero).sap), (3, 2.0 * LIGHT_SAP));
}

#[test]
fn a_spell_is_paid_when_it_leaves() {
    let (mut app, hero, _) = scene(Weapon::Staff, &[Seed::Ember], 6.0);
    // Not enough.
    sap(&mut app, hero, cost(Seed::Ember) - 1.0);
    wish(&mut app, hero, |i| i.cast = Some(0));
    assert_eq!(hear::<Refused>(&mut app, 30), [Refused { by: hero, why: Why::Sap }]);
    assert!(fields(&mut app).is_empty() && vitals(&app, hero).sap == cost(Seed::Ember) - 1.0);
    // A roll takes it back, and it blocks other attacks meanwhile.
    spell(&mut app, hero, 0);
    run(&mut app, 8);
    attack(&mut app, hero, false);
    run(&mut app, 2);
    assert_eq!(fighter(&app, hero).swing, Some(Attack::Spell));
    wish(&mut app, hero, |i| (i.roll, i.walk) = (true, Vec2::X));
    run(&mut app, 90);
    assert_eq!(vitals(&app, hero).sap, SAP_MOST);
    // So does a wound.
    spell(&mut app, hero, 0);
    run(&mut app, 8);
    let claw = enemy(&mut app, Dweller::Hollow, hero, Vec3::NEG_Z * 1.4);
    wish(&mut app, claw, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
    app.world_mut().get_mut::<Fighter>(claw).unwrap().swings = 0;
    // The claw takes 0.7 s, so the cast is asked for again just before it lands.
    run(&mut app, 40);
    spell(&mut app, hero, 0);
    run(&mut app, 30);
    assert!(lost(&app, hero) > 0.0);
    assert_eq!(vitals(&app, hero).sap, SAP_MOST);
    // An empty slot says nothing and does nothing.
    wish(&mut app, hero, |i| i.cast = Some(2));
    run(&mut app, 2);
    assert_eq!(fighter(&app, hero).swing, None);
}

#[test]
fn ice_holds_at_a_distance_and_only_slows_the_tough() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Frost], 7.0);
    let elder = enemy(&mut app, Dweller::Elder, hero, Vec3::new(1.5, 0.0, -7.0));
    spell(&mut app, hero, 0);
    run(&mut app, 30);
    assert_eq!(vitals(&app, hero).sap, SAP_MOST - cost(Seed::Frost));
    assert_eq!((lost(&app, hollow), lost(&app, elder)), (PRISON_HURTS, PRISON_HURTS));
    assert!(fighter(&app, hollow).held > 2.0 && fighter(&app, hollow).marks.frozen > 2.0);
    let slowed = fighter(&app, elder);
    assert!(slowed.held == 0.0 && slowed.chill > 0.0 && slowed.marks.frozen > 0.5 && slowed.marks.frozen < TOUGH_FROZEN);
    run(&mut app, 160);
    assert!(fighter(&app, hollow).held == 0.0 && fighter(&app, hollow).marks.frozen == 0.0);
}

#[test]
fn a_wall_of_brambles_slows_and_bleeds_who_touches_it() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Thorn], 7.0);
    let beside = enemy(&mut app, Dweller::Hollow, hero, Vec3::new(2.5, 0.0, -7.0));
    let past = enemy(&mut app, Dweller::Hollow, hero, Vec3::new(0.0, 0.0, -10.0));
    for who in [hollow, beside, past] {
        sturdy(&mut app, who);
    }
    spell(&mut app, hero, 0);
    run(&mut app, 30);
    assert!(fighter(&app, hollow).marks.mired > 0.0 && body(&app, hollow).pace == MIRED);
    assert!(fighter(&app, beside).marks.bleeding > 0.0);
    assert_eq!(fighter(&app, past).marks.bleeding, 0.0);
    run(&mut app, 60 * 12);
    assert!(lost(&app, hollow) > 30.0 && lost(&app, past) == 0.0);
    assert!(fields(&mut app).is_empty());
}

#[test]
fn a_lotus_gives_only_so_much() {
    let (mut app, hero, _) = scene(Weapon::Staff, &[Seed::Bloom], 12.0);
    let at = body(&app, hero).at + Vec3::NEG_Z * AHEAD;
    wish(&mut app, hero, |i| i.look = Some(Vec2::NEG_Y));
    spell(&mut app, hero, 0);
    // Nobody to aim at: it falls ahead. The hollow is beyond its reach.
    run(&mut app, 25);
    app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
    let mut hurt = app.world_mut().get_mut::<Vitals>(hero).unwrap();
    (hurt.health, hurt.calm) = (20.0, -100.0);
    run(&mut app, 60 * 7);
    assert!((vitals(&app, hero).health - 20.0 - LOTUS_HOLDS).abs() < 0.5, "{}", vitals(&app, hero).health);
}

#[test]
fn a_fire_seed_falls_late_and_bursts_wide() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Ember], 7.0);
    let beside = enemy(&mut app, Dweller::Hollow, hero, Vec3::new(2.5, 0.0, -7.0));
    sturdy(&mut app, hollow);
    spell(&mut app, hero, 0);
    run(&mut app, 45);
    assert_eq!(lost(&app, hollow), 0.0, "still falling");
    run(&mut app, 30);
    assert_eq!(lost(&app, hollow), FIRE_HURTS);
    assert!(vitals(&app, beside).health < 72.0);
    assert_eq!((lost(&app, hero), fields(&mut app)[0].kind), (0.0, Kind::Embers));
}

#[test]
fn a_whirlwind_gathers_all_but_the_tough() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Gale], 7.0);
    let beside = enemy(&mut app, Dweller::Hollow, hero, Vec3::new(3.5, 0.0, -7.0));
    let elder = enemy(&mut app, Dweller::Elder, hero, Vec3::new(-4.0, 0.0, -7.0));
    run(&mut app, 2);
    let stood = body(&app, elder).at;
    spell(&mut app, hero, 0);
    run(&mut app, 200);
    assert!(body(&app, beside).at.distance(body(&app, hollow).at) < 1.6);
    assert!(body(&app, elder).at.distance(stood) < 0.1);
    assert!(lost(&app, hollow) > 20.0 && lost(&app, beside) > 10.0);
}

#[test]
fn daggers_frost_holds_around_and_leaps_back() {
    let (mut app, hero, hollow) = scene(Weapon::Daggers, &[Seed::Frost], 1.5);
    let from = body(&app, hero).at;
    spell(&mut app, hero, 0);
    run(&mut app, 22);
    assert!(fighter(&app, hero).dashing(), "untouchable");
    assert!(fighter(&app, hollow).held > 0.0);
    run(&mut app, 40);
    let gone = body(&app, hero).at.distance(from);
    assert!((4.0..5.5).contains(&gone), "leapt {gone} m");
}

#[test]
fn daggers_thorn_leaves_brambles_behind_a_dash() {
    let (mut app, hero, hollow) = scene(Weapon::Daggers, &[Seed::Thorn], 3.0);
    let from = body(&app, hero).at;
    sturdy(&mut app, hollow);
    spell(&mut app, hero, 0);
    run(&mut app, 60);
    assert!(body(&app, hero).at.distance(from) > 4.5);
    let trail = fields(&mut app)[0];
    assert!(trail.kind == Kind::Brambles && trail.half > 2.0);
    assert!(fighter(&app, hollow).marks.bleeding > 0.0 && lost(&app, hollow) > 0.0);
}

#[test]
fn daggers_bloom_feeds_whoever_hits_the_marked() {
    let (mut app, hero, hollow) = scene(Weapon::Daggers, &[Seed::Bloom], 1.5);
    app.world_mut().get_mut::<Arms>(hero).unwrap().seeds.toggle(Seed::Bloom);
    app.world_mut().get_mut::<Arms>(hero).unwrap().seeds.toggle(Seed::Bloom);
    app.world_mut().get_mut::<Body>(hollow).unwrap().yaw = std::f32::consts::PI;
    spell(&mut app, hero, 0);
    run(&mut app, 60);
    assert!(fighter(&app, hollow).marks.lotus > 0.0);
    let mut hurt = app.world_mut().get_mut::<Vitals>(hero).unwrap();
    (hurt.health, hurt.calm) = (30.0, 0.0);
    attack(&mut app, hero, false);
    run(&mut app, 30);
    // A cut in the face: the passive seed gives nothing, the mark does.
    assert!((vitals(&app, hero).health - 30.0 - lost(&app, hollow) * DRAINS).abs() < 0.1);
    // Nobody to mark, nothing spent.
    let (mut app, hero, _) = scene(Weapon::Daggers, &[Seed::Bloom], 15.0);
    spell(&mut app, hero, 0);
    assert_eq!(hear::<Refused>(&mut app, 30), [Refused { by: hero, why: Why::Nobody }]);
    assert_eq!(vitals(&app, hero).sap, SAP_MOST);
}

#[test]
fn daggers_ember_waits_for_a_blade_in_the_back() {
    let hurt = |back: bool| {
        let (mut app, hero, hollow) = scene(Weapon::Daggers, &[Seed::Ember], 1.5);
        app.world_mut().get_mut::<Arms>(hero).unwrap().seeds.toggle(Seed::Ember);
        app.world_mut().get_mut::<Arms>(hero).unwrap().seeds.toggle(Seed::Ember);
        sturdy(&mut app, hollow);
        app.world_mut().get_mut::<Body>(hollow).unwrap().yaw = if back { 0.0 } else { std::f32::consts::PI };
        spell(&mut app, hero, 0);
        run(&mut app, 45);
        assert!(fighter(&app, hollow).marks.seed.is_some() && lost(&app, hollow) == 0.0);
        attack(&mut app, hero, false);
        run(&mut app, 40);
        let early = lost(&app, hollow);
        run(&mut app, 60 * 6);
        (early, lost(&app, hollow))
    };
    let (early, all) = hurt(true);
    // A cut of 7 doubled from behind, and the seed. The passive seed does nothing on a light cut.
    assert_eq!((early, all), (14.0 + SET_OFF, 14.0 + SET_OFF));
    assert_eq!(hurt(false), (7.0, 7.0 + BY_ITSELF));
}

#[test]
fn daggers_gale_goes_up_and_comes_down_on_the_target() {
    let (mut app, hero, hollow) = scene(Weapon::Daggers, &[Seed::Gale], 6.0);
    let beside = enemy(&mut app, Dweller::Hollow, hero, Vec3::new(1.8, 0.0, -6.0));
    sturdy(&mut app, hollow);
    let (ground, stood) = (body(&app, hero).at.y, body(&app, beside).at);
    let aimed = body(&app, hollow).at;
    spell(&mut app, hero, 0);
    let mut top = 0.0f32;
    for _ in 0..90 {
        app.update();
        top = top.max(body(&app, hero).at.y - ground);
    }
    assert!((2.4..3.6).contains(&top), "rose {top} m");
    assert!(body(&app, hero).at.distance(aimed) < 1.0);
    assert_eq!(lost(&app, hollow), DIVE_HURTS);
    assert!(lost(&app, beside) >= GUST_HURTS && body(&app, beside).at.distance(stood) > 1.0);
    assert!(fighter(&app, hero).flight.is_none());
}

fn kinds(reacted: &[Reacted]) -> Vec<Reaction> {
    reacted.iter().map(|reacted| reacted.kind).collect()
}

#[test]
fn a_heavy_blow_shatters_the_frozen() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Frost], 4.0);
    let beside = enemy(&mut app, Dweller::Hollow, hero, Vec3::new(2.0, 0.0, -4.0));
    sturdy(&mut app, hollow);
    spell(&mut app, hero, 0);
    run(&mut app, 40);
    // A light one does not.
    attack(&mut app, hero, false);
    assert!(hear::<Reacted>(&mut app, 45).is_empty());
    sap(&mut app, hero, 0.0);
    let before = (lost(&app, hollow), lost(&app, beside));
    attack(&mut app, hero, true);
    let told = hear::<Reacted>(&mut app, 45);
    assert_eq!(kinds(&told), [Reaction::Shatter]);
    assert_eq!((told[0].by, told[0].victim), (hero, Some(hollow)));
    assert!(lost(&app, hollow) - before.0 >= 20.0 + SHATTERS);
    assert!(lost(&app, beside) - before.1 >= SPLINTERS);
    assert_eq!(fighter(&app, hollow).marks.frozen, 0.0);
    assert_eq!(vitals(&app, hero).sap, HEAVY_SAP + REACTION_SAP);
}

#[test]
fn fire_shatters_too_and_ignites_the_bleeding() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Thorn, Seed::Ember, Seed::Frost], 6.0);
    sturdy(&mut app, hollow);
    spell(&mut app, hero, 0);
    run(&mut app, 45);
    assert!(fighter(&app, hollow).marks.bleeding > 0.0);
    spell(&mut app, hero, 1);
    let told = hear::<Reacted>(&mut app, 80);
    assert_eq!(kinds(&told), [Reaction::Ignite]);

    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Frost, Seed::Ember], 6.0);
    sturdy(&mut app, hollow);
    spell(&mut app, hero, 0);
    run(&mut app, 45);
    spell(&mut app, hero, 1);
    assert_eq!(kinds(&hear::<Reacted>(&mut app, 80)), [Reaction::Shatter]);
}

#[test]
fn an_ember_heavy_blow_ignites() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Ember], 4.0);
    sturdy(&mut app, hollow);
    app.world_mut().get_mut::<Fighter>(hollow).unwrap().marks.bleeding = 4.0;
    app.world_mut().get_mut::<Fighter>(hollow).unwrap().marks.gash = GASH;
    attack(&mut app, hero, true);
    assert_eq!(kinds(&hear::<Reacted>(&mut app, 60)), [Reaction::Ignite]);
    assert!(lost(&app, hollow) > 20.0 + 3.0 * GASH * IGNITES);
    assert_eq!(fighter(&app, hollow).marks.bleeding, 0.0);
}

#[test]
fn nobody_is_set_alight_twice_in_a_second_whoever_lights_it() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Ember], 4.0);
    sturdy(&mut app, hollow);
    let at = body(&app, hollow).at;
    let other = join(&mut app, Weapon::Staff, &[Seed::Ember], at + Vec3::X * 8.0);
    // Brambles that wound on every tick, and fire that lasts under them.
    app.world_mut().spawn(Field { lasts: 30.0, ..Field::brambles(hero, at - Vec3::X, at + Vec3::X, 1.0) });
    let fire = app.world_mut().spawn(Field::new(Kind::Cinders, hero, at, 30.0, 1.0)).id();
    let first = hear::<Reacted>(&mut app, 50);
    assert_eq!(kinds(&first), [Reaction::Ignite]);
    // Another takes their turn once the wait is over.
    app.world_mut().despawn(fire);
    app.world_mut().spawn(Field::new(Kind::Cinders, other, at, 30.0, 1.0));
    let next = hear::<Reacted>(&mut app, 60);
    assert_eq!((kinds(&next), next.first().map(|told| told.by)), (vec![Reaction::Ignite], Some(other)));
}

#[test]
fn a_fire_seed_gives_its_sap_back_once_whatever_it_sets_off() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Ember], 4.0);
    crate::skills::tests::learnt(&mut app, hero, &[Skill::Sparks, Skill::EndlessFuse], [None; 3]);
    let at = body(&app, hollow).at;
    let gap = at - body(&app, hero).at;
    let mut all = vec![hollow];
    all.extend((0..14).map(|i| enemy(&mut app, Dweller::Hollow, hero, gap + Vec3::new((i % 5) as f32 - 2.0, 0.0, (i / 5) as f32 - 1.0))));
    all.iter().for_each(|foe| sturdy(&mut app, *foe));
    sap(&mut app, hero, 0.0);
    app.world_mut().spawn(Field::new(Kind::FireSeed, hero, at, 0.0, 1.0));
    run(&mut app, 60);
    assert_eq!(vitals(&app, hero).sap, crate::newspells::FUSE_SAP);
}

#[test]
fn wind_and_fire_make_a_storm_in_either_order() {
    for fire_first in [true, false] {
        let seeds = if fire_first { [Seed::Ember, Seed::Gale] } else { [Seed::Gale, Seed::Ember] };
        let (mut app, hero, hollow) = scene(Weapon::Staff, &seeds, 7.0);
        sturdy(&mut app, hollow);
        spell(&mut app, hero, 0);
        run(&mut app, if fire_first { 90 } else { 55 });
        let before = lost(&app, hollow);
        spell(&mut app, hero, 1);
        let told = hear::<Reacted>(&mut app, 180);
        assert_eq!(kinds(&told), [Reaction::Firestorm], "fire first: {fire_first}");
        assert!(lost(&app, hollow) - before > 30.0, "{}", lost(&app, hollow) - before);
    }
    // Too late, the ground is cold.
    let (mut app, hero, _) = scene(Weapon::Staff, &[Seed::Ember, Seed::Gale], 7.0);
    spell(&mut app, hero, 0);
    run(&mut app, 60 * 5);
    spell(&mut app, hero, 1);
    assert!(hear::<Reacted>(&mut app, 180).is_empty());
}

#[test]
fn whoever_is_thrown_into_another_is_stunned() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[Seed::Gale], 5.0);
    enemy(&mut app, Dweller::Hollow, hero, Vec3::NEG_Z * 6.2);
    attack(&mut app, hero, false);
    let told = hear::<Reacted>(&mut app, 60);
    assert_eq!(kinds(&told), [Reaction::Slam]);
    assert_eq!(told[0].victim, Some(hollow));
    assert!(lost(&app, hollow) >= 7.0 + SLAMS);
}

#[test]
fn passive_seeds_prepare_nothing() {
    for weapon in [Weapon::Staff, Weapon::Daggers] {
        let (mut app, hero, hollow) = scene(weapon, &[Seed::Frost, Seed::Thorn, Seed::Ember], 3.0);
        sturdy(&mut app, hollow);
        let mut told = Vec::new();
        for i in 0..8 {
            app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 100.0;
            attack(&mut app, hero, i % 2 == 0);
            told.extend(hear::<Reacted>(&mut app, 90));
            let marks = fighter(&app, hollow).marks;
            assert!(marks.frozen == 0.0 && marks.bleeding == 0.0 && marks.seed.is_none() && marks.lotus == 0.0);
        }
        assert!(told.is_empty() && lost(&app, hollow) > 20.0);
    }
}

#[test]
fn a_dodge_is_perfect_early_in_a_roll_only() {
    let claw = |rolling: f32| {
        let (mut app, hero, hollow) = scene(Weapon::Staff, &[], 1.5);
        wish(&mut app, hollow, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
        let mut told = Vec::new();
        for _ in 0..90 {
            let claw = fighter(&app, hollow);
            // Just before it lands.
            if claw.swing.is_some() && (0.70..0.75).contains(&claw.since) && body(&app, hero).roll == 0.0 {
                app.world_mut().get_mut::<Body>(hero).unwrap().roll = rolling;
            }
            told.extend(hear::<Dodged>(&mut app, 1));
        }
        (app, hero, hollow, told)
    };
    let (app, hero, hollow, told) = claw(ROLL_TIME - 0.02);
    assert_eq!(told.len(), 1, "once a roll");
    assert_eq!((told[0].by, told[0].whom), (hero, hollow));
    assert_eq!((lost(&app, hero), vitals(&app, hero).sap), (0.0, DODGE_SAP));
    let (app, hero, _, told) = claw(ROLL_TIME - 0.25);
    assert!(told.is_empty());
    assert_eq!((lost(&app, hero), vitals(&app, hero).sap), (0.0, 0.0), "avoided all the same");
}

#[test]
fn a_perfect_dodge_leaves_its_owner_open() {
    let (mut app, hero, hollow) = scene(Weapon::Staff, &[], 1.5);
    wish(&mut app, hollow, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
    run(&mut app, 30);
    app.world_mut().get_mut::<Fighter>(hero).unwrap().slipped = Some((hollow, false));
    app.update();
    assert_eq!(fighter(&app, hollow).swing, None);
    assert!(fighter(&app, hollow).marks.open > 0.9);
    sturdy(&mut app, hollow);
    attack(&mut app, hero, false);
    run(&mut app, 30);
    assert_eq!(lost(&app, hollow), 6.0 * OPEN_HURTS);
    assert_eq!(fighter(&app, hollow).marks.open, 0.0);
}

#[test]
fn the_push_sends_a_shot_back() {
    let (mut app, hero, _) = scene(Weapon::Staff, &[], 20.0);
    let thistle = enemy(&mut app, Dweller::Thistle, hero, Vec3::NEG_Z * 8.0);
    wish(&mut app, thistle, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
    let mut told = Vec::new();
    for _ in 0..200 {
        let here = body(&app, hero).at;
        let near = app.world_mut().query::<&Shot>().iter(app.world()).any(|shot| shot.side == Side::Foes && shot.at.xz().distance(here.xz()) < 3.6);
        if near && fighter(&app, hero).swing.is_none() {
            attack(&mut app, hero, false);
        }
        told.extend(hear::<Returned>(&mut app, 1));
    }
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].by, told[0].whom), (hero, thistle));
    assert_eq!(lost(&app, hero), 0.0);
    assert_eq!(lost(&app, thistle), 12.0 * 1.5);
    assert_eq!(vitals(&app, hero).sap, RETURN_SAP);
}

#[test]
fn seeds_are_not_changed_in_a_fight() {
    let (mut app, hero, _) = scene(Weapon::Staff, &[Seed::Frost], 12.0);
    app.world_mut().get_mut::<Arms>(hero).unwrap().found.toggle(Seed::Ember);
    let planted = |app: &App| app.world().get::<Arms>(hero).unwrap().planted().collect::<Vec<_>>();
    app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 0.0;
    wish(&mut app, hero, |i| (i.plant, i.hold) = (Some(Seed::Ember), Some(Own::Gear(0))));
    app.update();
    assert_eq!(planted(&app), [Seed::Frost]);
    run(&mut app, 60 * 5);
    wish(&mut app, hero, |i| i.plant = Some(Seed::Ember));
    app.update();
    assert_eq!(planted(&app), [Seed::Frost, Seed::Ember]);
}

#[test]
fn two_heroes_set_each_other_off() {
    let (mut app, mage, hollow) = scene(Weapon::Staff, &[Seed::Frost], 4.0);
    sturdy(&mut app, hollow);
    let at = body(&app, mage).at + Vec3::new(1.5, 0.0, 0.0);
    let friend = join(&mut app, Weapon::Staff, &[], at);
    spell(&mut app, mage, 0);
    run(&mut app, 40);
    // Without a lock the friend aims at whoever stands where they look.
    wish(&mut app, friend, |i| (i.heavy, i.look) = (true, Some(Vec2::NEG_Y)));
    let told = hear::<Reacted>(&mut app, 60);
    assert_eq!(kinds(&told), [Reaction::Shatter]);
    assert_eq!(told[0].by, friend);
    assert_eq!(vitals(&app, friend).sap, HEAVY_SAP + REACTION_SAP);
}

/// Someone who casts as soon as they can and strikes between, against a post that never falls.
/// Spells are about a third of the harm: more for some seeds, less for those that hold or heal.
#[test]
fn spells_are_about_a_third_of_the_harm() {
    for (weapon, gap) in [(Weapon::Staff, 6.0), (Weapon::Daggers, 1.4)] {
        let mut shares = Vec::new();
        for seed in [Seed::Frost, Seed::Thorn, Seed::Ember, Seed::Gale] {
            let (mut app, hero, post) = scene(weapon, &[seed], gap);
            let (mut health, mut spells, mut all) = (100_000.0, 0.0, 0.0);
            let mut casting = 0;
            let stands = body(&app, post).at;
            for tick in 0..60 * 90 {
                let at = stands + Vec3::Z * gap;
                // Its back is turned half of the time.
                let yaw = if tick / 180 % 2 == 0 { std::f32::consts::PI } else { 0.0 };
                *app.world_mut().get_mut::<Body>(post).unwrap() = Body { yaw, ..Body::new(stands) };
                // And a perfect dodge now and then, as a good player makes.
                if tick % 600 == 300 {
                    app.world_mut().get_mut::<Vitals>(hero).unwrap().draw(DODGE_SAP);
                }
                let mut vitals = app.world_mut().get_mut::<Vitals>(post).unwrap();
                (vitals.health_most, vitals.health) = (100_000.0, health);
                app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 100.0;
                if fighter(&app, hero).flight.is_none() && fighter(&app, hero).swing.is_none() {
                    app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
                    let full = self::vitals(&app, hero).sap >= cost(seed);
                    // The seed is in the weapon for its spell only, so that its passive effects
                    // are not counted.
                    let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
                    if arms.seeds.has(seed) != full {
                        arms.seeds.toggle(seed);
                    }
                    wish(&mut app, hero, |i| {
                        i.face = Some(Vec2::NEG_Y);
                        if full {
                            i.cast = Some(0);
                        } else if tick % 4 == 0 {
                            i.attack = true;
                        }
                    });
                }
                let told = hear::<Struck>(&mut app, 1);
                if fighter(&app, hero).swing == Some(Attack::Spell) {
                    casting += 1;
                }
                let now = self::vitals(&app, post).health;
                let harm = health - now;
                all += harm;
                // Whatever was not a blow of the weapon.
                let blows: f32 = told.iter().filter(|hit| hit.attack != Attack::Spell && hit.attack != Attack::Blast).map(|hit| hit.attack.blow().damage * if hit.behind { 2.0 } else { 1.0 }).sum();
                spells += (harm - blows).max(0.0);
                health = now;
            }
            assert!(casting > 0);
            println!("{weapon:?} {seed:?}: {spells:.0} of {all:.0} from spells");
            shares.push(spells / all);
        }
        let share = shares.iter().sum::<f32>() / shares.len() as f32;
        println!("{weapon:?}: {share:.2}");
        assert!((0.2..0.45).contains(&share), "{weapon:?}: {share} {shares:?}");
    }
}

#[test]
fn a_charged_dash_protects_only_once_released() {
    let (mut app, hero, _) = scene(Weapon::Daggers, &[], 3.0);
    wish(&mut app, hero, |intent| (intent.heavy, intent.heavy_held) = (true, true));
    for _ in 0..120 {
        app.update();
        assert!(!fighter(&app, hero).dashing(), "held back, the hero has not left");
    }
    wish(&mut app, hero, |intent| intent.heavy_held = false);
    let dashed = (0..20).any(|_| {
        app.update();
        fighter(&app, hero).dashing()
    });
    assert!(dashed);
}
