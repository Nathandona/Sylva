//! The line itself, over real sockets: bad links, cuts, refusals and coming again. Those that
//! need the internet are ignored: see `AGENTS.md`.
use super::*;
use crate::{check::{self, Held}, link::{Line, Loss, Reach, Ways, Where}};
use std::{
    collections::BinaryHeap, cmp::Reverse, net::{SocketAddr, UdpSocket},
    sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant},
};
use sylva_worldgen::noise::hash;

const STEP: Duration = Duration::from_nanos(16_666_667);

/// Plays both sides at the speed of the game until `done`, and says whether it came.
pub(crate) fn until(server: &mut App, guests: &mut [&mut App], seconds: f32, mut done: impl FnMut(&mut App, &mut [&mut App]) -> bool) -> bool {
    let start = Instant::now();
    for frame in 1.. {
        if done(server, guests) {
            return true;
        }
        if start.elapsed().as_secs_f32() > seconds {
            break;
        }
        server.update();
        guests.iter_mut().for_each(|guest| guest.update());
        std::thread::sleep((start + STEP * frame).saturating_duration_since(Instant::now()));
    }
    false
}

fn line(app: &App) -> Line {
    app.world().resource::<Line>().clone()
}

pub(crate) fn joined(app: &mut App) -> bool {
    let me = app.world().resource::<Me>().0;
    line(app) == Line::Joined && app.world_mut().query::<&Player>().iter(app.world()).any(|player| *player == me)
}

fn heroes(app: &mut App) -> usize {
    app.world_mut().query::<&Player>().iter(app.world()).count()
}

pub(crate) fn port(server: &App) -> u16 {
    match line(server) {
        Line::Open { port, .. } => port,
        other => panic!("not open: {other:?}"),
    }
}

fn call(port: u16) -> Where {
    Where::Direct(SocketAddr::from(([127, 0, 0, 1], port)))
}

/// What a bad link does to packets between a guest and the host.
pub(crate) struct Bad {
    /// One way.
    pub(crate) delay: Duration,
    /// Added at random, so that packets overtake one another.
    pub(crate) jitter: Duration,
    pub(crate) lost: f32,
    pub(crate) cut: Arc<AtomicBool>,
}

