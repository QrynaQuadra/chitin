#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

KERNEL="$BUILD_DIR/vmlinuz"
INITRD="${INITRD:-$BUILD_DIR/initramfs.cpio.gz}"

for f in "$KERNEL" "$INITRD"; do
  if [[ ! -f "$f" ]]; then
    echo "[chitin] Missing $f — run scripts/build-all.sh first." >&2
    exit 1
  fi
done

CMDLINE="${CMDLINE:-rdinit=/bin/init console=ttyS0 loglevel=7}"

exec qemu-system-x86_64 \
  -machine pc \
  -cpu qemu64 \
  -m "${MEMORY:-512M}" \
  -netdev user,id=net0 \
  -device e1000,netdev=net0 \
  -kernel "$KERNEL" \
  -initrd "$INITRD" \
  -append "$CMDLINE" \
  -nographic \
  -no-reboot \
  "$@"