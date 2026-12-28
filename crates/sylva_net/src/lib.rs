//! A host runs the usual simulation. A guest only sends keys and draws its replica.
mod input;
mod lean;
pub mod link;
mod replica;
mod smooth;
pub mod check;
#[cfg(test)]
mod line_tests;

/// The tests that play two copies against the clock take turns: side by side they cannot keep
/// its pace, and a late frame looks like a bad line.
#[cfg(test)]
fn turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};
use sylva_sim::{*, arms::Arms, fight::{Fighter, Side, Vitals}, mastery::Mastery};
pub use link::{PORT, close as leave};

/// The most health a visitor can bring.
const HEALTH_MOST: f32 = 400.0;
/// Bump for incompatible changes even when the registered type names stay the same.
const PROTOCOL: u32 = 1;

#[derive(Resource, Clone, Copy)]
pub struct Me(pub Player);

/// Present in a guest's app: it runs none of the rules and saves nothing.
#[derive(Resource)]
pub struct Guest(Visitor);

/// What a guest brings along from their own journey.
#[derive(Clone, Serialize, Deserialize)]
pub struct Visitor {
    pub arms: Arms,
    pub health_most: f32,
    pub mastery: Mastery,
}

impl Default for Visitor {
    fn default() -> Self {
        Self { arms: Arms::hero(), health_most: Vitals::hero(Vec3::ZERO).health_most, mastery: default() }
    }
}

