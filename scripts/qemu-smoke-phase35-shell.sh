#!/usr/bin/env bash
# Phase 3.5 tracks A–C: tools, object shell and .chi scripts (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

smoke_start qemu-run.sh
cmd 'ls /bin | filter name == "shell" and size > 1024 | show'
cmd 'open 1'
cmd 'ls /bin | filter size > 1GB | show'
cmd 'ls -l /bin | grep chitin-net'
cmd 'pick where name == "shell"'
cmd 'focus /etc/chitin'
cmd 'pwd'
cmd 'back'
cmd 'cp /etc/chitin/network.toml /tmp/n'
cmd 'cp /tmp/n /tmp/n'
cmd 'head -n 3 /tmp/n | tail -n 1 | wc -w'
cmd 'find /etc -name molt.toml'
cmd 'chitin-sh /root/examples/hello.chi'
cmd '/root/examples/hello.chi > /tmp/hello.out'
cmd 'if (grep countdown /tmp/hello.out > /dev/null) { echo script-ok }'
smoke_stop

expect $'shell\t[0-9]+\t/bin/shell'
expect '/bin/shell'
expect '-rwxr-xr-x +[0-9]+ chitin-net'
expect '/etc/chitin'
expect 'cp: /tmp/n: cannot copy onto or into itself'
expect ' *3'
expect '/etc/chitin/molt\.toml'
expect 'hello from Chitin'
expect 'files over 1KB: [0-9]+, first: cat'
expect 'countdown 1'
expect 'shell found'
expect 'script-ok'
smoke_end
