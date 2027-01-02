#!/usr/bin/env bash
# Every check: ./scripts/test-all.sh, or only those without QEMU: ./scripts/test-all.sh fast
# The full run needs the kernel: scripts/build-kernel.sh.
set -euo pipefail
source "$(dirname "$0")/common.sh"
cd "$ROOT"

OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
export MEMORY="${MEMORY:-256M}"
START=$SECONDS
FAILED=()

together() { # <script|unit>… all at the same time, then their results
  local t pids=()
  for t in "$@"; do
    if [[ "$t" == unit ]]; then
      cargo test --target "$TARGET" --workspace >"$OUT/$t" 2>&1 &
    else
      bash "scripts/$t.sh" >"$OUT/$t" 2>&1 &
    fi
    pids+=($!)
  done
  for t in "$@"; do
    if wait "${pids[0]}"; then
      echo "[PASS] $t"
    else
      FAILED+=("$t")
      tail -120 "$OUT/$t"
      echo "[FAIL] $t"
    fi
    pids=("${pids[@]:1}")
  done
}

quiet() { # show the output only after a failure
  "$@" >"$OUT/step" 2>&1 || { tail -60 "$OUT/step"; exit 1; }
}

quiet scripts/build-userspace.sh
# Alone: time limits in the other tests suffer when the compiler takes every core.
together unit
together test-host test-molt
if [[ "${1:-}" != fast ]]; then
  quiet scripts/build-rootfs.sh
  quiet scripts/build-initramfs.sh
  together qemu-smoke-phase{2,3,35-shell}
  together qemu-smoke-phase{35-molt,35-disk,351}
  together qemu-smoke-phase{36a,36b,37}
fi
echo "$((SECONDS - START)) s, ${#FAILED[@]} failed ${FAILED[*]:-}"
((${#FAILED[@]} == 0))