/// Passes packets on to the host and back, badly. One guest at a time, whoever spoke last.
pub(crate) fn through(port: u16, bad: Bad) -> u16 {
    // The guest speaks IPv4 and the host listens in IPv6 alone: no other path can be found.
    let (near, away) = (UdpSocket::bind("127.0.0.1:0").unwrap(), UdpSocket::bind("[::1]:0").unwrap());
    near.set_nonblocking(true).unwrap();
    away.set_nonblocking(true).unwrap();
    let listens = near.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut guest, mut away, born) = (None, away, Instant::now());
        let mut flying = BinaryHeap::new();
        let mut bytes = [0; 4096];
        let mut n = 0u64;
        let mut push = |flying: &mut BinaryHeap<_>, there: bool, packet: &[u8]| {
            n += 1;
            let dice = |salt| hash(n as i32, 5, salt);
            if !bad.cut.load(Ordering::Relaxed) && dice(1) >= bad.lost {
                flying.push(Reverse((Instant::now() + bad.delay + bad.jitter.mul_f32(dice(2)), n, there, packet.to_vec())));
            }
        };
        while born.elapsed() < Duration::from_secs(120) {
            while let Ok((length, from)) = near.recv_from(&mut bytes) {
                // A new guest is another caller for the host too.
                if guest.is_some_and(|known| known != from) {
                    away = UdpSocket::bind("[::1]:0").unwrap();
                    away.set_nonblocking(true).unwrap();
                }
                guest = Some(from);
                push(&mut flying, true, &bytes[..length]);
            }
            while let Ok((length, _)) = away.recv_from(&mut bytes) {
                push(&mut flying, false, &bytes[..length]);
            }
            while flying.peek().is_some_and(|Reverse((due, ..))| *due <= Instant::now()) {
                let Reverse((_, _, there, packet)) = flying.pop().unwrap();
                let _ = match guest {
                    _ if there => away.send_to(&packet, ("::1", port)),
                    Some(guest) => near.send_to(&packet, guest),
                    None => Ok(0),
                };
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    listens
}

/// Walks and strikes with a key pressed now and then.
fn press(client: &mut App, tick: u32) {
    let me = client.world().resource::<Me>().0;
    for (player, mut key) in client.world_mut().query::<(&Player, &mut Intent)>().iter_mut(client.world_mut()) {
        if *player == me {
            key.walk = Vec2::from_angle((tick / 50) as f32) * 0.5;
            key.attack |= tick % 9 == 0;
            key.roll |= tick % 71 == 3;
            key.jump |= tick % 53 == 7;
        }
    }
}

/// Keys rest and the host holds still: everything is said, then both sides must agree.
fn settle(server: &mut App, client: &mut App, seconds: f32) {
    let me = client.world().resource::<Me>().0;
    for (player, mut key) in client.world_mut().query::<(&Player, &mut Intent)>().iter_mut(client.world_mut()) {
        if *player == me {
            *key = default();
        }
    }
    until(server, &mut [client], 1.0, |_, _| false);
    server.insert_resource(Held);
    until(server, &mut [client], seconds, |_, _| false);
    server.world_mut().remove_resource::<Held>();
}

fn play(server: &mut App, client: &mut App, ticks: u32) {
    let mut tick = 0;
    until(server, &mut [client], 60.0, |_, guests| {
        tick += 1;
        press(guests[0], tick);
        // Nobody may fall: a fallen hero's keys are another matter.
        tick >= ticks
    });
}

#[test]
fn a_bad_link_loses_no_key_and_a_cut_one_is_heard_and_joined_again() {
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    let cut = Arc::new(AtomicBool::new(false));
    let relay = through(port(&server), Bad {
        delay: Duration::from_millis(75), jitter: Duration::from_millis(30), lost: 0.05, cut: cut.clone(),
    });
    let mut client = check::visitor(relay, default());
    for visit in 0..2 {
        assert!(until(&mut server, &mut [&mut client], 8.0, |_, guests| joined(guests[0])), "visit {visit}: {:?}", line(&client));
        play(&mut server, &mut client, 420);
        settle(&mut server, &mut client, 2.0);
        assert_eq!(presses(server.world_mut()), presses(client.world_mut()), "visit {visit}");
        assert!(presses(client.world_mut()) > 50);
        let wrong = check::differences(server.world_mut(), client.world_mut());
        assert!(wrong.is_empty(), "visit {visit}: {wrong:?}");

        cut.store(true, Ordering::Relaxed);
        let since = Instant::now();
        assert!(until(&mut server, &mut [&mut client], 12.0, |_, guests| matches!(line(guests[0]), Line::Lost(_))));
        assert_eq!(line(&client), Line::Lost(Loss::Cut));
        assert!(since.elapsed() < Duration::from_secs(8), "heard after {:?}", since.elapsed());
        assert!(until(&mut server, &mut [&mut client], 8.0, |server, _| heroes(server) == 1), "the guest's hero stayed");
        cut.store(false, Ordering::Relaxed);
        if visit == 0 {
            // As the game does before it joins again: nothing of the last visit's world stays.
            let old: Vec<Entity> = client.world_mut().query_filtered::<Entity, With<Body>>().iter(client.world()).collect();
            old.into_iter().for_each(|entity| { client.world_mut().despawn(entity); });
            link::join(client.world_mut(), call(relay)).unwrap();
        }
    }
}

#[test]
fn the_line_says_why_it_ended_and_opens_again() {
    let _turn = crate::turn();
    let (mut server, _) = check::server();
    let mut guests: Vec<App> = (1..=3).map(|id| check::visitor(port(&server), Visitor { id, ..default() })).collect();
    let mut all: Vec<&mut App> = guests.iter_mut().collect();
    assert!(until(&mut server, &mut all, 8.0, |_, guests| guests.iter_mut().all(|guest| joined(guest))));
    let mut fourth = check::visitor(port(&server), Visitor { id: 4, ..default() });
    assert!(until(&mut server, &mut [&mut fourth], 8.0, |_, guests| matches!(line(guests[0]), Line::Lost(_))));
    assert_eq!(line(&fourth), Line::Lost(Loss::Full));
    // The host closes, and everyone is told.
    close(server.world_mut());
    assert_eq!(line(&server), Line::Shut);
    let mut all: Vec<&mut App> = guests.iter_mut().collect();
    assert!(until(&mut server, &mut all, 3.0, |_, guests| guests.iter().all(|guest| line(guest) == Line::Lost(Loss::Ended))));
    assert_eq!(heroes(&mut server), 1);
    // Open again in the same process, and a guest who left comes in once more.
    link::host(server.world_mut(), None).unwrap();
    let again = port(&server);
    for _ in 0..2 {
        let guest = &mut guests[0];
        let old: Vec<Entity> = guest.world_mut().query_filtered::<Entity, With<Body>>().iter(guest.world()).collect();
        old.into_iter().for_each(|entity| { guest.world_mut().despawn(entity); });
        link::join(guest.world_mut(), call(again)).unwrap();
        assert!(until(&mut server, &mut [guest], 8.0, |_, guests| joined(guests[0])), "{:?}", line(guest));
        link::close(guest.world_mut());
        assert_eq!(line(guest), Line::Shut);
        assert!(until(&mut server, &mut [guest], 3.0, |server, _| heroes(server) == 1), "the guest's hero stayed");
    }
    // Nobody there.
    link::close(server.world_mut());
    let guest = &mut guests[0];
    link::join(guest.world_mut(), call(again)).unwrap();
    assert!(until(&mut server, &mut [guest], 9.0, |_, guests| matches!(line(guests[0]), Line::Lost(_))));
    assert_eq!(line(guest), Line::Lost(Loss::NoAnswer));
}

#[test]
fn another_version_is_told_so_by_the_line() {
    let _turn = crate::turn();
    let (mut server, _) = check::server();
    let mut client = check::app(7);
    client.world_mut().resource_mut::<ProtocolHasher>().add_custom("newer");
    client.finish();
    client.cleanup();
    check::again(&mut client, port(&server), default());
    assert!(until(&mut server, &mut [&mut client], 8.0, |_, guests| matches!(line(guests[0]), Line::Lost(_))));
    assert_eq!(line(&client), Line::Lost(Loss::Version));
}

#[test]
fn a_code_is_enough_on_one_network_with_no_internet() {
    let _turn = crate::turn();
    let (mut server, _) = check::server();
    // The code is shown at once.
    let Line::Open { code: Some(code), .. } = line(&server) else { panic!("{:?}", line(&server)) };
    let mut client = check::visitor(port(&server), default());
    link::close(client.world_mut());
    assert!(client.world().resource::<Ways>().local && !client.world().resource::<Ways>().internet);
    // As typed by hand.
    link::join(client.world_mut(), Where::Code(format!(" {} ", code.to_lowercase().replace('-', " ")))).unwrap();
    assert!(until(&mut server, &mut [&mut client], 10.0, |_, guests| joined(guests[0])), "{:?}", line(&client));
    // Another code finds nobody, and something that is no code says so at once.
    let mut lost = check::visitor(port(&server), default());
    link::join(lost.world_mut(), Where::Code("nope".into())).unwrap();
    assert_eq!(line(&lost), Line::Lost(Loss::NoAnswer));
    let other = if code.starts_with('A') { "BBBB-BBBB" } else { "AAAA-AAAA" };
    link::join(lost.world_mut(), Where::Code(other.into())).unwrap();
    assert!(until(&mut server, &mut [&mut lost], 30.0, |_, guests| matches!(line(guests[0]), Line::Lost(_))));
    assert_eq!(line(&lost), Line::Lost(Loss::NoAnswer));
}

/// Four heroes in a fight at the camp by the first road: what a guest receives, in kB a second.
#[test]
fn a_fight_at_a_camp_is_light_on_the_line() {
    let _turn = crate::turn();
    use sylva_worldgen::finds::FindKind;
    let (mut server, _) = check::server();
    let mut guests: Vec<App> = (1..=3).map(|id| check::visitor(port(&server), Visitor { id, ..default() })).collect();
    let mut all: Vec<&mut App> = guests.iter_mut().collect();
    assert!(until(&mut server, &mut all, 8.0, |_, guests| guests.iter_mut().all(|guest| joined(guest))));
    let camp = server.world().resource::<Place>().0.home().finds.iter().find(|find| find.kind == FindKind::Camp).unwrap().at;
    let (mut tick, mut sum, mut samples, mut foes) = (0u32, 0.0, 0, 0);
    until(&mut server, &mut all, 60.0, |server, guests| {
        tick += 1;
        let world = server.world_mut();
        if tick % 60 == 1 {
            world.query::<&mut Vitals>().iter_mut(world).for_each(|mut vitals| vitals.health = vitals.health_most);
            if tick % 300 == 1 {
                for (player, mut body) in world.query::<(&Player, &mut Body)>().iter_mut(world) {
                    *body = Body::new(camp + Vec3::new(player.0 as f32 - 1.5, 0.3, 0.0));
                }
            }
        }
        for (player, mut key) in world.query::<(&Player, &mut Intent)>().iter_mut(world) {
            if player.0 == 0 {
                key.walk = Vec2::from_angle((tick / 40) as f32) * 0.5;
                key.attack = tick % 30 == 0;
            }
        }
        guests.iter_mut().for_each(|guest| press(guest, tick));
        if tick > 240 && tick % 60 == 0 {
            sum += guests.iter().map(|guest| traffic(guest.world()).0).sum::<f64>() / guests.len() as f64;
            samples += 1;
            foes = foes.max(world.query::<&foe::Foe>().iter(world).count());
        }
        tick >= 1200
    });
    let each = sum / samples as f64 / 1000.0;
    println!("{foes} foes: a guest receives {each:.1} kB/s, {:?}", guests[0].world().resource::<Reach>().delay);
    assert!(foes >= 4, "no fight");
    assert!(each < 50.0, "{each:.1} kB/s");
}

/// Set for the second process of the tests below, which is the guest.
const CODE: &str = "SYLVA_TEST_CODE";

/// A host and a guest in two processes, by code, with the home network search off so that the
/// code goes the way it would from far away.
fn across_the_internet(relay_only: bool) {
    let ways = Ways { internet: true, local: false, relay_only, ..default() };
    if let Ok(code) = std::env::var(CODE) {
        return visit(code, ways);
    }
    let (mut server, _) = check::server();
    server.insert_resource(ways);
    server.insert_resource(wild::Quiet);
    link::host(server.world_mut(), None).unwrap();
    let Line::Open { code: Some(code), .. } = line(&server) else { panic!("{:?}", line(&server)) };
    let start = Instant::now();
    assert!(until(&mut server, &mut [], 30.0, |server, _| server.world().resource::<Reach>().online), "no relay answered");
    println!("host: reachable after {:?}, code {code}", start.elapsed());
    let name = if relay_only { "by_code_through_a_relay_only" } else { "by_code_over_the_internet" };
    let mut guest = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("line_tests::{name}"), "--ignored", "--nocapture", "--test-threads=1"])
        .env(CODE, &code)
        .spawn()
        .unwrap();
    let mut done = None;
    until(&mut server, &mut [], 60.0, |_, _| {
        done = guest.try_wait().unwrap();
        done.is_some()
    });
    let _ = guest.kill();
    assert!(done.is_some_and(|status| status.success()), "the guest failed");
}

