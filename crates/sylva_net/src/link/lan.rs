//! Finding a host by its code on the same network, with no internet. The guest calls out on every
//! real network card, the host that has the code answers. The code never travels: the question and
//! the answer are signed with a key that comes out of it.
use std::{io, net::{Ipv4Addr, SocketAddr, SocketAddrV4}, time::Duration};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;

/// Where hosts listen for the question, next to the port of the game.
pub(super) const DISCOVERY: u16 = super::PORT + 1;
/// How often a guest asks again: a lost packet costs this much.
const AGAIN: Duration = Duration::from_millis(300);
const ASK: &[u8; 8] = b"SYLVA?1\0";
const HERE: &[u8; 8] = b"SYLVA!1\0";
/// Network cards that lead nowhere a friend could be: containers, virtual machines and tunnels.
const NOT_REAL: [&str; 12] = ["lo", "docker", "br-", "veth", "virbr", "tun", "tap", "wg", "Meta", "utun", "tailscale", "zt"];

/// One network card of the home network.
pub(super) struct Card {
    pub name: String,
    pub at: Ipv4Addr,
    pub everyone: Ipv4Addr,
}

fn real(name: &str, at: Ipv4Addr) -> bool {
    !NOT_REAL.iter().any(|no| if *no == "lo" { name == *no } else { name.starts_with(no) }) && at.is_private()
}

/// Cards with a plug or an antenna first, then those with a way out.
pub(super) fn cards() -> Vec<Card> {
    let mut cards: Vec<(bool, bool, Card)> = Vec::new();
    for card in netdev::get_interfaces().into_iter().filter(|card| card.is_up() && !card.is_tun()) {
        let hard = std::path::Path::new(&format!("/sys/class/net/{}/device", card.name)).exists();
        let out = card.gateway.is_some();
        for net in card.ipv4.iter().filter(|net| real(&card.name, net.addr())) {
            cards.push((hard, out, Card { name: card.name.clone(), at: net.addr(), everyone: net.broadcast() }));
        }
    }
    cards.sort_by_key(|(hard, out, _)| (!hard, !out));
    cards.into_iter().map(|(.., card)| card).collect()
}

/// A socket that may call everyone, held to one network card where the system allows it, so that
/// a VPN does not take the packets elsewhere.
fn socket(port: u16, card: Option<&str>) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    if port != 0 {
        socket.set_reuse_address(true)?;
    }
    #[cfg(target_os = "linux")]
    if let Some(card) = card {
        // Older kernels want to be root for this: the route of the system then has to do.
        let _ = socket.bind_device(Some(card.as_bytes()));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = card;
    socket.bind(&SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).into())?;
    UdpSocket::from_std(socket.into())
}

fn signed(key: &[u8; 32], parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_keyed(key);
    for part in parts {
        hasher.update(part);
    }
    *hasher.finalize().as_bytes()
}

/// The host: answers whoever asks with its code, for as long as it is polled.
pub(super) async fn answer(key: [u8; 32], port: u16) {
    let Ok(socket) = socket(DISCOVERY, None) else { return };
    let mut bytes = [0u8; 128];
    loop {
        let Ok((n, from)) = socket.recv_from(&mut bytes).await else { continue };
        // Word, sixteen bytes drawn by the guest, signature.
        if n != 56 || &bytes[..8] != ASK || bytes[24..56] != signed(&key, &[ASK, &bytes[8..24]]) {
            continue;
        }
        let mut reply = [HERE.as_slice(), &bytes[8..24], &port.to_le_bytes()].concat();
        let sign = signed(&key, &[&reply]);
        reply.extend_from_slice(&sign);
        let _ = socket.send_to(&reply, from).await;
    }
}

/// The guest: asks until the host answers, and returns where it is.
pub(super) async fn find(key: [u8; 32]) -> SocketAddr {
    let drawn = iroh::SecretKey::generate().to_bytes();
    let drawn = &drawn[..16];
    let question = [ASK.as_slice(), drawn, &signed(&key, &[ASK, drawn])].concat();
    // One socket for each card, and one for hosts on this same computer: every one of them hears it.
    let mut asked: Vec<(UdpSocket, Ipv4Addr)> = cards().into_iter()
        .filter_map(|card| Some((socket(0, Some(&card.name)).ok()?, card.everyone)))
        .collect();
    asked.extend(socket(0, None).ok().map(|socket| (socket, Ipv4Addr::new(127, 255, 255, 255))));
    let (tell, mut heard) = tokio::sync::mpsc::channel(4);
    let mut tasks = tokio::task::JoinSet::new();
    for (socket, everyone) in asked {
        let (question, tell, drawn) = (question.clone(), tell.clone(), drawn.to_vec());
        tasks.spawn(async move {
            let mut bytes = [0u8; 128];
            let mut again = tokio::time::interval(AGAIN);
            loop {
                tokio::select! {
                    _ = again.tick() => { let _ = socket.send_to(&question, (everyone, DISCOVERY)).await; }
                    Ok((n, from)) = socket.recv_from(&mut bytes) => {
                        if n == 58 && &bytes[..8] == HERE && bytes[8..24] == drawn[..] && bytes[26..58] == signed(&key, &[&bytes[..26]]) {
                            let port = u16::from_le_bytes([bytes[24], bytes[25]]);
                            let _ = tell.send(SocketAddr::new(from.ip(), port)).await;
                        }
                    }
                }
            }
        });
    }
    drop(tell);
    match heard.recv().await {
        Some(found) => found,
        // No socket could be made: the internet has to do.
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containers_and_tunnels_are_not_the_home_network() {
        let lan = Ipv4Addr::new(192, 168, 1, 7);
        for name in ["docker0", "br-ae9a14d61fff", "veth12", "virbr0", "Meta", "tun0", "wg0", "lo", "tailscale0"] {
            assert!(!real(name, lan), "{name}");
        }
        assert!(real("wlp0s20f3", lan) && real("enp3s0", Ipv4Addr::new(10, 60, 2, 3)));
        assert!(!real("wlan0", Ipv4Addr::new(198, 18, 0, 1)), "a VPN's own addresses");
        assert!(cards().iter().all(|card| real(&card.name, card.at)));
    }
}
