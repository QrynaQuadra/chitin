#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

if [[ "${ROOT}" == /mnt/* ]]; then
  CHITIN_NATIVE="${CHITIN_NATIVE:-$HOME/.cache/chitin}"
  DISK="${DISK_IMG:-$CHITIN_NATIVE/chitin-disk.img}"
else
  DISK="${DISK_IMG:-$BUILD_DIR/chitin-disk.img}"
fi
if [[ ! -f "$DISK" ]]; then
  echo "[chitin] Missing $DISK — run scripts/build-disk.sh first." >&2
  exit 1
fi

CMDLINE="${CMDLINE:-rdinit=/bin/init root=/dev/vda console=ttyS0 loglevel=7}"
export CMDLINE

exec "$(dirname "$0")/qemu-run.sh" \
  -drive "file=$DISK,format=raw,if=virtio" \
  "$@"