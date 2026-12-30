//! Two copies of the game on this computer, each with its own entities and clock: what the tests
//! and `--monkey coop` start them with and compare them by.
use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use sylva_sim::roster::Roster;
use bevy_replicon::shared::server_entity_map::ServerEntityMap;
use std::time::Duration;

const STEP: Duration = Duration::from_nanos(16_666_667);
pub const SEED: i32 = 2024;
/// The id of the host's world, and of the host's hero.
pub const WORLD: u64 = 77;
const HOST: u64 = 5000;

/// Any copy of the game with nothing to draw: host or guest is chosen afterwards.
pub(crate) fn app(seed: i32) -> App {
    let mut app = App::new();
    // Nothing of the tests goes to the internet.
    app.insert_resource(link::Ways { internet: false, ..default() });
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, plugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .insert_resource(Me(Player(0)))
        .insert_resource(Place(sylva_worldgen::World::new(seed)));
    app
}

/// The host's own hero, who has a seat in the world.
fn home_hero(world: &mut World) {
    let at = world.resource::<Place>().0.home().steps[0].at;
    let mut roster = world.resource_mut::<Roster>();
    roster.world = WORLD;
    let seat = roster.seat(HOST, "Ash").expect("the first").seat;
    world.spawn((Player(seat), Body::new(at + Vec3::Z * 2.0), Vitals::hero(at), Arms::hero(), Fighter::new(Side::Heroes), Identity { id: HOST, name: "Ash".into() }));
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
    server.configure_sets(FixedUpdate, SimSystems.run_if(not(resource_exists::<Held>)));
    server.world_mut().resource_mut::<link::Ways>().at = at;
    server.finish();
    server.cleanup();
    home_hero(server.world_mut());
    let port = open(server.world_mut());
    (server, port)
}

/// Opens a world on any free port.
pub fn open(world: &mut World) -> u16 {
    host(world, Some(0)).expect("a free port");
    match world.resource::<Line>() {
        Line::Open { port, .. } => *port,
        line => panic!("not open: {line:?}"),
    }
}

/// The same fight without the network, to know what the network costs.
pub fn alone() -> App {
    let mut app = app(SEED);
    app.finish();
    app.cleanup();
    home_hero(app.world_mut());
    let at = app.world().resource::<Place>().0.home().steps[0].at;
    app.world_mut().spawn((Player(1), Body::new(at), Vitals::hero(at), Arms::hero(), Fighter::new(Side::Heroes)));
    app
}

/// A guest with nothing to draw. Its world starts from another seed, and its entities from
/// other numbers, so that nothing can agree by luck.
pub fn visitor(port: u16, brings: Visitor) -> App {
    let mut client = app(7);
    client.finish();
    client.cleanup();
    for _ in 0..23 { client.world_mut().spawn_empty(); }
    again(&mut client, port, brings);
    client
}

