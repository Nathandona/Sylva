//! Only this module knows how to reach another copy of the game. A host is reached by its address
//! on the home network, or by a short code that works on the home network with no internet and,
//! through iroh and its relays, from anywhere. Either way the game sees the same thing: the
//! channels of replicon, in order or not, over one QUIC connection.
mod code;
mod lan;
mod net;

use super::{Guest, Visiting, input::History};
use bevy::{prelude::*, state::{app::StatesPlugin, state::StateTransition}};
use bevy_replicon::{postcard_utils, prelude::*, shared::backend::connected_client::ConnectedClient};
use std::{net::{IpAddr, Ipv4Addr, SocketAddr}, time::{Duration, Instant}};

pub const PORT: u16 = 47631;
/// Kept the same from one version of the game to the next, so that two that differ can say so.
const ALPN: &[u8] = b"sylva/line/1";

// Where the internet side goes. They are the public services of iroh's makers: a player who
// cannot reach them will need their own, here.
const RELAYS: [&str; 4] = [
    "https://use1-1.relay.n0.iroh.link.",
    "https://usw1-1.relay.n0.iroh.link.",
    "https://euc1-1.relay.n0.iroh.link.",
    "https://aps1-1.relay.n0.iroh.link.",
];
/// Where a host says which relay it is at, and where a guest asks.
const PKARR: &str = "https://dns.iroh.link/pkarr";
const DNS_ORIGIN: &str = "dns.iroh.link";

/// Guests in one game, besides the host.
const GUESTS: usize = 3;
/// The largest message replicon should make before it is squeezed to about half: what still
/// does not fit in a packet arrives in order instead.
const PACKET: usize = 2400;
/// The channel on which the two ends speak before the game does.
const HELLO: u8 = u8::MAX;
/// How often the figures of the line are worked out.
const COUNTED: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    Direct(SocketAddr),
    Code(String),
}

/// How things stand. The client turns it into words.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub enum Line {
    #[default]
    Shut,
    Opening,
    /// The code works on the home network at once, and from anywhere once `Reach::online`.
    Open { code: Option<String>, port: u16 },
    Reaching,
    Joined,
    Lost(Loss),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    NoAnswer,
    Full,
    Version,
    Ended,
    /// The only one worth trying again by itself.
    Cut,
}

/// The ways that are tried. Everything is on in the game, tests shut some.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Ways {
    pub internet: bool,
    pub local: bool,
    /// No direct path through the internet: everything goes by a relay.
    pub relay_only: bool,
    /// Where a host listens for those who come by address: every network card, but for tests
    /// that must be sure which path packets take.
    pub at: IpAddr,
}

impl Default for Ways {
    fn default() -> Self {
        Self { internet: true, local: true, relay_only: false, at: Ipv4Addr::UNSPECIFIED.into() }
    }
}

/// What is known of the line, to show or to report.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Reach {
    /// Host: the code works from anywhere, not only at home.
    pub online: bool,
    pub relayed: bool,
    pub delay: Duration,
}

/// Host: the guests whose line was cut, as told from those who said goodbye.
#[derive(Resource, Default)]
pub(super) struct Cuts(pub Vec<Entity>);

enum Role {
    Host { peers: Vec<(net::Peer, Option<Entity>)> },
    Guest { host: Option<net::Peer>, joined: bool },
}

#[derive(Resource)]
struct Wire {
    net: net::Net,
    role: Role,
    /// Bytes received and sent when last counted, and when.
    counted: (u64, u64, Instant),
}

/// Once, at start, for host and guest alike. Opens nothing.
pub fn plugin(app: &mut App) {
    if !app.is_plugin_added::<StatesPlugin>() {
        app.add_plugins(StatesPlugin);
    }
    app.init_resource::<Line>().init_resource::<Ways>().init_resource::<Reach>().init_resource::<Cuts>()
        .add_systems(PreUpdate, receive.run_if(resource_exists::<Wire>)
            .in_set(ClientSystems::ReceivePackets).in_set(ServerSystems::ReceivePackets))
        .add_systems(PostUpdate, send.run_if(resource_exists::<Wire>)
            .in_set(ClientSystems::SendPackets).in_set(ServerSystems::SendPackets))
        // Whoever closes the game says goodbye, or the others would wait.
        .add_systems(Last, close.run_if(on_message::<AppExit>).run_if(resource_exists::<Wire>));
}

