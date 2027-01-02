#!/usr/bin/env bash
# Phase 3: static network at boot and local packages (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

mkdir -p "$SMOKE_DIR/overlay/etc/chitin"
cat >"$SMOKE_DIR/overlay/etc/chitin/network.toml" <<'END'
[loopback]
interface = "lo"
[ethernet]
interface = "eth0"
address = "10.0.2.15"
netmask = "255.255.255.0"
gateway = "10.0.2.2"
END
smoke_overlay

INITRD="$SMOKE_DIR/initrd" smoke_start qemu-run.sh
cmd 'molt list'
cmd 'molt add /var/lib/molt/example-hello.molt'
cmd 'molt list'
cmd 'cat /etc/chitin/snippets/hello.txt'
cmd 'hello'
cmd 'molt shed hello'
cmd 'hello'
# The kernel's own view: address and gateway are little-endian hex on x86.
cmd 'cat /var/log/dhcp.log'
cmd 'cat /proc/net/route'
cmd 'cat /proc/net/fib_trie | grep 10.0.2'
smoke_stop

expect '\[ OK \] eth0 up 10\.0\.2\.15'
expect '\[ OK \] default route via 10\.0\.2\.2'
expect '/etc/chitin/network\.toml sets a static address; nothing to do'
expect 'molt: installed hello 0\.1\.0'
expect 'hello 0\.1\.0'
expect 'installed-by=molt-example'
expect 'hello package 0\.1\.0'
expect 'molt: removed hello 0\.1\.0'
expect 'chitin: hello: command not found'
expect $'eth0\t00000000\t0202000A\t.*'
expect $'eth0\t0002000A\t00000000\t.*\t00FFFFFF\t.*'
expect '.*10\.0\.2\.15'
smoke_end