fn visit(code: String, ways: Ways) {
    let mut client = check::visitor(0, default());
    link::close(client.world_mut());
    client.insert_resource(ways);
    let start = Instant::now();
    link::join(client.world_mut(), Where::Code(code)).unwrap();
    // No host beside: only this side is played.
    let mut alone = App::new();
    assert!(until(&mut alone, &mut [&mut client], 30.0, |_, guests| {
        assert!(!matches!(line(guests[0]), Line::Lost(_)), "{:?}", line(guests[0]));
        joined(guests[0])
    }), "not joined");
    println!("guest: joined after {:?}", start.elapsed());
    let mut tick = 0;
    until(&mut alone, &mut [&mut client], 20.0, |_, guests| {
        tick += 1;
        press(guests[0], tick);
        tick >= 600
    });
    let reach = *client.world().resource::<Reach>();
    println!("guest: {} delay {:?} (there and back), {:.1} kB/s", if reach.relayed { "relayed," } else { "direct," }, reach.delay, traffic(client.world()).0 / 1000.0);
    assert!(matches!(line(&client), Line::Joined));
    assert!(reach.relayed || !ways.relay_only, "a direct path where none was allowed");
    link::close(client.world_mut());
}

#[test]
#[ignore = "needs the internet"]
fn by_code_over_the_internet() {
    let _turn = crate::turn();
    across_the_internet(false);
}

