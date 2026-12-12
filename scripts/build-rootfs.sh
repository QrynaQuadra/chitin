#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

BIN_DIR="$CARGO_TARGET_DIR/$TARGET/release"
for bin in init shell; do
  if [[ ! -f "$BIN_DIR/$bin" ]]; then
    echo "[chitin] Missing $BIN_DIR/$bin — run scripts/build-userspace.sh first." >&2
    exit 1
  fi
done

echo "[chitin] Assembling rootfs at $ROOTFS_DIR ..."
rm -rf "$ROOTFS_DIR"
mkdir -p "$ROOTFS_DIR"/{bin,etc,proc,sys,dev,tmp,run,var/lib/molt,etc/chitin}

install -m 0755 "$BIN_DIR/init" "$ROOTFS_DIR/bin/init"
install -m 0755 "$BIN_DIR/shell" "$ROOTFS_DIR/bin/shell"
ln -sf shell "$ROOTFS_DIR/bin/sh"

# Optional: ship molt early
if [[ -f "$BIN_DIR/molt" ]]; then
  install -m 0755 "$BIN_DIR/molt" "$ROOTFS_DIR/bin/molt"
fi

touch "$ROOTFS_DIR/etc/chitin/.keep"

echo "[chitin] Rootfs ready."
find "$ROOTFS_DIR" -maxdepth 3 -type f -o -type l | sort