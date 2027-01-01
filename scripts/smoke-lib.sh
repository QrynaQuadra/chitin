#!/usr/bin/env bash
# Drives Chitin in QEMU by watching the console instead of sleeping. Source after common.sh.

# Kernel messages would land in the middle of command output.
export CMDLINE="${CMDLINE:-rdinit=/bin/init console=ttyS0 loglevel=3}"
SMOKE_DIR="$(mktemp -d)"
LOG="$SMOKE_DIR/log"
SENT=0
FAIL=0

smoke_start() { # <runner script> [qemu args…]
  mkfifo "$SMOKE_DIR/in"
  timeout "${SMOKE_TIMEOUT:-170}" "$ROOT/scripts/$1" "${@:2}" <"$SMOKE_DIR/in" >"$LOG" 2>&1 &
  QEMU_PID=$!
  exec 3>"$SMOKE_DIR/in"
  trap 'kill "$QEMU_PID" 2>/dev/null || true; rm -rf "$SMOKE_DIR"' EXIT
}

count() { { grep -aoF -- "$1" "$LOG" || true; } | wc -l; }

wait_text() { # <text> [times seen]
  until (($(count "$1") >= ${2:-1})); do
    if ! kill -0 "$QEMU_PID" 2>/dev/null; then
      tail -40 "$LOG"
      echo "[FAIL] QEMU ended while waiting for: $1" >&2
      exit 1
    fi
    sleep 0.1
  done
}

keys() { printf '%s' "$1" >&3; }

cmd() { # wait for the prompt, then type one line
  wait_text 'chitin> ' $((SENT + 1))
  SENT=$((SENT + 1))
  keys "$1"$'\n'
}

smoke_stop() { # Ctrl-A x ends QEMU
  wait_text 'chitin> ' $((SENT + 1))
  keys $'\x01x'
  wait "$QEMU_PID" || true
  tr -d '\r' <"$LOG" >"$LOG.txt"
}

expect() { # a whole output line must match, so the echoed command never counts
  if grep -aqxE -- "$1" "$LOG.txt"; then
    echo "[ OK ] $1"
  else
    echo "[FAIL] no output line: $1"
    FAIL=1
  fi
}

smoke_end() {
  ((FAIL == 0)) || { echo "=== console ==="; tail -80 "$LOG.txt"; }
  exit "$FAIL"
}
