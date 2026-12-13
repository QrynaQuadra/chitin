#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

echo "[chitin] Building userspace (${TARGET}, release)..."
cd "$ROOT"
cargo build --release --target "$TARGET" -p init -p shell -p molt -p tools

echo "[chitin] Binaries:"
ls -la "$CARGO_TARGET_DIR/$TARGET/release/"{init,shell,molt,ls,cat,mkdir,rm,uname} 2>/dev/null || true