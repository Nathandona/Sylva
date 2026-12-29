//! A caravan saved by a host and a guest: both see the chest of the cart come free, which is all
//! the porters are drawn from.

use super::*;
use crate::{check, link::Line};
use std::time::{Duration, Instant};
use sylva_sim::{
    arms::{Attack, Seeds},
    fight::Struck,
    finds::Seal,
    foe::Foe,
    loot::Chest,
    wild::Lair,
};
use sylva_worldgen::{Find, FindKind, RegionId, Site};

/// Plays both at the speed of the game until `done`, and says whether it came.
fn until(server: &mut App, guest: &mut App, seconds: f32, mut done: impl FnMut(&mut App, &mut App) -> bool) -> bool {
    let start = Instant::now();
    let step = Duration::from_nanos(16_666_667);
    for frame in 1.. {
        if done(server, guest) {
            return true;
        }
        if start.elapsed().as_secs_f32() > seconds {
            break;
        }
        server.update();
        guest.update();
        std::thread::sleep((start + step * frame).saturating_duration_since(Instant::now()));
    }
    false
}

/// The chest of the cart, and whether it is still shut in.
fn seal(app: &mut App, chest: Lair) -> Option<Option<Seal>> {
    let world = app.world_mut();
    world.query::<(&Lair, &Chest)>().iter(world).find(|(lair, _)| **lair == chest).map(|(_, chest)| chest.seal)
}

fn caravan(server: &App) -> (RegionId, Find) {
    let terrain = server.world().resource::<Place>().0.terrain;
    let mut near: Vec<RegionId> = (-5..=5).flat_map(|x| (-5..=5).map(move |y| RegionId::new(x, y))).filter(|id| terrain.detour(*id) == Some(FindKind::Caravan)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    near.into_iter().find_map(|id| Site::new(terrain, id).finds.into_iter().find(|find| find.kind == FindKind::Caravan).map(|find| (id, find))).expect("there is one")
}

#[test]
fn a_guest_sees_the_caravan_saved() {
    let _turn = crate::turn();
    let (mut server, port) = check::server();
    assert!(matches!(server.world().resource::<Line>(), Line::Open { .. }));
    let mut guest = check::visitor(port, Visitor { id: 2, ..default() });
    assert!(until(&mut server, &mut guest, 10.0, |_, guest| matches!(guest.world().resource::<Line>(), Line::Joined)));
    let (region, find) = caravan(&server);
    let chest = Lair { region, which: find.chest.unwrap() };
    let stand = find.at + Vec3::Y * 0.3;
    let keep = move |server: &mut App| {
        let world = server.world_mut();
        for (player, mut body, mut vitals) in world.query::<(&Player, &mut Body, &mut Vitals)>().iter_mut(world) {
            vitals.health = vitals.health_most;
            if body.at.distance(stand) > 12.0 {
                *body = Body::new(stand + Vec3::X * player.0 as f32);
            }
        }
    };
    // Those of the cart, and those a party of two brings on top of them.
    let guards = move |server: &mut App| -> Vec<Entity> {
        let world = server.world_mut();
        world.query_filtered::<(Entity, &Body), With<Foe>>().iter(world).filter(|(_, body)| body.at.distance(find.at) < 25.0).map(|(foe, _)| foe).collect()
    };
    assert!(until(&mut server, &mut guest, 20.0, |server, guest| {
        keep(server);
        !guards(server).is_empty() && seal(guest, chest) == Some(Some(Seal::Guards))
    }), "the guest never saw the chest of the cart");
    let by = {
        let world = server.world_mut();
        world.query_filtered::<Entity, With<Player>>().iter(world).next().unwrap()
    };
    let at = stand;
    // Until none stands: a fight grows with the party, and more come as it goes.
    for _ in 0..30 {
        let standing: Vec<Entity> = guards(&mut server).into_iter().filter(|foe| server.world().get::<Vitals>(*foe).is_some_and(|vitals| !vitals.is_down())).collect();
        for foe in standing {
            server.world_mut().get_mut::<Vitals>(foe).unwrap().health = 0.0;
            server.world_mut().write_message(Struck { by, victim: foe, at, towards: Vec2::X, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
        }
        until(&mut server, &mut guest, 0.2, |server, _| {
            keep(server);
            false
        });
    }
    assert!(until(&mut server, &mut guest, 10.0, |server, guest| {
        keep(server);
        seal(server, chest) == Some(None) && seal(guest, chest) == Some(None)
    }), "host {:?}, guest {:?}", seal(&mut server, chest), seal(&mut guest, chest));
}
