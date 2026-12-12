#!/usr/bin/env bash
set -euo pipefail
DIR="$(dirname "$0")"

"$DIR/build-userspace.sh"
"$DIR/build-rootfs.sh"
"$DIR/build-initramfs.sh"

if [[ "${SKIP_KERNEL:-0}" != "1" ]]; then
  "$DIR/build-kernel.sh"
fi

echo "[chitin] Build complete. Run: scripts/qemu-run.sh"