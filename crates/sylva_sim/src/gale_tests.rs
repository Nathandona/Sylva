use super::*;
use crate::{
    Body, Intent, Place, Player,
    arms::Weapon,
    skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
    testing::{arena, run, vitals, wish},
};
use bevy_app::App;
use bevy_math::Vec2;

/// A second hero, `aside` metres to the right of the spawn.
pub(crate) fn friend(app: &mut App, spawn: Vec3, seat: u8, aside: f32) -> Entity {
    let at = spawn + Vec3::X * aside;
    let at = at.with_y(app.world().resource::<Place>().0.floor(at.x, at.z, at.y + 0.5));
    let who = app.world_mut().spawn((Player(seat), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
    app.update();
    who
}

pub(crate) fn of(app: &App, who: Entity) -> &Fighter {
    app.world().get::<Fighter>(who).unwrap()
}

pub(crate) fn body(app: &App, who: Entity) -> Body {
    *app.world().get::<Body>(who).unwrap()
}

pub(crate) fn holding(app: &mut App, hero: Entity, weapon: Weapon) {
    app.world_mut().get_mut::<Arms>(hero).unwrap().gear = crate::arms::Gear::worn(weapon);
}

pub(crate) fn flat(a: Vec3, b: Vec3) -> f32 {
    (a - b).xz().length()
}

#[test]
fn thin_air_and_the_two_new_spells() {
    let taken = Skill::ThinAir.bit();
    for spell in [Spell::Gale, Spell::Step, Spell::Updraft] {
        assert_eq!(spell.cost(taken), spell.cost(0) - 10.0, "{spell:?}");
    }
    assert_eq!((Spell::Step.cost(0), Spell::Updraft.cost(0)), (30.0, 45.0));
}

#[test]
fn tailwind_gives_two_rolls_and_slipstream_shares_the_speed() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::LightFeet, Skill::Tailwind, Skill::Slipstream], [Some(Spell::Gale), None, None]);
    let other = friend(&mut app, spawn, 1, 3.0);
    cast(&mut app, hero, 40);
    assert_eq!((of(&app, hero).boons.free_rolls, of(&app, other).boons.free_rolls), (2, 1));
    assert!((of(&app, hero).boons.pace() - 1.2).abs() < 1e-5 && (of(&app, other).boons.pace() - 1.1).abs() < 1e-5);
    run(&mut app, 60);
    let stamina = vitals(&app, hero).stamina;
    wish(&mut app, hero, |i| i.roll = true);
    run(&mut app, 2);
    assert!(body(&app, hero).roll > 0.0);
    assert_eq!((of(&app, hero).boons.free_rolls, vitals(&app, hero).stamina), (1, stamina));
}

#[test]
fn hard_walls_stun_longer_and_hurt_more() {
    let slam = |taken: &[Skill]| {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, taken, [None; 3]);
        let (one, two) = (still(&mut app, spawn, 3.0), still(&mut app, spawn, 4.2));
        app.world_mut().get_mut::<Fighter>(one).unwrap().marks.throw(hero);
        app.world_mut().get_mut::<Body>(one).unwrap().shove = Vec2::NEG_Y * 12.0;
        run(&mut app, 6);
        let _ = two;
        (hurt(&app, one), of(&app, one).flinch)
    };
    let (plain, hard) = (slam(&[]), slam(&[Skill::HardWalls]));
    assert!(hard.0 > plain.0 * 2.5 && hard.1 > plain.1 + 0.4, "{plain:?} {hard:?}");
}

#[test]
fn strong_wind_throws_harder() {
    let thrown = |taken: &[Skill]| {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, taken, [Some(Spell::Gale), None, None]);
        holding(&mut app, hero, Weapon::Sword);
        let foe = still(&mut app, spawn, 2.0);
        cast(&mut app, hero, 90);
        flat(body(&app, foe).at, spawn) - 2.0
    };
    let (plain, strong) = (thrown(&[]), thrown(&[Skill::StrongWind]));
    assert!(strong > plain * 1.1, "{strong} against {plain}");
}

#[test]
fn carried_fire_passes_the_bleeding_on() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::CarriedFire], [Some(Spell::Gale), None, None]);
    holding(&mut app, hero, Weapon::Sword);
    let (cut, whole) = (still(&mut app, spawn, 2.0), still(&mut app, spawn + Vec3::X * 2.0, 1.0));
    app.world_mut().get_mut::<Fighter>(cut).unwrap().marks.gashed(hero, 10.0);
    cast(&mut app, hero, 40);
    assert!(of(&app, whole).marks.bleeding > 0.0);
}

#[test]
fn a_burning_whirlwind_carries_a_wound_to_each_only_once() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::CarriedFire], [None; 3]);
    let (one, two) = (still(&mut app, spawn, 3.0), still(&mut app, spawn + Vec3::X * 0.8, 3.0));
    app.world_mut().get_mut::<Fighter>(one).unwrap().marks.gashed(hero, 10.0);
    let at = body(&app, one).at.midpoint(body(&app, two).at);
    app.world_mut().spawn(Field { burning: true, ..Field::new(Kind::Whirlwind, hero, at, 4.0, 1.0) });
    let mut lit = Vec::new();
    for _ in 0..60 * 4 {
        app.update();
        let mut messages = app.world_mut().resource_mut::<bevy_ecs::message::Messages<crate::spell::Reacted>>();
        lit.extend(messages.drain().filter(|told| told.kind == crate::spell::Reaction::Ignite).map(|told| told.victim));
    }
    assert!(lit.iter().filter(|who| **who == Some(one)).count() == 1 && lit.iter().filter(|who| **who == Some(two)).count() == 1, "{lit:?}");
}

#[test]
fn the_fifth_hit_in_a_row_sends_a_blade_far_ahead() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Storm], [None; 3]);
    let (near, far) = (still(&mut app, spawn, 3.0), still(&mut app, spawn, 9.0));
    for hit in 0..STORM_HIT {
        app.world_mut().write_message(Struck { by: hero, victim: near, at: spawn, towards: Vec2::NEG_Y, attack: crate::arms::Attack::Bolt, seeds: Default::default(), deadly: false, behind: false });
        run(&mut app, 12);
        assert_eq!(hurt(&app, far) > 0.0, hit == STORM_HIT - 1, "hit {hit}");
    }
}

#[test]
fn the_eye_of_the_storm_opens_with_two_enemies_close() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::EyeOfStorm], [None; 3]);
    still(&mut app, spawn, 3.0);
    run(&mut app, 3);
    assert_eq!(of(&app, hero).boons.eye, 0.0);
    still(&mut app, spawn + Vec3::X * 2.0, 2.0);
    run(&mut app, 3);
    assert_eq!(of(&app, hero).haste(), 1.0 + EYE_HASTE);
    let stamina = vitals(&app, hero).stamina;
    wish(&mut app, hero, |i| *i = Intent { roll: true, ..*i });
    app.update();
    assert_eq!(vitals(&app, hero).stamina, stamina - crate::numbers::ROLL_COST * EYE_ROLLS);
}
