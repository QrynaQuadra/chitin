#!/usr/bin/env bash
set -euo pipefail
DIR="$(dirname "$0")"
source "$DIR/common.sh"

for f in "$BUILD_DIR/vmlinuz" "$BUILD_DIR/initramfs.cpio.gz"; do
  [[ -f "$f" ]] || {
    echo "[chitin] Missing $f" >&2
    exit 1
  }
done

CMDS=(
  'molt list'
  'molt add /var/lib/molt/example-hello.molt'
  'molt list'
  'cat /etc/chitin/snippets/hello.txt'
  'molt help'
  'exit'
)

LOG="$(mktemp)"
trap 'rm -f "$LOG"' EXIT

(
  sleep 22
  for cmd in "${CMDS[@]}"; do
    printf '%s\n' "$cmd"
    sleep 3
  done
) | timeout 150 "$DIR/qemu-run.sh" >"$LOG" 2>&1 || true

echo "=== Phase 3 smoke (tail) ==="
tail -45 "$LOG"

FAIL=0
if grep -Eq '\[ OK \].* eth0 up' "$LOG"; then
  echo "[ OK ] eth0 configured"
else
  echo "[FAIL] eth0 not configured"
  FAIL=1
fi

for needle in 'installed-by=molt-example' 'hello 0.1.0' 'molt help' '\[ OK \].* up 127'; do
  if grep -Eq "$needle" "$LOG"; then
    echo "[ OK ] matched: $needle"
  else
    echo "[FAIL] missing: $needle"
    FAIL=1
  fi
done

exit "$FAIL"