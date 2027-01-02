#!/usr/bin/env bash
# Phase 3.5.1: Ctrl-C, processes, line editing, reboot, and poweroff with a clean disk (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

power_down() { # <command> <kernel message>
  cmd "$1"
  wait_text "$2"
  wait "$QEMU_PID" || true
  tr -d '\r' <"$LOG" >"$LOG.txt"
  rm -f "$SMOKE_DIR/in"
  SENT=0
}

smoke_start qemu-run.sh
cmd 'cat'
sleep 1
keys $'\x03'
cmd 'echo after-cat'
cmd 'while (true) { }'
sleep 1
keys $'\x03'
cmd $'echo acb\x1b[D\x1b[D\x7fx' # xcb
cmd $'\x1b[A!'
cmd 'ps | filter pid == 1 | show'
cmd 'ps -a | filter name == "kthreadd" | show'
cmd 'echo moved > /tmp/m'
cmd 'mv /tmp/m /dev/m' # /dev is another file system
cmd 'cat /dev/m'
power_down 'reboot' 'reboot: Restarting system'
for line in after-cat xcb 'xcb!' $'1\tsleeping\t[0-9]+\tinit' $'2\tsleeping\t0\tkthreadd' moved; do expect "$line"; done
expect '\[ INFO \] Rebooting\.\.\.'

export DISK_IMG="$SMOKE_DIR/disk.img"
truncate -s 64M "$DISK_IMG"
mkfs.ext4 -q -F -d "$ROOTFS_DIR" "$DISK_IMG"
export CMDLINE="rdinit=/bin/init root=/dev/vda rw console=ttyS0 loglevel=3"
smoke_start qemu-run-disk.sh
cmd 'echo unsaved > /root/note'
power_down 'poweroff' 'reboot: Power down'
expect '\[ OK \] Root file system is read-only'
if grep -q 'Killing processes' "$LOG.txt"; then
  echo "[FAIL] something ignored SIGTERM"
  FAIL=1
fi
if [[ "$(debugfs -R 'cat /root/note' "$DISK_IMG" 2>/dev/null)" == unsaved ]] &&
  ! dumpe2fs -h "$DISK_IMG" 2>/dev/null | grep -q needs_recovery &&
  e2fsck -fn "$DISK_IMG" >/dev/null 2>&1; then
  echo "[ OK ] the disk is clean and has the last file"
else
  echo "[FAIL] disk after poweroff"
  FAIL=1
fi
smoke_end