#[test]
#[ignore = "needs the internet"]
fn by_code_through_a_relay_only() {
    let _turn = crate::turn();
    across_the_internet(true);
}

#[test]
fn a_guest_is_told_of_a_run_of_the_roots_and_of_their_gifts() {
    use sylva_sim::{region::Regions, roots::{Ask, Delve, Delver, mouth_of}};
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    let clear = Bad { delay: Duration::ZERO, jitter: Duration::ZERO, lost: 0.0, cut: Arc::new(AtomicBool::new(false)) };
    let mut client = check::visitor(through(port(&server), clear), default());
    assert!(until(&mut server, &mut [&mut client], 8.0, |_, guests| joined(guests[0])), "{:?}", line(&client));
    let land = server.world().resource::<Place>().0.terrain;
    server.world_mut().resource_mut::<Regions>().tamed.insert(land.first_tree());
    let at = mouth_of(&land);
    let party: Vec<(Entity, Player)> = server.world_mut().query::<(Entity, &Player)>().iter(server.world()).map(|(who, player)| (who, *player)).collect();
    for (who, _) in &party {
        *server.world_mut().get_mut::<Body>(*who).unwrap() = Body::new(at);
    }
    let host = party.iter().find(|(_, player)| player.0 == 0).expect("the host").0;
    server.world_mut().get_mut::<Intent>(host).unwrap().roots = Some(Ask::Enter(5));
    assert!(until(&mut server, &mut [&mut client], 8.0, |_, guests| {
        let world = guests[0].world_mut();
        world.resource::<Delve>().run.as_ref().is_some_and(|run| run.depth == 1 && run.heroes.len() == 2) && world.query::<&Delver>().iter(world).count() == 2
    }));
}

