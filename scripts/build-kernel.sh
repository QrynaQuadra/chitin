#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

ARCHIVE_PATH="$BUILD_DIR/$KERNEL_ARCHIVE"
if [[ ! -f "$ARCHIVE_PATH" ]]; then
  echo "[chitin] Downloading $KERNEL_URL ..."
  curl -fL "$KERNEL_URL" -o "$ARCHIVE_PATH"
fi

if [[ ! -d "$KERNEL_SRC_DIR" ]]; then
  echo "[chitin] Extracting kernel sources to $KERNEL_SRC_DIR ..."
  mkdir -p "$(dirname "$KERNEL_SRC_DIR")"
  tar -xJf "$ARCHIVE_PATH" -C "$(dirname "$KERNEL_SRC_DIR")"
fi

cd "$KERNEL_SRC_DIR"
export ARCH=x86_64
export CROSS_COMPILE=""
# Linux 6.6 + GCC 15 (C23 default) breaks realmode; prefer gcc-14 when installed.
if [[ -z "${CC:-}" ]] && command -v gcc-12 >/dev/null; then
  # Linux 6.6 x86 boot + Ubuntu's newer GCC: gcc-12 is the reliable combo.
  export CC=gcc-12
  export HOSTCC=gcc-12
elif [[ -z "${CC:-}" ]] && command -v gcc-14 >/dev/null; then
  export CC=gcc-14
  export HOSTCC=gcc-14
elif [[ -z "${CC:-}" ]] && command -v gcc-13 >/dev/null; then
  export CC=gcc-13
  export HOSTCC=gcc-13
else
  export HOSTCC="${HOSTCC:-gcc}"
  export CC="${CC:-gcc}"
  export HOSTCFLAGS="${HOSTCFLAGS:--std=gnu11}"
  export KCFLAGS="${KCFLAGS:--std=gnu11}"
fi
export REALMODE_CFLAGS="${REALMODE_CFLAGS:--std=gnu11}"
echo "[chitin] Kernel compiler: CC=${CC} HOSTCC=${HOSTCC} REALMODE_CFLAGS=${REALMODE_CFLAGS}"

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
make -j"$(nproc)" REALMODE_CFLAGS="$REALMODE_CFLAGS"

install -m 0644 arch/x86/boot/bzImage "$BUILD_DIR/vmlinuz"
echo "[chitin] Kernel image: $BUILD_DIR/vmlinuz"