//! The named items worn by a guest, on a link as far and as bad as a friend's: what the lily boots
//! do under their own prediction, and what both windows are told of the others.

use super::*;
use crate::{check, lean::Sent, line_tests::{Bad, joined, port, through, until}};
use std::{sync::{Arc, atomic::AtomicBool}, time::Duration};
use sylva_sim::{
    arms::{Gear, Knack, Rank},
    fight::Side,
    magic::Blast,
    movement::on_water,
    named::{Chime, Chimed, SHELL_AT},
    spell::Dodged,
    wear::{Piece, Wear},
};
use sylva_worldgen::{World as Land, terrain::WATER_LEVEL};

/// 150 ms there and back, and one packet in twenty lost.
fn far(port: u16) -> u16 {
    through(port, Bad { delay: Duration::from_millis(75), jitter: Duration::from_millis(10), lost: 0.05, cut: Arc::new(AtomicBool::new(false)) })
}

fn guest_of(app: &mut App, me: Player) -> Entity {
    app.world_mut().query::<(Entity, &Player)>().iter(app.world()).find(|(_, player)| **player == me).expect("the guest").0
}

fn mine(app: &mut App, me: Player) -> Body {
    let who = guest_of(app, me);
    *app.world().get::<Body>(who).unwrap()
}

fn keys(app: &mut App, me: Player, f: impl Fn(&mut Intent)) {
    let who = guest_of(app, me);
    f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
}

/// A dry shore with water running on from it for `long` metres, all of it open: where to stand,
/// and which way the water lies.
fn lake(land: &mut Land, long: f32) -> (Vec3, Vec2) {
    let terrain = land.terrain;
    let near = (-6..=6).flat_map(|x| (-6..=6).map(move |y| sylva_worldgen::RegionId::new(x, y)));
    let mut regions: Vec<_> = near.collect();
    regions.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    for id in regions {
        let heart = terrain.heart(id);
        for i in 0..6000 {
            let shore = heart + Vec2::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 1.6;
            let ground = terrain.surface(shore.x, shore.y);
            if !(WATER_LEVEL + 0.2..WATER_LEVEL + 1.0).contains(&ground) {
                continue;
            }
            for turn in 0..16 {
                let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 16.0);
                let wet = |t: f32| {
                    let p = shore + way * t;
                    terrain.surface(p.x, p.y) < WATER_LEVEL - 0.15
                };
                if !(3..=(long * 2.0) as usize).all(|i| wet(i as f32 * 0.5)) {
                    continue;
                }
                land.follow(&[shore]);
                // Nothing to walk into on the way, and nothing else to stand on.
                let open = (0..=(long * 2.0) as usize).all(|i| {
                    let p = shore + way * (i as f32 * 0.5);
                    !land.blocked(p, 0.8) && land.floor(p.x, p.y, 8.0) < WATER_LEVEL + 1.1 && (i < 3 || on_water(land, p))
                });
                if open {
                    return (Vec3::new(shore.x, ground, shore.y), way);
                }
            }
        }
    }
    panic!("no lake with a shore");
}

/// The most a hero moved in one frame, over the ground and up or down.
#[derive(Default, Debug)]
struct Jumps {
    along: f32,
    up: f32,
    last: Option<Vec3>,
}

impl Jumps {
    fn saw(&mut self, at: Vec3) {
        if let Some(last) = self.last.replace(at) {
            self.along = self.along.max(at.xz().distance(last.xz()));
            self.up = self.up.max((at.y - last.y).abs());
        }
    }
}

