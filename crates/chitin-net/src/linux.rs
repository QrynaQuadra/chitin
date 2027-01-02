use std::ffi::{c_char, c_void, CString};
use std::mem;
use std::net::UdpSocket;
use std::os::fd::AsRawFd;

use libc::{
    ifreq, ioctl, sockaddr, sockaddr_in, AF_INET, IFF_UP, SIOCGIFFLAGS, SIOCSIFADDR, SIOCADDRT,
    SIOCSIFFLAGS, SIOCSIFNETMASK,
};

/// Address in network byte order, as `s_addr` stores it.
fn parse_ipv4(s: &str) -> Result<u32, String> {
    let parts: Vec<_> = s.split('.').collect();
    if parts.len() != 4 {
        return Err(format!("chitin-net: invalid address '{s}'"));
    }
    let mut octets = [0u8; 4];
    for (i, p) in parts.iter().enumerate() {
        octets[i] = p
            .parse()
            .map_err(|_| format!("chitin-net: invalid address '{s}'"))?;
    }
    Ok(u32::from_ne_bytes(octets))
}

fn ifr_name(name: &str) -> Result<[c_char; libc::IFNAMSIZ as usize], String> {
    if name.len() >= libc::IFNAMSIZ as usize {
        return Err(format!("chitin-net: interface name too long: {name}"));
    }
    let c = CString::new(name).map_err(|_| "chitin-net: bad interface name".to_string())?;
    let mut bytes = [0i8; libc::IFNAMSIZ as usize];
    let slice = c.as_bytes_with_nul();
    for (i, &b) in slice.iter().enumerate() {
        bytes[i] = b as i8;
    }
    Ok(bytes)
}

