use super::*;
use crate::movement::on_water;
use crate::{magic::Blast, mastery::{Feat, Mastery, Perk}, wear::Charm};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use crate::{SimPlugin, wild::Quiet};
use std::{sync::Arc, time::Duration};
use sylva_worldgen::{Great, GreatKind, Terrain, World, drafts::Draft};
use crate::{
    Intent, Place,
    arms::{Seed, Temper, Weapon},
    fight::Fighter,
    skills::{Skill, tests::learnt},
    testing::*,
    wear::Outfit,
};
use bevy_app::App;
use sylva_worldgen::{Dweller, terrain::WATER_LEVEL};

fn gear(app: &mut App, hero: Entity, kind: Weapon, knack: Option<Knack>) {
    let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
    arms.gear = Gear { knack, ..Gear::worn(kind) };
}

fn wear(app: &mut App, hero: Entity, wear: Wear) {
    app.world_mut().get_mut::<Arms>(hero).unwrap().outfit.put(Piece::plain(wear));
    app.update();
}

fn lost(app: &App, who: Entity) -> f32 {
    let vitals = vitals(app, who);
    vitals.health_most - vitals.health
}

/// What was heard of a kind, as it comes.
fn hear(app: &mut App, ticks: usize) -> Vec<Chimed> {
    let mut heard = std::collections::BTreeMap::new();
    for _ in 0..ticks {
        app.update();
        heard.extend(app.world_mut().query::<(Entity, &Chimed)>().iter(app.world()).map(|(id, chimed)| (id, *chimed)));
    }
    heard.into_values().collect()
}

/// A sword bash at a tough dummy: what the first blow took, and what was lost two seconds later.
fn bashed(knack: Option<Knack>, seed: Option<Seed>) -> (f32, f32, usize) {
    let (mut app, hero, spawn) = arena();
    gear(&mut app, hero, Weapon::Sword, knack);
    if let Some(seed) = seed {
        let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
        arms.found.toggle(seed);
        arms.plant(seed);
    }
    let foe = dummy(&mut app, spawn, Dweller::Elder, 1.8);
    // The knight raises the shield with the heavy key: the bash itself is what is tested here.
    app.world_mut().get_mut::<Fighter>(hero).unwrap().begin(Attack::Bash);
    let mut first = 0.0;
    for _ in 0..30 {
        app.update();
        first = lost(&app, foe).max(first);
    }
    let heard = hear(&mut app, 120);
    (first, lost(&app, foe), heard.iter().filter(|chimed| chimed.chime == Chime::Stings).count())
}

#[test]
fn a_late_sting_strikes_again_at_a_third() {
    let (first, after, _) = bashed(None, None);
    assert!(first > 0.0 && (after - first).abs() < 0.01, "{first} then {after}");
    let (first, after, stings) = bashed(Some(Knack::LateSting), None);
    assert!((after - first - first / 3.0).abs() < 0.05, "{first} then {after}");
    assert_eq!(stings, 1);
    // With a seed that blasts, the second strike sets off no blast of its own.
    let (with, plain) = (bashed(Some(Knack::LateSting), Some(Seed::Ember)), bashed(None, Some(Seed::Ember)));
    assert!((with.1 - plain.1 - plain.0.min(Attack::Bash.blow().damage) / 3.0).abs() < 0.2, "{with:?} and {plain:?}");
}

#[test]
fn a_late_sting_follows_charged_roots_and_dashes() {
    for (kind, attack) in [(Weapon::Staff, Attack::Roots), (Weapon::Daggers, Attack::Dash)] {
        for held in [false, true] {
            let took = |knack| {
                let (mut app, hero, spawn) = arena();
                gear(&mut app, hero, kind, knack);
                let foe = dummy(&mut app, spawn, Dweller::Elder, 3.0);
                for tick in 0..240 {
                    wish(&mut app, hero, |i| (i.heavy, i.heavy_held, i.look) = (tick == 0, held && tick < 90, Some(Vec2::NEG_Y)));
                    app.update();
                }
                lost(&app, foe)
            };
            let (plain, stung) = (took(None), took(Some(Knack::LateSting)));
            assert!(plain >= attack.blow().damage, "{kind:?} {held}: {plain}");
            assert!((stung - plain * 4.0 / 3.0).abs() < 0.3, "{kind:?} {held}: {plain} and {stung}");
        }
    }
}

