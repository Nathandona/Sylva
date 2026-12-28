//! Everything that waits: iroh, on a thread of its own. The game never waits for it, it only
//! hears of what happened.
use super::{code, lan, Ways, ALPN, DNS_ORIGIN, PKARR, RELAYS};
use bevy_replicon::bytes::Bytes;
use iroh::{
    Endpoint, EndpointAddr, RelayMap, RelayMode, RelayUrl, SecretKey, TransportAddr,
    address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver},
    endpoint::{Connection, ConnectionError, QuicTransportConfig, RecvStream, SendStream, presets},
};
use std::{net::{IpAddr, Ipv4Addr, SocketAddr}, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}, mpsc as plain}, time::Duration};
use tokio::{sync::{mpsc, oneshot}, time::{sleep, timeout}};

/// Without a word for this long the line is gone. Both sides speak far more often.
const SILENCE: Duration = Duration::from_secs(5);
const HEARTBEAT: Duration = Duration::from_secs(1);
/// How long a guest tries to reach a game, by address and by code.
const BY_ADDRESS: Duration = Duration::from_secs(6);
const BY_CODE: Duration = Duration::from_secs(20);
/// When the internet answers first, how long the home network is still waited for: it is the
/// better way when both are open.
const PREFERRED: Duration = Duration::from_millis(700);
/// The time the goodbyes are given before the line is torn down.
const GOODBYE: Duration = Duration::from_millis(150);
/// The time the thread then stays to hear them answered.
const LINGER: Duration = Duration::from_secs(1);
/// Listening on every network card of the computer.
const EVERY_CARD: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
/// What a guest says first: this and the proof that they know the code.
const KNOCK: &[u8; 6] = b"SYLVA1";
/// No message of the game is near this.
const LARGEST: usize = 4 << 20;
/// Small messages are not worth squeezing.
const SQUEEZED_FROM: usize = 48;

/// Why a connection was closed, as the other side hears it.
pub(super) const ENDED: u32 = 1;
pub(super) const LEFT: u32 = 2;
pub(super) const FULL: u32 = 3;
pub(super) const VERSION: u32 = 4;
pub(super) const REFUSED: u32 = 5;

/// The other end of one connection. Nothing here waits.
pub(super) struct Peer {
    pub id: u64,
    pub conn: Connection,
    reliable: mpsc::UnboundedSender<Vec<u8>>,
}

impl Peer {
    /// A message of the game on one of its channels, squeezed when that makes it smaller. What
    /// may be lost goes alone in a packet, and in order with the rest when it is too large.
    pub fn send(&self, channel: u8, may_be_lost: bool, bytes: &[u8]) {
        let squeezed = (bytes.len() >= SQUEEZED_FROM)
            .then(|| miniz_oxide::deflate::compress_to_vec(bytes, 6))
            .filter(|out| out.len() < bytes.len());
        let body = squeezed.as_deref().unwrap_or(bytes);
        let head = [channel, squeezed.is_some() as u8];
        if may_be_lost && self.conn.max_datagram_size().is_some_and(|most| body.len() + head.len() <= most) {
            // Lost like any other when it cannot go.
            let _ = self.conn.send_datagram([&head, body].concat().into());
        } else {
            let _ = self.reliable.send([&head, &(body.len() as u32).to_le_bytes()[..], body].concat());
        }
    }

    pub fn close(&self, why: u32) {
        self.conn.close(why.into(), b"");
    }
}

pub(super) enum Event {
    /// The relay is reached: the code now works from anywhere.
    Online,
    /// Host: a guest who knows the code. Guest: the host.
    Arrived(Peer),
    Message { from: u64, channel: u8, bytes: Bytes },
    Gone { from: u64, why: Option<u32> },
    /// Nobody was reached.
    Failed,
}

/// The thread, as the game holds it.
pub(super) struct Net {
    events: Mutex<plain::Receiver<Event>>,
    stop: Option<oneshot::Sender<()>>,
    done: Mutex<plain::Receiver<()>>,
}

impl Net {
    pub fn next(&self) -> Option<Event> {
        self.events.lock().ok()?.try_recv().ok()
    }

