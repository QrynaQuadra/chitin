#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

ARCHIVE_PATH="$BUILD_DIR/$KERNEL_ARCHIVE"
if [[ ! -f "$ARCHIVE_PATH" ]]; then
  echo "[chitin] Downloading $KERNEL_URL ..."
  curl -fL "$KERNEL_URL" -o "$ARCHIVE_PATH"
fi

if [[ ! -d "$KERNEL_SRC_DIR" ]]; then
  echo "[chitin] Extracting kernel sources ..."
  tar -xJf "$ARCHIVE_PATH" -C "$BUILD_DIR"
fi

cd "$KERNEL_SRC_DIR"
export ARCH=x86_64
export CROSS_COMPILE=""

if [[ ! -f .config ]]; then
  echo "[chitin] Using defconfig + minimal QEMU/virtio/ext4 options ..."
  make defconfig
  ./scripts/config --enable CONFIG_64BIT
  ./scripts/config --enable CONFIG_SERIAL_8250_CONSOLE
  ./scripts/config --enable CONFIG_DEVTMPFS
  ./scripts/config --enable CONFIG_DEVTMPFS_MOUNT
  ./scripts/config --enable CONFIG_EXT4_FS
  ./scripts/config --enable CONFIG_BLK_DEV_INITRD
  ./scripts/config --enable CONFIG_RD_GZIP
  ./scripts/config --enable CONFIG_VIRTIO
  ./scripts/config --enable CONFIG_VIRTIO_PCI
  ./scripts/config --enable CONFIG_VIRTIO_BLK
  ./scripts/config --enable CONFIG_VIRTIO_NET
  ./scripts/config --enable CONFIG_NET
  ./scripts/config --enable CONFIG_PACKET
  ./scripts/config --set-val CONFIG_CMDLINE "rdinit=/bin/init console=ttyS0"
  ./scripts/config --enable CONFIG_CMDLINE_BOOL
  ./scripts/config --enable CONFIG_CMDLINE_OVERRIDE
  make olddefconfig
fi

echo "[chitin] Building kernel (this may take a while) ..."
make -j"$(nproc)"

install -m 0644 arch/x86/boot/bzImage "$BUILD_DIR/vmlinuz"
echo "[chitin] Kernel image: $BUILD_DIR/vmlinuz"