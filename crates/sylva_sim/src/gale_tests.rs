use super::*;
use crate::{
    Body, Intent, Player,
    skills::{Skill, tests::{cast, hurt, learnt, still}},
    testing::{arena, run, vitals, wish},
};
use bevy_app::App;

/// A second hero, `aside` metres to the right of the spawn.
pub(crate) fn friend(app: &mut App, spawn: Vec3, seat: u8, aside: f32) -> Entity {
    let at = spawn + Vec3::X * aside;
    let at = at.with_y(app.world().resource::<Place>().0.floor(at.x, at.z, at.y + 0.5));
    let who = app.world_mut().spawn((Player(seat), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
    app.update();
    who
}

fn of(app: &App, who: Entity) -> &Fighter {
    app.world().get::<Fighter>(who).unwrap()
}

fn body(app: &App, who: Entity) -> Body {
    *app.world().get::<Body>(who).unwrap()
}

fn holding(app: &mut App, hero: Entity, weapon: Weapon) {
    app.world_mut().get_mut::<Arms>(hero).unwrap().gear = crate::arms::Gear::worn(weapon);
}

fn flat(a: Vec3, b: Vec3) -> f32 {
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
fn a_step_of_wind_carries_far_through_everyone() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::StepOfWind], [Some(Spell::Step), None, None]);
    // Past the whirlwind the staff leaves behind.
    let foe = still(&mut app, spawn, 6.6);
    let reaches = clear_run(app.world().resource::<Place>(), spawn, Vec2::NEG_Y, STEP, 0.32);
    assert!(reaches > 4.0, "the glade is too small: {reaches}");
    cast(&mut app, hero, 60);
    let gone = flat(body(&app, hero).at, spawn);
    assert!((gone - reaches).abs() < 0.8, "{gone} of {reaches}");
    assert_eq!(hurt(&app, foe), 0.0, "nothing is touched on the way");
}

#[test]
fn a_step_stops_short_of_a_trunk() {
    let (app, _, _) = arena();
    let place = app.world().resource::<Place>();
    let trunk = place.0.home().solids[0];
    let from = trunk.at + Vec2::Y * (trunk.radius + 3.0);
    let from = Vec3::new(from.x, place.0.terrain.surface(from.x, from.y), from.y);
    assert!(clear_run(place, from, Vec2::NEG_Y, STEP, 0.32) < 3.2);
}

#[test]
fn the_daggers_step_behind_their_target_and_the_sword_throws_aside() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::StepOfWind], [Some(Spell::Step), None, None]);
    holding(&mut app, hero, Weapon::Daggers);
    let foe = still(&mut app, spawn, 4.0);
    cast(&mut app, hero, 60);
    // It faces its own way, towards -z at birth: behind is nearer to the spawn or beyond.
    let (there, faces) = (body(&app, foe).at, body(&app, foe).forward());
    let gap = (body(&app, hero).at - there).xz();
    assert!(gap.length() < 2.2 && gap.dot(faces) < 0.0, "{gap} against {faces}");

    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::StepOfWind], [Some(Spell::Step), None, None]);
    holding(&mut app, hero, Weapon::Sword);
    let foe = still(&mut app, spawn - Vec3::X * 0.5, 3.0);
    let was = body(&app, foe).at;
    cast(&mut app, hero, 60);
    assert!(hurt(&app, foe) > 0.0 && (body(&app, foe).at.x - was.x) < -0.5, "thrown to the side it stood on");
}

#[test]
fn an_updraft_holds_enemies_in_the_air_but_only_slows_the_tough() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Updraft], [Some(Spell::Updraft), None, None]);
    holding(&mut app, hero, Weapon::Sword);
    let small = still(&mut app, spawn, 1.0);
    let great = still(&mut app, spawn + Vec3::X * 0.8, 0.8);
    app.world_mut().get_mut::<Fighter>(great).unwrap().tough = true;
    cast(&mut app, hero, 40);
    assert!(body(&app, small).at.y > spawn.y + 0.6 && of(&app, small).held > 0.0, "{}", body(&app, small).at.y - spawn.y);
    assert!(body(&app, great).at.y < spawn.y + 0.3 && of(&app, great).held == 0.0 && of(&app, great).marks.dozy <= HANGS);
    run(&mut app, 90);
    assert!(body(&app, small).at.y < spawn.y + 0.3 && of(&app, small).held == 0.0, "let go after 1.2 s, once");
}

#[test]
fn any_hero_rides_an_updraft_up_and_glides() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Updraft], [Some(Spell::Updraft), None, None]);
    holding(&mut app, hero, Weapon::Sword);
    let other = friend(&mut app, spawn, 1, 0.4);
    cast(&mut app, hero, 40);
    wish(&mut app, other, |i| (i.jump, i.jump_held) = (true, true));
    let (mut top, mut glided) = (spawn.y, false);
    for _ in 0..90 {
        app.update();
        top = top.max(body(&app, other).at.y);
        glided |= body(&app, other).gliding;
    }
    assert!(top > spawn.y + 4.0 && glided, "rose {} and glided {glided}", top - spawn.y);
}

#[test]
fn the_daggers_rise_first_and_their_next_dive_hurts_more() {
    let dive = |taken: &[Skill], keys| {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, taken, keys);
        holding(&mut app, hero, Weapon::Daggers);
        let foe = still(&mut app, spawn, 3.0);
        cast(&mut app, hero, 150);
        if keys[1].is_some() {
            assert!(of(&app, hero).boons.dive > 0.0, "kept for the dive");
            app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 100.0;
            wish(&mut app, hero, |i| (i.cast, i.face) = (Some(1), Some(Vec2::NEG_Y)));
            run(&mut app, 120);
        }
        hurt(&app, foe)
    };
    let plain = dive(&[], [Some(Spell::Gale), None, None]);
    let high = dive(&[Skill::Updraft], [Some(Spell::Updraft), Some(Spell::Gale), None]);
    assert!(high > plain * 1.3, "{high} after rising, {plain} from the ground");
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
