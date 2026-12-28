use super::*;
use crate::{
    answers::Answer,
    magic::Blast,
    newspells::Boons,
    skills::{Skills, tests::{cast, hurt, learnt, still}},
    spell::{FROZEN, WALL, WALL_LASTS},
    testing::{arena, run, vitals},
};
use bevy_app::App;

fn frozen(app: &mut App, hero: Entity, foe: Entity) {
    let world = app.world_mut();
    let mut state = bevy_ecs::system::SystemState::<Everyone>::new(world);
    let mut everyone = state.get_mut(world).unwrap();
    spell::freeze(foe, hero, FROZEN, true, &mut everyone);
}

fn of(app: &App, who: Entity) -> &Fighter {
    app.world().get::<Fighter>(who).unwrap()
}

fn boons(app: &App, who: Entity) -> Boons {
    of(app, who).boons
}

fn fields(app: &mut App, kind: Kind) -> Vec<Field> {
    app.world_mut().query::<&Field>().iter(app.world()).filter(|field| field.kind == kind).copied().collect()
}

/// A blow of an enemy of 40, on whoever stands at `at`.
fn blow(app: &mut App, by: Entity, at: Vec3) {
    app.world_mut().spawn(Blast::new(by, Side::Foes, Default::default(), at, 40.0));
    run(app, 30);
}

fn tough(app: &mut App, foe: Entity) {
    app.world_mut().get_mut::<Fighter>(foe).unwrap().tough = true;
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

fn place_of(app: &App, who: Entity) -> Vec3 {
    app.world().get::<Body>(who).unwrap().at
}

#[test]
fn long_winter_holds_longer_but_never_the_tough_past_their_limit() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::LongWinter, Skill::Patience], [None; 3]);
    let (small, great) = (still(&mut app, spawn, 3.0), still(&mut app, spawn, 9.0));
    tough(&mut app, great);
    frozen(&mut app, hero, small);
    frozen(&mut app, hero, great);
    assert_eq!(of(&app, small).held, FROZEN * LONG_WINTER);
    assert_eq!((of(&app, great).held, of(&app, great).marks.frozen), (0.0, TOUGH_MOST));
}

#[test]
fn wide_winter_reaches_further() {
    for (taken, caught) in [(&[][..], false), (&[Skill::WideWinter][..], true)] {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, taken, [Some(Spell::Frost), None, None]);
        app.world_mut().get_mut::<Arms>(hero).unwrap().gear = crate::arms::Gear::worn(Weapon::Daggers);
        let foe = still(&mut app, spawn, 2.9);
        cast(&mut app, hero, 40);
        assert_eq!(hurt(&app, foe) > 0.0, caught);
    }
}

#[test]
fn clear_water_and_rich_soil_take_less_sap() {
    let taken = Skill::ClearWater.bit() | Skill::RichSoil.bit();
    for spell in [Spell::Frost, Spell::Hail, Spell::Double, Spell::Thorn, Spell::Bark, Spell::Roots] {
        assert_eq!(spell.cost(taken), spell.cost(0) - 10.0, "{spell:?}");
    }
    assert_eq!((Spell::Hail.cost(0), Spell::Double.cost(0), Spell::Bark.cost(0), Spell::Roots.cost(0)), (55.0, 45.0, 45.0, 50.0));
}

#[test]
fn cold_skin_and_thin_ice_come_with_a_frost_spell() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::ColdSkin, Skill::ThinIce], [Some(Spell::Frost), None, None]);
    let foe = still(&mut app, spawn, 4.0);
    cast(&mut app, hero, 40);
    assert!((of(&app, hero).eased() - (1.0 - COLD_EASES)).abs() < 1e-5);
    assert_eq!(fields(&mut app, Kind::Ice).len(), 1);
    assert!((of(&app, foe).marks.slowed() - (1.0 - ICE_SLOWS)).abs() < 1e-5);
    app.world_mut().get_mut::<Body>(hero).unwrap().at = place_of(&app, foe);
    run(&mut app, 2);
    assert!((boons(&app, hero).pace() - (1.0 + ICE_SPEEDS)).abs() < 1e-5);
}

#[test]
fn the_frozen_are_brittle() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Brittle], [None; 3]);
    let foe = still(&mut app, spawn, 3.0);
    frozen(&mut app, hero, foe);
    let mut marks = of(&app, foe).marks;
    assert!((marks.suffer(hero, 10.0) - 12.0).abs() < 1e-4);
}

#[test]
fn a_shatter_spreads_the_cold_once() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::SpreadingCold], [None; 3]);
    let (one, two) = (still(&mut app, spawn, 3.0), still(&mut app, spawn, 5.0));
    frozen(&mut app, hero, one);
    app.world_mut().get_mut::<Fighter>(one).unwrap().marks.struck(hero, true, false, false);
    run(&mut app, 3);
    assert!(of(&app, two).marks.frozen > 0.0 && of(&app, two).held <= SPREADS.1 * LONG_WINTER + 0.01);
    app.world_mut().get_mut::<Fighter>(two).unwrap().marks.struck(hero, true, false, false);
    run(&mut app, 3);
    assert_eq!(of(&app, one).marks.frozen, 0.0, "it goes no further");
}