/// The same window sets out once more.
pub fn again(client: &mut App, port: u16, brings: Visitor) {
    client.insert_resource(brings);
    join(client.world_mut(), Where::Direct(([127, 0, 0, 1], port).into())).expect("an address");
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
            wrong.push(format!("{id} ({kind:?}, {player:?}) is {} m away: {at} on the host, {} on the guest", at.distance(body.at), body.at));
        }
    }
    for (remote, local) in map {
        // Something may still name a hero who has left. The guest makes an empty place for that
        // name, which is nothing left behind.
        let empty = |world: &World, entity: Entity| world.get_entity(entity).is_ok_and(|entity| entity.archetype().component_count() == 0);
        if server.get_entity(remote).is_err() && empty(client, local) {
            continue;
        }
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
        brings.health = 160.0;
        let mut client = visitor(port, brings);
        run(&mut server, &mut client, 40);
        assert_eq!(client.world().resource::<Visiting>().0, WORLD);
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
        close(server.world_mut());
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
        run(&mut server, &mut client, 30);
        assert_eq!(*client.world().resource::<Line>(), Line::Lost(Loss::Ended));
        close(client.world_mut());
        assert!(!client.world().contains_resource::<Guest>());
    }

    #[test]
    fn a_guest_rides_a_column_of_air_that_a_spell_raised() {
        use sylva_sim::{arms::{Gear, Seed, Weapon}, skills::{Skill, Skills, Spell}};
        let _turn = crate::turn();
        let (mut server, port) = server();
        server.insert_resource(sylva_sim::wild::Quiet);
        let mut client = visitor(port, Visitor::default());
        run(&mut server, &mut client, 60);
        let hero = server.world_mut().query::<(Entity, &Player)>().iter(server.world()).find(|(_, p)| p.0 == 1).unwrap().0;
        // The guest knows the Updraft, and holds a sword: it rises around them.
        let mut arms = server.world_mut().get_mut::<Arms>(hero).unwrap();
        arms.found.toggle(Seed::Gale);
        arms.gear = Gear::worn(Weapon::Sword);
        let mut skills = server.world_mut().get_mut::<Skills>(hero).unwrap();
        (skills.away, skills.keys, skills.offered) = ([23; 5], [Some(Spell::Updraft), None, None], u8::MAX);
        skills.taken = [Skill::StrongWind, Skill::LightFeet, Skill::ThinAir, Skill::WideWind, Skill::Tailwind, Skill::HardWalls, Skill::Updraft].iter().fold(0, |all, skill| all | skill.bit());
        server.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 100.0;
        run(&mut server, &mut client, 40);
        let press = |client: &mut App, change: &dyn Fn(&mut Intent)| {
            for (player, mut intent) in client.world_mut().query::<(&Player, &mut Intent)>().iter_mut(client.world_mut()) {
                if player.0 == 1 {
                    change(&mut intent);
                }
            }
        };
        press(&mut client, &|intent| intent.cast = Some(0));
        run(&mut server, &mut client, 60);
        let at = |app: &mut App| app.world_mut().query::<(&Player, &Body)>().iter(app.world()).find(|(p, _)| p.0 == 1).map(|(_, body)| (body.at, body.gliding, body.spout.is_some())).unwrap();
        let (low, ..) = at(&mut client);
        assert!(at(&mut client).2, "the guest's own hero stands in the column");
        press(&mut client, &|intent| (intent.jump, intent.jump_held) = (true, true));
        let (mut high, mut glided) = (low.y, false);
        for _ in 0..70 {
            run(&mut server, &mut client, 1);
            let (here, gliding, _) = at(&mut client);
            high = high.max(here.y);
            glided |= gliding;
        }
        // A plain jump is little over one metre.
        assert!(high > low.y + 4.0 && glided, "rose {} and glided {glided}", high - low.y);
        close(server.world_mut());
        close(client.world_mut());
    }

    #[test]
    fn a_guest_calls_a_trial_and_both_are_in_it() {
        let _turn = crate::turn();
        let (mut server, port) = server();
        server.insert_resource(wild::Quiet);
        let mut client = visitor(port, Visitor::default());
        run(&mut server, &mut client, 40);
        let home = server.world().resource::<Place>().0.home().id;
        let tree = server.world().resource::<Place>().0.home().heart_tree;
        server.world_mut().resource_mut::<Regions>().tamed.insert(home);
        let mut heroes = server.world_mut().query::<(&Player, &mut Body, &mut Vitals)>();
        for (player, mut body, mut vitals) in heroes.iter_mut(server.world_mut()) {
            *body = Body::new(tree + Vec3::new(player.0 as f32 - 0.5, 0.0, 3.0));
            vitals.calm = 100.0;
        }
        run(&mut server, &mut client, 20);
        let me = *client.world().resource::<Me>();
        for (player, mut intent) in client.world_mut().query::<(&Player, &mut Intent)>().iter_mut(client.world_mut()) {
            if *player == me.0 {
                intent.trial = Some(0);
            }
        }
        run(&mut server, &mut client, 40);
        let told = client.world().resource::<trials::Trials>().running.clone().expect("the guest was told");
        assert_eq!((told.region, told.heroes.len()), (home, 2));
        assert_eq!(server.world().resource::<trials::Trials>().running.as_ref().map(|trial| trial.region), Some(home));
        close(client.world_mut());
        close(server.world_mut());
    }

    fn seat_of(server: &mut App, id: u64) -> Option<(Entity, u8)> {
        server.world_mut().query::<(Entity, &Player, &Identity)>().iter(server.world())
            .find(|(.., who)| who.id == id).map(|(entity, player, _)| (entity, player.0))
    }

    #[test]
    fn whoever_leaves_comes_back_to_their_seat_their_place_and_their_things() {
        let _turn = crate::turn();
        let (mut server, port) = server();
        server.insert_resource(wild::Quiet);
        let brings = Visitor { id: 9, name: "Moss".into(), flasks: 2, ..default() };
        let mut client = visitor(port, brings.clone());
        run(&mut server, &mut client, 40);
        let (hero, seat) = seat_of(&mut server, 9).expect("joined");
        assert_eq!(seat, 1);
        // They carry a heart-seed, stand somewhere and lose the line.
        let at = server.world().get::<Body>(hero).unwrap().at + Vec3::new(1.5, 0.0, -1.0);
        *server.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(at);
        server.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 1;
        run(&mut server, &mut client, 3);
        close(client.world_mut());
        run(&mut server, &mut client, 30);
        assert!(seat_of(&mut server, 9).is_none(), "their hero stayed behind");
        let kept = server.world().resource::<Roster>().of(9).unwrap().clone();
        assert_eq!((kept.seat, kept.hearts, kept.name.as_str()), (1, 1, "Moss"));
        // Another comes in between, and takes a seat of their own.
        let mut other = visitor(port, Visitor { id: 10, name: "Fern".into(), ..default() });
        run(&mut server, &mut other, 40);
        assert_eq!(seat_of(&mut server, 10).map(|(_, seat)| seat), Some(2), "never the seat of one who is away");
        // Meanwhile their window has been at home, in a land of its own.
        client.world_mut().insert_resource(Place(sylva_worldgen::World::new(7)));
        again(&mut client, port, brings.clone());
        run(&mut server, &mut client, 40);
        assert_eq!(client.world().resource::<Place>().0.terrain.seed, SEED, "the friend's land, again");
        let (hero, seat) = seat_of(&mut server, 9).expect("back");
        assert_eq!(seat, 1);
        assert!(server.world().get::<Body>(hero).unwrap().at.distance(at) < 0.6, "not where they stood");
        assert_eq!(server.world().get::<Arms>(hero).unwrap().hearts, 1);
        assert_eq!(server.world().get::<risk::Flasks>(hero).unwrap().used, 2);
        assert_eq!(server.world().resource::<Roster>().hearts(), 0, "carried, not stored as well");
        // The same hero cannot be there twice.
        let mut twin = visitor(port, brings);
        run(&mut server, &mut twin, 40);
        assert_eq!(*twin.world().resource::<Line>(), Line::Lost(Loss::Full));
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 3);
    }

    #[test]
    fn a_friend_gets_into_a_world_that_waits_for_its_lone_hero() {
        let _turn = crate::turn();
        // As when the host reads the code off the board, the game paused behind it.
        let (mut server, port) = server();
        server.world_mut().resource_mut::<Time<Virtual>>().pause();
        server.update();
        let mut client = visitor(port, Visitor { id: 9, ..default() });
        run(&mut server, &mut client, 60);
        assert!(seat_of(&mut server, 9).is_some(), "kept at the door by the pause");
    }

    #[test]
    fn one_window_can_host_stop_and_join() {
        let _turn = crate::turn();
        let (mut first, _) = server();
        close(first.world_mut());
        assert_eq!(*first.world().resource::<Line>(), Line::Shut);
        first.update();
        let port = open(first.world_mut());
        let mut client = visitor(port, default());
        run(&mut first, &mut client, 40);
        assert_eq!(*client.world().resource::<Line>(), Line::Joined);
        // The window that was a guest now hosts, and the one that hosted visits it.
        close(client.world_mut());
        close(first.world_mut());
        client.world_mut().insert_resource(Me(Player(0)));
        let mine: Vec<Entity> = client.world_mut().query_filtered::<Entity, With<Body>>().iter(client.world()).collect();
        mine.into_iter().for_each(|entity| { let _ = client.world_mut().try_despawn(entity); });
        client.world_mut().insert_resource(Roster::default());
        client.world_mut().insert_resource(region::Regions::default());
        home_hero(client.world_mut());
        let port = open(client.world_mut());
        let guests: Vec<Entity> = first.world_mut().query_filtered::<Entity, With<Body>>().iter(first.world()).collect();
        guests.into_iter().for_each(|entity| { let _ = first.world_mut().try_despawn(entity); });
        again(&mut first, port, default());
        run(&mut client, &mut first, 40);
        assert_eq!(*first.world().resource::<Line>(), Line::Joined);
        for _ in 0..20 { first.update(); }
        let wrong = differences(client.world_mut(), first.world_mut());
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn another_version_is_turned_away() {
        let _turn = crate::turn();
        let (mut server, port) = server();
        let mut client = app(7);
        // As if it came from an older build.
        client.world_mut().resource_mut::<ProtocolHasher>().add_custom("older");
        client.finish();
        client.cleanup();
        again(&mut client, port, default());
        run(&mut server, &mut client, 60);
        assert_eq!(*client.world().resource::<Line>(), Line::Lost(Loss::Version));
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
    }

    #[test]
    fn nobody_at_the_address_is_no_answer() {
        let _turn = crate::turn();
        let mut client = app(7);
        client.finish();
        client.cleanup();
        join(client.world_mut(), Where::Code("ABCD".into())).unwrap();
        assert_eq!(*client.world().resource::<Line>(), Line::Lost(Loss::NoAnswer));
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

    #[test]
    fn a_guest_brings_an_old_oak_whole() {
        use sylva_sim::skills::{Skill, Skills};
        let _turn = crate::turn();
        let (mut server, port) = server();
        let mut brings = Visitor::default();
        brings.skills = Skills::default();
        brings.bounties = vec![(999, [23; 5])];
        for skill in Skill::of(Skill::OldOak.branch()).filter(|skill| *skill != Skill::PunchingBag) {
            assert!(brings.skills.take(skill, 23), "{skill:?}");
        }
        // One's own health, and what is left of what the oak makes of it.
        (brings.health_most, brings.health) = (100.0, 120.0);
        // Nobody on the road may lay a hand on them before it is read.
        server.insert_resource(Held);
        let mut client = visitor(port, brings);
        run(&mut server, &mut client, 60);
        let vitals = *server.world_mut().query::<(&Player, &Vitals)>().iter(server.world()).find(|(p, _)| p.0 == 1).unwrap().1;
        assert_eq!((vitals.health_most, vitals.whole(), vitals.health), (140.0, 100.0, 120.0));
    }

    #[test]
    fn a_guest_brings_the_wait_of_their_second_spring() {
        use sylva_sim::skills::Skills;
        let _turn = crate::turn();
        let (mut server, port) = server();
        server.insert_resource(wild::Quiet);
        let brings = Visitor { skills: Skills { spring: 90.0, ..default() }, ..default() };
        let mut client = visitor(port, brings);
        run(&mut server, &mut client, 60);
        let spring = server.world_mut().query::<(&Player, &Skills)>().iter(server.world()).find(|(p, _)| p.0 == 1).unwrap().1.spring;
        assert!(spring > 80.0 && spring <= 90.0, "{spring}");
    }

    #[test]
    fn what_only_counts_down_is_told_once_a_second() {
        use sylva_sim::skills::Skills;
        let _turn = crate::turn();
        let (mut server, port) = server();
        server.insert_resource(wild::Quiet);
        let mut client = visitor(port, Visitor::default());
        run(&mut server, &mut client, 60);
        let hero = server.world_mut().query::<(Entity, &Player)>().iter(server.world()).find(|(_, p)| p.0 == 1).unwrap().0;
        server.world_mut().get_mut::<Skills>(hero).unwrap().spring = 100.0;
        run(&mut server, &mut client, 10);
        let (mut changes, mut last) = (0, 0.0);
        for _ in 0..180 {
            run(&mut server, &mut client, 1);
            let spring = client.world_mut().query::<&Skills>().iter(client.world()).map(|skills| skills.spring).fold(0.0, f32::max);
            changes += (spring != last) as u32;
            last = spring;
        }
        assert!(last > 90.0 && changes <= 6, "{changes} words for three seconds, {last} left");
    }

    #[test]
    fn a_guest_who_has_forgotten_their_own_run_is_told_the_hosts() {
        use sylva_sim::roots::{Delve, Run};
        let _turn = crate::turn();
        let (mut server, port) = server();
        server.insert_resource(Held);
        server.world_mut().resource_mut::<Delve>().run = Some(Run::before(5, 3, vec![0]));
        let mut client = visitor(port, Visitor::default());
        // As `journey::clear` does before setting out.
        client.insert_resource(Delve::default());
        run(&mut server, &mut client, 60);
        assert_eq!(client.world().resource::<Delve>(), server.world().resource::<Delve>());
        assert!(client.world().resource::<Delve>().run.is_some());
    }
}