/// Opens this game to others: at `port` on the home network, or with None at `PORT` and any free
/// one if taken, and by a new code.
pub fn host(world: &mut World, port: Option<u16>) -> Result<(), String> {
    close(world);
    let code = code::fresh();
    world.insert_resource(Line::Opening);
    let (net, port) = net::host(port, Some(code.clone()), *world.resource::<Ways>())
        .inspect_err(|_| { world.insert_resource(Line::Shut); })?;
    let shown = code::shown(&code);
    world.insert_resource(Wire { net, role: Role::Host { peers: Vec::new() }, counted: (0, 0, Instant::now()) });
    world.insert_resource(Line::Open { code: Some(shown), port });
    set_server(world, ServerState::Running);
    Ok(())
}

pub fn join(world: &mut World, to: Where) -> Result<(), String> {
    close(world);
    let net = match to {
        Where::Direct(at) => net::call(at)?,
        Where::Code(text) => match code::typed(&text) {
            Some(code) => net::seek(code, *world.resource::<Ways>())?,
            // No game has such a code.
            None => {
                world.insert_resource(Line::Lost(Loss::NoAnswer));
                return Ok(());
            }
        },
    };
    world.insert_resource(Guest);
    world.insert_resource(History::default());
    world.insert_resource(Wire { net, role: Role::Guest { host: None, joined: false }, counted: (0, 0, Instant::now()) });
    world.insert_resource(Line::Reaching);
    world.insert_resource(NextState::Pending(ClientState::Connecting));
    let _ = world.try_run_schedule(StateTransition);
    Ok(())
}

/// Ends whichever there is. Guests are told, and what this world keeps of their heroes is noted.
pub fn close(world: &mut World) {
    if world.get_resource::<Wire>().is_some_and(|wire| matches!(wire.role, Role::Host { .. })) {
        super::send_home(world);
    }
    if let Some(wire) = world.remove_resource::<Wire>() {
        match wire.role {
            Role::Host { peers, .. } => {
                for (peer, client) in peers {
                    peer.close(net::ENDED);
                    if let Some(client) = client {
                        world.despawn(client);
                    }
                }
                wire.net.shut();
                set_server(world, ServerState::Stopped);
            }
            Role::Guest { host, .. } => {
                if let Some(host) = host {
                    host.close(net::LEFT);
                }
                wire.net.shut();
                set_client(world, ClientState::Disconnected);
            }
        }
    }
    world.remove_resource::<Guest>();
    world.remove_resource::<Visiting>();
    world.insert_resource(Reach::default());
    world.insert_resource(Line::Shut);
}

/// This computer's address on the home network, never one of a container, a bridge or a VPN.
pub fn at_home() -> Option<Ipv4Addr> {
    lan::cards().first().map(|card| card.at)
}

// At once, so that closing and opening again in one frame does not keep anything of before.
fn set_server(world: &mut World, state: ServerState) {
    world.insert_resource(NextState::Pending(state));
    let _ = world.try_run_schedule(StateTransition);
}

fn set_client(world: &mut World, state: ClientState) {
    world.insert_resource(NextState::Pending(state));
    let _ = world.try_run_schedule(StateTransition);
}

/// What the two ends must agree on before the game speaks.
fn version(world: &World) -> Vec<u8> {
    let mut bytes = Vec::new();
    if let Some(hash) = world.get_resource::<ProtocolHash>() {
        let _ = postcard_utils::to_extend_mut(hash, &mut bytes);
    }
    bytes
}