#[test]
fn a_guest_runs_over_a_lake_sinks_and_comes_ashore_without_a_jump() {
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    let mut client = check::visitor(far(port(&server)), default());
    assert!(until(&mut server, &mut [&mut client], 10.0, |_, guests| joined(guests[0])));
    let me = client.world().resource::<Me>().0;
    let guest = guest_of(&mut server, me);
    let (shore, way) = lake(&mut server.world_mut().resource_mut::<Place>().0, 14.0);
    client.world_mut().resource_mut::<Place>().0.follow(&[shore.xz()]);
    server.world_mut().get_mut::<Arms>(guest).unwrap().outfit.put(Piece::plain(Wear::LilyBoots));
    *server.world_mut().get_mut::<Body>(guest).unwrap() = Body::new(shore);
    assert!(until(&mut server, &mut [&mut client], 6.0, |_, guests| {
        let body = mine(guests[0], me);
        body.lily && body.at.distance(shore) < 0.3
    }), "the guest is not on the shore with their boots: {:?}", mine(&mut client, me).at);

    // A run on the shore's own side of the water first, to know what a step is.
    let back = -way;
    let mut dry = Jumps::default();
    let step = |server: &mut App, client: &mut App, seconds: f32, walk: Vec2, jumps: &mut Jumps, done: &dyn Fn(Body) -> bool| {
        keys(client, me, |intent| (intent.walk, intent.run) = (walk, true));
        let came = until(server, &mut [client], seconds, |_, guests| {
            let body = mine(guests[0], me);
            jumps.saw(body.at);
            done(body)
        });
        keys(client, me, |intent| (intent.walk, intent.run) = (Vec2::ZERO, false));
        came
    };
    step(&mut server, &mut client, 1.2, back, &mut dry, &|_| false);
    step(&mut server, &mut client, 1.2, way, &mut dry, &|body| (body.at - shore).xz().dot(way) > 0.0);

    // Out over the water, on top of it.
    let mut wet = Jumps::default();
    let out = |body: Body| (body.at - shore).xz().dot(way);
    let mut lowest = f32::MAX;
    assert!(step(&mut server, &mut client, 5.0, way, &mut wet, &|body| out(body) > 9.0), "never got out: {}", out(mine(&mut client, me)));
    let body = mine(&mut client, me);
    assert!((body.at.y - WATER_LEVEL).abs() < 0.1, "the guest runs at {} and the water is at {WATER_LEVEL}", body.at.y);
    // Standing still, they sink.
    until(&mut server, &mut [&mut client], 2.0, |_, guests| {
        let body = mine(guests[0], me);
        wet.saw(body.at);
        lowest = lowest.min(body.at.y);
        false
    });
    assert!(lowest < WATER_LEVEL - 0.1, "never sank: {lowest}");
    let (there, here) = (server.world().get::<Body>(guest).unwrap().at, mine(&mut client, me).at);
    assert!(there.distance(here) < 0.3, "host {there}, guest {here}");
    // And back to the shore, wading or running as the depth lets them.
    assert!(step(&mut server, &mut client, 9.0, back, &mut wet, &|body| out(body) < 0.0 && body.at.y > WATER_LEVEL), "never came ashore: {} at {}", out(mine(&mut client, me)), mine(&mut client, me).at.y);
    until(&mut server, &mut [&mut client], 1.5, |_, guests| {
        wet.saw(mine(guests[0], me).at);
        false
    });
    let (there, here) = (server.world().get::<Body>(guest).unwrap().at, mine(&mut client, me).at);
    assert!(there.distance(here) < 0.3, "host {there}, guest {here}");
    println!("on land {dry:?}, on the lake {wet:?}");
    // A frame may hold two ticks of a run, and a step up is half a metre.
    assert!(wet.along <= dry.along.max(0.3) + 0.05, "over the ground: {} against {}", wet.along, dry.along);
    assert!(wet.up <= dry.up.max(0.55) + 0.05, "up or down: {} against {}", wet.up, dry.up);
    close(client.world_mut());
    close(server.world_mut());
}

/// What a window has been told of, once for each chime.
fn hear(app: &mut App, heard: &mut Vec<(Entity, Chime)>) {
    let world = app.world_mut();
    for (chime, news) in world.query::<(Entity, &Chimed)>().iter(world) {
        if !heard.iter().any(|(had, _)| *had == chime) {
            heard.push((chime, news.chime));
        }
    }
}

fn kinds(heard: &[(Entity, Chime)], of: fn(&Chime) -> bool) -> usize {
    heard.iter().filter(|(_, chime)| of(chime)).count()
}

