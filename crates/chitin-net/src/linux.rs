use std::ffi::{c_char, c_void, CString};
use std::mem;

use libc::{
    ifreq, ioctl, socket, sockaddr, sockaddr_in, AF_INET, IFF_UP, SIOCGIFFLAGS, SIOCSIFADDR,
    SIOCADDRT, SIOCSIFFLAGS, SIOCSIFNETMASK, SOCK_DGRAM,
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
    let fd = unsafe { socket(AF_INET, SOCK_DGRAM, 0) };
    if fd < 0 {
        return Err("chitin-net: socket() failed".into());
    }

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

    unsafe { libc::close(fd) };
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

    let fd = unsafe { socket(AF_INET, SOCK_DGRAM, 0) };
    if fd < 0 {
        return Err("chitin-net: socket() failed".into());
    }
    let failed = unsafe { ioctl(fd, SIOCADDRT as libc::Ioctl, &route) } < 0;
    let e = std::io::Error::last_os_error();
    unsafe { libc::close(fd) };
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
