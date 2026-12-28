//! Two actual UDP peers, with independent entity allocators and clocks.
use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use bevy_replicon::shared::server_entity_map::ServerEntityMap;
use std::time::{Duration, Instant};

const STEP: Duration = Duration::from_nanos(16_666_667);
const SEED: i32 = 2024;

fn app(seed: i32) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .insert_resource(Place(sylva_worldgen::World::new(seed)));
    app
}

pub fn server() -> (App, u16) {
    let mut server = app(SEED);
    server.add_plugins(SimPlugin);
    let port = host(&mut server, 0, SEED).unwrap();
    let at = server.world().resource::<Place>().0.home().steps[0].at;
    server.world_mut().spawn((Player(0), Body::new(at + Vec3::Z * 2.0), Vitals::hero(at), Arms::hero(), Fighter::new(Side::Heroes)));
    server.finish();
    server.cleanup();
    (server, port)
}

fn visitor(port: u16) -> App {
    let mut client = app(7);
    join(&mut client, &format!("127.0.0.1:{port}"), Arms::hero()).unwrap();
    for _ in 0..23 { client.world_mut().spawn_empty(); }
    client.finish();
    client.cleanup();
    client
}

fn compare(server: &mut World, client: &mut World) {
    assert_eq!(client.resource::<Place>().0.terrain.seed, SEED);
    let mut actors = client.query::<(&Vitals, Option<&Player>, Option<&foe::Foe>)>();
    let map = client.resource::<ServerEntityMap>();
    let mut count = 0;
    let mut heroes = 0;
    for (id, health, player, foe) in server.query::<(Entity, &Vitals, Option<&Player>, Option<&foe::Foe>)>().iter(server) {
        let local = map.to_client()[&id];
        let (other, who, kind) = actors.get(client, local).unwrap();
        assert_eq!(player, who);
        assert_eq!(foe.map(|f| f.0), kind.map(|f| f.0));
        assert!((health.health - other.health).abs() < 0.01, "health differs on {id}");
        count += 1;
        heroes += usize::from(player.is_some());
    }
    assert_eq!(heroes, 2);
    assert_eq!(count, actors.iter(client).count());
    assert!(count > heroes);
    for (&remote, &local) in map.to_client() {
        assert!(server.entities().contains(remote) && client.entities().contains(local), "orphan {remote} -> {local}");
    }
}

fn keys(world: &mut World, frame: usize) -> usize {
    let local = world.resource::<Me>().0;
    let Some((_, mut key)) = world.query::<(&Player, &mut Intent)>().iter_mut(world).find(|(p, _)| **p == local) else { return 0 };
    let dice = sylva_worldgen::noise::hash((frame / 30) as i32, local.0 as i32, 18);
    let walk = Vec2::from_angle(dice * std::f32::consts::TAU);
    *key = Intent { walk: walk * 0.45, face: Some(walk), attack: frame % 21 == 1,
        roll: frame % 169 == 31, jump: frame % 107 == 29, heavy: frame % 132 == 80, ..default() };
    presses(&key)
}

fn presses(key: &Intent) -> usize {
    [key.attack, key.roll, key.jump, key.heavy].into_iter().filter(|b| *b).count()
}

#[derive(Resource, Default)]
struct Count(usize);

fn count(mut total: ResMut<Count>, guests: Query<&Intent, With<Owner>>) {
    total.0 += guests.iter().map(presses).sum::<usize>();
}

pub fn run() {
    let (mut server, port) = server();
    server.init_resource::<Count>().add_systems(FixedUpdate, count.after(input::play).before(SimSystems));
    let mut sent = 0;
    let mut cost = Duration::ZERO;
    let mut traffic = (0.0, 0.0, 0);
    for visit in 0..2 {
        let mut client = visitor(port);
        let start = Instant::now();
        for frame in 0..1200 {
            if frame < 1180 {
                keys(server.world_mut(), frame);
                sent += keys(client.world_mut(), frame);
            }
            let now = Instant::now();
            server.update();
            if frame >= 120 { cost += now.elapsed(); }
            client.update();
            if frame >= 120 {
                let rates = client.world().resource::<ClientStats>();
                traffic.0 += rates.received_bps;
                traffic.1 += rates.sent_bps;
                traffic.2 += 1;
            }
            if frame % 120 == 119 { compare(server.world_mut(), client.world_mut()); }
            std::thread::sleep((start + STEP * (frame as u32 + 1)).saturating_duration_since(Instant::now()));
        }
        assert_eq!(server.world().resource::<Count>().0, sent);
        leave(client.world_mut());
        for _ in 0..12 { server.update(); }
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
        println!("Visit {} ended, {sent} presses used once.", visit + 1);
    }
    let samples = traffic.2 as f64;
    println!("Guest received {:.1} kB/s, sent {:.1} kB/s. Host simulation and networking {:.3} ms/frame.",
        traffic.0 / samples / 1000.0, traffic.1 / samples / 1000.0, cost.as_secs_f64() * 1000.0 / samples);
    println!("still together");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_refers_to_the_local_hero() {
        let (mut server, port) = server();
        let mut client = visitor(port);
        for _ in 0..30 { server.update(); client.update(); }
        compare(server.world_mut(), client.world_mut());
        let hero = server.world_mut().query::<(Entity, &Player)>().iter(server.world()).find(|(_, p)| p.0 == 1).unwrap().0;
        server.world_mut().write_message(risk::Rested { who: hero });
        server.update();
        client.update();
        let event = client.world().resource::<Messages<risk::Rested>>().iter_current_update_messages().next().unwrap();
        assert_ne!(event.who, hero);
        assert_eq!(client.world().get::<Player>(event.who), Some(&Player(1)));
    }
}