#[test]
fn patience_holds_the_tough_longer_and_wears_their_balance() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Patience, Skill::Hail], [None; 3]);
    let foe = still(&mut app, spawn, 3.0);
    tough(&mut app, foe);
    let world = app.world_mut();
    let mut state = bevy_ecs::system::SystemState::<Everyone>::new(world);
    spell::freeze(foe, hero, 0.8, false, &mut state.get_mut(world).unwrap());
    assert_eq!(of(&app, foe).marks.frozen, TOUGH_MOST);
    run(&mut app, 60);
    assert!(of(&app, foe).balance.fill > 8.0, "{}", of(&app, foe).balance.fill);
}

#[test]
fn hail_falls_eight_times_and_every_third_stone_freezes() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Hail], [Some(Spell::Hail), None, None]);
    let foe = still(&mut app, spawn, 4.0);
    let mut froze = false;
    cast(&mut app, hero, 1);
    for _ in 0..60 * 5 {
        app.update();
        froze |= of(&app, foe).marks.frozen > 0.0;
    }
    assert_eq!(of(&app, foe).marks.hailed, 8);
    assert!(froze && (60.0..100.0).contains(&hurt(&app, foe)), "{}", hurt(&app, foe));
    assert!(fields(&mut app, Kind::Hail).is_empty());
}

#[test]
fn an_ice_double_draws_enemies_and_bursts() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::IceDouble], [Some(Spell::Double), None, None]);
    app.world_mut().get_mut::<Arms>(hero).unwrap().gear = crate::arms::Gear::worn(Weapon::Daggers);
    let hunter = app.world_mut().spawn(crate::foe::foe(sylva_worldgen::Dweller::Hollow, spawn - Vec3::Z * 4.0, 3)).id();
    cast(&mut app, hero, 40);
    assert!(boons(&app, hero).unseen > 0.0);
    assert_eq!(app.world_mut().query::<&Double>().iter(app.world()).count(), 1);
    run(&mut app, 60 * 6);
    assert_eq!(app.world_mut().query::<&Double>().iter(app.world()).count(), 0);
    assert!(app.world().get_entity(hunter).is_ok());
}

#[test]
fn a_double_that_ends_freezes_those_near() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::IceDouble], [Some(Spell::Double), None, None]);
    let foe = still(&mut app, spawn, 7.0);
    cast(&mut app, hero, 40);
    let mut held = 0.0f32;
    for _ in 0..60 * 6 {
        app.update();
        held = held.max(of(&app, foe).held);
    }
    assert!((1.0..=1.3).contains(&held), "{held}");
}

#[test]
fn absolute_zero_freezes_all_around_and_then_waits() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::AbsoluteZero], [None; 3]);
    let foe = still(&mut app, spawn, 3.0);
    app.world_mut().get_mut::<Fighter>(hero).unwrap().boons.zero = true;
    run(&mut app, 2);
    assert!(of(&app, foe).held > 1.0);
    run(&mut app, 120);
    app.world_mut().get_mut::<Fighter>(hero).unwrap().boons.zero = true;
    run(&mut app, 2);
    assert_eq!(of(&app, foe).held, 0.0, "once every eight seconds");
}

#[test]
fn a_frozen_one_that_is_thrown_knocks_into_the_next() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::IceBilliards], [None; 3]);
    let (one, two) = (still(&mut app, spawn, 3.0), still(&mut app, spawn, 6.0));
    frozen(&mut app, hero, one);
    app.world_mut().get_mut::<Body>(one).unwrap().shove = Vec2::NEG_Y * 8.0;
    run(&mut app, 60);
    assert!(hurt(&app, two) >= BILLIARD_HURTS - 1.0, "{}", hurt(&app, two));
    assert!(of(&app, two).marks.frozen > 0.0);
}

fn walled(taken: &[Skill]) -> (App, Entity, Entity) {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, taken, [Some(Spell::Thorn), None, None]);
    let foe = still(&mut app, spawn, 4.0);
    cast(&mut app, hero, 40);
    (app, hero, foe)
}

#[test]
fn long_thorns_bleed_more_and_old_brambles_last() {
    let lost = |taken: &[Skill]| {
        let (mut app, _, foe) = walled(taken);
        run(&mut app, 120);
        hurt(&app, foe)
    };
    let (plain, long) = (lost(&[]), lost(&[Skill::LongThorns]));
    assert!((long / plain - 1.25).abs() < 0.05, "{long} {plain}");
    let (mut app, ..) = walled(&[Skill::OldBrambles]);
    let wall = fields(&mut app, Kind::Brambles)[0];
    assert_eq!((wall.half, wall.lasts), (WALL * 1.25, WALL_LASTS + 2.0));
}

