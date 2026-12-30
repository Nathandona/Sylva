//! A cursed shrine with a guest at the far end of a poor link: the guest lights the first bowl,
//! sees those who climb out, opens the chest once they are beaten and takes what it owes them.

use crate::{
    Me, Visitor, check,
    line_tests::{Bad, joined, port, through, until},
};
use bevy::prelude::*;
use std::time::Duration;
use sylva_sim::{
    Body, Intent, Place, Player,
    arms::{Attack, Seeds},
    fight::{Struck, Vitals},
    foe::Foe,
    loot::Fallen,
    shrine::{Shrine, Stage},
};
use sylva_worldgen::{Find, FindKind, RegionId, Site, shrine::{BOWLS, CHEST}};

fn closest(server: &App) -> (RegionId, Find) {
    let terrain = server.world().resource::<Place>().0.terrain;
    let mut near: Vec<RegionId> = (-5..=5).flat_map(|x| (-5..=5).map(move |y| RegionId::new(x, y))).filter(|id| terrain.shrine(*id)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    near.into_iter().find_map(|id| Site::new(terrain, id).finds.into_iter().find(|find| find.kind == FindKind::Shrine).map(|find| (id, find))).expect("there is one")
}

fn shrine(app: &mut App, region: RegionId) -> Option<Shrine> {
    let world = app.world_mut();
    world.query::<&Shrine>().iter(world).find(|shrine| shrine.region == region).cloned()
}

/// Puts the guest's hero somewhere, on the host, and keeps both whole.
fn stand(server: &mut App, at: Option<Vec3>) {
    let world = server.world_mut();
    for (player, mut body, mut vitals) in world.query::<(&Player, &mut Body, &mut Vitals)>().iter_mut(world) {
        vitals.health = vitals.health_most;
        if let Some(at) = at.filter(|_| player.0 == 1) {
            *body = Body::new(at);
        }
    }
}

/// Holds the key on the guest, as their hand would.
fn reach(guest: &mut App, down: bool) {
    let me = guest.world().resource::<Me>().0;
    let world = guest.world_mut();
    for (player, mut intent) in world.query::<(&Player, &mut Intent)>().iter_mut(world) {
        if *player == me {
            intent.reach_out |= down;
        }
    }
}

#[test]
fn a_guest_on_a_slow_link_lights_a_bowl_and_takes_their_reward() {
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    let slow = through(port(&server), Bad { delay: Duration::from_millis(75), jitter: Duration::from_millis(30), lost: 0.05, cut: Default::default() });
    let mut guest = check::visitor(slow, Visitor { id: 2, ..default() });
    assert!(until(&mut server, &mut [&mut guest], 15.0, |_, guests| joined(guests[0])));
    let (region, find) = closest(&server);
    // The host's hero stays well away: all of it is the guest's.
    stand(&mut server, Some(find.at));
    let spot = |shrine: &Shrine, local: Vec2| {
        let p = shrine.spot(local);
        Vec3::new(p.x, find.at.y + 0.3, p.y)
    };
    assert!(until(&mut server, &mut [&mut guest], 20.0, |server, guests| shrine(server, region).is_some() && shrine(guests[0], region).is_some()));
    let bowl = spot(&shrine(&mut server, region).unwrap(), BOWLS[0]);
    let mut pressed = 0;
    assert!(until(&mut server, &mut [&mut guest], 20.0, |server, guests| {
        stand(server, Some(bowl));
        pressed += 1;
        reach(guests[0], pressed % 40 > 20);
        shrine(guests[0], region).is_some_and(|shrine| shrine.stage == Stage::Fighting && shrine.lit == 1)
    }), "the guest never lit the bowl");
    reach(&mut guest, false);
    let by = {
        let world = server.world_mut();
        world.query::<(Entity, &Player)>().iter(world).find(|(_, player)| player.0 == 1).unwrap().0
    };
    assert!(until(&mut server, &mut [&mut guest], 30.0, |server, guests| {
        stand(server, Some(bowl));
        let world = server.world_mut();
        let standing: Vec<(Entity, Vec3)> = world.query_filtered::<(Entity, &Body, &Vitals), With<Foe>>().iter(world).filter(|(_, body, vitals)| !vitals.is_down() && body.at.distance(find.at) < 20.0).map(|(foe, body, _)| (foe, body.at)).collect();
        for (foe, at) in standing {
            world.get_mut::<Vitals>(foe).unwrap().health = 0.0;
            world.write_message(Struck { by, victim: foe, at, towards: Vec2::X, attack: Attack::Bolt, seeds: Seeds::default(), deadly: true, behind: false });
        }
        shrine(guests[0], region).is_some_and(|shrine| shrine.stage == Stage::Calm)
    }), "the round was never won: {:?}", shrine(&mut server, region));
    let chest = spot(&shrine(&mut server, region).unwrap(), CHEST);
    let owed = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&Fallen>().iter(world).filter(|fallen| fallen.owner == Some(Player(1))).map(|fallen| fallen.at).next()
    };
    assert!(until(&mut server, &mut [&mut guest], 20.0, |server, guests| {
        stand(server, Some(chest));
        pressed += 1;
        let wants = owed(guests[0]).is_none();
        reach(guests[0], pressed % 40 > 20 && wants);
        owed(guests[0]).is_some() && shrine(guests[0], region).is_some_and(|shrine| shrine.stage == Stage::Spent)
    }), "the chest never opened for the guest");
    // And they take it.
    let at = owed(&mut server).unwrap();
    assert!(until(&mut server, &mut [&mut guest], 20.0, |server, guests| {
        stand(server, Some(at));
        pressed += 1;
        reach(guests[0], pressed % 40 > 20);
        owed(server).is_none() && owed(guests[0]).is_none()
    }), "what was owed was never taken");
}
