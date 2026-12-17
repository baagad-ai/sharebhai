//! Finding this PC's LAN address and a free port. Standard library only.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs, UdpSocket};
use std::ops::RangeInclusive;

use tokio::net::TcpListener;

fn usable(ip: Ipv4Addr) -> bool {
    !(ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast())
}

/// 0 = best. 192.168.x, then 10.x, then 172.16-31.x, then anything else usable.
fn rank(ip: Ipv4Addr) -> u8 {
    let o = ip.octets();
    match o {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        [172, b, ..] if (16..=31).contains(&b) => 2,
        _ => 3,
    }
}

/// Choose the best address. The first candidate is the one the OS would use
/// to reach the outside; if it is a private address it wins outright, so a
/// virtual adapter (WSL, VMware) cannot outrank the real Wi-Fi address.
pub fn pick_lan_ip(candidates: &[Ipv4Addr]) -> Option<Ipv4Addr> {
    let usable: Vec<Ipv4Addr> = candidates.iter().copied().filter(|i| usable(*i)).collect();
    if let Some(first) = candidates.first()
        && usable.contains(first)
        && rank(*first) < 3
    {
        return Some(*first);
    }
    usable.into_iter().min_by_key(|i| rank(*i))
}

/// Which address the servers listen on. The real app listens on every
/// interface (phones need the LAN). SHAREBHAI_BIND (for example 127.0.0.1) is
/// for test runs: with it set, nothing opens a LAN socket, so Windows never
/// asks to allow the program through the firewall.
pub fn bind_host() -> IpAddr {
    std::env::var("SHAREBHAI_BIND")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

/// This PC's LAN IPv4 address, if it has one. None when listening on loopback
/// only (there is no LAN address to share).
pub fn detect_lan_ip() -> Option<Ipv4Addr> {
    if bind_host().is_loopback() {
        return None;
    }
    let mut candidates = Vec::new();
    // Connecting a UDP socket sends no packet; it only asks the OS which
    // local address it would route from.
    if let Ok(s) = UdpSocket::bind("0.0.0.0:0")
        && s.connect("192.0.2.1:9").is_ok()
        && let Ok(std::net::SocketAddr::V4(a)) = s.local_addr()
    {
        candidates.push(*a.ip());
    }
    if let Ok(name) = std::env::var("COMPUTERNAME")
        && let Ok(addrs) = (name.as_str(), 0).to_socket_addrs()
    {
        for a in addrs {
            if let std::net::SocketAddr::V4(a) = a {
                candidates.push(*a.ip());
            }
        }
    }
    pick_lan_ip(&candidates)
}

/// Bind the configured host (see `bind_host`) on the first free port in the
/// range. Port 0 means "any".
pub async fn bind_first_free(ports: RangeInclusive<u16>) -> std::io::Result<TcpListener> {
    bind_first_free_on(bind_host(), ports).await
}

/// Loopback only. Tests use this: a socket nothing else can reach never
/// triggers a firewall prompt.
pub async fn bind_loopback(ports: RangeInclusive<u16>) -> std::io::Result<TcpListener> {
    bind_first_free_on(IpAddr::V4(Ipv4Addr::LOCALHOST), ports).await
}

pub async fn bind_first_free_on(
    host: IpAddr,
    ports: RangeInclusive<u16>,
) -> std::io::Result<TcpListener> {
    let mut last = None;
    for p in ports {
        match TcpListener::bind((host, p)).await {
            Ok(l) => return Ok(l),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("empty port range")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
        Ipv4Addr::new(a, b, c, d)
    }

    #[test]
    fn skips_loopback_and_link_local() {
        assert_eq!(
            pick_lan_ip(&[ip(127, 0, 0, 1), ip(169, 254, 1, 2), ip(10, 0, 0, 4)]),
            Some(ip(10, 0, 0, 4))
        );
        assert_eq!(pick_lan_ip(&[ip(169, 254, 1, 2)]), None);
    }

    #[test]
    fn prefers_os_route_when_private() {
        assert_eq!(
            pick_lan_ip(&[ip(10, 0, 0, 4), ip(192, 168, 56, 1)]),
            Some(ip(10, 0, 0, 4))
        );
    }

    #[test]
    fn ranks_private_ranges() {
        assert_eq!(
            pick_lan_ip(&[ip(8, 8, 8, 8), ip(172, 20, 0, 1), ip(10, 1, 1, 1)]),
            Some(ip(10, 1, 1, 1))
        );
        assert_eq!(pick_lan_ip(&[ip(172, 15, 0, 1)]), Some(ip(172, 15, 0, 1)));
    }
}