/// A trial with one flask: the line is cut and found again, then the guest goes home and comes back.
#[test]
fn a_cut_line_keeps_a_guest_in_a_trial_and_going_home_does_not() {
    use sylva_sim::trials::{Hardship, Trials};
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    let cut = Arc::new(AtomicBool::new(false));
    let relay = through(port(&server), Bad { delay: Duration::ZERO, jitter: Duration::ZERO, lost: 0.0, cut: cut.clone() });
    // What their save holds all along: one empty flask of their own.
    let brings = Visitor { id: 9, flasks: 1, ..default() };
    let mut client = check::visitor(relay, brings.clone());
    assert!(until(&mut server, &mut [&mut client], 8.0, |_, guests| joined(guests[0])));
    let home = server.world().resource::<Place>().0.home().id;
    let tree = server.world().resource::<Place>().0.home().heart_tree;
    server.world_mut().resource_mut::<Regions>().tamed.insert(home);
    for (player, mut body, mut vitals) in server.world_mut().query::<(&Player, &mut Body, &mut Vitals)>().iter_mut(server.world_mut()) {
        *body = Body::new(tree + Vec3::new(player.0 as f32 - 0.5, 0.0, 3.0));
        vitals.calm = 100.0;
    }
    until(&mut server, &mut [&mut client], 0.5, |_, _| false);
    for (player, mut intent) in server.world_mut().query::<(&Player, &mut Intent)>().iter_mut(server.world_mut()) {
        if player.0 == 0 {
            intent.trial = Some(Hardship::OneFlask.bit());
        }
    }
    let takes = |app: &App| app.world().resource::<Trials>().running.as_ref().is_some_and(|trial| trial.heroes.contains(&1));
    let empty = |app: &mut App| app.world_mut().query::<(&Player, &Flasks)>().iter(app.world()).find(|(player, _)| player.0 == 1).map(|(_, flasks)| (flasks.used, flasks.most));
    assert!(until(&mut server, &mut [&mut client], 4.0, |_, guests| takes(guests[0])));
    let most = empty(&mut server).unwrap().1;

    cut.store(true, Ordering::Relaxed);
    assert!(until(&mut server, &mut [&mut client], 12.0, |server, guests| heroes(server) == 1 && matches!(line(guests[0]), Line::Lost(_))));
    cut.store(false, Ordering::Relaxed);
    check::again(&mut client, relay, brings.clone());
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, guests| heroes(server) == 2 && joined(guests[0])));
    assert!(takes(&server));
    assert_eq!(empty(&mut server), Some((most - 1, most)), "what was left, not what the save holds");
    assert!(until(&mut server, &mut [&mut client], 4.0, |_, guests| takes(guests[0])), "they see that they are in");

    close(client.world_mut());
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, _| heroes(server) == 1));
    assert!(!takes(&server), "they chose to go");
    check::again(&mut client, relay, brings);
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, guests| heroes(server) == 2 && joined(guests[0])));
    until(&mut server, &mut [&mut client], 0.5, |_, _| false);
    assert!(!takes(&server) && !takes(&client), "and are told that they are out");
    assert!(server.world().resource::<Trials>().running.is_some(), "the host goes on");
    assert_eq!(empty(&mut server).map(|(used, _)| used), Some(1));
    close(client.world_mut());
    close(server.world_mut());
}

