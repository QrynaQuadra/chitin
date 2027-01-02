#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

echo "[chitin] Building userspace (${TARGET}, release)..."
cd "$ROOT"
cargo build --release --target "$TARGET" -p init -p shell -p molt -p tools -p chitin-net

echo "[chitin] Binaries:"
ls -la "$CARGO_TARGET_DIR/$TARGET/release/"{init,shell,molt,chitin-net,ls,cat,mkdir,rm,uname,cp,mv,wc,grep,head,tail,find,ps,kill,poweroff,reboot,service,chmod,ln,touch,sleep,date,df,mount,umount,ping,edit} 2>/dev/null || true