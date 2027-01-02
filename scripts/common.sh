#!/usr/bin/env bash
# Shared paths for Chitin build scripts (run from WSL2).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export ROOT

export TARGET="${TARGET:-x86_64-unknown-linux-musl}"
export BUILD_DIR="${BUILD_DIR:-$ROOT/build}"
export ROOTFS_DIR="${ROOTFS_DIR:-$BUILD_DIR/rootfs}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"

KERNEL_VERSION="$(tr -d '[:space:]' < "$ROOT/kernel/VERSION")"
export KERNEL_VERSION
export KERNEL_ARCHIVE="linux-${KERNEL_VERSION}.tar.xz"
export KERNEL_URL="https://cdn.kernel.org/pub/linux/kernel/v6.x/${KERNEL_ARCHIVE}"
# Kernel on drvfs (/mnt/c) breaks depfiles; keep sources on the Linux filesystem.
if [[ "${ROOT}" == /mnt/* ]]; then
  CHITIN_NATIVE="${CHITIN_NATIVE:-$HOME/.cache/chitin}"
  export KERNEL_SRC_DIR="${KERNEL_SRC_DIR:-$CHITIN_NATIVE/linux-${KERNEL_VERSION}}"
else
  export KERNEL_SRC_DIR="${KERNEL_SRC_DIR:-$BUILD_DIR/linux-${KERNEL_VERSION}}"
fi

mkdir -p "$BUILD_DIR"