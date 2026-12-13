#!/usr/bin/env bash
# Phase 2 console smoke test (run from repo root in WSL).
set -euo pipefail
DIR="$(dirname "$0")"
source "$DIR/common.sh"

if [[ ! -f "$BUILD_DIR/vmlinuz" ]] || [[ ! -f "$BUILD_DIR/initramfs.cpio.gz" ]]; then
  echo "[chitin] Missing kernel or initramfs. Run scripts/build-all.sh first." >&2
  exit 1
fi

CMDS=(
  'ls /bin'
  'uname -a'
  'pwd'
  'mkdir /tmp/p2test'
  'ls -a /tmp'
  'echo hello-chitin > /tmp/out.txt'
  'cat /tmp/out.txt'
  'echo piped-test | cat'
  'exit'
)

LOG="$(mktemp)"
trap 'rm -f "$LOG"' EXIT

(
  sleep 20
  for cmd in "${CMDS[@]}"; do
    printf '%s\n' "$cmd"
    sleep 3
  done
) | timeout 180 "$DIR/qemu-run.sh" >"$LOG" 2>&1 || true

echo "=== QEMU smoke log (tail) ==="
tail -40 "$LOG"

FAIL=0
for needle in 'chitin>' hello-chitin piped-test Linux p2test; do
  if grep -q "$needle" "$LOG"; then
    echo "[ OK ] saw: $needle"
  else
    echo "[FAIL] missing: $needle"
    FAIL=1
  fi
done

if grep -q 'chitin:.*not found' "$LOG"; then
  echo "[FAIL] command not found in log"
  FAIL=1
fi
if grep -q 'cat: missing file operand' "$LOG"; then
  echo "[FAIL] cat did not read pipe stdin"
  FAIL=1
fi

exit "$FAIL"