#!/usr/bin/env bash
# Phase 3.7: DHCP, ping, mounts, edit, clock, host name, log rotation (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

DISK_IMG="$SMOKE_DIR/data.img"
truncate -s 16M "$DISK_IMG"
mkfs.ext4 -q -F "$DISK_IMG"

O="$SMOKE_DIR/overlay"
mkdir -p "$O/etc/chitin" "$O/root"
echo testbox >"$O/etc/hostname"
cat "$ROOT/etc/chitin/services.toml" - >"$O/etc/chitin/services.toml" <<'END'

[[service]]
name = "chatty"
command = "/root/chatty.chi"
END
cat >"$O/root/chatty.chi" <<'END'
#!/bin/chitin-sh
cat /bin/shell
while (true) { sleep 1 }
END
chmod +x "$O/root/chatty.chi"
smoke_overlay

INITRD="$SMOKE_DIR/initrd" smoke_start qemu-run.sh -drive "file=$DISK_IMG,format=raw,if=virtio"
smoke_network
cmd 'cat /var/log/dhcp.log'
cmd 'service list | filter name == "dhcp" | show'
cmd 'cat /etc/resolv.conf'
cmd 'cat /proc/net/route'
cmd 'ping -c 2 10.0.2.2'
cmd 'cat /proc/sys/kernel/hostname'
cmd 'mount /dev/vda /tmp'
cmd 'df | filter path == "/tmp" | show'
cmd 'mkdir -p /tmp/a/b'
cmd 'edit /tmp/a/b/note.txt'
wait_text 'Ctrl-S save'
keys $'written in chitin\x13'
wait_text 'Saved'
keys $'\x11'
cmd 'cat /tmp/a/*/*.txt'
cmd 'umount /dev/vda'
cmd 'ls /tmp | wc -l'
cmd 'mount -t ext4 -r /dev/vda /tmp'
cmd 'touch /tmp/new'
cmd 'date -s "2030-05-06 07:08:09"'
cmd 'date'
cmd 'mount | grep devpts'
cmd 'sleep 10'
cmd 'ls /var/log | filter name == "chatty.log.1" | show'
cmd 'ls /var/log | filter name == "chatty.log" | show'
smoke_stop

expect 'eth0 has 10\.0\.2\.15 for [0-9]+ s'
expect $'dhcp\trunning\t[0-9]+\t/bin/chitin-net dhcp'
expect 'nameserver 10\.0\.2\.3'
expect $'eth0\t00000000\t0202000A\t.*'
expect '10\.0\.2\.2: seq 2, [0-9.]+ ms'
expect '2 of 2 answered'
expect 'testbox'
expect '/dev/vda .* free +/tmp'
expect 'written in chitin'
expect ' *0'
expect 'touch: /tmp/new: Read-only file system.*'
expect '2030-05-06 07:0[89]:[0-9]+ UTC'
expect 'devpts on /dev/pts type devpts .*'
expect $'chatty\.log\.1\t1048576\t/var/log/chatty\.log\.1'
expect $'chatty\.log\t0\t/var/log/chatty\.log'
smoke_end
