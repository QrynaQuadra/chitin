# Network

`/etc/chitin/network.toml` describes one Ethernet interface. The default asks the router for everything:

```toml
[ethernet]
interface = "eth0"
address = "dhcp"
```

The `dhcp` service gets an address, sets the gateway, writes the DNS servers to `/etc/resolv.conf` and renews the lease. This takes a few seconds after the first prompt.

```text
cat /var/log/dhcp.log      # what happened
ping 1.1.1.1               # is the Internet there?
service restart dhcp       # ask again
```

## Static address

```toml
[ethernet]
interface = "eth0"
address = "192.168.1.20"
netmask = "255.255.255.0"
gateway = "192.168.1.1"
```

Put the DNS server into `/etc/resolv.conf` yourself: `nameserver 192.168.1.1`. Then `reboot`.

## Limits

IPv4, one Ethernet interface, no Wi-Fi.

## Host name

The first line of `/etc/hostname`; it counts from the next boot.