    /// Ends the thread, after the goodbyes have had their chance to leave.
    pub fn shut(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Ok(done) = self.done.lock() {
            let _ = done.recv_timeout(GOODBYE * 2);
        }
    }
}

/// What the tasks of one thread share.
#[derive(Clone)]
struct Hands {
    events: plain::Sender<Event>,
    /// Every endpoint that was opened, to close them at the end.
    open: Arc<Mutex<Vec<Endpoint>>>,
    ids: Arc<AtomicU64>,
}

impl Hands {
    fn tell(&self, event: Event) {
        let _ = self.events.send(event);
    }
}

fn start<F: Future<Output = ()> + Send + 'static>(run: impl FnOnce(Hands) -> F + Send + 'static) -> Result<Net, String> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name("sylva-line").enable_all().build()
        .map_err(|err| err.to_string())?;
    let (events, heard) = plain::channel();
    let (stop, stopped) = oneshot::channel();
    let (ended, done) = plain::channel();
    let hands = Hands { events, open: default(), ids: default() };
    std::thread::Builder::new().name("sylva-line".into()).spawn(move || {
        runtime.block_on(async {
            let open = hands.open.clone();
            tokio::spawn(run(hands));
            let _ = stopped.await;
            let ends: Vec<Endpoint> = open.lock().map(|mut open| std::mem::take(&mut *open)).unwrap_or_default();
            let closing = async {
                for end in &ends {
                    end.close().await;
                }
            };
            tokio::pin!(closing);
            // The game waits for the goodbyes to be on their way, not for the answers.
            if timeout(GOODBYE, &mut closing).await.is_err() {
                let _ = ended.send(());
                let _ = timeout(LINGER, closing).await;
            }
        });
        let _ = ended.send(());
        runtime.shutdown_background();
    }).map_err(|err| err.to_string())?;
    Ok(Net { events: Mutex::new(heard), stop: Some(stop), done: Mutex::new(done) })
}

fn default<T: Default>() -> T {
    T::default()
}

enum Bind {
    /// On the home network, at this address and port.
    Local(IpAddr, u16),
    /// Through routers, with the relays and the lookup.
    Internet { relay_only: bool },
}

async fn open(hands: &Hands, secret: SecretKey, bind: Bind) -> Result<Endpoint, String> {
    let timeouts = QuicTransportConfig::builder()
        .max_idle_timeout(Some(SILENCE.try_into().expect("a short time")))
        .keep_alive_interval(HEARTBEAT)
        .default_path_max_idle_timeout(SILENCE)
        .default_path_keep_alive_interval(HEARTBEAT)
        .build();
    let mut builder = Endpoint::builder(presets::Minimal).secret_key(secret).alpns(vec![ALPN.to_vec()]).transport_config(timeouts);
    match bind {
        Bind::Local(at, port) => {
            builder = builder.relay_mode(RelayMode::Disabled).clear_ip_transports()
                .bind_addr(SocketAddr::new(at, port)).map_err(|err| err.to_string())?;
        }
        Bind::Internet { relay_only } => {
            let relays: RelayMap = RELAYS.iter().map(|url| url.parse::<RelayUrl>().expect("a fixed address")).collect();
            let pkarr: url::Url = PKARR.parse().expect("a fixed address");
            builder = builder.relay_mode(RelayMode::Custom(relays))
                .address_lookup(PkarrPublisher::builder(pkarr.clone()))
                .address_lookup(PkarrResolver::builder(pkarr))
                .address_lookup(DnsAddressLookup::builder(DNS_ORIGIN.into()));
            if relay_only {
                builder = builder.clear_ip_transports();
            }
        }
    }
    let end = builder.bind().await.map_err(|err| err.to_string())?;
    if let Ok(mut open) = hands.open.lock() {
        open.push(end.clone());
    }
    Ok(end)
}

fn port_of(end: &Endpoint) -> Option<u16> {
    let bound = end.bound_sockets();
    bound.iter().find(|at| at.is_ipv4()).or(bound.first()).map(|at| at.port())
}

