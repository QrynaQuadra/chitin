#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

if [[ ! -d "$ROOTFS_DIR" ]]; then
  echo "[chitin] No rootfs — run scripts/build-rootfs.sh first." >&2
  exit 1
fi

OUT="$BUILD_DIR/initramfs.cpio.gz"
echo "[chitin] Packing initramfs -> $OUT"
(
  cd "$ROOTFS_DIR"
  find . -print0 | cpio --null --create --verbose --format=newc
) | gzip -9 > "$OUT"

ls -lh "$OUT"