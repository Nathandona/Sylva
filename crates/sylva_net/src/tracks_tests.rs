//! The beast of the tracks, hunted by a guest over a slow link: who stops when they see the sign
//! is never seen, and both sides end with the same beast and its chest free.

use super::*;
use crate::{check, line_tests::{Bad, joined, through, until}};
use std::{sync::{Arc, atomic::AtomicBool}, time::Duration};
use sylva_sim::{
    finds::Seal,
    loot::Chest,
    tracks::{Beast, Doing},
    wild::{Lair, Quiet},
};
use sylva_worldgen::{FindKind, RegionId, Site, Tracks};

fn closest(app: &App) -> (RegionId, Tracks, Lair) {
    let terrain = app.world().resource::<Place>().0.terrain;
    let mut near: Vec<RegionId> = (-4..=4).flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y))).filter(|id| terrain.tracked(*id)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    near.into_iter()
        .find_map(|id| {
            let site = Site::new(terrain, id);
            let which = site.finds.iter().find(|find| find.kind == FindKind::Tracks)?.chest?;
            Some((id, site.tracks?, Lair { region: id, which }))
        })
        .expect("there are some")
}

fn beast(app: &mut App, region: RegionId) -> Option<Beast> {
    let world = app.world_mut();
    world.query::<&Beast>().iter(world).find(|beast| beast.region == region).copied()
}

fn feet(app: &mut App, me: Player) -> Option<Vec3> {
    let world = app.world_mut();
    world.query::<(&Player, &Body)>().iter(world).find(|(player, _)| **player == me).map(|(_, body)| body.at)
}

#[test]
fn a_guest_on_a_slow_link_who_freezes_in_time_is_never_seen() {
    let _turn = crate::turn();
    let (mut server, port) = check::far_server();
    server.insert_resource(Quiet);
    // 75 ms each way, give or take, and one packet in fifty lost.
    let bad = Bad { delay: Duration::from_millis(70), jitter: Duration::from_millis(10), lost: 0.02, cut: Arc::new(AtomicBool::new(false)) };
    let mut guest = check::visitor(through(port, bad), Visitor { id: 2, ..default() });
    assert!(until(&mut server, &mut [&mut guest], 20.0, |_, guests| joined(guests[0])));
    let me = *guest.world().resource::<Me>();
    let me = Player(me.0.0);
    let (region, tracks, chest) = closest(&server);
    let way: Vec<Vec2> = tracks.stretches[2].iter().skip(tracks.stretches[2].len().saturating_sub(24)).copied().chain([tracks.rests[0].at.xz()]).collect();
    let start = way[0];
    let at = Vec3::new(start.x, server.world().resource::<Place>().0.terrain.surface(start.x, start.y), start.y);
    {
        let world = server.world_mut();
        for (player, mut body) in world.query::<(&Player, &mut Body)>().iter_mut(world) {
            if *player == me {
                *body = Body::new(at);
            }
        }
    }
    assert!(until(&mut server, &mut [&mut guest], 20.0, |_, guests| {
        beast(guests[0], region).is_some() && feet(guests[0], me).is_some_and(|feet| feet.distance(at) < 3.0)
    }), "the guest never came to the trail");
    let (mut next, mut stuck, mut last, mut aside) = (1, 0, at.xz(), 0i32);
    let mut looks = 0;
    let mut told = Doing::Dozes;
    let reached = until(&mut server, &mut [&mut guest], 60.0, |server, guests| {
        let real = beast(server, region).expect("it stays");
        assert_eq!(real.rest, 0, "seen");
        assert_ne!(real.doing, Doing::Rises, "seen");
        // All the guest goes by is what they were told.
        let seen = beast(guests[0], region).expect("it stays").doing;
        looks += (seen == Doing::Looks && told != Doing::Looks) as u32;
        told = seen;
        let feet = feet(guests[0], me).expect("there").xz();
        while next + 1 < way.len() && way[next].distance(feet) < 1.4 {
            next += 1;
        }
        let still = matches!(seen, Doing::Stirs | Doing::Looks);
        stuck = if !still && feet.distance(last) < 0.02 { stuck + 1 } else { 0 };
        last = feet;
        if stuck > 30 {
            (aside, stuck) = (if aside >= 0 { -40 } else { 40 }, 0);
        }
        let mut walk = (way[next] - feet).normalize_or_zero();
        if aside != 0 {
            walk = (walk.perp() * aside.signum() as f32 + walk * 0.2).normalize();
            aside -= aside.signum();
        }
        let world = guests[0].world_mut();
        for (player, mut keys) in world.query::<(&Player, &mut Intent)>().iter_mut(world) {
            if *player == me {
                (keys.walk, keys.jump, keys.jump_held) = if still { (Vec2::ZERO, false, false) } else { (walk, stuck > 8, stuck > 8) };
            }
        }
        real.doing == Doing::Kneels
    });
    assert!(reached, "never reached: {:?}", beast(&mut server, region));
    assert!(looks >= 1, "it never looked at them");
    assert!(until(&mut server, &mut [&mut guest], 10.0, |_, guests| {
        let free = {
            let world = guests[0].world_mut();
            world.query::<(&Lair, &Chest)>().iter(world).any(|(lair, stands)| *lair == chest && stands.seal != Some(Seal::Beast))
        };
        free && beast(guests[0], region).is_some_and(|beast| beast.doing == Doing::Kneels)
    }), "the guest never saw it kneel");
}