#[test]
fn bark_and_hedge_add_up_near_ones_own_brambles() {
    let (mut app, hero, foe) = walled(&[Skill::Bark, Skill::Hedge]);
    app.world_mut().get_mut::<Body>(hero).unwrap().at = place_of(&app, foe) + Vec3::Z * 1.5;
    run(&mut app, 2);
    assert!((of(&app, hero).eased() - (1.0 - BARK_EASES - HEDGE_EASES)).abs() < 1e-5);
}

#[test]
fn hungry_brambles_feed_whoever_grew_them() {
    let (mut app, hero, _) = walled(&[Skill::HungryBrambles]);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 50.0;
    run(&mut app, 120);
    assert!(vitals(&app, hero).health > 51.0);
}

#[test]
fn brambles_provoke_and_hook() {
    let (mut app, hero, foe) = walled(&[Skill::Provoke, Skill::Hooks]);
    run(&mut app, 3);
    assert_eq!(of(&app, foe).marks.provoked.map(|(by, _)| by), Some(hero));
    let at = place_of(&app, foe);
    app.world_mut().get_mut::<Body>(foe).unwrap().at = at - Vec3::Z * 3.0;
    run(&mut app, 30);
    assert!(place_of(&app, foe).z > at.z - 2.5, "pulled back");
}

#[test]
fn a_skin_of_bark_eases_blows_and_cuts_who_gives_them() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::SkinOfBark], [Some(Spell::Bark), None, None]);
    let foe = still(&mut app, spawn, 8.0);
    cast(&mut app, hero, 40);
    blow(&mut app, foe, spawn);
    let lost = hurt(&app, hero);
    assert!((lost - 40.0 * (1.0 - SKIN_EASES)).abs() < 1.0, "{lost}");
    assert!(of(&app, foe).marks.bleeding > 0.0);
}

#[test]
fn roots_pull_the_small_together_and_only_hold_the_tough() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::GraspingRoots], [Some(Spell::Roots), None, None]);
    let (one, two) = (still(&mut app, spawn, 6.0), still(&mut app, spawn, 9.5));
    let great = still(&mut app, spawn, 10.5);
    tough(&mut app, great);
    let stood = place_of(&app, great);
    cast(&mut app, hero, 25);
    assert!(of(&app, great).held <= TOUGH_MOST && of(&app, great).held > 0.0);
    run(&mut app, 20);
    assert!(place_of(&app, one).distance(place_of(&app, two)) < 2.0, "{}", place_of(&app, one).distance(place_of(&app, two)));
    assert!(flat(place_of(&app, great), stood) < 1.0, "{}", flat(place_of(&app, great), stood));
    assert!(of(&app, one).held > 0.0);
}

#[test]
fn a_punching_bag_gives_back_three_times() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::PunchingBag], [None; 3]);
    let foe = still(&mut app, spawn, 3.0);
    blow(&mut app, foe, spawn);
    let stored = boons(&app, hero).stored;
    assert!((stored - 20.0).abs() < 1.0, "{stored}");
    app.world_mut().get_mut::<Fighter>(hero).unwrap().boons.punch = true;
    run(&mut app, 2);
    assert!((hurt(&app, foe) - stored * 3.0).abs() < 1.0, "{}", hurt(&app, foe));
    assert_eq!(boons(&app, hero).stored, 0.0);
}

#[test]
fn an_old_oak_takes_a_share_of_what_friends_suffer() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::OldOak], [None; 3]);
    assert_eq!(vitals(&app, hero).health_most, 140.0);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 140.0;
    let beside = spawn + Vec3::X * 6.0;
    let friend = app.world_mut().spawn((Player(1), Arms::hero(), Body::new(beside), Fighter::new(Side::Heroes), Vitals::hero(beside))).id();
    let foe = still(&mut app, spawn, 12.0);
    run(&mut app, 3);
    blow(&mut app, foe, beside);
    assert!((hurt(&app, friend) - 30.0).abs() < 1.0, "{}", hurt(&app, friend));
    assert!((hurt(&app, hero) - 10.0).abs() < 1.0, "{}", hurt(&app, hero));
    app.world_mut().get_mut::<Skills>(hero).unwrap().taken = 0;
    app.update();
    assert_eq!(vitals(&app, hero).health_most, 100.0);
}

#[test]
fn those_too_heavy_to_move_are_only_held() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::GraspingRoots], [Some(Spell::Roots), None, None]);
    let foe = still(&mut app, spawn, 6.0);
    app.world_mut().get_mut::<Fighter>(foe).unwrap().answers = Answer::Heavy;
    let stood = place_of(&app, foe);
    cast(&mut app, hero, 45);
    assert!(of(&app, foe).answered > 0);
    assert!(flat(place_of(&app, foe), stood) < 0.5, "{}", flat(place_of(&app, foe), stood));
}
