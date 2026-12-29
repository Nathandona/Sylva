//! The caravan and the tower, played: a fight that sets two porters free, and a climb to the top.

use crate::{
    Body, Intent, Place, Player, SimPlugin,
    arms::{Arms, Attack, Seeds, Weapon},
    fight::{Fighter, Side, Struck, Vitals},
    finds::{Seal, Solved},
    foe::{Brain, Foe},
    loot::Chest,
    wild::{Lair, Quiet},
};
use bevy_app::App;
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::{Find, FindKind, RegionId, World, detours::turned, tower};

/// The closest region around the start that got one, with the world already there.
fn closest(world: &mut World, kind: FindKind) -> (RegionId, Find) {
    let mut near: Vec<RegionId> = (-5..=5).flat_map(|x| (-5..=5).map(move |y| RegionId::new(x, y))).filter(|id| world.terrain.detour(*id) == Some(kind)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    for id in near {
        let heart = world.terrain.heart(id);
        world.follow(&[heart]);
        if let Some(find) = world.site(id).and_then(|site| site.finds.iter().find(|find| find.kind == kind)) {
            return (id, find.clone());
        }
    }
    panic!("no {kind:?} anywhere");
}

fn game(world: World) -> App {
    let mut app = App::new();
    app.insert_resource(Place(world))
        .add_plugins((TimePlugin, SimPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    app
}

fn hero(app: &mut App, player: u8, at: Vec3) -> Entity {
    app.world_mut().spawn((Player(player), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
}

fn chest(app: &mut App, lair: Lair) -> (Option<Seal>, bool, Vec3, f32) {
    let world = app.world_mut();
    world.query::<(&Lair, &Chest)>().iter(world).find(|(own, _)| **own == lair).map(|(_, chest)| (chest.seal, chest.open, chest.at, chest.yaw)).unwrap()
}

fn open(app: &mut App, hero: Entity, lair: Lair) {
    let (_, _, at, yaw) = chest(app, lair);
    let beside = at - Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 1.2;
    *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(beside);
    app.world_mut().get_mut::<Intent>(hero).unwrap().reach_out = true;
    (0..3).for_each(|_| app.update());
}

#[test]
fn a_caravan_is_saved_by_beating_those_around_it() {
    let mut world = World::new(7);
    let (region, caravan) = closest(&mut world, FindKind::Caravan);
    let lair = Lair { region, which: caravan.chest.unwrap() };
    let stand = caravan.at + Vec3::Y * 0.3;
    let mut app = game(world);
    let hero = hero(&mut app, 0, stand);
    (0..30).for_each(|_| app.update());
    let world = app.world_mut();
    let guards: Vec<Entity> = world.query_filtered::<(Entity, &Lair), With<Foe>>().iter(world).filter(|(_, own)| own.region == region && caravan.lairs.contains(&own.which)).map(|(foe, _)| foe).collect();
    assert_eq!(guards.len(), caravan.lairs.len());
    for foe in guards {
        assert_eq!(chest(&mut app, lair).0, Some(Seal::Guards));
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 0.0;
        app.world_mut().write_message(Struck { by: hero, victim: foe, at: caravan.at, towards: Vec2::X, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
        *app.world_mut().get_mut::<Vitals>(hero).unwrap() = Vitals::hero(stand);
        (0..2).for_each(|_| app.update());
    }
    assert_eq!(chest(&mut app, lair).0, None);
    let told: Vec<FindKind> = app.world().resource::<bevy_ecs::message::Messages<Solved>>().iter_current_update_messages().map(|solved| solved.kind).collect();
    assert!(told.is_empty() || told == [FindKind::Caravan]);
    open(&mut app, hero, lair);
    assert!(chest(&mut app, lair).1);
}

/// Those around a cart see it, not the road, until somebody comes.
#[test]
fn guards_are_busy_with_the_cart() {
    let mut world = World::new(7);
    let (region, caravan) = closest(&mut world, FindKind::Caravan);
    let mut app = game(world);
    hero(&mut app, 0, caravan.at + Vec3::new(40.0, 0.0, 0.0));
    (0..30).for_each(|_| app.update());
    let world = app.world_mut();
    let guards: Vec<(Vec3, f32)> = world.query::<(&Lair, &Body, &Brain)>().iter(world).filter(|(own, ..)| own.region == region && caravan.lairs.contains(&own.which)).map(|(_, body, _)| (body.at, body.yaw)).collect();
    assert_eq!(guards.len(), caravan.lairs.len());
    // Those that have not set off on a stroll look at the cart.
    let towards = |at: Vec3, yaw: f32| Vec2::new(-yaw.sin(), -yaw.cos()).dot((caravan.at - at).xz().normalize());
    assert!(guards.iter().filter(|(at, yaw)| towards(*at, *yaw) > 0.8).count() >= 2, "{guards:?}");
}

/// Walks to each point of the way in turn, jumping over what is missing, and says where it stopped.
fn climb(app: &mut App, hero: Entity, tower: tower::Tower) {
    for (step, (x, z, height, jumps)) in tower::WAY.into_iter().enumerate().skip(1) {
        let goal = tower.out(x, height, z);
        let mut there = false;
        for _ in 0..60 * 8 {
            let body = app.world().get::<Body>(hero).unwrap().clone();
            let way = (goal.xz() - body.at.xz()).normalize_or_zero();
            let ahead = body.at.xz() + way * 0.45;
            let hole = app.world().resource::<Place>().0.floor(ahead.x, ahead.y, body.at.y) < body.at.y - 0.4;
            let mut intent = app.world_mut().get_mut::<Intent>(hero).unwrap();
            intent.walk = way;
            intent.run = jumps;
            intent.jump = jumps && hole && body.grounded;
            intent.jump_held = jumps;
            app.update();
            let body = app.world().get::<Body>(hero).unwrap();
            if body.at.xz().distance(goal.xz()) < 0.4 && body.grounded && (body.at.y - goal.y).abs() < 0.3 {
                there = true;
                break;
            }
        }
        let at = app.world().get::<Body>(hero).unwrap().at;
        assert!(there, "stopped before step {step}, at {:?} {} m up", tower.own(at.xz()), at.y - tower.at.y);
    }
}

#[test]
fn a_tower_is_climbed_and_holds_four_at_its_top() {
    let mut world = World::new(7);
    let (region, find) = closest(&mut world, FindKind::Tower);
    let tower = world.site(region).unwrap().tower.unwrap();
    let start = {
        let (x, z, ..) = tower::WAY[0];
        let p = tower.out(x, 0.0, z);
        Vec3::new(p.x, world.terrain.surface(p.x, p.z), p.z)
    };
    let lair = Lair { region, which: find.chest.unwrap() };
    let mut app = game(world);
    app.insert_resource(Quiet);
    let first = hero(&mut app, 0, start);
    (0..10).for_each(|_| app.update());
    climb(&mut app, first, tower);
    assert_eq!(chest(&mut app, lair).0, None, "nothing keeps it shut");
    open(&mut app, first, lair);
    assert!(chest(&mut app, lair).1);
    let others: Vec<(Entity, Vec3)> = [(-1.5, -1.5), (-1.5, 1.0), (2.25, -1.5)].into_iter().enumerate().map(|(i, (x, z))| {
        let at = tower.out(x, tower::TOP, z);
        (hero(&mut app, i as u8 + 1, at), at)
    }).collect();
    (0..60).for_each(|_| app.update());
    for (other, at) in others {
        let body = app.world().get::<Body>(other).unwrap();
        assert!(body.grounded && (body.at.y - at.y).abs() < 0.01 && body.at.xz().distance(at.xz()) < 0.5, "{body:?}");
    }
}

/// Hands get a way up a wall, but the gallery juts out over them: the top is reached by the stairs.
#[test]
fn the_walls_cannot_be_climbed_to_the_top() {
    let mut world = World::new(7);
    let (region, _) = closest(&mut world, FindKind::Tower);
    let tower = world.site(region).unwrap().tower.unwrap();
    let mut app = game(world);
    app.insert_resource(Quiet);
    // The back and the left of its foot, and the right from the first stair.
    for (x, z, feet, into) in [(-2.0, -4.5, 0.0, Vec2::Y), (2.0, -4.5, 0.0, Vec2::Y), (-4.5, 0.0, 0.0, Vec2::X), (4.25, 0.75, 5.5, Vec2::NEG_X)] {
        let p = tower.out(x, feet, z);
        let world = &app.world().resource::<Place>().0;
        let at = p.with_y(world.floor(p.x, p.z, p.y + 0.1).max(p.y));
        let way = turned(tower.yaw, into);
        let who = hero(&mut app, 0, at);
        let mut most = 0.0f32;
        for _ in 0..60 * 12 {
            let mut intent = app.world_mut().get_mut::<Intent>(who).unwrap();
            (intent.walk, intent.look) = (way, Some(way));
            app.update();
            most = most.max(app.world().get::<Body>(who).unwrap().at.y - tower.at.y);
        }
        assert!(most < 9.5, "from {x} {z}: {most} m");
        app.world_mut().despawn(who);
    }
}
