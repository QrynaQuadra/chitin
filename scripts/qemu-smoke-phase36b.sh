#!/usr/bin/env bash
# Phase 3.6b: functions, kits and object templates (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

smoke_start qemu-run.sh
cmd 'chitin-sh /root/examples/import-demo.chi'
cmd 'if (chitin-sh /root/examples/import-demo.chi > /dev/null) { echo demo-exit-0 }'
cmd 'import fs'
cmd 'fs.files("/bin") | filter name == "init" | open /bin/init'
cmd 'fn twice(n) { return n * 2 }'
cmd 'echo "twice ${twice(21)}"'
cmd 'chitin-sh /lib/chitin/kits/fs.kit'
cmd 'object data service { name: String }'
cmd 'for s in service list { echo ${s.ref} }'
smoke_stop

expect '/etc/chitin: [0-9]+ files'
expect $'network.toml\t[0-9]+\t/etc/chitin/network.toml'
expect '3 words: one, two, three'
expect 'demo-exit-0'
expect '/bin/init'
expect 'twice 42'
expect 'chitin: /lib/chitin/kits/fs.kit: .kit files are modules, not scripts'
expect 'chitin: object: expected a name with a capital first letter'
smoke_end
