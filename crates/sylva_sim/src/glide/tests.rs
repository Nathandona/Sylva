use super::*;
use crate::{
    Body, Intent, Place,
    fight::Side,
    testing::{arena, run, vitals},
};
use bevy_app::App;
use bevy_ecs::prelude::*;
use sylva_worldgen::{RegionId, terrain::CLOUD_LEVEL};

fn body(app: &App, who: Entity) -> Body {
    *app.world().get::<Body>(who).unwrap()
}

fn set(app: &mut App, who: Entity, intent: Intent) {
    *app.world_mut().get_mut::<Intent>(who).unwrap() = intent;
}

/// Puts the hero somewhere high, over the first glade, and opens the glider.
fn aloft(app: &mut App, hero: Entity, spawn: Vec3, high: f32) {
    let mut b = body(app, hero);
    (b.at, b.before, b.grounded, b.footing, b.yaw) = (spawn + Vec3::Y * high, spawn + Vec3::Y * high, false, 0.0, 0.0);
    *app.world_mut().get_mut::<Body>(hero).unwrap() = b;
    set(app, hero, keyed(0.0, true));
    run(app, 1);
    assert!(body(app, hero).gliding);
    set(app, hero, keyed(0.0, false));
}

/// Keys ahead (1) or back (-1), looking towards -z.
fn keyed(ahead: f32, jump: bool) -> Intent {
    Intent { walk: Vec2::NEG_Y * ahead, jump, look: Some(Vec2::NEG_Y), ..Default::default() }
}

fn speed(app: &App, who: Entity) -> f32 {
    body(app, who).velocity.xz().length()
}

#[test]
fn level_flight_covers_the_promised_ratio() {
    let (mut app, hero, spawn) = arena();
    aloft(&mut app, hero, spawn, 400.0);
    run(&mut app, 60 * 6);
    let from = body(&app, hero).at;
    run(&mut app, 60 * 5);
    let to = body(&app, hero).at;
    let (far, lost) = (from.xz().distance(to.xz()), from.y - to.y);
    assert!((far - 55.0).abs() < 4.0, "{far} m in five seconds");
    assert!((lost - 10.0).abs() < 1.0, "sank {lost} m");
}

#[test]
fn a_dive_and_a_pull_give_back_most_height_but_never_all() {
    let (mut app, hero, spawn) = arena();
    aloft(&mut app, hero, spawn, 400.0);
    run(&mut app, 60 * 6);
    let start = body(&app, hero).at.y;
    set(&mut app, hero, keyed(1.0, false));
    run(&mut app, 60 * 2);
    let (low, fast) = (body(&app, hero).at.y, speed(&app, hero));
    assert!(fast > 17.0, "only {fast} m/s in a dive");
    let mut top = low;
    set(&mut app, hero, keyed(-1.0, false));
    for _ in 0..60 * 4 {
        app.update();
        top = top.max(body(&app, hero).at.y);
    }
    let share = (top - low) / (start - low);
    assert!(top < start, "gained height: {top} from {start}");
    assert!((0.55..0.95).contains(&share), "gave back {share} of {} m", start - low);
}

#[test]
fn a_stall_never_drops() {
    let (mut app, hero, spawn) = arena();
    aloft(&mut app, hero, spawn, 400.0);
    set(&mut app, hero, keyed(-1.0, false));
    run(&mut app, 60 * 3);
    let from = body(&app, hero).at.y;
    let mut worst = 0.0f32;
    for _ in 0..60 * 5 {
        app.update();
        worst = worst.min(body(&app, hero).velocity.y);
    }
    let sank = (from - body(&app, hero).at.y) / 5.0;
    assert!(speed(&app, hero) < STALL, "still {} m/s", speed(&app, hero));
    assert!(worst > -4.0 && (2.5..3.7).contains(&sank), "{sank} m/s, at worst {worst}");
}

#[test]
fn keys_bank_and_two_glide_at_once() {
    let (mut app, hero, spawn) = arena();
    let other = app.world_mut().spawn((crate::Player(1), crate::arms::Arms::new(crate::arms::Weapon::Staff), Body::new(spawn), Fighter::new(Side::Heroes), Vitals::hero(spawn))).id();
    aloft(&mut app, hero, spawn, 300.0);
    aloft(&mut app, other, spawn, 200.0);
    set(&mut app, hero, Intent { walk: Vec2::X, look: Some(Vec2::NEG_Y), ..Default::default() });
    run(&mut app, 60);
    let turned = body(&app, hero).yaw;
    assert!((-2.2..-1.1).contains(&turned), "turned {turned}");
    assert_eq!(body(&app, other).yaw, 0.0);
    assert!(body(&app, hero).gliding && body(&app, other).gliding);
}