/// A swipe of a hollow on a hero who has this much health left.
fn swiped(health: f32, cloak: bool) -> (App, Entity, Entity) {
    let (mut app, hero, spawn) = arena();
    if cloak {
        wear(&mut app, hero, Wear::EggshellCloak);
    }
    let foe = dummy(&mut app, spawn, Dweller::Hollow, 1.4);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = health;
    wish(&mut app, foe, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
    (app, hero, foe)
}

fn swipe(app: &mut App, hero: Entity) {
    let before = vitals(app, hero).health;
    for _ in 0..240 {
        app.update();
        if vitals(app, hero).health != before {
            return;
        }
    }
    let fighter = fighter(app, hero);
    panic!("the hollow missed: {before} {:?} {:?}", fighter.hurt_by, app.world().get::<Body>(hero).unwrap().at);
}

#[test]
fn an_eggshell_cloak_holds_off_a_deadly_blow_once_for_each_rest() {
    let (mut app, hero, _) = swiped(5.0, false);
    swipe(&mut app, hero);
    assert!(vitals(&app, hero).is_down());
    let (mut app, hero, foe) = swiped(5.0, true);
    swipe(&mut app, hero);
    let shelled = |app: &App| fighter(app, hero).boons.shelled;
    assert_eq!(vitals(&app, hero).health, SHELL_LEFT);
    assert!(shelled(&app) > 1.9);
    // Nothing hurts: not another blow, not a cut, not a second blow of the same tick.
    let (stood, hollow) = (*app.world().get::<Body>(hero).unwrap(), *app.world().get::<Body>(foe).unwrap());
    app.world_mut().get_mut::<Fighter>(hero).unwrap().cut(Some(foe), 3.0);
    wish(&mut app, foe, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
    run(&mut app, 100);
    assert_eq!(vitals(&app, hero).health, SHELL_LEFT);
    run(&mut app, 60);
    assert_eq!(shelled(&app), 0.0);
    // Once until a rest. Out of reach meanwhile, so that no blow waits.
    app.world_mut().get_mut::<Body>(hero).unwrap().at.x += 30.0;
    run(&mut app, 180);
    (*app.world_mut().get_mut::<Body>(hero).unwrap(), *app.world_mut().get_mut::<Body>(foe).unwrap()) = (stood, hollow);
    app.world_mut().get_mut::<Fighter>(hero).unwrap().bleeds = 0.0;
    app.world_mut().get_mut::<Fighter>(hero).unwrap().hurt_by = None;
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 5.0;
    wish(&mut app, foe, |i| (i.attack, i.face) = (true, Some(Vec2::Y)));
    swipe(&mut app, hero);
    assert!(vitals(&app, hero).is_down(), "{}", vitals(&app, hero).health);
    assert!(app.world().get::<Arms>(hero).unwrap().cracked);
    app.world_mut().write_message(crate::risk::Rested { who: hero });
    app.update();
    assert!(!app.world().get::<Arms>(hero).unwrap().cracked);
}

#[test]
fn a_shell_shuts_at_a_quarter_and_not_above() {
    let damage = |health: f32| {
        let (mut app, hero, _) = swiped(health, true);
        swipe(&mut app, hero);
        (vitals(&app, hero).health, fighter(&app, hero).boons.shelled > 0.0)
    };
    let (left, shut) = damage(100.0);
    assert!(!shut, "{left}");
    let took = 100.0 - left;
    assert!(damage(took + 26.0).1 == false && damage(took + 25.0).1 && damage(took + 3.0).1);
}

#[test]
fn a_shell_comes_before_a_second_spring() {
    let (mut app, hero, _) = swiped(5.0, true);
    learnt(&mut app, hero, &[Skill::SecondSpring], [None; 3]);
    swipe(&mut app, hero);
    run(&mut app, 5);
    assert_eq!(vitals(&app, hero).health, SHELL_LEFT);
    // The spring is still there for the next fall.
    assert_eq!(app.world().get::<crate::skills::Skills>(hero).map_or(0.0, |skills| skills.spring), 0.0);
}

#[test]
fn the_price_of_the_clothes() {
    let mut outfit = Outfit::default();
    outfit.put(Piece::plain(Wear::LilyBoots));
    assert_eq!(outfit.rolls(), LILY_ROLL);
    outfit.put(Piece::plain(Wear::EggshellCloak));
    assert_eq!(outfit.rolls_for(), SHELL_ROLLS);
}

/// A hero in the middle of the stream, and whether they stand on it, run across or stop.
fn stream(boots: bool) -> (App, Entity, Vec3) {
    let (mut app, hero, _) = arena();
    if boots {
        wear(&mut app, hero, Wear::LilyBoots);
    }
    let world = &app.world().resource::<Place>().0;
    let x = 12.0;
    let z = world.terrain.stream_z(x);
    let bed = world.floor(x, z, 1.0);
    let at = Vec3::new(x, bed, z);
    assert!(bed < WATER_LEVEL - 0.2 && crate::movement::on_water(world, at.xz()), "{bed}");
    *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(at);
    (app, hero, at)
}

#[test]
fn lily_boots_carry_whoever_runs_and_let_them_sink() {
    for boots in [false, true] {
        let (mut app, hero, at) = stream(boots);
        // Along the stream, which runs towards x.
        let mut top = f32::MIN;
        for _ in 0..90 {
            wish(&mut app, hero, |i| (i.walk, i.run) = (Vec2::X, true));
            app.update();
            let body = app.world().get::<Body>(hero).unwrap();
            if crate::movement::on_water(&app.world().resource::<Place>().0, body.at.xz()) {
                top = top.max(body.at.y - WATER_LEVEL);
            }
        }
        assert!(if boots { top.abs() < 0.01 } else { top < -0.1 }, "{boots}: {top} from {at}");
        run(&mut app, 90);
        let body = app.world().get::<Body>(hero).unwrap();
        if crate::movement::on_water(&app.world().resource::<Place>().0, body.at.xz()) {
            assert!(body.at.y < WATER_LEVEL - 0.1, "stopped at {}", body.at);
        }
    }
}

#[test]
fn a_lamp_is_seen_from_further_off() {
    let notices = |lamp: bool, gap: f32| {
        let (mut app, hero, spawn) = arena();
        if lamp {
            wear(&mut app, hero, Wear::LampHat);
        }
        let foe = facing(&mut app, spawn, Dweller::Hollow, gap);
        run(&mut app, 55);
        app.world().get::<crate::foe::Brain>(foe).unwrap().mood != crate::foe::Mood::Rest
    };
    // A hollow notices at 8.5 m, and half as far again under a lamp.
    assert!(notices(false, 7.0) && !notices(false, 11.0));
    assert!(notices(true, 11.0) && !notices(true, 14.0));
}

fn dodge(app: &mut App, hero: Entity, foe: Entity) {
    let at = app.world().get::<Body>(hero).unwrap().at + Vec3::Y;
    app.world_mut().write_message(Dodged { by: hero, at, whom: foe });
}

fn lights(app: &mut App) -> usize {
    app.world_mut().query::<&Wanderlight>().iter(app.world()).count()
}

#[test]
fn a_wandering_light_draws_foes_and_bursts() {
    let (mut app, hero, spawn) = arena();
    gear(&mut app, hero, Weapon::Sword, Some(Knack::Wandering));
    let foe = facing(&mut app, spawn, Dweller::Hollow, 5.0);
    app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 500.0;
    let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
    arms.gear.power = 20;
    app.update();
    dodge(&mut app, hero, foe);
    app.update();
    assert_eq!(lights(&mut app), 1);
    // The hero steps aside: the foe still goes for the light.
    let left = app.world_mut().query_filtered::<&Body, With<Wanderlight>>().iter(app.world()).next().unwrap().at;
    app.world_mut().get_mut::<Body>(hero).unwrap().at.x += 6.0;
    for _ in 0..100 {
        app.update();
        let face = app.world().get::<Intent>(foe).unwrap().face;
        let to = (left - app.world().get::<Body>(foe).unwrap().at).xz().normalize_or_zero();
        assert!(face.is_none_or(|face| face.dot(to) > 0.9), "{face:?} and {to}");
    }
    let before = lost(&app, foe);
    let heard = hear(&mut app, 40);
    assert_eq!(lights(&mut app), 0);
    assert!(heard.iter().any(|chimed| chimed.chime == Chime::Burst));
    // Half a bash, twice as strong as a worn sword.
    let near = app.world().get::<Body>(foe).unwrap().at.distance(left) < 2.3;
    assert!(!near || (lost(&app, foe) - before - Attack::Bash.blow().damage).abs() < 1.0, "{}", lost(&app, foe) - before);
    // Not another for six seconds.
    dodge(&mut app, hero, foe);
    app.update();
    assert_eq!(lights(&mut app), 0);
    run(&mut app, (60.0 * LIGHT_EVERY) as usize);
    dodge(&mut app, hero, foe);
    app.update();
    assert_eq!(lights(&mut app), 1);
}

#[test]
fn a_wandering_light_does_not_draw_a_guardian() {
    let (mut app, hero, spawn) = arena();
    gear(&mut app, hero, Weapon::Staff, Some(Knack::Wandering));
    let elder = facing(&mut app, spawn, Dweller::Elder, 6.0);
    run(&mut app, 20);
    dodge(&mut app, hero, elder);
    app.update();
    app.world_mut().get_mut::<Body>(hero).unwrap().at.x += 6.0;
    run(&mut app, 20);
    let to = (app.world().get::<Body>(hero).unwrap().at - app.world().get::<Body>(elder).unwrap().at).xz().normalize_or_zero();
    let face = app.world().get::<Intent>(elder).unwrap().face.unwrap();
    assert!(face.dot(to) > 0.95, "{face} and {to}");
}

/// A landing from a glide begun this high over where the hero stands, with a tough dummy ahead.
fn landed(knack: Option<Knack>, height: f32) -> (f32, bool) {
    let (mut app, hero, spawn) = arena();
    gear(&mut app, hero, Weapon::Sword, Some(Knack::RamsFall));
    let foe = dummy(&mut app, spawn, Dweller::Elder, 2.5);
    run(&mut app, 2);
    gear(&mut app, hero, Weapon::Sword, knack);
    let at = app.world().get::<Body>(hero).unwrap().at;
    let mut kept = app.world_mut().get_mut::<Kept>(hero).unwrap();
    (kept.glided, kept.peak) = (true, at.y + height);
    let heard = hear(&mut app, 2);
    (lost(&app, foe), heard.iter().any(|chimed| matches!(chimed.chime, Chime::Lands(_))))
}

#[test]
fn a_rams_fall_is_harder_from_higher_up() {
    let bash = Attack::Bash.blow().damage;
    assert_eq!(landed(None, 12.0), (0.0, false));
    assert_eq!(landed(Some(Knack::RamsFall), 1.0), (0.0, false));
    assert!((landed(Some(Knack::RamsFall), 6.0).0 - bash / 2.0).abs() < 0.3);
    assert!((landed(Some(Knack::RamsFall), 12.0).0 - bash).abs() < 0.3);
    assert!((landed(Some(Knack::RamsFall), 40.0).0 - bash).abs() < 0.3);
}

#[test]
fn a_glide_that_lands_strikes_and_a_leap_elsewhere_does_not() {
    let (mut app, hero, _) = arena();
    gear(&mut app, hero, Weapon::Staff, Some(Knack::RamsFall));
    let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
    body.at.y += 6.0;
    (body.before, body.grounded, body.gliding, body.velocity) = (body.at, false, true, Vec3::new(0.0, -2.0, -1.0));
    let heard = hear(&mut app, 600);
    assert!(app.world().get::<Body>(hero).unwrap().grounded);
    assert_eq!(heard.iter().filter(|chimed| matches!(chimed.chime, Chime::Lands(_))).count(), 1);
    // Taken elsewhere in mid air, nothing strikes.
    let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
    body.at.y += 6.0;
    (body.grounded, body.gliding) = (false, true);
    app.update();
    let spawn = app.world().resource::<Place>().0.home().spawn;
    *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(spawn);
    assert!(hear(&mut app, 20).iter().all(|chimed| !matches!(chimed.chime, Chime::Lands(_))));
}

#[test]
fn a_place_gives_its_item_and_then_grows_its_weapon() {
    for (short, named) in [("fort", Named::LateSting), ("temple", Named::LilyBoots), ("nest", Named::EggshellCloak), ("mine", Named::LampHat), ("bridge", Named::RamsFall), ("mushroom", Named::WanderingLight)] {
        assert_eq!(Named::of_place(short), Some(named));
        let mut luck = Luck::new(3);
        let mut arms = Arms::hero();
        arms.hold(0);
        assert!(!named.had(&arms));
        let gift = named.gift(&arms, 2, &mut luck);
        assert!(named.is(&gift), "{gift:?}");
        match gift {
            Gift::Gear(gear) => {
                assert_eq!((gear.kind, gear.rank, gear.slots, gear.knack), (arms.weapon(), Rank::Rare, 3, named.knack()));
                assert!(gear.temper.is_some() && gear.power >= 15);
                arms.bag.push(gear);
                assert!(named.had(&arms));
                named.raise(&mut arms, gear.power + 4);
                assert!(arms.bag.iter().any(|g| g.knack == named.knack() && g.power == gear.power + 4));
                named.raise(&mut arms, 1);
                assert!(arms.bag.iter().any(|g| g.knack == named.knack() && g.power == gear.power + 4));
            }
            Gift::Wear(piece) => {
                assert_eq!(piece.charm, None);
                arms.receive(piece);
                assert!(named.had(&arms));
            }
            _ => panic!("{gift:?}"),
        }
    }
    assert_eq!(Named::of_place("cave"), None);
    assert!(Wear::ALL.iter().all(|wear| Named::of_wear(*wear).is_none()));
}

#[test]
fn a_late_sting_is_a_third_of_a_blow_made_stronger() {
    let took = |knack, stronger: bool| {
        let (mut app, hero, _) = arena();
        gear(&mut app, hero, Weapon::Staff, knack);
        if stronger {
            app.world_mut().get_mut::<Arms>(hero).unwrap().gear.temper = Some((Temper::Heavy, 40));
            wear(&mut app, hero, Wear::LeatherHat);
            // Just out of a roll, which the hat rewards.
            wish(&mut app, hero, |i| (i.roll, i.walk) = (true, Vec2::Y));
            run(&mut app, 55);
            wish(&mut app, hero, |i| (i.roll, i.walk) = (false, Vec2::ZERO));
        }
        let at = app.world().get::<Body>(hero).unwrap().at;
        let foe = dummy(&mut app, at, Dweller::Elder, 3.0);
        wish(&mut app, hero, |i| (i.heavy, i.look) = (true, Some(Vec2::NEG_Y)));
        run(&mut app, 240);
        lost(&app, foe)
    };
    let (plain, strong, stung) = (took(None, false), took(None, true), took(Some(Knack::LateSting), true));
    assert!(strong > plain * 1.5, "not stronger: {plain} and {strong}");
    assert!((stung - strong * 4.0 / 3.0).abs() < 0.3, "{strong} and {stung}");
}

/// A spot of open ground where the land climbs by `rise` over `long` metres, and which way.
fn slope(app: &mut App, rise: std::ops::Range<f32>, long: f32) -> (Vec3, Vec3) {
    let place = &mut app.world_mut().resource_mut::<Place>().0;
    let spawn = place.home().spawn;
    for i in 0..4000 {
        let at = spawn.xz() + Vec2::from_angle(i as f32 * 2.4) * (i as f32).sqrt();
        for turn in 0..16 {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 16.0);
            let height = |t: f32| {
                let p = at + way * t;
                place.floor(p.x, p.y, 100.0)
            };
            let (low, high) = (height(0.0), height(long));
            if low > WATER_LEVEL + 0.5 && rise.contains(&(high - low)) && !place.blocked(at + way * long, 0.6) {
                return (at.extend(low).xzy(), (at + way * long).extend(high).xzy());
            }
        }
    }
    panic!("no such slope");
}

#[test]
fn a_late_sting_follows_the_ground_up_a_slope() {
    // Roots reach as high as they did the first time, a dash whoever stands on its way.
    for (height, rise) in [(Height::Roots, 1.9..2.4), (Height::Ground, 1.9..2.4), (Height::Ground, 3.0..5.0), (Height::Swing, 1.9..2.4)] {
        let (mut app, hero, _) = arena();
        let (low, high) = slope(&mut app, rise, 5.0);
        let foe = dummy(&mut app, high, Dweller::Elder, 0.0);
        *app.world_mut().get_mut::<Body>(foe).unwrap() = Body::new(high);
        app.world_mut().spawn(Echo { by: hero, from: low, to: high, radius: 1.0, damage: 10.0, left: 0.0, told: false, height });
        app.update();
        let there = app.world().get::<Body>(foe).unwrap().at;
        assert_eq!(lost(&app, foe) > 0.0, !matches!(height, Height::Swing), "{height:?} {low} {high} {there}");
    }
}

#[test]
fn lily_boots_hold_over_deep_lakes_and_not_over_the_void() {
    // The deepest lake of 60 seeds, 2.2 m.
    let (world, deep) = (World::new(134_624), Vec2::new(960.3, 356.3));
    assert!(world.terrain.surface(deep.x, deep.y) < WATER_LEVEL - 2.0);
    assert!(on_water(&world, deep));
    // The brink of the void, as shallow as any lake.
    let world = World::new(2024);
    let brink = (0..400_000)
        .map(|i| Vec2::new((i % 632) as f32, (i / 632) as f32) * 4.0 - 1264.0)
        .find(|p| {
            let under = WATER_LEVEL - world.terrain.surface(p.x, p.y);
            (0.1..1.0).contains(&under) && world.terrain.shape(p.x, p.y).clouds > 0.8
        })
        .expect("a brink");
    assert!(!on_water(&world, brink), "{brink}");
}

/// What a tough dummy this far ahead loses to one heavy attack made with a change of mastery.
fn changed(kind: Weapon, attack: Attack, perk: Perk, knack: Option<Knack>, gap: f32) -> f32 {
    let (mut app, hero, spawn) = arena();
    gear(&mut app, hero, kind, knack);
    let feat = Feat::ALL.into_iter().find(|feat| Perk::of(*feat).contains(&perk)).unwrap();
    let mut mastery = Mastery::default();
    mastery.done = u16::MAX;
    mastery.picks[feat as usize] = 1 + Perk::of(feat).iter().position(|p| *p == perk).unwrap() as u8;
    app.world_mut().entity_mut(hero).insert(mastery);
    let foe = dummy(&mut app, spawn, Dweller::Elder, gap);
    // Not quite on the line: straight behind is the one bearing that no sweep counts.
    app.world_mut().get_mut::<Body>(foe).unwrap().at.x += 0.4;
    run(&mut app, 2);
    assert!(fighter(&app, hero).has(perk), "{perk:?} is not in hand");
    if kind == Weapon::Sword {
        app.world_mut().get_mut::<Fighter>(hero).unwrap().begin(attack);
        run(&mut app, 240);
    } else {
        for tick in 0..240 {
            wish(&mut app, hero, |i| (i.heavy, i.look) = (tick == 0, Some(Vec2::NEG_Y)));
            app.update();
        }
    }
    lost(&app, foe)
}

#[test]
fn a_late_sting_keeps_up_with_the_changes_to_heavy_attacks() {
    for (kind, attack, perk, gap) in [
        (Weapon::Staff, Attack::Roots, Perk::Rooted, 3.0),
        (Weapon::Daggers, Attack::Dash, Perk::DashWind, 3.0),
        (Weapon::Daggers, Attack::Dash, Perk::FreeDash, 3.0),
        (Weapon::Sword, Attack::Bash, Perk::BashOpens, 1.8),
        (Weapon::Sword, Attack::Riposte, Perk::Leap, 2.0),
        (Weapon::Sword, Attack::Riposte, Perk::Whirl, 2.0),
        // What sweeps all round stings behind too.
        (Weapon::Sword, Attack::Riposte, Perk::Whirl, -1.0),
    ] {
        let (plain, stung) = (changed(kind, attack, perk, None, gap), changed(kind, attack, perk, Some(Knack::LateSting), gap));
        assert!(plain > 0.0, "{perk:?} {gap}: missed");
        assert!(stung - plain > attack.blow().damage * 0.25, "{perk:?} {gap}: {plain} and {stung}");
    }
}

#[test]
fn a_shell_charm_and_an_eggshell_cloak_work_together() {
    let (mut app, hero, spawn) = arena();
    wear(&mut app, hero, Wear::EggshellCloak);
    app.world_mut().get_mut::<Arms>(hero).unwrap().outfit.put(Piece { charm: Some(Charm::Shell), ..Piece::plain(Wear::LeatherHat) });
    app.update();
    let by = dummy(&mut app, spawn, Dweller::Hollow, 6.0);
    let blast = |app: &mut App, damage: f32| {
        let at = app.world().get::<Body>(hero).unwrap().at;
        app.world_mut().spawn(Blast::new(by, Side::Foes, Seeds::default(), at, damage));
        hear(app, 30)
    };
    // Whole, the charm takes half: what is left is not yet little enough for the shell.
    let heard = blast(&mut app, 100.0);
    assert!(heard.is_empty() && fighter(&app, hero).boons.shelled == 0.0);
    assert!((vitals(&app, hero).health - 50.0).abs() < 1.0, "{}", vitals(&app, hero).health);
    // The next one is felt whole, and shuts it.
    run(&mut app, 60);
    let heard = blast(&mut app, 30.0);
    assert_eq!(heard.iter().filter(|chimed| chimed.chime == Chime::Shell).count(), 1);
    assert!((vitals(&app, hero).health - 20.0).abs() < 1.0, "{}", vitals(&app, hero).health);
}

/// A column of rising air, the hero above it with the glider open and Ram's Fall in hand.
#[test]
fn a_rams_fall_out_of_a_draft_strikes_once_when_the_ground_is_reached() {
    let (mut app, hero, spawn) = arena();
    gear(&mut app, hero, Weapon::Staff, Some(Knack::RamsFall));
    let draft = Draft { at: spawn, radius: 500.0, top: spawn.y + 30.0 };
    app.world_mut().resource_mut::<Place>().0.home_mut().drafts.push(draft);
    let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
    body.at.y += 2.0;
    (body.before, body.grounded, body.gliding, body.velocity) = (body.at, false, true, Vec3::ZERO);
    let mut top = 0.0f32;
    let heard = hear(&mut app, 60 * 5);
    top = top.max(app.world().get::<Body>(hero).unwrap().at.y - spawn.y);
    assert!(top > 12.0, "not borne up: {top}");
    assert!(heard.is_empty(), "struck in mid air");
    app.world_mut().resource_mut::<Place>().0.home_mut().drafts.pop();
    let heard = hear(&mut app, 60 * 40);
    assert!(app.world().get::<Body>(hero).unwrap().grounded);
    let lands: Vec<_> = heard.iter().filter_map(|chimed| if let Chime::Lands(share) = chimed.chime { Some(share) } else { None }).collect();
    assert_eq!(lands, [1.0]);
}

/// A temple with a hero of Ram's Fall at its way in.
fn at_a_temple() -> (App, Entity, Arc<Great>) {
    let terrain = Terrain { seed: 7 };
    let id = terrain.first_of(GreatKind::Temple.design().character).expect("there are such regions");
    let great = terrain.great(id).expect("and a place there");
    let mut world = World::new(7);
    world.follow(&[great.at.xz(), terrain.heart(id)]);
    let mut app = App::new();
    app.insert_resource(Place(world)).add_plugins((TimePlugin, SimPlugin)).insert_resource(Quiet).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let start = great.way[0];
    let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(start), Fighter::new(Side::Heroes), Vitals::hero(start))).id();
    gear(&mut app, hero, Weapon::Staff, Some(Knack::RamsFall));
    run(&mut app, 2);
    (app, hero, great)
}

