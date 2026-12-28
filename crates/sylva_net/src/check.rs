//! Two copies of the game on this computer, each with its own entities and clock: what the tests
//! and `--monkey coop` start them with and compare them by.
use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use bevy_replicon::shared::server_entity_map::ServerEntityMap;
use std::time::Duration;

const STEP: Duration = Duration::from_nanos(16_666_667);
pub const SEED: i32 = 2024;

pub(crate) fn app(seed: i32) -> App {
    let mut app = App::new();
    // Nothing of the tests goes to the internet.
    app.insert_resource(link::Ways { internet: false, ..default() });
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .insert_resource(Place(sylva_worldgen::World::new(seed)));
    app
}

fn home_hero(world: &mut World) {
    let at = world.resource::<Place>().0.home().steps[0].at;
    world.spawn((Player(0), Body::new(at + Vec3::Z * 2.0), Vitals::hero(at), Arms::hero(), Fighter::new(Side::Heroes)));
}

/// Present while the rules of a host are held still, so that all it has to say is said before
/// both sides are compared. The network goes on.
#[derive(Resource)]
pub struct Held;

/// A host with nothing to draw, its hero on the first road. It listens on a free port.
pub fn server() -> (App, u16) {
    server_at(std::net::Ipv4Addr::UNSPECIFIED.into())
}

/// The same, listening in IPv6 alone: a guest who speaks IPv4 can only reach it through what a
/// test puts in between, and no quicker path can be found behind its back.
#[cfg(test)]
pub(crate) fn far_server() -> (App, u16) {
    server_at(std::net::Ipv6Addr::LOCALHOST.into())
}

fn server_at(at: std::net::IpAddr) -> (App, u16) {
    let mut server = app(SEED);
    server.add_plugins(SimPlugin).configure_sets(FixedUpdate, SimSystems.run_if(not(resource_exists::<Held>)));
    server.world_mut().resource_mut::<link::Ways>().at = at;
    let port = host(&mut server, 0, SEED).unwrap();
    home_hero(server.world_mut());
    server.finish();
    server.cleanup();
    (server, port)
}

/// The same fight without the network, to know what the network costs.
pub fn alone() -> App {
    let mut app = app(SEED);
    app.add_plugins(SimPlugin);
    home_hero(app.world_mut());
    home_hero(app.world_mut());
    app.world_mut().query::<&mut Player>().iter_mut(app.world_mut()).skip(1).for_each(|mut player| player.0 = 1);
    app.finish();
    app.cleanup();
    app
}

/// A guest with nothing to draw. Its world starts from another seed, and its entities from
/// other numbers, so that nothing can agree by luck.
pub fn visitor(port: u16, brings: Visitor) -> App {
    let mut client = app(7);
    join(&mut client, &format!("127.0.0.1:{port}"), brings).unwrap();
    for _ in 0..23 { client.world_mut().spawn_empty(); }
    client.finish();
    client.cleanup();
    client
}

