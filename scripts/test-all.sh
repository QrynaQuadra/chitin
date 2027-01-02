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

failed() { # <name> <log>
  tail -120 "$2"
  echo "[FAIL] $1"
  # On GitHub, show the reason on the pull request itself.
  if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
    echo "::error title=$1::$(grep -vE '^(\[ OK \]|test .* ok$|$)' "$2" | tail -40 | sed 's/%/%25/g; s/\r//g; s/$/%0A/' | tr -d '\n')"
  fi
}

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
      failed "$t" "$OUT/$t"
    fi
    pids=("${pids[@]:1}")
  done
}

quiet() { # show the output only after a failure
  "$@" >"$OUT/step" 2>&1 || { failed "$1" "$OUT/step"; exit 1; }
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