#[test]
fn a_guest_turns_the_wheel_of_a_temple_pushes_its_pad_and_rides_it() {
    use sylva_sim::places::temple::{Flow, Sluice};
    use sylva_worldgen::{Character, temple::{HIGH, LOW, PAD, UPPER}};
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    let clear = Bad { delay: Duration::from_millis(40), jitter: Duration::ZERO, lost: 0.0, cut: Arc::new(AtomicBool::new(false)) };
    let mut client = check::visitor(through(port(&server), clear), default());
    assert!(until(&mut server, &mut [&mut client], 8.0, |_, guests| joined(guests[0])), "{:?}", line(&client));
    let land = server.world().resource::<Place>().0.terrain;
    let id = land.first_of(Character::Lakes).expect("there are lakes");
    let great = land.great(id).expect("and a temple there");
    for app in [&mut server, &mut client] {
        app.world_mut().resource_mut::<Place>().0.follow(&[great.at.xz(), land.heart(id)]);
    }
    // In the frame of the temple as it is not mirrored.
    let s = -great.halls[1].cells[0].x.signum();
    let at = |u: f32, v: f32, y: f32| {
        let p = great.world(Vec2::new(s * u, v));
        Vec3::new(p.x, great.at.y + y, p.y)
    };
    let me = client.world().resource::<Me>().0;
    let party: Vec<(Entity, Player)> = server.world_mut().query::<(Entity, &Player)>().iter(server.world()).map(|(who, player)| (who, *player)).collect();
    let host = party.iter().find(|(_, player)| player.0 == 0).expect("the host").0;
    let guest = party.iter().find(|(_, player)| *player == me).expect("the guest").0;
    let put = |server: &mut App, who: Entity, p: Vec3| *server.world_mut().get_mut::<Body>(who).unwrap() = Body::new(p);
    let mine = |app: &mut App| app.world_mut().query::<(&Player, &Body)>().iter(app.world()).find(|(player, _)| **player == me).map(|(_, body)| body.at).unwrap();
    let flow = |app: &mut App| app.world_mut().query::<&Flow>().iter(app.world()).next().copied();
    let key = |client: &mut App, f: &dyn Fn(&mut Intent)| {
        for (player, mut intent) in client.world_mut().query::<(&Player, &mut Intent)>().iter_mut(client.world_mut()) {
            if *player == me {
                f(&mut intent);
            }
        }
    };
    put(&mut server, host, at(0.0, -8.0, LOW + PAD));
    put(&mut server, guest, at(0.0, -12.5, UPPER));
    assert!(until(&mut server, &mut [&mut client], 5.0, |_, guests| flow(guests[0]).is_some() && mine(guests[0]).distance(at(0.0, -12.5, UPPER)) < 0.5), "the temple wakes on both sides");

    // The guest turns the wheel, and the host rides up.
    key(&mut client, &|intent| intent.reach_out = true);
    assert!(until(&mut server, &mut [&mut client], 10.0, |server, guests| {
        let top = great.at.y + UPPER;
        flow(guests[0]).is_some_and(|flow| (flow.level[0] - HIGH).abs() < 0.01) && (server.world().get::<Body>(host).unwrap().at.y - top).abs() < 0.1
    }), "the water did not rise for both");

    // The guest on the pad while the host lowers it: ridden down without a fall.
    put(&mut server, guest, at(0.5, -8.0, UPPER));
    put(&mut server, host, at(0.0, -12.5, UPPER));
    until(&mut server, &mut [&mut client], 1.0, |_, _| false);
    server.world_mut().get_mut::<Intent>(host).unwrap().reach_out = true;
    let mut apart: f32 = 0.0;
    assert!(until(&mut server, &mut [&mut client], 10.0, |server, guests| {
        let (there, here) = (server.world().get::<Body>(guest).unwrap().at, mine(guests[0]));
        apart = apart.max((there.y - here.y).abs());
        flow(guests[0]).is_some_and(|flow| (flow.level[0] - LOW).abs() < 0.01) && (here.y - great.at.y - LOW - PAD).abs() < 0.1
    }), "the guest was not carried down");
    assert!(apart < 0.4, "the ride jumps by {apart}");

    // The guest pushes at a wall of the second hall from its terrace: neither side lets them up,
    // though the guest moves their own hero before the host has said anything.
    put(&mut server, guest, at(-9.0, 2.5, UPPER));
    until(&mut server, &mut [&mut client], 1.0, |_, _| false);
    let at_wall = great.world(Vec2::new(s, 0.0)) - great.at.xz();
    key(&mut client, &|intent| intent.walk = at_wall);
    let mut highest: f32 = 0.0;
    until(&mut server, &mut [&mut client], 3.0, |server, guests| {
        let (here, there) = (mine(guests[0]), server.world().get::<Body>(guest).unwrap().at);
        if here.y.max(there.y) > great.at.y + UPPER + 0.3 && highest <= great.at.y + UPPER + 0.3 { println!("guest {:?} {} host {:?} {}", great.local(here.xz()) * Vec2::new(s, 1.0), here.y - great.at.y, great.local(there.xz()) * Vec2::new(s, 1.0), there.y - great.at.y); }
        highest = highest.max(here.y).max(there.y);
        false
    });
    key(&mut client, &|intent| intent.walk = Vec2::ZERO);
    assert!(highest < great.at.y + UPPER + 0.3, "climbed to {}", highest - great.at.y);

    // Ridden sideways too: the guest on the pad of the second hall, which the host sends on.
    put(&mut server, guest, at(-2.0, 2.5, LOW + PAD));
    put(&mut server, host, at(-5.4, 2.5, 1.25));
    until(&mut server, &mut [&mut client], 1.0, |_, _| false);
    let way = great.world(Vec2::new(s, 0.0)) - great.at.xz();
    server.world_mut().get_mut::<Intent>(host).unwrap().face = Some(way);
    until(&mut server, &mut [&mut client], 0.7, |_, _| false);
    server.world_mut().get_mut::<Intent>(host).unwrap().attack = true;
    let to = at(2.0, 2.5, LOW + PAD);
    let mut apart: f32 = 0.0;
    let mut jumped: f32 = 0.0;
    let mut last = mine(&mut client);
    assert!(until(&mut server, &mut [&mut client], 8.0, |server, guests| {
        let (there, here) = (server.world().get::<Body>(guest).unwrap().at, mine(guests[0]));
        apart = apart.max(there.xz().distance(here.xz()));
        jumped = jumped.max(here.xz().distance(last.xz()));
        last = here;
        here.distance(to) < 0.3 && there.distance(to) < 0.3
    }), "the guest was not carried across: {} {}", mine(&mut client), to);
    println!("sideways: {apart} apart at most, {jumped} in one frame");
    assert!(jumped < 0.4, "the ride jumps by {jumped}");
    server.world_mut().get_mut::<Intent>(host).unwrap().attack = false;
    // And back, for what follows.
    let back = server.world_mut().query_filtered::<Entity, With<Sluice>>().single(server.world()).unwrap();
    server.world_mut().get_mut::<Sluice>(back).unwrap().pads[1] = 0;
    until(&mut server, &mut [&mut client], 2.0, |_, _| false);

    // From the walk of the second hall, a blow of the guest sends the pad on.
    put(&mut server, guest, at(-5.4, 2.5, 1.25));
    until(&mut server, &mut [&mut client], 1.0, |_, _| false);
    key(&mut client, &|intent| intent.face = Some(way));
    until(&mut server, &mut [&mut client], 0.7, |_, _| false);
    key(&mut client, &|intent| intent.attack = true);
    assert!(until(&mut server, &mut [&mut client], 5.0, |_, guests| {
        let world = guests[0].world_mut();
        world.query::<&Sluice>().iter(world).any(|sluice| sluice.pads[1] == 1)
    }), "the pad did not move");
}
