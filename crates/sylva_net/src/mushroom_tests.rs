//! The soft caps of the giant mushroom, ridden by a guest on a link as far and as bad as a
//! friend's: their own prediction throws them, and they climb to the top without a jump.

use super::*;
use crate::{check, line_tests::{Bad, joined, port, through, until}};
use std::{sync::Arc, sync::atomic::AtomicBool, time::Duration};
use sylva_worldgen::GreatKind;

#[test]
fn a_guest_is_thrown_up_a_giant_mushroom_without_a_jump() {
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    // 150 ms there and back, and one packet in twenty lost.
    let far = through(port(&server), Bad { delay: Duration::from_millis(75), jitter: Duration::from_millis(10), lost: 0.05, cut: Arc::new(AtomicBool::new(false)) });
    let mut client = check::visitor(far, default());
    assert!(until(&mut server, &mut [&mut client], 10.0, |_, guests| joined(guests[0])));
    let me = client.world().resource::<Me>().0;
    let guest = server.world_mut().query::<(Entity, &Player)>().iter(server.world()).find(|(_, player)| **player == me).expect("the guest").0;
    let terrain = server.world().resource::<Place>().0.terrain;
    let id = terrain.first_of(GreatKind::Mushroom.design().character).expect("great caps");
    let great = terrain.great(id).expect("a mushroom");
    for app in [&mut server, &mut client] {
        app.world_mut().resource_mut::<Place>().0.follow(&[great.at.xz(), terrain.heart(id)]);
    }
    let mine = |app: &mut App| {
        *app.world_mut().query::<(&Player, &Body)>().iter(app.world()).find(|(player, _)| **player == me).expect("the guest").1
    };
    let keys = |app: &mut App, walk: Vec2| {
        let who = app.world_mut().query::<(Entity, &Player)>().iter(app.world()).find(|(_, player)| **player == me).expect("the guest").0;
        app.world_mut().get_mut::<Intent>(who).unwrap().walk = walk;
    };
    // Held inside the stem until both windows have built the land under them.
    let inside = great.way[2];
    assert!(until(&mut server, &mut [&mut client], 20.0, |server, guests| {
        let built = |app: &App| app.world().resource::<Place>().0.site(id).is_some();
        if built(server) && built(guests[0]) && mine(guests[0]).at.distance(inside) < 0.3 {
            return true;
        }
        *server.world_mut().get_mut::<Body>(guest).unwrap() = Body::new(inside);
        false
    }), "the guest is not inside");

    let (mut along, mut up) = (0.0f32, 0.0f32);
    let mut last = None;
    for (k, soft) in great.softs.iter().enumerate() {
        let push = (soft.to.xz() - soft.at.xz()).normalize();
        let mut flying = false;
        let came = until(&mut server, &mut [&mut client], 20.0, |_, guests| {
            let body = mine(guests[0]);
            if let Some(last) = last.replace(body.at) {
                along = along.max(body.at.xz().distance(last.xz()));
                up = up.max((body.at.y - last.y).abs());
            }
            flying |= body.sprung;
            if flying && body.grounded {
                keys(guests[0], Vec2::ZERO);
                return true;
            }
            keys(guests[0], if flying { push } else { (soft.at.xz() - body.at.xz()).normalize_or_zero() });
            false
        });
        let at = mine(&mut client).at;
        assert!(came && (at.y - soft.to.y).abs() < 0.1, "cap {k}: at {at}, not on {}", soft.to.y);
    }
    println!("in one frame at most {along} along, {up} up or down");
    // A frame may hold two ticks, and a throw climbs a third of a metre in each.
    assert!(along < 0.35 && up < 0.75, "a jump: {along} along, {up} up or down");
    until(&mut server, &mut [&mut client], 1.0, |_, _| false);
    let (there, here) = (server.world().get::<Body>(guest).unwrap().at, mine(&mut client).at);
    assert!(there.distance(here) < 0.3, "host {there}, guest {here}");
    close(client.world_mut());
    close(server.world_mut());
}