/// Everything that differs between a host and a guest, once the host has been still for long
/// enough to be heard. Empty when both are together.
pub fn differences(server: &mut World, client: &mut World) -> Vec<String> {
    let mut wrong = Vec::new();
    let me = client.resource::<Me>().0;
    if client.resource::<Place>().0.terrain.seed != server.resource::<Place>().0.terrain.seed {
        wrong.push("another land".to_string());
    }
    let theirs: Vec<_> = server.query::<(Entity, &Vitals, &Body, Option<&Player>, Option<&foe::Foe>)>()
        .iter(server).map(|(id, vitals, body, player, foe)| (id, vitals.health, body.at, player.copied(), foe.map(|f| f.0))).collect();
    let mut actors = client.query::<(&Vitals, &Body, Option<&Player>, Option<&foe::Foe>)>();
    let count = actors.iter(client).count();
    if count != theirs.len() {
        wrong.push(format!("{} on the host, {count} on the guest", theirs.len()));
    }
    let map = client.resource::<ServerEntityMap>().to_client().clone();
    for (id, health, at, player, kind) in theirs {
        let Some((other, body, who, its)) = map.get(&id).and_then(|local| actors.get(client, *local).ok()) else {
            wrong.push(format!("{id} is missing"));
            continue;
        };
        // The guest's own hero is where its own rules put it.
        let near = if player == Some(me) { 0.6 } else { 0.1 };
        if player != who.copied() || kind != its.map(|f| f.0) {
            wrong.push(format!("{id} is someone else"));
        } else if (health - other.health).abs() > 0.01 {
            wrong.push(format!("{id} has {health} health on the host, {} on the guest", other.health));
        } else if at.distance(body.at) > near {
            wrong.push(format!("{id} ({player:?}) is {} m away", at.distance(body.at)));
        }
    }
    for (remote, local) in map {
        if server.get_entity(remote).is_err() || client.get_entity(local).is_err() {
            wrong.push(format!("{remote} stays behind"));
        }
    }
    let (here, there) = (server.resource::<region::Regions>(), client.resource::<region::Regions>());
    if here.reached != there.reached || here.freed() != there.freed() {
        wrong.push("other regions".to_string());
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::VecDeque, net::UdpSocket, time::Instant};

    fn run(server: &mut App, client: &mut App, frames: usize) {
        for _ in 0..frames {
            server.update();
            client.update();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_guest_sees_the_hosts_world_and_hears_it_end() {
        let _turn = crate::turn();
        let (mut server, port) = server();
        let mut brings = Visitor::default();
        brings.health_most = 160.0;
        let mut client = visitor(port, brings);
        run(&mut server, &mut client, 40);
        // Still, so that everything has arrived.
        server.insert_resource(Held);
        run(&mut server, &mut client, 20);
        server.world_mut().remove_resource::<Held>();
        let wrong = differences(server.world_mut(), client.world_mut());
        assert!(wrong.is_empty(), "{wrong:?}");
        let (hero, vitals) = server.world_mut().query::<(Entity, &Player, &Vitals)>().iter(server.world())
            .find(|(_, p, _)| p.0 == 1).map(|(id, _, vitals)| (id, *vitals)).unwrap();
        assert_eq!(vitals.health_most, 160.0);
        // A message about a hero speaks of the guest's own entity for it.
        server.world_mut().write_message(risk::Rested { who: hero });
        // It leaves with the next word of the host, and takes the time the line takes.
        let event = (0..30).find_map(|_| {
            run(&mut server, &mut client, 1);
            client.world().resource::<Messages<risk::Rested>>().iter_current_update_messages().next().copied()
        }).expect("the message arrived");
        assert_ne!(event.who, hero);
        assert_eq!(client.world().get::<Player>(event.who), Some(&Player(1)));
        stop(server.world_mut());
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
        run(&mut server, &mut client, 30);
        assert_eq!(client.world().resource::<Left>().0, "The host ended the game.");
    }

    #[test]
    fn another_version_is_turned_away() {
        let _turn = crate::turn();
        let (mut server, port) = server();
        let mut client = app(7);
        join(&mut client, &format!("127.0.0.1:{port}"), default()).unwrap();
        // As if it came from an older build.
        client.world_mut().resource_mut::<ProtocolHasher>().add_custom("older");
        client.finish();
        client.cleanup();
        run(&mut server, &mut client, 60);
        assert_eq!(client.world().resource::<Left>().0, "You and the host need the same version of Sylva.");
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
    }

    /// Passes packets on to the host, and back, each one late by `delay`.
    fn far(port: u16, delay: Duration) -> u16 {
        let (near, away) = (UdpSocket::bind("127.0.0.1:0").unwrap(), UdpSocket::bind("[::1]:0").unwrap());
        away.connect(("::1", port)).unwrap();
        near.set_nonblocking(true).unwrap();
        away.set_nonblocking(true).unwrap();
        let listens = near.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut guest = None;
            let mut flying: VecDeque<(Instant, bool, Vec<u8>)> = VecDeque::new();
            let mut bytes = [0; 2048];
            let born = Instant::now();
            while born.elapsed() < Duration::from_secs(30) {
                while let Ok((n, from)) = near.recv_from(&mut bytes) {
                    guest = Some(from);
                    flying.push_back((Instant::now() + delay, true, bytes[..n].to_vec()));
                }
                while let Ok(n) = away.recv(&mut bytes) {
                    flying.push_back((Instant::now() + delay, false, bytes[..n].to_vec()));
                }
                while flying.front().is_some_and(|(due, ..)| *due <= Instant::now()) {
                    let (_, there, packet) = flying.pop_front().unwrap();
                    let _ = match guest {
                        _ if there => away.send(&packet),
                        Some(guest) => near.send_to(&packet, guest),
                        None => Ok(0),
                    };
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        listens
    }

    #[test]
    fn far_from_the_host_the_guests_hero_still_moves_at_once() {
        let _turn = crate::turn();
        let (mut server, port) = far_server();
        server.insert_resource(wild::Quiet);
        let mut client = visitor(far(port, Duration::from_millis(75)), default());
        let start = Instant::now();
        let mut frame = 0;
        let mut step = |server: &mut App, client: &mut App| {
            server.update();
            client.update();
            frame += 1;
            std::thread::sleep((start + STEP * frame).saturating_duration_since(Instant::now()));
        };
        let own = |client: &mut App| {
            let me = client.world().resource::<Me>().0;
            client.world_mut().query::<(&Player, &Body)>().iter(client.world()).find(|(p, _)| **p == me).map(|(_, body)| body.at)
        };
        for _ in 0..90 { step(&mut server, &mut client); }
        let mut at = own(&mut client).expect("the guest has a hero by now");
        let from = at;
        let (mut longest, mut began) = (0.0f32, None);
        for tick in 0..240 {
            let me = client.world().resource::<Me>().0;
            for (player, mut key) in client.world_mut().query::<(&Player, &mut Intent)>().iter_mut(client.world_mut()) {
                if *player == me {
                    key.walk = if tick < 150 { Vec2::X } else { Vec2::ZERO };
                    key.roll |= tick == 60;
                    key.jump |= tick == 110;
                }
            }
            step(&mut server, &mut client);
            let now = own(&mut client).unwrap();
            if began.is_none() && now.xz().distance(from.xz()) > 0.01 {
                began = Some(tick);
            }
            longest = longest.max(now.xz().distance(at.xz()));
            at = now;
        }
        // The host needs nine ticks to hear of it and answer.
        let heard = client.world().resource::<link::Reach>().delay;
        assert!(heard >= Duration::from_millis(140), "the packets took a shorter way: {heard:?}");
        assert!(began.is_some_and(|tick| tick < 4), "began at {began:?}");
        assert!(longest < 0.35, "a jump of {longest} m");
        assert!(at.xz().distance(from.xz()) > 4.0, "went {} m", at.xz().distance(from.xz()));
        let host = server.world_mut().query::<(&Player, &Body)>().iter(server.world()).find(|(p, _)| p.0 == 1).map(|(_, body)| body.at).unwrap();
        assert!(host.distance(at) < 0.2, "the host has them {} m away", host.distance(at));
        assert_eq!(presses(server.world_mut()), presses(client.world_mut()));
    }
}