#[test]
fn both_windows_see_a_guests_shell_second_strike_light_and_landing() {
    let _turn = crate::turn();
    let (mut server, _) = check::far_server();
    server.insert_resource(wild::Quiet);
    let mut client = check::visitor(far(port(&server)), default());
    assert!(until(&mut server, &mut [&mut client], 10.0, |_, guests| joined(guests[0])));
    let me = client.world().resource::<Me>().0;
    let guest = guest_of(&mut server, me);
    let start = server.world().get::<Body>(guest).unwrap().at;
    let weapon = |server: &mut App, knack: Knack| {
        let mut arms = server.world_mut().get_mut::<Arms>(guest).unwrap();
        arms.gear = Gear { rank: Rank::Rare, knack: Some(knack), ..arms.gear };
    };
    let (mut host, mut theirs) = (Vec::new(), Vec::new());
    let mut watch = |server: &mut App, client: &mut App, seconds: f32, host: &mut Vec<_>, theirs: &mut Vec<_>| {
        until(server, &mut [client], seconds, |server, guests| {
            hear(server, host);
            hear(guests[0], theirs);
            false
        });
    };
    let both = |host: &[(Entity, Chime)], theirs: &[(Entity, Chime)], of: fn(&Chime) -> bool, what: &str| {
        assert_eq!((kinds(host, of), kinds(theirs, of)), (1, 1), "{what}: on the host and on the guest");
    };

    // A heavy attack of a Late Sting, asked for by the guest.
    weapon(&mut server, Knack::LateSting);
    watch(&mut server, &mut client, 1.0, &mut host, &mut theirs);
    keys(&mut client, me, |intent| intent.heavy = true);
    watch(&mut server, &mut client, 3.0, &mut host, &mut theirs);
    both(&host, &theirs, |c| *c == Chime::Waits, "the sting waits");
    both(&host, &theirs, |c| *c == Chime::Stings, "the sting strikes");

    // A perfect dodge leaves a light. The dodge itself is the host's word.
    weapon(&mut server, Knack::Wandering);
    watch(&mut server, &mut client, 0.5, &mut host, &mut theirs);
    let at = server.world().get::<Body>(guest).unwrap().at;
    server.world_mut().write_message(Dodged { by: guest, at, whom: guest });
    watch(&mut server, &mut client, 0.8, &mut host, &mut theirs);
    both(&host, &theirs, |c| *c == Chime::Lit, "the light");
    // Its body stands on both sides, can't be hurt, is nobody's hero, and is not told of again.
    let light = server.world_mut().query_filtered::<Entity, With<sylva_sim::named::Wanderlight>>().single(server.world()).expect("a light");
    let said = server.world().entity(light).get_ref::<Sent<Fighter>>().expect("told of").last_changed();
    watch(&mut server, &mut client, 0.5, &mut host, &mut theirs);
    assert_eq!(server.world().entity(light).get_ref::<Sent<Fighter>>().unwrap().last_changed(), said, "the light's fighter is sent again");
    let remote = client.world().resource::<bevy_replicon::shared::server_entity_map::ServerEntityMap>().to_client()[&light];
    let seen = client.world().get::<Fighter>(remote).expect("on the guest too");
    assert!(format!("{seen:?}").contains("mercy: inf"), "{seen:?}");
    assert!(client.world().get::<Player>(remote).is_none(), "a window draws a hero only for a player");
    watch(&mut server, &mut client, 2.5, &mut host, &mut theirs);
    both(&host, &theirs, |c| *c == Chime::Burst, "the burst");
    assert!(client.world().get_entity(remote).is_err(), "the light's body stays on the guest");

    // A landing from a glide.
    weapon(&mut server, Knack::RamsFall);
    watch(&mut server, &mut client, 0.5, &mut host, &mut theirs);
    let high = Body { gliding: true, grounded: false, ..Body::new(start + Vec3::Y * 7.0) };
    *server.world_mut().get_mut::<Body>(guest).unwrap() = high;
    watch(&mut server, &mut client, 6.0, &mut host, &mut theirs);
    both(&host, &theirs, |c| matches!(c, Chime::Lands(_)), "the landing");

    // A blow that leaves them nearly dead shuts the shell.
    server.world_mut().get_mut::<Arms>(guest).unwrap().outfit.put(Piece::plain(Wear::EggshellCloak));
    watch(&mut server, &mut client, 1.0, &mut host, &mut theirs);
    let at = server.world().get::<Body>(guest).unwrap().at;
    server.world_mut().spawn(Blast::new(guest, Side::Foes, default(), at, 10_000.0));
    let mut shut = false;
    until(&mut server, &mut [&mut client], 1.5, |server, guests| {
        hear(server, &mut host);
        hear(guests[0], &mut theirs);
        let theirs = guest_of(guests[0], me);
        shut |= guests[0].world().get::<Fighter>(theirs).unwrap().boons.shelled > 0.0;
        false
    });
    both(&host, &theirs, |c| *c == Chime::Shell, "the shell");
    assert!(shut, "the guest never knew they were shut in");
    let vitals = *server.world().get::<Vitals>(guest).unwrap();
    assert!(vitals.health > 0.0 && vitals.health <= vitals.health_most * SHELL_AT, "{}", vitals.health);
    close(client.world_mut());
    close(server.world_mut());
}
