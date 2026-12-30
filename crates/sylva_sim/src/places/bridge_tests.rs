use super::*;
use crate::{
    Intent, SimPlugin,
    arms::{Arms, Weapon},
    fight::{Fighter, Side, Vitals},
    places::Keeper,
    testing::{run, vitals, wish},
    wild::Quiet,
};
use bevy_app::App;
use bevy_math::Vec2;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::{sync::Arc, time::Duration};
use sylva_worldgen::{Terrain, World, bridge::{FIRST_GAP, RISES, SECOND_GAP}};

/// A new hero at the first bridge of this world.
fn at_a_bridge(seed: i32, quiet: bool) -> (App, Entity, Arc<Great>, RegionId) {
    let terrain = Terrain { seed };
    let (id, great) = (-4..=4)
        .flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y)))
        .filter(|id| terrain.character(*id) == Some(GreatKind::Bridge.design().character))
        .find_map(|id| terrain.great(id).map(|great| (id, great)))
        .expect("a bridge");
    let mut world = World::new(seed);
    world.follow(&[great.at.xz(), terrain.heart(id)]);
    let mut app = App::new();
    app.insert_resource(Place(world)).add_plugins((TimePlugin, SimPlugin)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    if quiet {
        app.insert_resource(Quiet);
    }
    let start = great.way[1];
    let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(start), Fighter::new(Side::Heroes), Vitals::hero(start))).id();
    app.update();
    (app, hero, great, id)
}

fn body(app: &App, who: Entity) -> Body {
    *app.world().get::<Body>(who).unwrap()
}

/// A point of the bridge: across, along, and over its first deck.
fn on(great: &Great, u: f32, v: f32, over: f32) -> Vec3 {
    let p = great.world(Vec2::new(u, v));
    Vec3::new(p.x, great.at.y + over, p.y)
}

fn put(app: &mut App, who: Entity, at: Vec3) {
    *app.world_mut().get_mut::<Body>(who).unwrap() = Body::new(at);
    app.update();
}

/// Runs to the edge at `edge`, jumps, presses jump again in the air to glide, and holds the stick.
/// Says where the hero came down: on the deck they flew to, or back after a fall.
fn leap(app: &mut App, who: Entity, great: &Great, edge: f32, to: Vec3) -> Body {
    let mut left = false;
    for _ in 0..60 * 12 {
        let now = body(app, who);
        let gap = to.xz() - now.at.xz();
        let v = great.local(now.at.xz()).y;
        let jumps = now.grounded && v > edge - 0.5 && v < edge + 0.3 && !left;
        let opens = left && !now.grounded && !now.gliding && now.velocity.y < 3.0;
        left |= jumps;
        wish(app, who, |intent: &mut Intent| {
            // Forward noses the glider down: once it is open, the eyes steer and the stick rests.
            let way = gap.normalize_or_zero();
            (intent.walk, intent.run, intent.look) = (if left && !now.grounded && now.gliding { Vec2::ZERO } else { way }, true, Some(way));
            (intent.jump, intent.jump_held) = (jumps || opens, true);
        });
        app.update();
        if left && body(app, who).grounded {
            break;
        }
    }
    body(app, who)
}

#[test]
fn a_new_hero_crosses_both_gaps_in_many_worlds() {
    for seed in [1, 4, 7, 9] {
        let (mut app, hero, great, _) = at_a_bridge(seed, true);
        put(&mut app, hero, on(&great, 0.0, FIRST_GAP.0 - 5.0, 0.0));
        let there = leap(&mut app, hero, &great, FIRST_GAP.0, on(&great, 0.0, FIRST_GAP.1 + 8.0, 0.0));
        let v = great.local(there.at.xz()).y;
        assert!(v > FIRST_GAP.1 - 0.35 && (there.at.y - great.at.y).abs() < 0.3, "seed {seed}: first gap, at {v} {}", there.at.y - great.at.y);

        put(&mut app, hero, on(&great, 0.0, SECOND_GAP.0 - 5.0, 0.0));
        let there = leap(&mut app, hero, &great, SECOND_GAP.0, on(&great, 0.0, SECOND_GAP.1 + 9.0, RISES));
        let v = great.local(there.at.xz()).y;
        assert!(v > SECOND_GAP.1 && (there.at.y - great.at.y - RISES).abs() < 0.3, "seed {seed}: second gap, at {v} {}", there.at.y - great.at.y);
    }
}