fn receive(world: &mut World) {
    let Some(mut wire) = world.remove_resource::<Wire>() else { return };
    let mine = version(world);
    let mut lost = None;
    while lost.is_none() && let Some(event) = wire.net.next() {
        match (event, &mut wire.role) {
            (net::Event::Online, Role::Host { .. }) => world.resource_mut::<Reach>().online = true,
            (net::Event::Arrived(peer), Role::Host { peers, .. }) => peers.push((peer, None)),
            (net::Event::Arrived(peer), Role::Guest { host, .. }) => {
                peer.send(HELLO, false, &mine);
                *host = Some(peer);
            }
            (net::Event::Message { from, channel, bytes }, Role::Host { peers, .. }) => {
                let seated = peers.iter().filter(|(_, client)| client.is_some()).count();
                let Some((peer, client)) = peers.iter_mut().find(|(peer, _)| peer.id == from) else { continue };
                match *client {
                    Some(client) if channel != HELLO => {
                        world.resource_mut::<ServerMessages>().insert_received(client, channel, bytes);
                    }
                    None if channel == HELLO => {
                        if bytes[..] != mine[..] {
                            peer.close(net::VERSION);
                        } else if seated >= GUESTS {
                            peer.close(net::FULL);
                        } else {
                            peer.send(HELLO, false, &[]);
                            *client = Some(world.spawn(ConnectedClient { max_size: PACKET }).id());
                        }
                    }
                    _ => {}
                }
            }
            (net::Event::Message { channel, bytes, .. }, Role::Guest { joined, .. }) => {
                if channel == HELLO {
                    // `Line::Joined` waits for the welcome of the world itself.
                    *joined = true;
                    world.insert_resource(NextState::Pending(ClientState::Connected));
                    // The game hears the rest once it knows it is connected.
                    break;
                }
                world.resource_mut::<ClientMessages>().insert_received(channel, bytes);
            }
            (net::Event::Gone { from, why }, Role::Host { peers, .. }) => {
                if let Some(i) = peers.iter().position(|(peer, _)| peer.id == from) {
                    if let (_, Some(client)) = peers.remove(i) {
                        if why != Some(net::LEFT) {
                            world.resource_mut::<Cuts>().0.push(client);
                        }
                        world.despawn(client);
                    }
                }
            }
            (net::Event::Gone { why, .. }, Role::Guest { joined, .. }) => {
                lost = Some(match why {
                    Some(net::ENDED) => Loss::Ended,
                    // Refused: this hero is in that world already.
                    Some(net::FULL | net::REFUSED) => Loss::Full,
                    Some(net::VERSION) => Loss::Version,
                    _ if *joined => Loss::Cut,
                    _ => Loss::NoAnswer,
                });
            }
            (net::Event::Failed, Role::Guest { .. }) => lost = Some(Loss::NoAnswer),
            _ => {}
        }
    }
    if let Some(loss) = lost {
        wire.net.shut();
        world.insert_resource(Line::Lost(loss));
        world.insert_resource(NextState::Pending(ClientState::Disconnected));
        return;
    }
    count(world, &mut wire);
    world.insert_resource(wire);
}

/// Bytes a second on the wire, for who asks replicon, and the path they take.
fn count(world: &mut World, wire: &mut Wire) {
    let (received, sent, since) = wire.counted;
    let past = since.elapsed();
    if past < COUNTED {
        return;
    }
    let peers: Vec<&net::Peer> = match &wire.role {
        Role::Host { peers, .. } => peers.iter().map(|(peer, _)| peer).collect(),
        Role::Guest { host, .. } => host.iter().collect(),
    };
    let (mut now_received, mut now_sent) = (0, 0);
    let mut reach = *world.resource::<Reach>();
    for peer in &peers {
        let stats = peer.conn.stats();
        now_received += stats.udp_rx.bytes;
        now_sent += stats.udp_tx.bytes;
        if let Some(path) = peer.conn.paths().iter().find(|path| path.is_selected()) {
            (reach.relayed, reach.delay) = (path.is_relay(), path.rtt());
        }
    }
    wire.counted = (now_received, now_sent, Instant::now());
    world.insert_resource(reach);
    if let Some(mut stats) = world.get_resource_mut::<ClientStats>()
        && matches!(wire.role, Role::Guest { .. })
    {
        stats.rtt = reach.delay.as_secs_f64();
        stats.received_bps = now_received.saturating_sub(received) as f64 / past.as_secs_f64();
        stats.sent_bps = now_sent.saturating_sub(sent) as f64 / past.as_secs_f64();
    }
}

fn may_be_lost(channels: &[Channel], channel: usize) -> bool {
    matches!(channels.get(channel), Some(Channel::Unreliable))
}

fn send(world: &mut World) {
    let Some(mut wire) = world.remove_resource::<Wire>() else { return };
    match &mut wire.role {
        Role::Host { peers, .. } => {
            let kinds = world.resource::<RepliconChannels>().server_channels().to_vec();
            for (client, channel, bytes) in world.resource_mut::<ServerMessages>().drain_sent() {
                if let Some((peer, _)) = peers.iter().find(|(_, seat)| *seat == Some(client)) {
                    peer.send(channel as u8, may_be_lost(&kinds, channel), &bytes);
                }
            }
            // After sending, so that the reason reaches whoever is turned away.
            let gone: Vec<Entity> = world.resource_mut::<Messages<DisconnectRequest>>().drain().map(|request| request.client).collect();
            for client in gone {
                if let Some((peer, seat)) = peers.iter_mut().find(|(_, seat)| *seat == Some(client)) {
                    peer.close(net::REFUSED);
                    *seat = None;
                    world.despawn(client);
                }
            }
        }
        Role::Guest { host: Some(host), joined: true } => {
            let kinds = world.resource::<RepliconChannels>().client_channels().to_vec();
            for (channel, bytes) in world.resource_mut::<ClientMessages>().drain_sent() {
                host.send(channel as u8, may_be_lost(&kinds, channel), &bytes);
            }
        }
        Role::Guest { .. } => {}
    }
    world.insert_resource(wire);
}