/// Opens a game on the home network at `port` and, with a code, by that code too. Returns once
/// the port is taken.
pub(super) fn host(port: Option<u16>, code: Option<String>, ways: Ways) -> Result<(Net, u16), String> {
    let (taken, port_taken) = plain::channel();
    let net = start(move |hands| async move {
        let keys = code::home();
        let home = match port {
            Some(port) => open(&hands, keys.host, Bind::Local(ways.at, port)).await,
            None => match open(&hands, keys.host.clone(), Bind::Local(ways.at, super::PORT)).await {
                Ok(end) => Ok(end),
                Err(_) => open(&hands, keys.host, Bind::Local(ways.at, 0)).await,
            },
        };
        let home = match home {
            Ok(end) => end,
            Err(err) => return drop(taken.send(Err(err))),
        };
        let _ = taken.send(port_of(&home).ok_or_else(|| "no port".to_string()));
        tokio::spawn(accept(hands.clone(), home, keys.proof));
        let Some(code) = code else { return };
        let Ok(keys) = tokio::task::spawn_blocking(move || code::keys(&code)).await else { return };
        let bind = if ways.internet { Bind::Internet { relay_only: ways.relay_only } } else { Bind::Local(EVERY_CARD, 0) };
        let Ok(end) = open(&hands, keys.host, bind).await else { return };
        if ways.local && let Some(port) = port_of(&end) {
            tokio::spawn(lan::answer(keys.lan, port));
        }
        tokio::spawn(accept(hands.clone(), end.clone(), keys.proof));
        if ways.internet {
            end.online().await;
            hands.tell(Event::Online);
        }
    })?;
    match port_taken.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(port)) => Ok((net, port)),
        Ok(Err(err)) => Err(err),
        Err(_) => Err("the network did not start".into()),
    }
}

async fn accept(hands: Hands, end: Endpoint, proof: [u8; 32]) {
    while let Some(incoming) = end.accept().await {
        let hands = hands.clone();
        tokio::spawn(async move {
            let Ok(Ok(conn)) = timeout(BY_ADDRESS, incoming).await else { return };
            let knock = async {
                let (send, mut recv) = conn.accept_bi().await.ok()?;
                let mut said = [0u8; 38];
                recv.read_exact(&mut said).await.ok()?;
                // Signed with the caller's own name, so that it is worth nothing to anyone else.
                let right = blake3::keyed_hash(&proof, conn.remote_id().as_bytes());
                (&said[..6] == KNOCK && blake3::Hash::from_bytes(*said[6..].first_chunk().expect("32 left")) == right)
                    .then_some((send, recv))
            };
            match timeout(BY_ADDRESS, knock).await {
                Ok(Some((send, recv))) => carry(hands, conn, send, recv).await,
                _ => conn.close(REFUSED.into(), b""),
            }
        });
    }
}

/// Calls a game by its address.
pub(super) fn call(at: SocketAddr) -> Result<Net, String> {
    start(move |hands| async move {
        let keys = code::home();
        let reached = async {
            let end = open(&hands, SecretKey::generate(), Bind::Local(EVERY_CARD, 0)).await.ok()?;
            let host = EndpointAddr::from_parts(keys.host.public(), [TransportAddr::Ip(at)]);
            Some((end.clone(), end.connect(host, ALPN).await.ok()?))
        };
        match timeout(BY_ADDRESS, reached).await {
            Ok(Some((end, conn))) => greet(hands, end, conn, keys.proof).await,
            _ => hands.tell(Event::Failed),
        }
    })
}

