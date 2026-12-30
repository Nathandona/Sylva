//! The rope bridge of the broken bridge, let down and crossed by a guest on a link as far and as
//! bad as a friend's: under their own prediction they walk it without a jump.

use super::*;
use crate::{check, line_tests::{Bad, joined, port, through, until}};
use std::{sync::Arc, sync::atomic::AtomicBool, time::Duration};
use sylva_sim::region::Regions;
use sylva_worldgen::{GreatKind, RegionId, bridge};

#[test]
fn a_guest_lets_down_a_rope_bridge_and_walks_it_without_a_jump() {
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
    let (id, great) = (-4..=4)
        .flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y)))
        .filter(|id| terrain.character(*id) == Some(GreatKind::Bridge.design().character))
        .find_map(|id| terrain.great(id).map(|great| (id, great)))
        .expect("a bridge");
    for app in [&mut server, &mut client] {
        app.world_mut().resource_mut::<Place>().0.follow(&[great.at.xz(), terrain.heart(id)]);
    }
    let on = |u: f32, v: f32, over: f32| {
        let p = great.world(Vec2::new(u, v));
        Vec3::new(p.x, great.at.y + over, p.y)
    };
    let post = bridge::post(&great);
    // Beside it, on the side of the middle of the deck: the post itself is in the way.
    let q = great.local(post.xz());
    let post = on(q.x - q.x.signum() * 0.8, q.y, bridge::RISES);
    let mine = |app: &mut App| {
        *app.world_mut().query::<(&Player, &Body)>().iter(app.world()).find(|(player, _)| **player == me).expect("the guest").1
    };
    let keys = |app: &mut App, f: &dyn Fn(&mut Intent)| {
        let who = app.world_mut().query::<(Entity, &Player)>().iter(app.world()).find(|(_, player)| **player == me).expect("the guest").0;
        f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
    };
    // Held on the post until both windows have built the land under them.
    assert!(until(&mut server, &mut [&mut client], 20.0, |server, guests| {
        let built = |app: &App| app.world().resource::<Place>().0.site(id).is_some();
        if built(server) && built(guests[0]) && mine(guests[0]).at.distance(post) < 0.3 {
            return true;
        }
        *server.world_mut().get_mut::<Body>(guest).unwrap() = Body::new(post);
        false
    }), "the guest is not at the post");
    keys(&mut client, &|intent| intent.reach_out = true);
    assert!(until(&mut server, &mut [&mut client], 5.0, |_, guests| {
        guests[0].world().resource::<Regions>().roped.contains(&(id.x, id.y)) && guests[0].world().resource::<Place>().0.ropes() == [id]
    }), "the guest was not told of the bridge");

    // To the head of the bridge, then over it and back with the plain stick.
    let run = |server: &mut App, client: &mut App, to: Vec3, watched: bool| {
        let mut last = None;
        let (mut along, mut up) = (0.0f32, 0.0f32);
        let came = until(server, &mut [client], 20.0, |_, guests| {
            let body = mine(guests[0]);
            if let Some(last) = last.replace(body.at).filter(|_| watched) {
                along = along.max(body.at.xz().distance(last.xz()));
                up = up.max((body.at.y - last.y).abs());
            }
            let gap = to.xz() - body.at.xz();
            let near = gap.length() < 0.7;
            keys(guests[0], &|intent| intent.walk = if near { Vec2::ZERO } else { gap.normalize() });
            near
        });
        assert!(came, "never got to {}, at {}", great.local(to.xz()), great.local(mine(client).at.xz()));
        (along, up)
    };
    run(&mut server, &mut client, on(0.0, bridge::SECOND_GAP.1 + 2.0, bridge::RISES), false);
    let over = run(&mut server, &mut client, on(0.0, bridge::SECOND_GAP.0 - 2.0, 0.0), true);
    let back = run(&mut server, &mut client, on(0.0, bridge::SECOND_GAP.1 + 2.0, bridge::RISES), true);
    println!("over {over:?}, back {back:?}");
    // A frame may hold two ticks of a walk.
    for (along, up) in [over, back] {
        assert!(along < 0.35 && up < 0.3, "a jump: {along} along, {up} up or down");
    }
    until(&mut server, &mut [&mut client], 1.0, |_, _| false);
    let (there, here) = (server.world().get::<Body>(guest).unwrap().at, mine(&mut client).at);
    assert!(there.distance(here) < 0.3, "host {there}, guest {here}");
    close(client.world_mut());
    close(server.world_mut());
}
