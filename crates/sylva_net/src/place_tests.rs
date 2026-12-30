//! The abandoned mine visited by a guest, on a link as far and as bad as a friend's: they light a
//! lamp, see a sleeper wake, and both windows agree on the lamps, the sleepers and the keeper.

use super::*;
use crate::{check, line_tests::{Bad, joined, port, through, until}};
use std::{sync::{Arc, atomic::AtomicBool}, time::Duration};
use sylva_sim::{
    foe::Foe,
    places::{Dormant, Keeper, mine::Lamps},
    wild::Lair,
};
use sylva_worldgen::Character;

/// The sleepers as a window sees them: which lizard, and whether it is still under.
fn lizards(app: &mut App) -> Vec<(usize, bool, Vec3)> {
    let world = app.world_mut();
    let mut found: Vec<(usize, bool, Vec3)> = world.query::<(&Lair, &Foe, &Body, Has<Dormant>)>().iter(world).filter(|(_, foe, ..)| foe.0 == sylva_worldgen::Dweller::Lizard).map(|(lair, _, body, under)| (lair.which, under, body.at)).collect();
    found.sort_by_key(|(which, ..)| *which);
    found
}

fn lamps(app: &mut App) -> Option<u32> {
    let world = app.world_mut();
    world.query::<&Lamps>().iter(world).next().map(|lamps| lamps.lit)
}

fn keeper(app: &mut App) -> Option<(Vec3, f32)> {
    let world = app.world_mut();
    world.query_filtered::<(&Body, &Vitals), With<Keeper>>().iter(world).next().map(|(body, vitals)| (body.at, vitals.health_most))
}

#[test]
fn a_guest_lights_a_lamp_of_the_mine_and_sees_what_the_host_sees() {
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    let far = through(port(&server), Bad { delay: Duration::from_millis(75), jitter: Duration::from_millis(10), lost: 0.05, cut: Arc::new(AtomicBool::new(false)) });
    let mut client = check::visitor(far, default());
    assert!(until(&mut server, &mut [&mut client], 10.0, |_, guests| joined(guests[0])));
    let me = client.world().resource::<Me>().0;
    let terrain = server.world().resource::<Place>().0.terrain;
    let region = terrain.first_of(Character::DeepGorge).expect("there are gorges");
    let great = terrain.great(region).expect("and a mine there");

    // Every hero is kept whole, and the guest stands where they are put.
    let keep = |server: &mut App| {
        let world = server.world_mut();
        for mut vitals in world.query_filtered::<&mut Vitals, With<Player>>().iter_mut(world) {
            vitals.health = vitals.health_most;
        }
    };
    let put = |server: &mut App, at: Vec3| {
        let world = server.world_mut();
        for (player, mut body) in world.query::<(&Player, &mut Body)>().iter_mut(world) {
            if *player == me {
                *body = Body::new(at);
            }
        }
    };
    // Beside the lamp of the mouth, on the far side of it from the lizard that sleeps there.
    let lamp = great.lamps[0];
    let way_in = great.way[1];
    let stand = Vec3::new(lamp.x, way_in.y, lamp.z) + (way_in - great.way[2]).with_y(0.0).normalize() * 1.5;
    client.world_mut().resource_mut::<Place>().0.follow(&[great.at.xz()]);
    put(&mut server, stand);
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, guests| {
        keep(server);
        lamps(guests[0]) == Some(0) && lizards(guests[0]).len() >= 3
    }), "the guest is not told of the mine: {:?} {:?}", lamps(&mut client), lizards(&mut client));

    // They light it by the key that opens things.
    let guest = client.world_mut().query::<(Entity, &Player)>().iter(client.world()).find(|(_, player)| **player == me).expect("the guest").0;
    let mut frames = 0;
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, guests| {
        keep(server);
        frames += 1;
        guests[0].world_mut().get_mut::<Intent>(guest).unwrap().reach_out = frames % 30 == 0;
        lamps(server) == Some(1) && lamps(guests[0]) == Some(1)
    }), "the lamp did not light: host {:?}, guest {:?}", lamps(&mut server), lamps(&mut client));

    // Another lizard, far from that light, comes out for them.
    let (which, _, at) = *lizards(&mut server).iter().filter(|(_, under, _)| *under).max_by(|a, b| a.2.distance(lamp).total_cmp(&b.2.distance(lamp))).expect("one still sleeps");
    put(&mut server, at + Vec3::X * 1.0);
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, guests| {
        keep(server);
        lizards(guests[0]).iter().any(|(other, under, _)| *other == which && !under)
    }), "the guest did not see it wake");

    // In the great hall, with the keeper.
    put(&mut server, great.keep - (great.keep - great.way[great.way.len() - 1]).with_y(0.0).normalize_or_zero() * 2.0);
    let agree = |server: &mut App, client: &mut App| {
        let same_sleepers = lizards(server).iter().map(|(which, under, _)| (*which, *under)).eq(lizards(client).iter().map(|(which, under, _)| (*which, *under)));
        let same_keeper = keeper(server).zip(keeper(client)).is_some_and(|(a, b)| a.0.distance(b.0) < 1.5 && (a.1 - b.1).abs() < 1.0);
        same_sleepers && same_keeper && lamps(server) == lamps(client)
    };
    let mut agreed = 0;
    let came = until(&mut server, &mut [&mut client], 15.0, |server, guests| {
        keep(server);
        agreed = if agree(server, guests[0]) { agreed + 1 } else { 0 };
        agreed > 30
    });
    assert!(came, "they do not agree: lamps {:?} {:?}, keeper {:?} {:?}, lizards {:?} {:?}", lamps(&mut server), lamps(&mut client), keeper(&mut server), keeper(&mut client), lizards(&mut server), lizards(&mut client));
}
