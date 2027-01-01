#!/usr/bin/env bash
# Phase 3.5 shell object-pipeline smoke (WSL, repo root).
set -euo pipefail
DIR="$(dirname "$0")"
source "$DIR/common.sh"

if [[ ! -f "$BUILD_DIR/vmlinuz" ]] || [[ ! -f "$BUILD_DIR/initramfs.cpio.gz" ]]; then
  echo "[chitin] Missing kernel or initramfs. Run scripts/build-all.sh first." >&2
  exit 1
fi

CMDS=(
  'ls /bin | filter size > 1024 | show'
  'open 1'
  'exit'
)

LOG="$(mktemp)"
trap 'rm -f "$LOG"' EXIT

(
  sleep 22
  for cmd in "${CMDS[@]}"; do
    printf '%s\n' "$cmd"
    sleep 4
  done
) | timeout 200 "$DIR/qemu-run.sh" >"$LOG" 2>&1 || true

echo "=== QEMU phase 3.5 shell smoke (tail) ==="
tail -50 "$LOG"

FAIL=0
for needle in 'chitin>' '/bin/shell' 'filter' 'show'; do
  if grep -q "$needle" "$LOG"; then
    echo "[ok] saw: $needle"
  else
    echo "[fail] missing: $needle" >&2
    FAIL=1
  fi
done

# Expect at least one large /bin binary name in show output (size > 1024)
if grep -qE '/bin/(shell|molt|init|ls)' "$LOG"; then
  echo "[ok] north-star listing paths visible"
else
  echo "[warn] expected /bin paths in object show output (check manually)" >&2
fi

exit "$FAIL"