#!/usr/bin/env bash
# Root disk: a package survives a power cut, and a missing disk still gives a shell (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

export DISK_IMG="$SMOKE_DIR/disk.img"
truncate -s 64M "$DISK_IMG"
mkfs.ext4 -q -F -d "$ROOTFS_DIR" "$DISK_IMG" # fills the image without mounting it
export CMDLINE="rdinit=/bin/init root=/dev/vda rw console=ttyS0 loglevel=3"

boot() { # <runner> <command…>
  rm -f "$SMOKE_DIR/in"
  SENT=0
  smoke_start "$1"
  for c in "${@:2}"; do cmd "$c"; done
  smoke_stop
}

boot qemu-run-disk.sh 'molt add /var/lib/molt/example-hello.molt' 'grep vda /proc/mounts'
expect '/dev/vda / ext4 .*'
# QEMU was killed right after the install. The socket file of the first boot is still on the disk.
boot qemu-run-disk.sh 'hello' 'service stop nope'
expect "service: no service 'nope' in services\\.toml"
expect 'hello package 0\.1\.0'
boot qemu-run.sh 'echo fallback-shell'
expect 'fallback-shell'
expect '\[ WARN \] No root disk; staying on the initramfs'
smoke_end
