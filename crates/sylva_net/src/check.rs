//! Two copies of the game on this computer, each with its own entities and clock: what the tests
//! and `--monkey coop` start them with and compare them by.
use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use bevy_replicon::shared::server_entity_map::ServerEntityMap;
use std::time::Duration;

const STEP: Duration = Duration::from_nanos(16_666_667);
pub const SEED: i32 = 2024;

fn app(seed: i32) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .insert_resource(Place(sylva_worldgen::World::new(seed)));
    app
}

fn home_hero(world: &mut World) {
    let at = world.resource::<Place>().0.home().steps[0].at;
    world.spawn((Player(0), Body::new(at + Vec3::Z * 2.0), Vitals::hero(at), Arms::hero(), Fighter::new(Side::Heroes)));
}

/// A host with nothing to draw, its hero on the first road. It listens on a free port.
pub fn server() -> (App, u16) {
    let mut server = app(SEED);
    server.add_plugins(SimPlugin);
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

    fn run(server: &mut App, client: &mut App, frames: usize) {
        for _ in 0..frames {
            server.update();
            client.update();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_guest_sees_the_hosts_world_and_hears_it_end() {
        let (mut server, port) = server();
        let mut brings = Visitor::default();
        brings.health_most = 160.0;
        let mut client = visitor(port, brings);
        run(&mut server, &mut client, 40);
        // Still, so that everything has arrived.
        for _ in 0..20 { client.update(); }
        let wrong = differences(server.world_mut(), client.world_mut());
        assert!(wrong.is_empty(), "{wrong:?}");
        let (hero, vitals) = server.world_mut().query::<(Entity, &Player, &Vitals)>().iter(server.world())
            .find(|(_, p, _)| p.0 == 1).map(|(id, _, vitals)| (id, *vitals)).unwrap();
        assert_eq!(vitals.health_most, 160.0);
        // A message about a hero speaks of the guest's own entity for it.
        server.world_mut().write_message(risk::Rested { who: hero });
        server.update();
        client.update();
        let event = client.world().resource::<Messages<risk::Rested>>().iter_current_update_messages().next().unwrap();
        assert_ne!(event.who, hero);
        assert_eq!(client.world().get::<Player>(event.who), Some(&Player(1)));
        stop(server.world_mut());
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
        run(&mut server, &mut client, 30);
        assert_eq!(client.world().resource::<Left>().0, "The host ended the game.");
    }

    #[test]
    fn another_version_is_turned_away() {
        let (mut server, port) = server();
        let mut client = app(7);
        protocol(&mut client, false);
        // As if it came from an older build.
        client.world_mut().resource_mut::<ProtocolHasher>().add_custom("older");
        client.insert_resource(Me(Player(u8::MAX))).insert_resource(Guest(Visitor::default()))
            .add_observer(|_: On<ProtocolMismatch>, mut commands: Commands| commands.insert_resource(Left("version")));
        link::open(&mut client, Ok(format!("127.0.0.1:{port}").parse().unwrap())).unwrap();
        client.finish();
        client.cleanup();
        run(&mut server, &mut client, 40);
        assert_eq!(client.world().resource::<Left>().0, "version");
        assert_eq!(server.world_mut().query::<&Player>().iter(server.world()).count(), 1);
    }
}