fn set_if_addr(fd: i32, ifr: &mut ifreq, addr: u32) -> Result<(), String> {
    unsafe {
        let mut sin: sockaddr_in = mem::zeroed();
        sin.sin_family = AF_INET as libc::sa_family_t;
        sin.sin_addr.s_addr = addr;
        std::ptr::copy_nonoverlapping(
            &sin as *const sockaddr_in as *const u8,
            &mut ifr.ifr_ifru.ifru_addr as *mut sockaddr as *mut u8,
            mem::size_of::<sockaddr_in>(),
        );
    }
    if unsafe { ioctl(fd, SIOCSIFADDR as libc::Ioctl, ifr as *mut _ as *mut c_void) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

fn set_if_netmask(fd: i32, ifr: &mut ifreq, mask: u32) -> Result<(), String> {
    unsafe {
        let mut sin: sockaddr_in = mem::zeroed();
        sin.sin_family = AF_INET as libc::sa_family_t;
        sin.sin_addr.s_addr = mask;
        std::ptr::copy_nonoverlapping(
            &sin as *const sockaddr_in as *const u8,
            &mut ifr.ifr_ifru.ifru_netmask as *mut sockaddr as *mut u8,
            mem::size_of::<sockaddr_in>(),
        );
    }
    if unsafe { ioctl(fd, SIOCSIFNETMASK as libc::Ioctl, ifr as *mut _ as *mut c_void) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

fn bring_up(fd: i32, ifr: &mut ifreq) -> Result<(), String> {
    if unsafe { ioctl(fd, SIOCGIFFLAGS as libc::Ioctl, ifr as *mut _ as *mut c_void) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    unsafe {
        ifr.ifr_ifru.ifru_flags |= IFF_UP as i16;
    }
    if unsafe { ioctl(fd, SIOCSIFFLAGS as libc::Ioctl, ifr as *mut _ as *mut c_void) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

pub fn set_ipv4(ifname: &str, addr: &str, netmask: &str) -> Result<(), String> {
    let socket = control()?;
    let fd = socket.as_raw_fd();
    let ip = parse_ipv4(addr)?;
    let mask = parse_ipv4(netmask)?;

    let mut ifr: ifreq = unsafe { mem::zeroed() };
    ifr.ifr_name = ifr_name(ifname)?;

    bring_up(fd, &mut ifr).map_err(|e| format!("chitin-net: bring up {ifname}: {e}"))?;

    ifr.ifr_name = ifr_name(ifname)?;
    set_if_addr(fd, &mut ifr, ip)
        .map_err(|e| format!("chitin-net: SIOCSIFADDR on {ifname}: {e}"))?;

    ifr.ifr_name = ifr_name(ifname)?;
    set_if_netmask(fd, &mut ifr, mask)
        .map_err(|e| format!("chitin-net: SIOCSIFNETMASK on {ifname}: {e}"))?;
    Ok(())
}

/// Any IPv4 socket takes the interface ioctls.
fn control() -> Result<UdpSocket, String> {
    UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("chitin-net: socket: {e}"))
}

fn request(ifname: &str) -> Result<ifreq, String> {
    let mut ifr: ifreq = unsafe { mem::zeroed() };
    ifr.ifr_name = ifr_name(ifname)?;
    Ok(ifr)
}

pub fn up(ifname: &str) -> Result<(), String> {
    let result = bring_up(control()?.as_raw_fd(), &mut request(ifname)?);
    result.map_err(|e| format!("bring up {ifname}: {e}"))
}

/// Remove the address, and with it the routes that use it.
pub fn clear_ipv4(ifname: &str) {
    if let (Ok(socket), Ok(mut ifr)) = (control(), request(ifname)) {
        // Fails when there is no address, which is just as good.
        let _ = set_if_addr(socket.as_raw_fd(), &mut ifr, 0);
    }
}

pub fn mac(ifname: &str) -> Result<[u8; 6], String> {
    let mut ifr = request(ifname)?;
    let fail = |what: &dyn std::fmt::Display| format!("{ifname}: {what}");
    if unsafe { ioctl(control()?.as_raw_fd(), libc::SIOCGIFHWADDR as libc::Ioctl, &mut ifr) } < 0 {
        return Err(fail(&std::io::Error::last_os_error()));
    }
    let address = unsafe { ifr.ifr_ifru.ifru_hwaddr };
    if address.sa_family != libc::ARPHRD_ETHER {
        return Err(fail(&"not an Ethernet interface"));
    }
    Ok(std::array::from_fn(|i| address.sa_data[i] as u8))
}

/// Send and receive only through this interface, even before it has an address.
pub fn bind_to(socket: &UdpSocket, ifname: &str) -> Result<(), String> {
    let result = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_BINDTODEVICE,
            ifname.as_ptr().cast(),
            ifname.len() as libc::socklen_t,
        )
    };
    if result < 0 {
        return Err(format!("bind to {ifname}: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

pub fn add_default_route(gateway: &str) -> Result<(), String> {
    let address = |s_addr: u32| -> sockaddr {
        let mut sin: sockaddr_in = unsafe { mem::zeroed() };
        sin.sin_family = AF_INET as libc::sa_family_t;
        sin.sin_addr.s_addr = s_addr;
        // Both are 16-byte C structs with the same family field.
        unsafe { mem::transmute(sin) }
    };
    let mut route: libc::rtentry = unsafe { mem::zeroed() };
    route.rt_dst = address(0);
    route.rt_genmask = address(0);
    route.rt_gateway = address(parse_ipv4(gateway)?);
    route.rt_flags = (libc::RTF_UP | libc::RTF_GATEWAY) as _;

    let socket = control()?;
    let failed = unsafe { ioctl(socket.as_raw_fd(), SIOCADDRT as libc::Ioctl, &route) } < 0;
    let e = std::io::Error::last_os_error();
    if failed && e.raw_os_error() != Some(libc::EEXIST) {
        return Err(format!("chitin-net: default route via {gateway}: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_in_network_order() {
        assert_eq!(parse_ipv4("10.0.2.15").unwrap().to_ne_bytes(), [10, 0, 2, 15]);
        assert!(parse_ipv4("10.0.2").is_err());
        assert!(parse_ipv4("10.0.2.256").is_err());
    }
}
