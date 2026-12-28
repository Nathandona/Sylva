//! Only this module knows how to reach another copy of the game.
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon_renet::{
    RenetChannelsExt, RenetClient, RenetServer, RepliconRenetPlugins,
    netcode::{ClientAuthentication, NetcodeDisconnectReason, NetcodeClientTransport, NetcodeServerTransport, ServerAuthentication, ServerConfig},
    renet::ConnectionConfig,
};
use std::{net::{Ipv4Addr, SocketAddr, UdpSocket}, time::{SystemTime, UNIX_EPOCH}};

// Stable across game versions. Replicon can then explain a mismatched protocol.
const SYLVA: u64 = 0x53594c5641;
pub const PORT: u16 = 47631;

pub fn open(app: &mut App, address: Result<SocketAddr, u16>) -> Result<u16, Box<dyn std::error::Error>> {
    app.add_plugins(RepliconRenetPlugins);
    let channels = app.world().resource::<RepliconChannels>();
    let config = ConnectionConfig {
        server_channels_config: channels.server_configs(),
        client_channels_config: channels.client_configs(),
        ..default()
    };
    let current_time = SystemTime::now().duration_since(UNIX_EPOCH)?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, address.err().unwrap_or(0)))?;
    let port = socket.local_addr()?.port();
    if let Ok(server_addr) = address {
        let auth = ClientAuthentication::Unsecure {
            client_id: current_time.as_nanos() as u64,
            protocol_id: SYLVA,
            server_addr,
            user_data: None,
        };
        app.insert_resource(RenetClient::new(config))
            .insert_resource(NetcodeClientTransport::new(current_time, auth, socket)?)
            .add_systems(Last, lost);
    } else {
        let server = ServerConfig {
            current_time,
            max_clients: 3,
            protocol_id: SYLVA,
            authentication: ServerAuthentication::Unsecure,
            public_addresses: default(),
        };
        app.insert_resource(RenetServer::new(config))
            .insert_resource(NetcodeServerTransport::new(server, socket)?);
    }
    Ok(port)
}

fn lost(mut commands: Commands, client: Res<RenetClient>, transport: Res<NetcodeClientTransport>, state: Res<State<ClientState>>, reason: Option<Res<super::Left>>, mut answered: Local<bool>) {
    *answered |= *state.get() == ClientState::Connected;
    if !client.is_disconnected() || reason.is_some() {
        return;
    }
    commands.insert_resource(super::Left(match transport.disconnect_reason() {
        Some(NetcodeDisconnectReason::DisconnectedByServer) if *answered => "The host ended the game.",
        _ if !*answered => "No game answered at that address, or it is already full.",
        _ => "The connection to the host was lost.",
    }));
}

pub fn leave(world: &mut World) {
    if let Some(mut transport) = world.get_resource_mut::<NetcodeClientTransport>() {
        transport.disconnect();
    }
}

pub fn close(world: &mut World) {
    if let Some(mut transport) = world.remove_resource::<NetcodeServerTransport>()
        && let Some(mut server) = world.remove_resource::<RenetServer>()
    {
        transport.disconnect_all(&mut server);
    }
}
