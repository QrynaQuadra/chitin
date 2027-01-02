#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

BIN_DIR="$CARGO_TARGET_DIR/$TARGET/release"
TOOL_BINS=(ls cat mkdir rm uname cp mv wc grep head tail find ps kill poweroff reboot service chmod ln touch sleep date df mount umount ping edit)
REQUIRED_BINS=(init shell molt chitin-net "${TOOL_BINS[@]}")
for bin in "${REQUIRED_BINS[@]}"; do
  if [[ ! -f "$BIN_DIR/$bin" ]]; then
    echo "[chitin] Missing $BIN_DIR/$bin — run scripts/build-userspace.sh first." >&2
    exit 1
  fi
done

echo "[chitin] Assembling rootfs at $ROOTFS_DIR ..."
rm -rf "$ROOTFS_DIR"
mkdir -p "$ROOTFS_DIR"/{bin,etc,proc,sys,dev,tmp,run,var/lib/molt,etc/chitin,lib/chitin/kits,root/examples}

install -m 0755 "$BIN_DIR/init" "$ROOTFS_DIR/bin/init"
install -m 0755 "$BIN_DIR/shell" "$ROOTFS_DIR/bin/shell"
install -m 0755 "$BIN_DIR/molt" "$ROOTFS_DIR/bin/molt"
install -m 0755 "$BIN_DIR/chitin-net" "$ROOTFS_DIR/bin/chitin-net"
ln -sf shell "$ROOTFS_DIR/bin/sh"
ln -sf shell "$ROOTFS_DIR/bin/chitin-sh"
for bin in "${TOOL_BINS[@]}"; do
  install -m 0755 "$BIN_DIR/$bin" "$ROOTFS_DIR/bin/$bin"
done

install -m 0644 "$ROOT/etc/chitin/network.toml" "$ROOTFS_DIR/etc/chitin/network.toml"
install -m 0644 "$ROOT/etc/chitin/services.toml" "$ROOTFS_DIR/etc/chitin/services.toml"
install -m 0644 "$ROOT/etc/chitin/molt.toml" "$ROOTFS_DIR/etc/chitin/molt.toml"
install -m 0644 "$ROOT/etc/hostname" "$ROOTFS_DIR/etc/hostname"
install -m 0644 "$ROOT/etc/resolv.conf" "$ROOTFS_DIR/etc/resolv.conf"
install -m 0755 "$ROOT"/examples/*.chi "$ROOTFS_DIR/root/examples/"
install -m 0644 "$ROOT"/lib/chitin/kits/*.kit "$ROOTFS_DIR/lib/chitin/kits/"

"$ROOT/scripts/build-example-molt.sh"
install -m 0644 "$BUILD_DIR/example-hello.molt" "$ROOTFS_DIR/var/lib/molt/example-hello.molt"

echo "[chitin] Rootfs ready."
find "$ROOTFS_DIR" -maxdepth 4 \( -type f -o -type l \) | sort