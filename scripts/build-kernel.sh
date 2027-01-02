#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

ARCHIVE_PATH="$BUILD_DIR/$KERNEL_ARCHIVE"
if [[ ! -f "$ARCHIVE_PATH" ]]; then
  echo "[chitin] Downloading $KERNEL_URL ..."
  curl -fL "$KERNEL_URL" -o "$ARCHIVE_PATH"
fi
# The sum comes from https://cdn.kernel.org/pub/linux/kernel/v6.x/sha256sums.asc
if ! (cd "$BUILD_DIR" && sha256sum --check --strict "$ROOT/kernel/SHA256SUMS"); then
  echo "[chitin] $ARCHIVE_PATH is not the pinned kernel source; delete it and try again." >&2
  exit 1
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

# GCC 13+ defaults to C23; Linux 6.6 realmode needs gnu11. Never pass
# REALMODE_CFLAGS=-std=gnu11 on the make command line — it overrides arch/x86's
# -m16 flags and breaks arch/x86/boot (int-to-pointer-cast / -Werror).
_x86_makefile="$KERNEL_SRC_DIR/arch/x86/Makefile"
if [[ -f "$_x86_makefile" ]] && ! grep -q 'chitin-realmode-gnu11' "$_x86_makefile"; then
  sed -i '/^export REALMODE_CFLAGS$/i REALMODE_CFLAGS += -std=gnu11  # chitin-realmode-gnu11' "$_x86_makefile"
fi

# Linux 6.6 assigns `CC = $(CROSS_COMPILE)gcc` in the Makefile, which
# overrides an exported CC. Command-line assignments win.
MAKE_CC=(CC="$CC" HOSTCC="$HOSTCC")
echo "[chitin] Kernel compiler: CC=${CC} HOSTCC=${HOSTCC}"

# x86 EFI stub replaces KBUILD_CFLAGS and drops -std=gnu11. GCC 15 then
# defaults to C23 and rejects kernel bool/false. gcc-12 avoids that; pin
# the flag anyway so a newer fallback compiler still builds the stub.
_stub_makefile="$KERNEL_SRC_DIR/drivers/firmware/efi/libstub/Makefile"
if [[ -f "$_stub_makefile" ]] && ! grep -q 'chitin-stub-gnu11' "$_stub_makefile"; then
  sed -i '/cflags-$(CONFIG_X86)/i # chitin-stub-gnu11' "$_stub_makefile"
  sed -i '/cflags-$(CONFIG_X86)/s/+= /+= -std=gnu11 /' "$_stub_makefile"
fi

chitin_apply_kernel_config() {
  echo "[chitin] Applying QEMU/Phase-1 kernel options ..."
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
  # Phase 1: BIOS -kernel boot only (see SPEC/.cursorrules); avoids EFI libstub
  # builds that break under newer GCC C defaults even with gnu11 host flags.
  ./scripts/config --disable CONFIG_EFI_STUB
  make "${MAKE_CC[@]}" olddefconfig
}

if [[ ! -f .config ]]; then
  echo "[chitin] Creating defconfig ..."
  make "${MAKE_CC[@]}" defconfig
fi
chitin_apply_kernel_config

echo "[chitin] Building kernel (this may take a while) ..."
make -j"$(nproc)" "${MAKE_CC[@]}"

install -m 0644 arch/x86/boot/bzImage "$BUILD_DIR/vmlinuz"
echo "[chitin] Kernel image: $BUILD_DIR/vmlinuz"