#[derive(Resource)]
pub struct Left(pub &'static str);

#[derive(Resource, Serialize, Deserialize)]
pub struct Seed(pub i32);

#[derive(Message, Serialize, Deserialize)]
struct Join(Visitor);

#[derive(Message, Serialize, Deserialize)]
struct Welcome(Player);

#[derive(Component)]
struct Owner(Entity);

#[derive(Component, Default, PartialEq, Serialize, Deserialize)]
struct Ack(u64);

#[derive(SystemSet, Hash, Debug, PartialEq, Eq, Clone)]
pub struct Received;

fn protocol(app: &mut App) {
    app.add_plugins(replica::replicon())
        .add_client_message::<Join>(Channel::Ordered)
        .add_client_message::<input::Keys>(Channel::Unreliable)
        .add_server_message::<Welcome>(Channel::Ordered)
        .replicate::<Ack>()
        .replicate_resource::<Seed>();
    app.world_mut().resource_mut::<ProtocolHasher>().add_custom((env!("CARGO_PKG_VERSION"), PROTOCOL));
    replica::install(app);
    link::plugin(app);
    app.add_systems(PreUpdate, lost.run_if(resource_changed::<link::Line>).after(ClientSystems::Receive));
}

fn lost(line: Res<link::Line>, mut commands: Commands) {
    if let link::Line::Lost(why) = *line {
        commands.insert_resource(Left(match why {
            link::Loss::Ended => "The host ended the game.",
            link::Loss::Version => "You and the host need the same version of Sylva.",
            link::Loss::Cut => "The connection to the host was lost.",
            link::Loss::NoAnswer | link::Loss::Full => "No game answered at that address, or it is already full.",
        }));
    }
}

/// Install after SimPlugin. Port zero asks the OS for a free port.
pub fn host(app: &mut App, port: u16, seed: i32) -> Result<u16, Box<dyn std::error::Error>> {
    protocol(app);
    app.insert_resource(Me(Player(0))).insert_resource(Seed(seed))
        .add_systems(PreUpdate, (admit, input::receive).chain().after(ServerSystems::Receive))
        .add_systems(FixedUpdate, input::play.before(SimSystems))
        .add_systems(FixedPostUpdate, acknowledge);
    link::host(app.world_mut(), (port != 0).then_some(port))?;
    match app.world().resource::<link::Line>() {
        link::Line::Open { port, .. } => Ok(*port),
        _ => Err("the game was not opened".into()),
    }
}

pub fn join(app: &mut App, address: &str, visitor: Visitor) -> Result<(), Box<dyn std::error::Error>> {
    protocol(app);
    app.insert_resource(Me(Player(u8::MAX))).insert_resource(Guest(visitor))
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
        .init_resource::<loot::Luck>()
        .init_resource::<input::History>()
        .add_observer(|_: On<ProtocolMismatch>, mut commands: Commands| {
            commands.insert_resource(Left("You and the host need the same version of Sylva."));
        })
        .add_systems(OnEnter(ClientState::Connected), |guest: Res<Guest>, mut hello: MessageWriter<Join>| {
            hello.write(Join(guest.0.clone()));
        })
        .add_systems(PreUpdate, (welcome, smooth::fighters).after(ClientSystems::Receive).in_set(Received))
        .add_systems(FixedUpdate, (input::send, smooth::predict, smooth::others, smooth::swings).chain());
    link::join(app.world_mut(), link::Where::Direct(address.parse()?))?;
    Ok(())
}

fn admit(
    mut commands: Commands, mut arrivals: MessageReader<FromClient<Join>>,
    clients: Query<(), With<AuthorizedClient>>, heroes: Query<(Entity, &Player, &Body, Option<&Owner>)>,
    mut answers: MessageWriter<ToClients<Welcome>>, mut close: MessageWriter<DisconnectRequest>,
) {
    let mut taken = Vec::new();
    let mut home = None;
    for (id, player, body, owner) in &heroes {
        if let Some(owner) = owner {
            if !clients.contains(owner.0) {
                commands.entity(id).despawn();
            } else {
                taken.push((owner.0, player.0));
            }
        } else if player.0 == 0 {
            home = Some(body.at);
        }
    }
    for request in arrivals.read() {
        let Some(client) = request.client_id.entity() else { continue };
        if !clients.contains(client) || taken.iter().any(|(id, _)| *id == client) { continue }
        let Some(n) = (1..=3).find(|n| !taken.iter().any(|(_, i)| i == n)) else { continue };
        let visitor = &request.message.0;
        let (Some(at), Some(arms), Some(mastery), true) = (home, input::equipment(&visitor.arms), input::learnt(&visitor.mastery), visitor.health_most.is_finite()) else {
            close.write(DisconnectRequest { client });
            continue;
        };
        taken.push((client, n));
        let mut vitals = Vitals::hero(at);
        vitals.health_most = visitor.health_most.clamp(vitals.health_most, HEALTH_MOST);
        vitals.health = vitals.health_most;
        commands.spawn((Player(n), Body::new(at), arms, mastery, Fighter::new(Side::Heroes), vitals,
            Owner(client), input::Queue::default(), Ack::default()));
        answers.write(ToClients { targets: SendTargets::Single(request.client_id), message: Welcome(Player(n)) });
    }
}

fn acknowledge(mut heroes: Query<(&input::Queue, &mut Ack)>) {
    for (queue, mut ack) in &mut heroes {
        ack.set_if_neq(Ack(queue.used));
    }
}

/// The host ends the session: the guests are told, and their heroes leave the world. Returning
/// to the title ends it, even if a different journey is opened later in the same process.
pub fn stop(world: &mut World) {
    link::close(world);
    let gone: Vec<Entity> = world.query_filtered::<Entity, With<Owner>>().iter(world).collect();
    for hero in gone {
        world.despawn(hero);
    }
}

/// Bytes a second a guest receives and sends.
pub fn traffic(world: &World) -> (f64, f64) {
    world.get_resource::<ClientStats>().map_or((0.0, 0.0), |stats| (stats.received_bps, stats.sent_bps))
}

/// Keys pressed by guests since they joined, as used by the host or as sent by this guest.
pub fn presses(world: &mut World) -> u64 {
    match world.get_resource::<input::History>() {
        Some(history) => history.presses,
        None => world.query::<&input::Queue>().iter(world).map(|queue| queue.presses).sum(),
    }
}

fn welcome(mut me: ResMut<Me>, mut replies: MessageReader<Welcome>, seed: Option<Res<Seed>>, mut place: ResMut<Place>) {
    if let Some(seed) = seed && place.0.terrain.seed != seed.0 {
        place.0 = sylva_worldgen::World::new(seed.0);
    }
    for reply in replies.read() { me.0 = reply.0; }
}