#[test]
fn it_does_not_open_on_the_ground_and_closes_on_a_press() {
    let (mut app, hero, spawn) = arena();
    set(&mut app, hero, keyed(0.0, true));
    run(&mut app, 2);
    assert!(!body(&app, hero).gliding && !body(&app, hero).grounded, "that was only a jump");
    run(&mut app, 60);
    aloft(&mut app, hero, spawn, 100.0);
    set(&mut app, hero, keyed(0.0, true));
    run(&mut app, 1);
    assert!(!body(&app, hero).gliding, "a second press folds it");
    set(&mut app, hero, keyed(0.0, true));
    run(&mut app, 1);
    set(&mut app, hero, Intent { attack: true, ..Default::default() });
    run(&mut app, 2);
    assert!(!body(&app, hero).gliding, "an attack folds it");
}

#[test]
fn landing_fast_runs_out_of_speed() {
    let (mut app, hero, spawn) = arena();
    aloft(&mut app, hero, spawn, 6.0);
    set(&mut app, hero, keyed(1.0, false));
    while !body(&app, hero).grounded {
        app.update();
    }
    let at = speed(&app, hero);
    set(&mut app, hero, keyed(0.0, false));
    run(&mut app, 6);
    assert!(speed(&app, hero) > at * 0.6, "stopped dead: {} of {at}", speed(&app, hero));
    run(&mut app, 120);
    assert!(speed(&app, hero) < 1.0);
}

/// The hero on the brink by the heart-tree of the clouds.
fn clouds() -> (App, Entity, Vec3) {
    let (mut app, hero, _) = arena();
    let land = app.world().resource::<Place>().0.terrain;
    let heart = land.heart(RegionId::new(0, -1));
    app.world_mut().resource_mut::<Place>().0.follow(&[heart]);
    let draft = land.drafts(RegionId::new(0, -1))[0];
    let mut b = body(&app, hero);
    let at = draft.at + Vec3::Y * 12.0;
    (b.at, b.before, b.firm) = (at, at, at);
    *app.world_mut().get_mut::<Body>(hero).unwrap() = b;
    (app, hero, at)
}

#[test]
fn a_draft_lifts_and_lets_go_at_the_top() {
    let (mut app, hero, at) = clouds();
    let draft = app.world().resource::<Place>().0.terrain.drafts(RegionId::new(0, -1))[0];
    aloft(&mut app, hero, at, 0.0);
    let start = body(&app, hero).at.y;
    let mut top = start;
    for _ in 0..60 * 20 {
        // Turns round and round inside.
        let way = (draft.at.xz() - body(&app, hero).at.xz()).normalize_or(Vec2::X);
        set(&mut app, hero, Intent { look: Some(way), ..Default::default() });
        app.update();
        top = top.max(body(&app, hero).at.y);
    }
    assert!(top > start + 30.0, "only {} m up", top - start);
    assert!(top < draft.top + 2.0, "went on past the top: {}", top - draft.top);
}

#[test]
fn a_glider_under_the_clouds_is_fallen() {
    let (mut app, hero, _) = clouds();
    // Out over the void, past an edge.
    let (edge, way) = crate::wild::edge(&app.world().resource::<Place>().0);
    let out = Vec3::new(edge.x + way.x * 8.0, CLOUD_LEVEL, edge.z + way.y * 8.0);
    app.world_mut().get_mut::<Body>(hero).unwrap().firm = edge;
    aloft(&mut app, hero, out, 0.3);
    run(&mut app, 90);
    assert!(!body(&app, hero).gliding && body(&app, hero).at.y > CLOUD_LEVEL);
}

fn under_a_cliff() -> (App, Entity, Vec3, Vec2) {
    let (mut app, hero, _) = arena();
    let (at, way) = {
        let world = &mut app.world_mut().resource_mut::<Place>().0;
        let (at, way) = cliff(world);
        world.follow(&[at.xz()]);
        (at, way)
    };
    let mut b = body(&app, hero);
    (b.at, b.before, b.firm, b.yaw) = (at, at, at, heading(way));
    *app.world_mut().get_mut::<Body>(hero).unwrap() = b;
    (app, hero, at, way)
}