/// Beside the bridge, out of its column: a glide from the same height comes down to the height
/// of the far deck well short of it.
#[test]
fn without_the_rising_air_the_second_gap_is_too_wide() {
    let (mut app, hero, great, _) = at_a_bridge(7, true);
    let start = on(&great, 14.0, SECOND_GAP.0, 0.0);
    let ahead = (on(&great, 0.0, 1.0, 0.0) - on(&great, 0.0, 0.0, 0.0)).xz();
    let mut over = Body::new(start + Vec3::Y * 1.5);
    (over.grounded, over.velocity) = (false, Vec3::new(ahead.x * 8.0, 2.0, ahead.y * 8.0));
    *app.world_mut().get_mut::<Body>(hero).unwrap() = over;
    let reached = (0..60 * 8).find_map(|tick| {
        wish(&mut app, hero, |intent: &mut Intent| (intent.walk, intent.run, intent.jump, intent.jump_held) = (ahead, true, tick == 2, true));
        app.update();
        let now = body(&app, hero);
        (now.velocity.y < 0.0 && now.at.y < great.at.y + RISES).then(|| great.local(now.at.xz()).y)
    });
    let reached = reached.expect("it comes down");
    assert!(reached < SECOND_GAP.1 - 3.0, "a glide alone reaches {reached}");
}

#[test]
fn a_fall_gives_back_the_deck_left() {
    let (mut app, hero, great, _) = at_a_bridge(7, true);
    put(&mut app, hero, on(&great, 0.0, SECOND_GAP.0 - 5.0, 0.0));
    run(&mut app, 30);
    let health = vitals(&app, hero).health;
    // Into the gap, and no leaf.
    for _ in 0..60 * 8 {
        let ahead = (on(&great, 0.0, 1.0, 0.0) - on(&great, 0.0, 0.0, 0.0)).xz();
        let v = great.local(body(&app, hero).at.xz()).y;
        let go = v < SECOND_GAP.0 + 2.0 && vitals(&app, hero).health == health;
        wish(&mut app, hero, |intent: &mut Intent| intent.walk = if go { ahead } else { Vec2::ZERO });
        app.update();
    }
    let at = body(&app, hero).at;
    let v = great.local(at.xz()).y;
    assert!(v < SECOND_GAP.0 && v > FIRST_GAP.1 && (at.y - great.at.y).abs() < 0.3, "back on the pier, not at {v} {}", at.y - great.at.y);
    assert!(vitals(&app, hero).health < health, "a fall costs");
}

#[test]
fn the_hidden_way_goes_under_the_deck_and_comes_up_behind_the_bells() {
    for seed in [1, 7] {
        let (mut app, hero, great, _) = at_a_bridge(seed, true);
        put(&mut app, hero, great.hidden[0]);
        let mut lowest = 0.0f32;
        for (leg, to) in great.hidden.iter().enumerate().skip(1) {
            let there = (0..60 * 10).any(|_| {
                let now = body(&app, hero);
                let gap = to.xz() - now.at.xz();
                // A hop whenever the ledge ends ahead.
                let ahead = now.at.xz() + gap.normalize_or_zero() * 0.7;
                let drops = app.world().resource::<Place>().0.floor(ahead.x, ahead.y, now.at.y) < now.at.y - 1.5;
                let jumps = drops && now.grounded;
                wish(&mut app, hero, |intent: &mut Intent| {
                    (intent.walk, intent.run) = (gap.normalize_or_zero(), true);
                    (intent.jump, intent.jump_held) = (jumps, true);
                });
                app.update();
                lowest = lowest.min(body(&app, hero).at.y - great.at.y);
                gap.length() < 0.5
            });
            let at = body(&app, hero).at;
            assert!(there, "seed {seed}: leg {leg}, at {} {} {}", great.local(at.xz()), at.y - great.at.y, great.local(to.xz()));
        }
        let at = body(&app, hero).at;
        assert!(lowest < -4.0 && lowest > -6.5 && (at.y - great.at.y).abs() < 0.3 && great.local(at.xz()).y > -4.0, "seed {seed}: {lowest} {}", great.local(at.xz()));
    }
}

#[test]
fn the_post_lets_down_a_bridge_that_is_walked_both_ways_and_stays() {
    let (mut app, hero, great, id) = at_a_bridge(7, true);
    let post = sylva_worldgen::bridge::post(&great);
    let key = |app: &mut App| {
        wish(app, hero, |intent: &mut Intent| intent.reach_out = true);
        app.update();
    };
    // From across the gap, nothing.
    put(&mut app, hero, on(&great, 0.0, SECOND_GAP.0 - 3.0, 0.0));
    key(&mut app);
    assert!(app.world().resource::<Regions>().roped.is_empty());
    put(&mut app, hero, post + Vec3::new(0.0, 0.0, 0.0) + (on(&great, 0.0, 0.0, 0.0) - on(&great, 1.0, 0.0, 0.0)).normalize() * 0.6);
    key(&mut app);
    assert!(app.world().resource::<Regions>().roped.contains(&(id.x, id.y)));
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Place>().0.ropes(), [id]);
    // Walked back, then over again, with never a jump.
    put(&mut app, hero, on(&great, 0.0, SECOND_GAP.1 + 2.0, RISES));
    let mut lowest = 0.0f32;
    for to in [on(&great, 0.0, SECOND_GAP.0 - 2.0, 0.0), on(&great, 0.0, SECOND_GAP.1 + 2.0, RISES)] {
        let there = (0..60 * 14).any(|_| {
            let gap = to.xz() - body(&app, hero).at.xz();
            wish(&mut app, hero, |intent: &mut Intent| (intent.walk, intent.run) = (gap.normalize_or_zero(), false));
            app.update();
            let now = body(&app, hero);
            assert!(now.grounded, "it left the planks at {} {}", great.local(now.at.xz()), now.at.y - great.at.y);
            lowest = lowest.min(now.at.y - great.at.y);
            gap.length() < 0.6
        });
        assert!(there, "stopped at {}", great.local(body(&app, hero).at.xz()));
    }
    assert!(lowest < -1.2, "it sags: {lowest}");
}