#[test]
fn a_rams_fall_lands_in_a_temple_and_not_in_its_water() {
    let (mut app, hero, great) = at_a_temple();
    // Dropped as at the end of a glide, straight down.
    let drop = |app: &mut App, from: Vec3| {
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body { grounded: false, ..Body::new(from) };
        let mut kept = app.world_mut().get_mut::<Kept>(hero).unwrap();
        (kept.glided, kept.peak, kept.last) = (true, from.y, from);
        let heard = hear(app, 60 * 3);
        let landed = heard.iter().any(|chimed| matches!(chimed.chime, Chime::Lands(_)));
        (app.world().get::<Body>(hero).unwrap().at, landed)
    };
    // On the stone before the way in.
    let (at, landed) = drop(&mut app, great.way[0] + Vec3::Y * 6.0);
    assert!(landed, "no strike on stone, at {at}");
    // Into the water: it takes the hero back to dry stone, which is no landing.
    let taken = (-24..24).flat_map(|u| (-24..48).map(move |v| Vec2::new(u as f32, v as f32) * 0.5)).find_map(|q| {
        let over = great.world(q);
        let (at, landed) = drop(&mut app, Vec3::new(over.x, great.at.y + 5.0, over.y));
        (at.xz().distance(over) > 3.0 && app.world().get::<Body>(hero).unwrap().grounded).then_some((q, landed))
    });
    let (q, landed) = taken.expect("some water in the temple");
    assert!(!landed, "struck from the water at {q}");
}