fn into(way: Vec2) -> Intent {
    Intent { walk: way, look: Some(way), ..Default::default() }
}

#[test]
fn climbs_a_cliff_and_gets_over() {
    let (mut app, hero, at, way) = under_a_cliff();
    set(&mut app, hero, into(way));
    let (mut held, mut least) = (false, 100.0f32);
    for _ in 0..60 * 8 {
        app.update();
        held |= body(&app, hero).climbing.is_some();
        least = least.min(vitals(&app, hero).stamina);
        // Up there, before walking on to wherever the land goes.
        if held && body(&app, hero).climbing.is_none() && body(&app, hero).grounded {
            break;
        }
    }
    let b = body(&app, hero);
    assert!(held, "never took hold");
    assert!(b.grounded && b.at.y > at.y + 3.0 && b.climbing.is_none(), "{} from {at}, {:?}", b.at, b.climbing);
    assert!(least < 100.0 - 10.0, "climbing cost {}", 100.0 - least);
}

#[test]
fn out_of_stamina_one_falls() {
    let (mut app, hero, at, way) = under_a_cliff();
    app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 14.0;
    set(&mut app, hero, into(way));
    run(&mut app, 45);
    assert!(body(&app, hero).climbing.is_some());
    set(&mut app, hero, Intent { look: Some(way), ..Default::default() });
    run(&mut app, 120);
    let b = body(&app, hero);
    let top = app.world().resource::<Place>().0.terrain.surface(at.x + way.x * 1.2, at.z + way.y * 1.2);
    assert!(b.climbing.is_none() && b.grounded && b.at.y < top - 0.3, "{} from {at}, top at {top}", b.at);
}

#[test]
fn a_leap_from_the_wall_opens_into_a_glide() {
    let (mut app, hero, _, way) = under_a_cliff();
    set(&mut app, hero, into(way));
    run(&mut app, 60);
    assert!(body(&app, hero).climbing.is_some());
    set(&mut app, hero, Intent { jump: true, jump_held: true, ..Default::default() });
    run(&mut app, 8);
    assert!(body(&app, hero).climbing.is_none() && body(&app, hero).velocity.xz().dot(way) < 0.0);
    set(&mut app, hero, Intent { jump: true, ..Default::default() });
    run(&mut app, 1);
    assert!(body(&app, hero).gliding);
}

#[test]
fn a_stride_comes_and_goes() {
    let (mut app, hero, _) = arena();
    let go = Intent { walk: Vec2::X, run: true, ..Default::default() };
    set(&mut app, hero, go);
    run(&mut app, 60 * 2);
    assert_eq!(stride_pace(&body(&app, hero)), 1.0, "too soon");
    run(&mut app, 60 * 3);
    assert!((stride_pace(&body(&app, hero)) - STRIDE).abs() < 0.01);
    assert!(speed(&app, hero) > 7.4 * 1.3);
    set(&mut app, hero, Intent { roll: true, ..go });
    run(&mut app, 2);
    assert!(body(&app, hero).roll > 0.0);
    set(&mut app, hero, go);
    run(&mut app, 60);
    assert!(stride_pace(&body(&app, hero)) > 1.3, "a roll keeps it");
    set(&mut app, hero, Intent { attack: true, ..go });
    run(&mut app, 30);
    set(&mut app, hero, go);
    assert_eq!(stride_pace(&body(&app, hero)), 1.0, "an attack loses it");
}

/// Rock overhead stops whoever rises. It used to be taken for ground, and to put them on top.
#[test]
fn rising_under_an_island_never_ends_on_top_of_it() {
    let (mut app, hero, _) = clouds();
    let isle = app.world().resource::<Place>().0.terrain.isles(RegionId::new(0, -1))[0];
    let (bottom, _) = isle.column(isle.at.x, isle.at.y).expect("its middle is rock");
    for glides in [true, false] {
        let at = Vec3::new(isle.at.x, bottom - 4.0, isle.at.y);
        let mut b = Body::new(at);
        (b.grounded, b.gliding, b.velocity) = (false, glides, Vec3::Y * 30.0);
        *app.world_mut().get_mut::<Body>(hero).unwrap() = b;
        let mut top = f32::MIN;
        for _ in 0..60 {
            app.update();
            top = top.max(body(&app, hero).at.y);
        }
        assert!(top > at.y + 0.5, "never rose");
        assert!(top < isle.top - 2.0, "went through the rock, to {top} under a top of {}", isle.top);
    }
}
