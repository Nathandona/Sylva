//! Only this module knows how to reach another copy of the game. This is the plain way, straight
//! to an address: a short code through home routers is another one behind the same functions.
use super::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet::{
    RenetChannelsExt, RenetClient, RenetServer, RepliconRenetPlugins,
    netcode::{ClientAuthentication, NetcodeDisconnectReason, NetcodeClientTransport, NetcodeServerTransport, ServerAuthentication, ServerConfig},
    renet::ConnectionConfig,
};
use std::{net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket}, time::{SystemTime, UNIX_EPOCH}};

// Stable across game versions. Replicon can then explain a mismatched protocol.
const SYLVA: u64 = 0x53594c5641;
pub const PORT: u16 = 47631;

/// Where a world is: an address, or the short code of its host.
#[derive(Clone, Debug, PartialEq)]
pub enum Where {
    Direct(SocketAddr),
    Code(String),
}

/// How the line stands.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub enum Line {
    #[default]
    Shut,
    Opening,
    Open { code: Option<String>, port: u16 },
    Reaching,
    Joined,
    Lost(Loss),
}

/// Why a guest is no longer there, or never was. `Cut` is the only one worth trying again by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    NoAnswer,
    Full,
    Version,
    Ended,
    Cut,
}

/// Whether the host answered since the last join.
#[derive(Resource, Default)]
struct Answered(bool);

/// Once, at the start, for host and guest alike. Opens nothing.
pub fn plugin(app: &mut App) {
    app.add_plugins((RepliconPlugins, RepliconRenetPlugins)).init_resource::<Line>().init_resource::<Answered>();
    app.add_observer(|_: On<ProtocolMismatch>, mut line: ResMut<Line>| *line = Line::Lost(Loss::Version));
    crate::protocol(app);
    app.configure_sets(FixedUpdate, SimSystems.run_if(not(resource_exists::<Guest>)));
    app.add_systems(Last, watch.run_if(resource_exists::<Guest>));
}

fn config(world: &World) -> ConnectionConfig {
    let channels = world.resource::<RepliconChannels>();
    ConnectionConfig { server_channels_config: channels.server_configs(), client_channels_config: channels.client_configs(), ..default() }
}

fn now() -> std::time::Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// Opens this world to guests. Without a port: the usual one, or any free one if it is taken.
pub fn host(world: &mut World, port: Option<u16>) -> Result<(), String> {
    close(world);
    let bind = |port: u16| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port));
    let socket = match port {
        Some(port) => bind(port),
        None => bind(PORT).or_else(|_| bind(0)),
    }
    .map_err(|error| error.to_string())?;
    let port = socket.local_addr().map_err(|error| error.to_string())?.port();
    let server = ServerConfig { current_time: now(), max_clients: GUESTS, protocol_id: SYLVA, authentication: ServerAuthentication::Unsecure, public_addresses: default() };
    let transport = NetcodeServerTransport::new(server, socket).map_err(|error| error.to_string())?;
    let config = config(world);
    world.insert_resource(RenetServer::new(config));
    world.insert_resource(transport);
    world.insert_resource(Line::Open { code: None, port });
    Ok(())
}

/// Sets out for another world. The hero who goes is the `Visitor` in the world of this window.
pub fn join(world: &mut World, to: Where) -> Result<(), String> {
    close(world);
    let Where::Direct(address) = to else {
        world.insert_resource(Line::Lost(Loss::NoAnswer));
        return Ok(());
    };
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|error| error.to_string())?;
    let auth = ClientAuthentication::Unsecure { client_id: now().as_nanos() as u64, protocol_id: SYLVA, server_addr: address, user_data: None };
    let transport = NetcodeClientTransport::new(now(), auth, socket).map_err(|error| error.to_string())?;
    let config = config(world);
    world.insert_resource(Guest);
    world.insert_resource(Answered(false));
    world.insert_resource(input::History::default());
    world.insert_resource(RenetClient::new(config));
    world.insert_resource(transport);
    world.insert_resource(Line::Reaching);
    Ok(())
}

fn watch(client: Option<Res<RenetClient>>, transport: Option<Res<NetcodeClientTransport>>, state: Res<State<ClientState>>, mut line: ResMut<Line>, mut answered: ResMut<Answered>) {
    answered.0 |= *state.get() == ClientState::Connected;
    let (Some(client), Some(transport)) = (client, transport) else { return };
    if !client.is_disconnected() || matches!(*line, Line::Lost(_) | Line::Shut) {
        return;
    }
    let turned_away = matches!(transport.disconnect_reason(), Some(NetcodeDisconnectReason::DisconnectedByServer));
    *line = Line::Lost(match (*line == Line::Joined, turned_away) {
        (true, true) => Loss::Ended,
        (true, false) => Loss::Cut,
        // Heard, then turned away: the world is full, or this hero is already in it.
        (false, true) if answered.0 => Loss::Full,
        (false, _) if answered.0 => Loss::Cut,
        _ => Loss::NoAnswer,
    });
}

/// Ends whichever there is. Guests are told, and the host is told goodbye.
pub fn close(world: &mut World) {
    if let Some(mut transport) = world.remove_resource::<NetcodeServerTransport>()
        && let Some(mut server) = world.remove_resource::<RenetServer>()
    {
        transport.disconnect_all(&mut server);
        send_home(world);
    }
    if let Some(mut transport) = world.remove_resource::<NetcodeClientTransport>() {
        transport.disconnect();
        world.remove_resource::<RenetClient>();
        world.remove_resource::<Guest>();
        world.remove_resource::<Visiting>();
    }
    if let Some(mut line) = world.get_resource_mut::<Line>() {
        *line = Line::Shut;
    }
}

/// This computer's address on the home network, if it has one.
pub fn at_home() -> Option<Ipv4Addr> {
    // Asked which way it would go to the usual routers: nothing is sent.
    ["192.168.1.1:9", "192.168.0.1:9", "10.0.0.1:9"].into_iter().find_map(|router| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect(router).ok()?;
        match socket.local_addr().ok()?.ip() {
            // Not the one Docker gives itself, nor a tunnel.
            IpAddr::V4(own) if own.is_private() && own.octets()[..2] != [172, 17] => Some(own),
            _ => None,
        }
    })
}
