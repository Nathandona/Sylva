use super::*;
use crate::{
    Intent, SimPlugin,
    arms::{Arms, Weapon},
    fight::{Fighter, Side},
    testing::{run, vitals, wish},
    wear::{Piece, Wear},
};
use bevy_app::App;
use bevy_math::{Vec2, Vec3};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::{sync::Arc, time::Duration};
use sylva_worldgen::{Great, Terrain, World, mushroom::FLOORS};

/// A world with a hero at the foot of the giant mushroom of seed 7, or of this seed.
fn at_a(seed: i32, quiet: bool) -> (App, Entity, Arc<Great>) {
    let terrain = Terrain { seed };
    let id = terrain.first_of(GreatKind::Mushroom.design().character).expect("great caps somewhere");
    let great = terrain.great(id).expect("and a mushroom there");
    let mut world = World::new(seed);
    world.follow(&[great.at.xz(), terrain.heart(id)]);
    let mut app = App::new();
    app.insert_resource(Place(world)).add_plugins((TimePlugin, SimPlugin)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    if quiet {
        app.insert_resource(Quiet);
    }
    let hero = hero(&mut app, 0, great.way[0], Weapon::Staff);
    app.update();
    (app, hero, great)
}

fn hero(app: &mut App, seat: u8, at: Vec3, weapon: Weapon) -> Entity {
    app.world_mut().spawn((Player(seat), Arms::new(weapon), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
}

fn body(app: &App, who: Entity) -> Body {
    *app.world().get::<Body>(who).unwrap()
}

fn put(app: &mut App, who: Entity, at: Vec3) {
    *app.world_mut().get_mut::<Body>(who).unwrap() = Body::new(at);
}

/// Walks to a point, jumping if it stands higher. True once there.
fn go(app: &mut App, hero: Entity, to: Vec3) -> bool {
    (0..600).any(|_| {
        let now = body(app, hero);
        let way: Vec2 = to.xz() - now.at.xz();
        wish(app, hero, |intent| {
            (intent.walk, intent.run) = (way.normalize_or_zero(), false);
            intent.jump = now.grounded && to.y > now.at.y + 0.55 && way.length() < 2.4;
            intent.jump_held = true;
        });
        app.update();
        way.length() < 0.3 && body(app, hero).grounded
    })
}

/// Walks onto a soft cap, then pushes one way until it stands again. Says where.
fn thrown(app: &mut App, hero: Entity, soft: Vec3, push: Vec2) -> Vec3 {
    let up = (0..600).any(|_| {
        let way: Vec2 = soft.xz() - body(app, hero).at.xz();
        wish(app, hero, |intent| (intent.walk, intent.run, intent.jump, intent.jump_held) = (way.normalize_or_zero(), false, false, false));
        app.update();
        body(app, hero).sprung
    });
    assert!(up, "never thrown at {soft}, stands at {}", body(app, hero).at);
    let mut top = body(app, hero).at.y;
    let mut rising = body(app, hero).velocity.y;
    for _ in 0..180 {
        wish(app, hero, |intent| intent.walk = push);
        app.update();
        let now = body(app, hero);
        top = top.max(now.at.y);
        // Down on the same cap again, it throws again at once.
        let again = now.velocity.y > rising + 5.0;
        rising = now.velocity.y;
        if now.grounded || again {
            wish(app, hero, |intent| intent.walk = Vec2::ZERO);
            // The throw is the same from any height.
            assert!((top - soft.y - crate::movement::SPRING_HIGH).abs() < 0.6 || push != Vec2::ZERO, "rose to {top} from {soft}");
            return now.at;
        }
    }
    panic!("never came down from {soft}, at {}", body(app, hero).at);
}

/// From each soft cap the next floor is reached with a plain push of the stick, by every weapon
/// and with bark boots, up to the light.
#[test]
fn a_hero_is_thrown_from_floor_to_floor_and_onto_the_top() {
    for seed in [7, 3] {
        for (weapon, boots) in [(Weapon::Staff, false), (Weapon::Daggers, false), (Weapon::Sword, false), (Weapon::Staff, true)] {
            let (mut app, hero, great) = at_a(seed, true);
            if boots {
                app.world_mut().get_mut::<Arms>(hero).unwrap().outfit.put(Piece::plain(Wear::BarkBoots));
            }
            app.world_mut().get_mut::<Arms>(hero).unwrap().gear = crate::arms::Gear::worn(weapon);
            put(&mut app, hero, great.way[0]);
            for point in &great.way[1..3] {
                assert!(go(&mut app, hero, *point), "seed {seed} {weapon:?}: stopped before {point}, at {}", body(&app, hero).at);
            }
            for (k, soft) in great.softs.iter().enumerate() {
                let push = (soft.to.xz() - soft.at.xz()).normalize();
                let at = thrown(&mut app, hero, soft.at, push);
                assert!((at.y - soft.to.y).abs() < 0.1, "seed {seed} {weapon:?} boots {boots}: from cap {k} came down at {at}, not on {}", soft.to.y);
            }
            assert!(go(&mut app, hero, great.keep), "seed {seed}: to the light, at {}", body(&app, hero).at);
        }
    }
}

/// Missing a throw costs the climb of one floor at most.
#[test]
fn a_missed_throw_costs_one_floor() {
    let (mut app, hero, great) = at_a(7, true);
    for (k, soft) in great.softs.iter().enumerate() {
        let way = (soft.to.xz() - soft.at.xz()).normalize();
        for push in [Vec2::ZERO, -way, way.perp(), -way.perp(), way * 0.35] {
            put(&mut app, hero, soft.at + Vec3::Y * 0.3);
            let mut body = app.world_mut().get_mut::<Body>(hero).unwrap();
            body.grounded = false;
            app.update();
            let at = thrown(&mut app, hero, soft.at, push);
            let least = great.at.y + FLOORS[k.saturating_sub(1)];
            assert!(at.y >= least - 0.1, "cap {k}, pushing {push}: down at {at}, under {least}");
        }
    }
}

#[test]
fn a_fall_from_high_throws_no_higher_and_four_share_a_cap() {
    let (mut app, first, great) = at_a(7, true);
    let soft = great.softs[0].at;
    let heroes: Vec<Entity> = [first].into_iter().chain((1..4).map(|seat| hero(&mut app, seat, soft, Weapon::Staff))).collect();
    for (i, who) in heroes.iter().enumerate() {
        put(&mut app, *who, soft + Vec3::new(0.2 * i as f32 - 0.3, 0.5 + i as f32, 0.0));
        app.world_mut().get_mut::<Body>(*who).unwrap().grounded = false;
    }
    let mut tops = [f32::MIN; 4];
    let mut throws = [0; 4];
    let mut was = [false; 4];
    for _ in 0..600 {
        app.update();
        for (i, who) in heroes.iter().enumerate() {
            let now = body(&app, *who);
            let rising = now.sprung && now.velocity.y > 0.0;
            throws[i] += (rising && !was[i]) as u32;
            was[i] = rising;
            if now.sprung {
                tops[i] = tops[i].max(now.at.y);
            }
        }
    }
    for i in 0..4 {
        assert!(throws[i] >= 3, "hero {i}: thrown {} times", throws[i]);
        assert!((tops[i] - soft.y - crate::movement::SPRING_HIGH).abs() < 0.2, "hero {i}: to {}", tops[i] - soft.y);
    }
}

#[test]
fn a_blow_never_starts_a_soft_cap() {
    let (mut app, hero, great) = at_a(7, true);
    let soft = great.softs[0].at;
    put(&mut app, hero, soft);
    app.world_mut().get_mut::<Fighter>(hero).unwrap().flinch = 1.0;
    app.world_mut().get_mut::<Body>(hero).unwrap().shove = Vec2::X;
    run(&mut app, 30);
    assert!(!body(&app, hero).sprung && body(&app, hero).at.y < soft.y + 0.1, "thrown by a blow: {}", body(&app, hero).at);
}

/// The hidden way: small caps round the outside, a shelf and a crack halfway up.
#[test]
fn the_hidden_way_is_jumped_to_the_crack() {
    for seed in [7, 3, 12] {
        for held in [true, false] {
            let (mut app, hero, great) = at_a(seed, true);
            put(&mut app, hero, great.hidden[0]);
            let inside = great.hidden.iter().position(|p| great.local(p.xz()).length() < 4.5).expect("a point inside");
            for (leg, point) in great.hidden[1..=inside].iter().enumerate() {
                let there = (0..600).any(|_| {
                    let now = body(&app, hero);
                    let way: Vec2 = point.xz() - now.at.xz();
                    wish(&mut app, hero, |intent| {
                        (intent.walk, intent.run) = (way.normalize_or_zero(), false);
                        intent.jump = now.grounded && point.y > now.at.y + 0.55 && way.length() < 2.4;
                        intent.jump_held = held;
                    });
                    app.update();
                    way.length() < 0.35 && body(&app, hero).grounded && body(&app, hero).at.y > point.y - 0.2
                });
                assert!(there, "seed {seed}, held {held}: stopped before leg {leg} {point} (local {}), at {} (local {})", great.local(point.xz()), body(&app, hero).at, great.local(body(&app, hero).at.xz()));
            }
            assert!((body(&app, hero).at.y - (great.at.y + FLOORS[2])).abs() < 0.1);
        }
    }
}

fn keeper(app: &mut App) -> Entity {
    app.world_mut().query_filtered::<Entity, With<Keeper>>().single(app.world()).expect("one keeper")
}

/// On the dome, close enough to the light to wake it.
fn near(great: &Great) -> Vec3 {
    great.keep + (great.softs[4].to - great.keep).with_y(0.0).normalize() * 4.0
}

fn asleep(app: &App, who: Entity) -> bool {
    app.world().get::<Dormant>(who).is_some()
}

#[test]
fn the_light_wakes_up_close_and_sleeps_again_once_all_have_gone() {
    let (mut app, hero, great) = at_a(7, false);
    // Under it, on the top floor: it stays a light.
    put(&mut app, hero, great.softs[4].at - Vec3::Y * 0.5);
    run(&mut app, 200);
    let it = keeper(&mut app);
    assert!(asleep(&app, it) && body(&app, it).at.distance(great.keep) < 0.1, "stirred from below");
    assert_eq!(app.world().get::<Elite>(it).unwrap().rule, Rule::Echoes);
    put(&mut app, hero, great.keep - Vec3::new(9.0, 0.0, 0.0));
    run(&mut app, 30);
    assert!(asleep(&app, it), "it wakes only up close");
    // Where the last throw lands one, it is still only a light.
    put(&mut app, hero, great.softs[4].to);
    run(&mut app, 30);
    assert!(asleep(&app, it), "it woke before one could look at it");
    let close = near(&great);
    put(&mut app, hero, close);
    run(&mut app, 5);
    assert!(!asleep(&app, it));
    put(&mut app, hero, great.way[0]);
    run(&mut app, 60 * 20);
    let it = keeper(&mut app);
    assert!(asleep(&app, it), "back to being a light");
    assert!(body(&app, it).at.distance(great.keep) < 0.5);
}

/// A minute of a hero who stays on the dome, far from it, and shoots at nothing: it is never
/// kept off. Then the same from below: it mends.
#[test]
fn a_fight_on_the_dome_never_sets_off_its_mending() {
    let (mut app, hero, great) = at_a(7, false);
    put(&mut app, hero, great.softs[4].to);
    run(&mut app, 30);
    let it = keeper(&mut app);
    let most = vitals(&app, it).health_most;
    app.world_mut().get_mut::<Vitals>(it).unwrap().health = most * 0.5;
    let far = great.keep + (great.softs[4].to - great.keep).with_y(0.0).normalize() * 12.0;
    for _ in 0..600 {
        put(&mut app, hero, far - Vec3::Y * 1.0);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
        app.world_mut().get_mut::<Body>(it).unwrap().at = great.keep;
        app.update();
    }
    assert!(vitals(&app, it).health < most * 0.55, "it mended: {}", vitals(&app, it).health);
    for _ in 0..900 {
        put(&mut app, hero, great.softs[4].at - Vec3::Y * 0.5);
        app.update();
    }
    assert!(vitals(&app, it).health > most * 0.9, "shot at from below, it mends: {}", vitals(&app, it).health);
}

#[test]
fn nobody_can_shoot_it_from_below() {
    for spot in 0..4 {
        let (mut app, hero, great) = at_a(7, false);
        put(&mut app, hero, great.softs[4].to);
        run(&mut app, 30);
        let it = keeper(&mut app);
        app.world_mut().entity_mut(it).remove::<Dormant>();
        let at = [great.softs[4].at - Vec3::Y * 0.5, great.softs[3].at - Vec3::Y * 0.5, great.way[0], great.hidden[0]][spot];
        put(&mut app, hero, at);
        let mut least = f32::MAX;
        for tick in 0..900 {
            assert!(app.world().get::<Vitals>(it).is_some(), "spot {spot}, tick {tick}: the keeper is gone");
            let to = (body(&app, it).at.xz() - at.xz()).normalize_or_zero();
            wish(&mut app, hero, |i: &mut Intent| (i.face, i.attack) = (Some(to), tick % 30 == 0));
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
            put(&mut app, hero, at);
            app.update();
            assert!(app.world().get::<Vitals>(it).is_some(), "spot {spot}, tick {tick}: gone, hero at {}", body(&app, hero).at);
            least = least.min(vitals(&app, it).health / vitals(&app, it).health_most);
        }
        assert!(least > 0.9, "from spot {spot}: down to {least}");
    }
}

#[test]
fn one_thrown_into_the_hole_rises_back() {
    let (mut app, hero, great) = at_a(7, false);
    put(&mut app, hero, near(&great));
    run(&mut app, 30);
    let it = keeper(&mut app);
    run(&mut app, 30);
    let health = vitals(&app, it).health_most * 0.4;
    app.world_mut().get_mut::<Vitals>(it).unwrap().health = health;
    put(&mut app, it, great.softs[4].at + Vec3::X * 1.5);
    run(&mut app, 60 * 3);
    assert_eq!(keeper(&mut app), it);
    assert!(body(&app, it).at.y > great.keep.y - 3.0, "still down at {}", body(&app, it).at);
    assert!(vitals(&app, it).health < health * 1.5);
}

/// Nobody is shoved through the stem, or onto the top of it, by whoever leans on them.
#[test]
fn nobody_is_pushed_into_the_wall() {
    let (mut app, one, great) = at_a(7, true);
    // Ever nearer the wall of a floor, with a friend standing half inside them on the inner side.
    let at = great.softs[2].at.xz();
    let out = (at - great.at.xz()).normalize();
    let high = great.at.y + FLOORS[2];
    let two = hero(&mut app, 1, great.way[0], Weapon::Sword);
    for step in 0..12 {
        let wall = great.at.xz() + out * (sylva_worldgen::mushroom::INNER - 0.9 + step as f32 * 0.05);
        put(&mut app, one, Vec3::new(wall.x, high, wall.y));
        let near = wall - out * 0.1;
        put(&mut app, two, Vec3::new(near.x, high, near.y));
        run(&mut app, 10);
        let now = body(&app, one).at;
        assert!((now.y - high).abs() < 0.1 && now.xz().distance(great.at.xz()) < sylva_worldgen::mushroom::INNER, "pushed to {now} from {high}");
    }
}
