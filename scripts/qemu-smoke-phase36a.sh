#!/usr/bin/env bash
# Phase 3.6a: supervised services and their control from the shell (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

O="$SMOKE_DIR/overlay"
mkdir -p "$O/etc/chitin"
cp "$ROOT/etc/chitin/services.toml" "$O/etc/chitin/"
cat >>"$O/etc/chitin/services.toml" <<'EOF'
[[service]]
name = "klog"
command = "/bin/cat /proc/kmsg"
[[service]]
name = "broken"
command = "/bin/cat /no/such/file"
[[service]]
name = "script"
command = "/root/examples/hello.chi"
[[service]]
name = "typo"
comand = "/bin/ls"
EOF
(cd "$O" && find . -print0 | cpio --null --create --quiet --format=newc | gzip) >"$SMOKE_DIR/overlay.gz"
cat "$BUILD_DIR/initramfs.cpio.gz" "$SMOKE_DIR/overlay.gz" >"$SMOKE_DIR/initrd"

INITRD="$SMOKE_DIR/initrd" smoke_start qemu-run.sh
cmd 'service list | filter name == "klog" | show'
cmd 'service list | filter name == "broken" and restarts > 0 | show'
cmd 'service stop klog'
cmd 'service list | filter ref == "service:klog" | service start'
cmd 'for s in service list | filter name == "klog" { kill -KILL ${s.pid} }'
sleep 2
cmd 'for s in service list | filter name == "klog" { echo "again ${s.state} ${s.restarts}" }'
cmd 'grep "Linux version" /var/log/klog.log | wc -l'
cmd 'grep found /var/log/script.log'
cmd 'head -n 2 /var/log/broken.log'
cmd 'service stop nope'
cmd 'ls /bin | service stop'
cmd 'ls -l /run'
cmd 'service stop broken'
cmd 'poweroff'
wait_text 'reboot: Power down'
wait "$QEMU_PID" || true
tr -d '\r' <"$LOG" >"$LOG.txt"

expect '\[ WARN \] services\.toml:[0-9]+: unknown key .comand.'
expect '\[ OK \] Service klog started'
expect $'klog\trunning\t[1-9][0-9]*\t/bin/cat /proc/kmsg'
expect $'broken\t(waiting|running)\t[0-9]+\t.*'
expect 'klog +stopped +0 .*'
expect 'klog +running +[1-9][0-9]* .*'
expect 'again running 1'
expect 'shell found'
expect 'cat: /no/such/file: No such file or directory.*'
expect '\[init\] ended with exit status: 1, restart in 1s'
expect "service: no service 'nope' in services\.toml"
expect 'chitin: service: needs services from service list'
expect 'drwx------ +[0-9]+ chitin'
expect 'broken +stopped +0 .*'
if grep -q 'Killing processes' "$LOG.txt"; then
  echo "[FAIL] a service ignored SIGTERM"
  FAIL=1
fi
smoke_end