/// Calls a game by its code: on the home network and through the internet at once.
pub(super) fn seek(code: String, ways: Ways) -> Result<Net, String> {
    start(move |hands| async move {
        let Ok(keys) = tokio::task::spawn_blocking(move || code::keys(&code)).await else { return hands.tell(Event::Failed) };
        let host = keys.host.public();
        let local = async {
            if !ways.local {
                std::future::pending::<()>().await;
            }
            let Ok(end) = open(&hands, SecretKey::generate(), Bind::Local(EVERY_CARD, 0)).await else { return std::future::pending().await };
            loop {
                let at = lan::find(keys.lan).await;
                let there = EndpointAddr::from_parts(host, [TransportAddr::Ip(at)]);
                if let Ok(Ok(conn)) = timeout(BY_ADDRESS, end.connect(there, ALPN)).await {
                    return (end, conn);
                }
            }
        };
        let far = async {
            if !ways.internet {
                std::future::pending::<()>().await;
            }
            let bind = Bind::Internet { relay_only: ways.relay_only };
            let Ok(end) = open(&hands, SecretKey::generate(), bind).await else { return std::future::pending().await };
            loop {
                if let Ok(Ok(conn)) = timeout(BY_ADDRESS, end.connect(host, ALPN)).await {
                    return (end, conn);
                }
                // The host's address may not have reached the lookup yet.
                sleep(HEARTBEAT).await;
            }
        };
        let first = async {
            tokio::pin!(local, far);
            tokio::select! {
                biased;
                found = &mut local => found,
                found = &mut far => match timeout(PREFERRED, &mut local).await {
                    Ok(near) => {
                        found.1.close(LEFT.into(), b"");
                        near
                    }
                    Err(_) => found,
                },
            }
        };
        match timeout(BY_CODE, first).await {
            Ok((end, conn)) => greet(hands.clone(), end, conn, keys.proof).await,
            Err(_) => hands.tell(Event::Failed),
        }
    })
}

/// The guest knocks on the connection that was made.
async fn greet(hands: Hands, end: Endpoint, conn: Connection, proof: [u8; 32]) {
    let knock = async {
        let (mut send, recv) = conn.open_bi().await.ok()?;
        let proof = blake3::keyed_hash(&proof, end.id().as_bytes());
        send.write_all(&[KNOCK.as_slice(), proof.as_bytes()].concat()).await.ok()?;
        Some((send, recv))
    };
    match timeout(BY_ADDRESS, knock).await {
        Ok(Some((send, recv))) => carry(hands, conn, send, recv).await,
        _ => hands.tell(Event::Failed),
    }
}

fn unpack(squeezed: u8, body: &[u8]) -> Option<Bytes> {
    match squeezed {
        0 => Some(Bytes::copy_from_slice(body)),
        _ => miniz_oxide::inflate::decompress_to_vec_with_limit(body, LARGEST).ok().map(Bytes::from),
    }
}

/// Moves the messages of one connection until it ends.
async fn carry(hands: Hands, conn: Connection, mut send: SendStream, mut recv: RecvStream) {
    let id = hands.ids.fetch_add(1, Ordering::Relaxed);
    let (reliable, mut waiting) = mpsc::unbounded_channel::<Vec<u8>>();
    hands.tell(Event::Arrived(Peer { id, conn: conn.clone(), reliable }));
    let out = tokio::spawn(async move {
        while let Some(frame) = waiting.recv().await {
            if send.write_all(&frame).await.is_err() {
                break;
            }
        }
    });
    let (theirs, told) = (conn.clone(), hands.clone());
    let lossy = tokio::spawn(async move {
        while let Ok(packet) = theirs.read_datagram().await {
            if let [channel, squeezed, body @ ..] = &packet[..] && let Some(bytes) = unpack(*squeezed, body) {
                told.tell(Event::Message { from: id, channel: *channel, bytes });
            }
        }
    });
    let ordered = async {
        loop {
            let mut head = [0u8; 6];
            recv.read_exact(&mut head).await.ok()?;
            let length = u32::from_le_bytes([head[2], head[3], head[4], head[5]]) as usize;
            if length > LARGEST {
                return None::<()>;
            }
            let mut body = vec![0; length];
            recv.read_exact(&mut body).await.ok()?;
            hands.tell(Event::Message { from: id, channel: head[0], bytes: unpack(head[1], &body)? });
        }
    };
    tokio::select! {
        _ = ordered => {}
        _ = conn.closed() => {}
    }
    // The stream can break a moment before the reason is known.
    let why = match timeout(SILENCE, conn.closed()).await {
        Ok(ConnectionError::ApplicationClosed(close)) => Some(close.error_code.into_inner() as u32),
        _ => None,
    };
    out.abort();
    lossy.abort();
    hands.tell(Event::Gone { from: id, why });
}
