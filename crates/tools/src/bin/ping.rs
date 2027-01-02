//! ICMP echo over IPv4.

#[cfg(not(unix))]
fn main() {
    tools::fail("ping", "supported on Linux only");
}

#[cfg(unix)]
fn main() {
    linux::main();
}

#[cfg(unix)]
mod linux {
    use std::env;
    use std::io::{self, ErrorKind};
    use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs, UdpSocket};
    use std::thread;
    use std::time::{Duration, Instant};

    use rustix::net::{ipproto, socket, AddressFamily, SocketType};

    const WAIT: Duration = Duration::from_secs(2);

    /// The Internet checksum (RFC 1071).
    fn checksum(data: &[u8]) -> u16 {
        let words = data.chunks(2).map(|w| u32::from(w[0]) << 8 | u32::from(*w.get(1).unwrap_or(&0)));
        let mut sum: u32 = words.sum();
        while sum > 0xffff {
            sum = (sum & 0xffff) + (sum >> 16);
        }
        !(sum as u16)
    }

    fn request(id: u16, seq: u16) -> Vec<u8> {
        let mut p = vec![8, 0, 0, 0];
        p.extend(id.to_be_bytes());
        p.extend(seq.to_be_bytes());
        p.extend([b'c'; 56]);
        let sum = checksum(&p);
        p[2..4].copy_from_slice(&sum.to_be_bytes());
        p
    }

    /// Sequence number of an echo reply; a raw socket puts the IP header in front.
    fn reply(mut packet: &[u8], raw: bool, id: u16) -> Option<u16> {
        if raw {
            packet = packet.get(usize::from(packet.first()? & 15) * 4..)?;
        }
        let header = packet.get(..8)?;
        // Without raw access the kernel chooses the id and checks it.
        let mine = !raw || header[4..6] == id.to_be_bytes();
        (header[0] == 0 && mine).then(|| u16::from_be_bytes([header[6], header[7]]))
    }

    fn find(host: &str) -> io::Result<Ipv4Addr> {
        let found = (host, 0).to_socket_addrs()?.find_map(|a| match a.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        });
        found.ok_or_else(|| io::Error::new(ErrorKind::NotFound, "no IPv4 address"))
    }

    fn open() -> io::Result<(UdpSocket, bool)> {
        // std's UdpSocket only wraps the calls sendto and recvfrom, so it fits ICMP too.
        let open = |kind| socket(AddressFamily::INET, kind, Some(ipproto::ICMP)).map(UdpSocket::from);
        match open(SocketType::RAW) {
            Ok(s) => Ok((s, true)),
            Err(e) => open(SocketType::DGRAM).map(|s| (s, false)).map_err(|_| e.into()),
        }
    }

    pub fn main() {
        let args: Vec<String> = env::args().skip(1).collect();
        let (host, count) = match args.as_slice() {
            [host] => (host, Some(4)),
            [flag, n, host] | [host, flag, n] if flag == "-c" => (host, n.parse::<u16>().ok()),
            _ => (&String::new(), None),
        };
        let Some(count) = count else {
            tools::fail("ping", "usage: ping [-c count] host");
        };
        let address = find(host).unwrap_or_else(|e| tools::fail("ping", format!("{host}: {e}")));
        let (socket, raw) = open().unwrap_or_else(|e| tools::fail("ping", format!("socket: {e}")));
        let id = std::process::id() as u16;
        let mut received = 0;
        for seq in 1..=count {
            if seq > 1 {
                thread::sleep(Duration::from_secs(1));
            }
            let start = Instant::now();
            match socket.send_to(&request(id, seq), (address, 0)).and_then(|_| wait(&socket, raw, id, seq, start)) {
                Ok(()) => {
                    received += 1;
                    let ms = start.elapsed().as_secs_f64() * 1000.0;
                    tools::print_line(format!("{address}: seq {seq}, {ms:.1} ms"));
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    tools::print_line(format!("{address}: seq {seq}, no answer"));
                }
                Err(e) => tools::print_line(format!("{address}: seq {seq}, {e}")),
            }
        }
        tools::print_line(format!("{received} of {count} answered"));
        std::process::exit(i32::from(received == 0));
    }

    fn wait(socket: &UdpSocket, raw: bool, id: u16, seq: u16, start: Instant) -> io::Result<()> {
        let mut buffer = [0; 1500];
        loop {
            let left = WAIT.checked_sub(start.elapsed()).filter(|d| !d.is_zero());
            socket.set_read_timeout(Some(left.ok_or(ErrorKind::TimedOut)?))?;
            let (n, _) = socket.recv_from(&mut buffer)?;
            if reply(&buffer[..n], raw, id) == Some(seq) {
                return Ok(());
            }
        }
    }

    #[test]
    fn packets() {
        let p = request(0x1234, 7);
        assert_eq!(checksum(&p), 0);
        let mut answer = vec![0x45; 20];
        answer.extend(&p);
        assert_eq!(reply(&answer, true, 0x1234), None); // a request, not a reply
        answer[20] = 0;
        assert_eq!(reply(&answer, true, 0x1234), Some(7));
        assert_eq!(reply(&answer, true, 1), None);
        assert_eq!(reply(&answer[20..], false, 1), Some(7));
        assert_eq!(reply(&answer[..24], true, 0x1234), None);
        assert_eq!(reply(&[], true, 1), None);
    }
}
