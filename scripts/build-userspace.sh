#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

echo "[chitin] Building userspace (${TARGET}, release)..."
cd "$ROOT"
cargo build --release --target "$TARGET" -p init -p shell -p molt

echo "[chitin] Binaries:"
ls -la "$CARGO_TARGET_DIR/$TARGET/release/"{init,shell,molt} 2>/dev/null || true