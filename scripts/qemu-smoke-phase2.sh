#!/usr/bin/env bash
# Phase 2 console smoke test (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

smoke_start qemu-run.sh
cmd 'ls /bin'
cmd 'uname -a'
cmd 'pwd'
cmd 'mkdir /tmp/p2test'
cmd 'ls -a /tmp'
cmd 'echo hello-chitin > /tmp/out.txt'
cmd 'cat /tmp/out.txt'
cmd 'echo piped-test | cat'
cmd 'exit'
cmd 'echo restarted'
smoke_stop

for line in uname '.*Linux.* 6\.6.*' / p2test hello-chitin piped-test restarted; do expect "$line"; done
smoke_end