/// The ram of the bridge, woken by a hero who stands on the last deck.
fn ram(app: &mut App, hero: Entity, great: &Great) -> Entity {
    put(app, hero, great.keep + (on(great, 0.0, 0.0, 0.0) - on(great, 0.0, 1.0, 0.0)) * 5.0);
    run(app, 120);
    let rams: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Keeper>>().iter(app.world()).collect();
    rams[0]
}

#[test]
fn the_ram_climbs_back_twice_and_then_the_edge_holds_it() {
    let (mut app, hero, great, _) = at_a_bridge(7, false);
    let ram = ram(&mut app, hero, &great);
    // One who cannot die: a ram with nobody left to fight mends and forgets.
    let mut unkillable = app.world_mut().get_mut::<Vitals>(hero).unwrap();
    (unkillable.health, unkillable.health_most) = (1e9, 1e9);
    let most = vitals(&app, ram).health_most;
    assert!(app.world().get::<crate::elites::Elite>(ram).is_some_and(|elite| elite.rule == crate::elites::Rule::Again));
    for time in 1..=CLIMBS {
        // The hero is still there to be fought, wherever the last blows threw them.
        put(&mut app, hero, on(&great, 0.0, 36.0, RISES));
        let mut over = body(&app, ram);
        (over.at, over.grounded) = (on(&great, 9.0, 40.0, RISES), false);
        *app.world_mut().get_mut::<Body>(ram).unwrap() = over;
        run(&mut app, 60 * 3);
        let back = body(&app, ram).at;
        assert!(sylva_worldgen::bridge::on_last(&great, back.xz(), 0.0) && (back.y - great.keep.y).abs() < 0.3, "{time}: not back, at {back}");
        let health = vitals(&app, ram).health;
        // A foe mends a little while nobody strikes it.
        let lost = health - most * (1.0 - CLIMB_COSTS * time as f32);
        assert!((-1.0..80.0).contains(&lost), "{time}: {health} of {most}");
    }
    let mut over = body(&app, ram);
    (over.at, over.grounded) = (on(&great, 9.0, 40.0, RISES), false);
    *app.world_mut().get_mut::<Body>(ram).unwrap() = over;
    run(&mut app, 30);
    let held = body(&app, ram).at;
    assert!(sylva_worldgen::bridge::on_last(&great, held.xz(), 0.0) && held.y > great.keep.y - 0.3, "the edge holds it, not {held}");
    assert!((-1.0..120.0).contains(&(vitals(&app, ram).health - most * 0.5)), "it costs no more");
}

#[test]
fn an_ordinary_foe_over_the_edge_falls_for_good() {
    let (mut app, hero, great, _) = at_a_bridge(7, false);
    put(&mut app, hero, on(&great, 0.0, -10.0, 0.0));
    run(&mut app, 120);
    let foes: Vec<Entity> = app.world_mut().query_filtered::<Entity, (With<crate::foe::Foe>, Without<Keeper>)>().iter(app.world()).collect();
    assert!(!foes.is_empty());
    let victim = foes[0];
    let mut over = body(&app, victim);
    (over.at, over.grounded) = (on(&great, 9.0, -10.0, 0.0), false);
    *app.world_mut().get_mut::<Body>(victim).unwrap() = over;
    run(&mut app, 60 * 3);
    assert!(app.world().get::<Vitals>(victim).is_none_or(|vitals| vitals.is_down()));
}

/// Left to themselves, nobody of the place walks off it.
#[test]
fn those_of_the_bridge_stay_on_it() {
    let (mut app, hero, great, _) = at_a_bridge(7, false);
    put(&mut app, hero, on(&great, 0.0, -40.0, 0.0));
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health_most = 1e9;
    for _ in 0..60 {
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 1e9;
        put(&mut app, hero, on(&great, 0.0, -10.0, 0.0));
        run(&mut app, 30);
    }
    let all: Vec<(Vec3, bool)> = app.world_mut().query_filtered::<(&Body, &Vitals), With<crate::foe::Foe>>().iter(app.world()).map(|(body, vitals)| (body.at, vitals.is_down())).collect();
    let near = all.iter().filter(|(at, _)| great.covers(at.xz(), 0.0));
    assert!(near.clone().count() >= 4);
    for (at, down) in near {
        // Some may come down the steps of the hidden way after a hero: never further.
        assert!(*down || at.y > great.at.y - 6.0, "one is under the bridge at {} {}", great.local(at.xz()), at.y - great.at.y);
    }
}
