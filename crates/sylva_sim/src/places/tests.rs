use super::*;
use crate::{
    Gait, Intent, SimPlugin,
    arms::{Arms, Attack, Seeds, Weapon},
    fight::{Fighter, Side},
    foe::Foe,
    testing::{run, vitals, wish},
};
use bevy_app::App;
use bevy_math::{Vec2, Vec3};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::{sync::Arc, time::Duration};
use sylva_worldgen::{Great, GreatKind, Terrain, World};

/// A world with a hero at a great place of this kind: the first that has one.
fn at_a(kind: GreatKind, quiet: bool) -> (App, Vec<Entity>, Arc<Great>, RegionId) {
    let terrain = Terrain { seed: 7 };
    let id = terrain.first_of(kind.design().character).expect("there are such regions");
    let great = terrain.great(id).expect("and a place there");
    let mut world = World::new(7);
    world.follow(&[great.at.xz(), terrain.heart(id)]);
    let mut app = App::new();
    app.insert_resource(Place(world)).add_plugins((TimePlugin, SimPlugin)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    if quiet {
        app.insert_resource(Quiet);
    }
    let start = great.way[0];
    let heroes = (0..1).map(|seat| hero(&mut app, seat, start)).collect();
    app.update();
    (app, heroes, great, id)
}

fn hero(app: &mut App, seat: u8, at: Vec3) -> Entity {
    app.world_mut().spawn((Player(seat), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
}

fn keepers(app: &mut App) -> Vec<Entity> {
    app.world_mut().query_filtered::<Entity, With<Keeper>>().iter(app.world()).collect()
}

/// A hero who walks from point to point gets to the keeper by both ways, under the rules that move
/// everybody: stairs, walls, the crack and what hangs over it.
#[test]
fn a_hero_walks_both_ways_in() {
    let kept = GreatKind::ALL.iter().filter(|kind| kind.design().keeper.is_some());
    // A way with gaps is crossed by its own test, with jumps and a glide.
    let kept = kept.filter(|kind| !kind.design().gaps);
    for (&kind, hidden) in kept.flat_map(|kind| [(kind, false), (kind, true)]).filter(|(kind, hidden)| !(*hidden && kind.design().drops)) {
        let (mut app, heroes, great, _) = at_a(kind, true);
        let hero = heroes[0];
        eprintln!("{kind:?}");
        let way = if hidden { great.hidden.clone() } else { great.way.clone() };
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(way[0]);
        for (leg, point) in way.iter().skip(1).chain([&great.keep]).enumerate() {
            let there = (0..600).any(|_| {
                let at = app.world().get::<Body>(hero).unwrap().at;
                let to: Vec2 = point.xz() - at.xz();
                wish(&mut app, hero, |intent: &mut Intent| (intent.walk, intent.run) = (to.normalize_or_zero(), false));
                app.update();
                to.length() < 0.3
            });
            let at = app.world().get::<Body>(hero).unwrap().at;
            assert!(there, "hidden {hidden}: stopped on the way to point {leg} {point}, at {at}");
        }
        let at = app.world().get::<Body>(hero).unwrap().at;
        assert!((at.y - great.keep.y).abs() < 0.3, "hidden {hidden}: on the keep, not at {at}");
    }
}

#[test]
fn the_keeper_leaves_a_piece_for_each_who_was_there_and_only_once() {
    let (mut app, heroes, great, id) = at_a(GreatKind::Fort, false);
    // Three more: two beside, one who is far away.
    let friends: Vec<Entity> = (1..4).map(|seat| hero(&mut app, seat, great.keep + Vec3::X * if seat == 3 { 80.0 } else { 1.5 * seat as f32 })).collect();
    *app.world_mut().get_mut::<Body>(heroes[0]).unwrap() = Body::new(great.keep - Vec3::Z * 3.0);
    run(&mut app, 120);
    let keeper = keepers(&mut app)[0];
    assert_eq!(keepers(&mut app).len(), 1);
    let elite = app.world().get::<Elite>(keeper).expect("it is an elite");
    assert_eq!(elite.rule, Rule::Venom);
    assert!(vitals(&app, keeper).health_most > 250.0, "{:?}", vitals(&app, keeper));
    let holds = app.world_mut().query_filtered::<&Lair, (With<Foe>, With<Garrison>)>().iter(app.world()).count();
    assert!(holds > great.garrison.len() / 2, "only {holds} hold the fort");

    let at = app.world().get::<Body>(keeper).unwrap().at;
    app.world_mut().write_message(Struck { by: heroes[0], victim: keeper, at, towards: Vec2::Y, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
    app.update();
    let regions = app.world().resource::<Regions>();
    assert!(regions.conquered.contains(&(id.x, id.y)));
    let prizes: Vec<_> = regions.owed.iter().filter(|(owed, _)| owed.0.0 == id.x + APART).collect();
    let mut seats: Vec<_> = prizes.iter().map(|(owed, _)| owed.2).collect();
    seats.sort();
    assert_eq!(seats, [Some(0), Some(1), Some(2)], "those who were there, each once");
    assert!(prizes.iter().all(|(_, (gift, _))| matches!(gift, Gift::Gear(gear) if gear.knack == Some(crate::arms::Knack::LateSting))), "the item of a fort");
    let _ = friends;

    // Struck again, or met again, it gives nothing more.
    app.world_mut().write_message(Struck { by: heroes[0], victim: keeper, at, towards: Vec2::Y, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
    app.update();
    assert_eq!(app.world().resource::<Regions>().owed.len(), 3);
    app.world_mut().despawn(keeper);
    run(&mut app, 120);
    assert!(keepers(&mut app).is_empty(), "a place that was won stays won");
}

#[test]
fn what_was_not_taken_waits_after_a_quit() {
    let (mut app, _, great, id) = at_a(GreatKind::Fort, true);
    let owed = spoil(id, Player(0));
    let piece = Gift::Wear(Luck::new(1).sew(Wear::SilkHat, 1.0));
    app.world_mut().resource_mut::<Regions>().owed.insert(owed, (piece, great.keep));
    run(&mut app, 5);
    let lying = app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.owed == Some(owed)).count();
    assert_eq!(lying, 1);
}

#[test]
fn one_thrown_off_its_wall_comes_back_to_it() {
    let (mut app, heroes, great, _) = at_a(GreatKind::Fort, false);
    *app.world_mut().get_mut::<Body>(heroes[0]).unwrap() = Body::new(great.way[0] + Vec3::X * 30.0);
    run(&mut app, 120);
    let (keeper, home) = (keepers(&mut app)[0], great.keep);
    *app.world_mut().get_mut::<Body>(keeper).unwrap() = Body::new(home - Vec3::Y * 6.0 + Vec3::X * 0.5);
    run(&mut app, 60 * 5);
    let again = keepers(&mut app);
    assert_eq!(again.len(), 1);
    let at = app.world().get::<Body>(again[0]).unwrap().at;
    assert!((at.y - home.y).abs() < 0.5, "back on the keep, not at {at}");
}

fn count<T: bevy_ecs::component::Component>(app: &mut App) -> usize {
    app.world_mut().query_filtered::<(), With<T>>().iter(app.world()).count()
}

fn awake_beside_keeper(app: &mut App) -> usize {
    app.world_mut().query_filtered::<(), (With<nest::Clutch>, Without<Dormant>, Without<Keeper>)>().iter(app.world()).count()
}

#[test]
fn the_eggs_that_sleep_wake_when_one_comes_near_or_strikes_them() {
    let (mut app, heroes, _, _) = at_a(GreatKind::Nest, false);
    run(&mut app, 120);
    assert_eq!(count::<Dormant>(&mut app), 5, "the four false eggs and the great one");
    let keeper = keepers(&mut app)[0];
    assert_eq!(app.world().get::<Elite>(keeper).unwrap().rule, Rule::Plated);
    assert!(app.world().get::<Gait>(keeper).unwrap().radius > 1.0, "larger than any");
    // They neither move nor think while they sleep.
    let places = |app: &mut App| -> Vec<Vec3> { app.world_mut().query_filtered::<&Body, With<Dormant>>().iter(app.world()).map(|body| body.at).collect() };
    let before = places(&mut app);
    run(&mut app, 300);
    assert_eq!(places(&mut app), before);

    let egg = app.world_mut().query_filtered::<Entity, (With<Dormant>, Without<Keeper>)>().iter(app.world()).next().unwrap();
    let at = app.world().get::<Body>(egg).unwrap().at;
    app.world_mut().write_message(Struck { by: heroes[0], victim: egg, at, towards: Vec2::Y, attack: Attack::Bolt, seeds: Seeds::default(), deadly: false, behind: false });
    run(&mut app, 2);
    assert!(app.world().get::<Dormant>(egg).is_none(), "one who is struck wakes");

    let other = app.world_mut().query_filtered::<Entity, (With<Dormant>, Without<Keeper>)>().iter(app.world()).next().unwrap();
    let at = app.world().get::<Body>(other).unwrap().at;
    *app.world_mut().get_mut::<Body>(heroes[0]).unwrap() = Body::new(at + Vec3::Y * 0.1 + Vec3::X * 1.6);
    run(&mut app, 30);
    assert!(app.world().get::<Dormant>(other).is_none(), "and one who is come near");
}

#[test]
fn a_roll_against_the_rim_wakes_one_more_but_never_more_than_two() {
    let (mut app, _, great, _) = at_a(GreatKind::Nest, false);
    run(&mut app, 120);
    let keeper = keepers(&mut app)[0];
    app.world_mut().entity_mut(keeper).remove::<Dormant>();
    let out = (great.world(Vec2::new(-20.0, 0.0)) - great.at.xz()).normalize();
    for turn in 1..=4 {
        // Rolling outwards, at the edge of the bowl.
        let middle = great.at.xz();
        let at = middle + out * 6.6;
        {
            let mut body = app.world_mut().get_mut::<Body>(keeper).unwrap();
            *body = Body::new(Vec3::new(at.x, great.keep.y, at.y));
            body.yaw = crate::movement::heading(out);
        }
        let mut fighter = app.world_mut().get_mut::<Fighter>(keeper).unwrap();
        fighter.flinch = 0.0;
        fighter.begin(Attack::Tumble);
        fighter.since = Attack::Tumble.blow().windup + 0.05;
        run(&mut app, 30);
        assert!(awake_beside_keeper(&mut app) <= nest::AWAKE, "turn {turn}");
        assert_eq!(awake_beside_keeper(&mut app), turn.min(nest::AWAKE), "turn {turn}");
        let body = app.world().get::<Body>(keeper).unwrap().at;
        assert!(body.xz().distance(great.at.xz()) <= sylva_worldgen::nest::BOWL - 1.0, "the keeper stays in the bowl");
    }
}

fn lamps(app: &mut App) -> Option<mine::Lamps> {
    app.world_mut().query::<&mine::Lamps>().iter(app.world()).next().copied()
}

fn set_lamps(app: &mut App, lit: u32) {
    for mut lamps in app.world_mut().query::<&mut mine::Lamps>().iter_mut(app.world_mut()) {
        lamps.lit = lit;
    }
}

fn put(app: &mut App, who: Entity, at: Vec3) {
    *app.world_mut().get_mut::<Body>(who).unwrap() = Body::new(at);
}

#[test]
fn a_guest_lights_a_lamp_and_it_stays_while_someone_is_there() {
    let (mut app, heroes, great, _) = at_a(GreatKind::Mine, true);
    let guest = hero(&mut app, 1, great.way[0]);
    run(&mut app, 2);
    assert_eq!(lamps(&mut app).expect("the lamps are there").lit, 0);
    put(&mut app, guest, great.lamps[0] - Vec3::Y * 1.6 + Vec3::X);
    wish(&mut app, guest, |intent: &mut Intent| intent.reach_out = true);
    run(&mut app, 2);
    assert_eq!(lamps(&mut app).unwrap().lit, 1);
    // It is still lit a long while later, and forgotten only once everyone has left.
    run(&mut app, 600);
    assert_eq!(lamps(&mut app).unwrap().lit, 1);
    for who in [heroes[0], guest] {
        put(&mut app, who, great.at + Vec3::X * 150.0);
    }
    run(&mut app, 2);
    assert!(lamps(&mut app).is_none());
}

#[test]
fn a_sleeping_lizard_stays_under_in_the_light() {
    let (mut app, heroes, great, _) = at_a(GreatKind::Mine, false);
    run(&mut app, 90);
    let asleep = |app: &mut App| {
        let mut found = app.world_mut().query::<(Entity, &Body, &Dormant)>();
        found.iter(app.world()).filter(|(.., dormant)| dormant.0 == Shape::Rubble).map(|(entity, body, _)| (entity, body.at)).collect::<Vec<_>>()
    };
    let all = asleep(&mut app);
    assert!(all.len() >= 3, "{} lizards sleep", all.len());
    let (lizard, at) = *all.iter().min_by(|a, b| a.1.distance(great.lamps[0]).total_cmp(&b.1.distance(great.lamps[0]))).unwrap();
    assert!(at.xz().distance(great.lamps[0].xz()) < mine::LIT, "the first lizard sleeps by the lamp of the mouth");
    set_lamps(&mut app, 1);
    put(&mut app, heroes[0], at + Vec3::X * 1.5);
    run(&mut app, 120);
    assert!(app.world().get::<Dormant>(lizard).is_some(), "it came out in the light");
    // It is under the ground: striking at it does nothing.
    let whole = vitals(&app, lizard).health;
    for tick in 0..240 {
        let to = at.xz() - app.world().get::<Body>(heroes[0]).unwrap().at.xz();
        wish(&mut app, heroes[0], |i: &mut Intent| (i.face, i.attack) = (Some(to.normalize_or_zero()), tick % 30 == 0));
        app.update();
    }
    assert!(app.world().get::<Fighter>(lizard).unwrap().buried);
    assert_eq!(vitals(&app, lizard).health, whole, "struck through the ground");
    wish(&mut app, heroes[0], |i: &mut Intent| i.attack = false);
    set_lamps(&mut app, 0);
    put(&mut app, heroes[0], at + Vec3::X * 1.5);
    run(&mut app, 2);
    assert!(app.world().get::<Dormant>(lizard).is_none(), "it sleeps on in the dark");
}

/// With lamps lit, watches the keeper go under again and again: where it comes out is dark, or a
/// lamp has just gone out for it.
#[test]
fn the_keeper_always_has_somewhere_to_come_out() {
    let (mut app, heroes, great, _) = at_a(GreatKind::Mine, false);
    let hero = heroes[0];
    put(&mut app, hero, great.keep - Vec3::Z * 4.0);
    run(&mut app, 120);
    let keeper = keepers(&mut app)[0];
    let every = (1 << great.lamps.len()) - 1;
    for (lit, least) in [(every, 1), (1 << 8, 2)] {
        set_lamps(&mut app, lit);
        let (mut came_out, mut under) = (0, false);
        for tick in 0..60 * 60 {
            // The hero stays well, and moves about the hall so as to be leapt at.
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
            if tick % 240 == 0 {
                let at = app.world().get::<Body>(keeper).unwrap().at;
                let spot = great.lamps[8 + tick / 240 % 4] - Vec3::Y * 1.6;
                put(&mut app, hero, at.lerp(spot, (5.5 / at.distance(spot).max(0.1)).min(1.0)));
            }
            app.update();
            let now = app.world().get::<Fighter>(keeper).unwrap().under();
            if under && !now {
                came_out += 1;
                let at = app.world().get::<Body>(keeper).unwrap().at;
                let lamps = lamps(&mut app).unwrap();
                assert!(!lamps.lights(&great, at), "it came out in the light at {at}, lamps {:b}", lamps.lit);
                // Lit again, so that it is asked the same every time.
                set_lamps(&mut app, lit);
            }
            under = now;
        }
        assert!(came_out >= least, "it only went under {came_out} times with {lit:b}");
    }
}


/// Stands a hero at this spot of the place and has them shoot at the keeper for half a minute,
/// never moving. The keeper's health at the end, of its most, and whether they were hurt.
fn shot_from(kind: GreatKind, spot: impl FnOnce(&Great) -> Vec2, over: f32) -> (f32, bool) {
    let (mut app, heroes, great, _) = at_a(kind, false);
    let hero = heroes[0];
    put(&mut app, hero, great.keep - Vec3::Z * 4.0);
    run(&mut app, 60);
    let keeper = keepers(&mut app)[0];
    app.world_mut().entity_mut(keeper).remove::<Dormant>();
    let p = spot(&great);
    let y = app.world().resource::<Place>().0.floor(p.x, p.y, great.keep.y + over);
    let at = Vec3::new(p.x, y, p.y);
    put(&mut app, hero, at);
    let mut hurt = false;
    for tick in 0..1800 {
        let Some(to) = app.world().get::<Body>(keeper).map(|body| body.at.xz() - at.xz()) else { break };
        wish(&mut app, hero, |i: &mut Intent| (i.face, i.attack) = (Some(to.normalize_or_zero()), tick % 30 == 0));
        let health = &mut app.world_mut().get_mut::<Vitals>(hero).unwrap().health;
        hurt |= tick > 0 && *health < 100.0;
        *health = 100.0;
        app.update();
    }
    let left = app.world().get::<Vitals>(keeper).map_or(1.0, |vitals| vitals.health / vitals.health_most);
    (left, hurt)
}

#[test]
fn the_keeper_of_a_nest_cannot_be_worn_down_from_its_rim() {
    for turn in [Vec2::new(0.0, 8.0), Vec2::new(-1.6, -8.0), Vec2::new(11.2, -3.2)] {
        let (left, hurt) = shot_from(GreatKind::Nest, |great| great.at.xz() + turn, 3.0);
        assert!(hurt || left > 0.9, "from {turn}: {left} of its health left, and never answered");
    }
}

#[test]
fn the_keeper_of_a_mine_cannot_be_worn_down_from_its_props() {
    // On the load of the cart, and behind the posts and the heaps along the walls of the hall.
    for (share, over) in [(Vec2::new(0.84, 0.5), 2.0), (Vec2::new(0.19, 0.02), 0.5), (Vec2::new(0.91, 0.07), 0.5), (Vec2::new(0.5, 0.96), 0.5)] {
        let spot = |great: &Great| {
            let (min, max) = sylva_worldgen::mine::hall(great);
            // The hall is mirrored with its mine: shares run from its doorway side.
            let across = if max.x > 10.0_f32 - 0.1 { share.x } else { 1.0 - share.x };
            great.world(min + (max - min) * Vec2::new(across, share.y))
        };
        let (left, hurt) = shot_from(GreatKind::Mine, spot, over);
        assert!(hurt || left > 0.9, "at {share}: {left} of its health left, and never answered");
    }
}
