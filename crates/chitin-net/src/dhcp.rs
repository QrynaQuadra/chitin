//! DHCP client (RFC 2131) for one Ethernet interface. Runs until it is stopped.

use std::fs;
use std::io::{self, ErrorKind, Read};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::linux;

const MAGIC: [u8; 4] = [99, 130, 83, 99];
const DISCOVER: u8 = 1;
const OFFER: u8 = 2;
const REQUEST: u8 = 3;
const ACK: u8 = 5;
const NAK: u8 = 6;

#[derive(Debug, Clone, PartialEq)]
struct Lease {
    address: Ipv4Addr,
    mask: Ipv4Addr,
    gateway: Option<Ipv4Addr>,
    dns: Vec<Ipv4Addr>,
    server: Ipv4Addr,
    seconds: u32,
}

/// What a message asks for.
#[derive(Default)]
struct Ask {
    kind: u8,
    /// Our address when it is being renewed.
    current: Option<Ipv4Addr>,
    /// Address and server of the accepted offer.
    accept: Option<(Ipv4Addr, Ipv4Addr)>,
}

fn message(id: u32, mac: [u8; 6], ask: &Ask) -> Vec<u8> {
    let mut m = vec![0; 236];
    m[..4].copy_from_slice(&[1, 1, 6, 0]); // request, Ethernet, 6 address bytes
    m[4..8].copy_from_slice(&id.to_be_bytes());
    match ask.current {
        Some(ip) => m[12..16].copy_from_slice(&ip.octets()),
        // Without an address the kernel takes only broadcast answers.
        None => m[10] = 0x80,
    }
    m[28..34].copy_from_slice(&mac);
    m.extend(MAGIC);
    m.extend([53, 1, ask.kind]);
    m.extend([61, 7, 1]);
    m.extend(mac);
    if let Some((address, server)) = ask.accept {
        m.extend([50, 4]);
        m.extend(address.octets());
        m.extend([54, 4]);
        m.extend(server.octets());
    }
    m.extend([55, 4, 1, 3, 6, 51, 255]); // wanted: mask, gateway, DNS, lease time
    m.resize(m.len().max(300), 0);
    m
}

/// Message type and lease of an answer to us; None for anything else.
fn parse(m: &[u8], id: u32, mac: [u8; 6]) -> Option<(u8, Lease)> {
    let ours = m.len() > 240 && m[0] == 2 && m[4..8] == id.to_be_bytes() && m[28..34] == mac;
    if !ours || m[236..240] != MAGIC {
        return None;
    }
    let ip = |b: &[u8]| Some(Ipv4Addr::from(<[u8; 4]>::try_from(b.get(..4)?).ok()?));
    let mut kind = 0;
    let mut lease = Lease {
        address: ip(&m[16..20])?,
        mask: Ipv4Addr::new(255, 255, 255, 0),
        gateway: None,
        dns: Vec::new(),
        server: Ipv4Addr::UNSPECIFIED,
        seconds: 3600,
    };
    let mut rest = &m[240..];
    while let [code, tail @ ..] = rest {
        match code {
            0 => {
                rest = tail;
                continue;
            }
            255 => break,
            _ => {}
        }
        let len = usize::from(*tail.first()?);
        let data = tail.get(1..1 + len)?;
        rest = &tail[1 + len..];
        match code {
            1 => lease.mask = ip(data)?,
            3 => lease.gateway = ip(data),
            6 => lease.dns = data.chunks_exact(4).filter_map(ip).collect(),
            51 => lease.seconds = u32::from(ip(data)?),
            53 => kind = *data.first()?,
            54 => lease.server = ip(data)?,
            _ => {}
        }
    }
    let usable = !lease.address.is_unspecified() && !lease.address.is_broadcast() && !lease.address.is_loopback();
    (kind == NAK || usable).then_some((kind, lease))
}

struct Client {
    name: String,
    mac: [u8; 6],
    socket: UdpSocket,
}

