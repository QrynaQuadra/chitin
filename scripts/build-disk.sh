#!/usr/bin/env bash
# Create a raw ext4 disk image and populate from build/rootfs (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"

SIZE_MB="${DISK_SIZE_MB:-512}"
# drvfs (/mnt/c) often cannot use loop mount; keep disk on Linux FS when needed.
if [[ "${ROOT}" == /mnt/* ]]; then
  CHITIN_NATIVE="${CHITIN_NATIVE:-$HOME/.cache/chitin}"
  DISK_IMG="${DISK_IMG:-$CHITIN_NATIVE/chitin-disk.img}"
else
  DISK_IMG="${DISK_IMG:-$BUILD_DIR/chitin-disk.img}"
fi
mkdir -p "$(dirname "$DISK_IMG")"

if [[ ! -d "$ROOTFS_DIR" ]]; then
  echo "[chitin] Missing rootfs — run build-rootfs.sh first." >&2
  exit 1
fi

echo "[chitin] Creating ${SIZE_MB}MB ext4 image at $DISK_IMG ..."
truncate -s "${SIZE_MB}M" "$DISK_IMG"
mkfs.ext4 -F "$DISK_IMG" >/dev/null

MNT="$(mktemp -d)"
cleanup() { umount "$MNT" 2>/dev/null || true; rmdir "$MNT" 2>/dev/null || true; }
trap cleanup EXIT

mount_disk() {
  mount -o loop "$DISK_IMG" "$MNT"
}
if ! mount_disk 2>/dev/null; then
  if command -v sudo >/dev/null && sudo -n true 2>/dev/null; then
    sudo mount -o loop "$DISK_IMG" "$MNT"
  else
  echo "[chitin] loop mount failed — try: wsl -u root ./scripts/build-disk.sh" >&2
    exit 1
  fi
fi
cp -a "$ROOTFS_DIR"/* "$MNT"/
sync
umount "$MNT" 2>/dev/null || sudo umount "$MNT" 2>/dev/null
trap - EXIT

echo "[chitin] Disk ready: $DISK_IMG"
ls -lh "$DISK_IMG"