impl Client {
    fn open(name: &str) -> Result<Client, String> {
        linux::up(name)?;
        let mac = linux::mac(name)?;
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 68)).map_err(|e| format!("port 68: {e}"))?;
        socket.set_broadcast(true).map_err(|e| e.to_string())?;
        linux::bind_to(&socket, name)?;
        Ok(Client { name: name.into(), mac, socket })
    }

    /// Send `ask` and wait for an answer of one of the kinds.
    fn exchange(&self, to: Ipv4Addr, ask: &Ask, kinds: &[u8], wait: Duration) -> io::Result<(u8, Lease)> {
        let mut id = [0; 4];
        fs::File::open("/dev/urandom")?.read_exact(&mut id)?;
        let id = u32::from_be_bytes(id);
        self.socket.send_to(&message(id, self.mac, ask), SocketAddrV4::new(to, 67))?;
        let end = Instant::now() + wait;
        let mut buffer = [0; 1500];
        loop {
            let left = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero());
            self.socket.set_read_timeout(Some(left.ok_or(ErrorKind::TimedOut)?))?;
            let n = self.socket.recv(&mut buffer)?;
            if let Some(answer) = parse(&buffer[..n], id, self.mac).filter(|(kind, _)| kinds.contains(kind)) {
                return Ok(answer);
            }
        }
    }

    /// One try to get a new lease.
    fn obtain(&self, wait: Duration) -> io::Result<Lease> {
        let broadcast = Ipv4Addr::BROADCAST;
        let (_, offer) = self.exchange(broadcast, &Ask { kind: DISCOVER, ..Ask::default() }, &[OFFER], wait)?;
        let ask = Ask { kind: REQUEST, accept: Some((offer.address, offer.server)), ..Ask::default() };
        match self.exchange(broadcast, &ask, &[ACK, NAK], wait)? {
            (ACK, lease) => Ok(lease),
            _ => Err(io::Error::other("the server took its offer back")),
        }
    }

    /// Keep the lease alive; returns when the address may no longer be used.
    fn hold(&self, mut lease: Lease) -> Result<(), String> {
        let mut since = Instant::now();
        loop {
            let length = Duration::from_secs(lease.seconds.into());
            let Some(left) = length.checked_sub(since.elapsed()).filter(|l| !l.is_zero()) else {
                println!("lease of {} ended", lease.address);
                return Ok(());
            };
            // Halfway first, then halfway through what is left.
            thread::sleep((left / 2).max(Duration::from_secs(1)).min(left));
            // The server that gave the lease, then any.
            let to = if left > length / 4 { lease.server } else { Ipv4Addr::BROADCAST };
            let ask = Ask { kind: REQUEST, current: Some(lease.address), ..Ask::default() };
            let asked = Instant::now();
            match self.exchange(to, &ask, &[ACK, NAK], Duration::from_secs(5)) {
                Ok((ACK, new)) => {
                    // Some servers leave their id out of a renewal.
                    let server = if new.server.is_unspecified() { lease.server } else { new.server };
                    let new = Lease { server, ..new };
                    if (Lease { seconds: lease.seconds, ..new.clone() }) != lease {
                        self.apply(&new)?;
                    }
                    println!("renewed {} for {} s", new.address, new.seconds);
                    (lease, since) = (new, asked);
                }
                Ok(_) => {
                    println!("the server refused to renew {}", lease.address);
                    return Ok(());
                }
                Err(_) => {}
            }
        }
    }

    fn apply(&self, lease: &Lease) -> Result<(), String> {
        // Removes the routes of the old address too.
        self.clear();
        linux::set_ipv4(&self.name, &lease.address.to_string(), &lease.mask.to_string())?;
        if let Some(gateway) = lease.gateway {
            linux::add_default_route(&gateway.to_string())?;
        }
        if !lease.dns.is_empty() {
            let lines: String = lease.dns.iter().map(|ip| format!("nameserver {ip}\n")).collect();
            write("/etc/resolv.conf", &format!("# Written by chitin-net (DHCP).\n{lines}"))?;
        }
        println!("{} has {} for {} s", self.name, lease.address, lease.seconds);
        Ok(())
    }

    fn clear(&self) {
        linux::clear_ipv4(&self.name);
    }
}

fn write(path: &str, text: &str) -> Result<(), String> {
    let tmp = format!("{path}.new");
    let save = fs::write(&tmp, text).and_then(|()| fs::rename(&tmp, path));
    save.map_err(|e| format!("{path}: {e}"))
}

pub fn run(name: &str) -> Result<(), String> {
    let client = Client::open(name)?;
    client.clear();
    loop {
        let mut wait = Duration::from_secs(2);
        let lease = loop {
            match client.obtain(wait) {
                Ok(lease) => break lease,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    println!("no DHCP server answers");
                }
                Err(e) => {
                    println!("{e}");
                    thread::sleep(wait);
                }
            }
            wait = (wait * 2).min(Duration::from_secs(64));
        };
        client.apply(&lease)?;
        client.hold(lease)?;
        client.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: [u8; 6] = [2, 0, 0, 0, 0, 9];

    fn answer(options: &[u8]) -> Vec<u8> {
        let mut m = message(7, MAC, &Ask::default());
        m.truncate(240);
        m[0] = 2;
        m[16..20].copy_from_slice(&[10, 0, 2, 15]);
        m.extend(options);
        m
    }

    #[test]
    fn answers() {
        let m = answer(&[
            53, 1, 5, 0, 1, 4, 255, 255, 0, 0, 3, 8, 10, 0, 2, 2, 10, 0, 2, 9, 6, 8, 1, 1, 1, 1, 8, 8, 8, 8, 51, 4,
            0, 0, 1, 0, 54, 4, 10, 0, 2, 2, 12, 1, b'x', 255, 9, 9,
        ]);
        let (kind, lease) = parse(&m, 7, MAC).unwrap();
        assert_eq!(kind, ACK);
        assert_eq!(lease, Lease {
            address: Ipv4Addr::new(10, 0, 2, 15),
            mask: Ipv4Addr::new(255, 255, 0, 0),
            gateway: Some(Ipv4Addr::new(10, 0, 2, 2)),
            dns: vec![Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(8, 8, 8, 8)],
            server: Ipv4Addr::new(10, 0, 2, 2),
            seconds: 256,
        });
        assert!(parse(&m, 8, MAC).is_none(), "another transaction");
        assert!(parse(&m, 7, [0; 6]).is_none(), "another machine");
        // Cut anywhere, it must not panic.
        for end in 0..m.len() {
            let _ = parse(&m[..end], 7, MAC);
        }
        for bad in [&[53u8, 9, 5][..], &[1, 2, 255, 0], &[51, 0], &[53, 0], &[53]] {
            assert!(parse(&answer(bad), 7, MAC).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn requests() {
        let server = Ipv4Addr::new(10, 0, 2, 2);
        let m = message(7, MAC, &Ask { kind: REQUEST, accept: Some((Ipv4Addr::new(10, 0, 2, 15), server)), current: None });
        assert_eq!((m.len(), m[10]), (300, 0x80));
        assert_eq!(m[240..243], [53, 1, 3]);
        assert_eq!(m[252..264], [50, 4, 10, 0, 2, 15, 54, 4, 10, 0, 2, 2]);
        let m = message(7, MAC, &Ask { kind: REQUEST, accept: None, current: Some(server) });
        assert_eq!((&m[12..16], m[10]), (&[10, 0, 2, 2][..], 0));
    }
}
