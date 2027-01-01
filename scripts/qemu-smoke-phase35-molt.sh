#!/usr/bin/env bash
# Phase 3.5 track D: molt v2 with a real HTTPS repository on the build host (WSL).
set -euo pipefail
source "$(dirname "$0")/common.sh"
source "$ROOT/scripts/smoke-lib.sh"

REPO="$SMOKE_DIR/repo"
bash "$ROOT/scripts/molt-test-repo.sh" "$REPO" ec 2>"$SMOKE_DIR/repo.log" &
REPO_PID=$!
trap 'kill "$REPO_PID" 2>/dev/null || true; rm -rf "$SMOKE_DIR"' EXIT
for _ in $(seq 100); do [[ -f "$REPO/port" ]] && break; sleep 0.1; done

# The kernel unpacks concatenated archives in order: test settings go on top of the real image.
O="$SMOKE_DIR/overlay"
mkdir -p "$O/etc/chitin"
cp "$REPO/ca.pem" "$O/etc/chitin/test-ca.pem"
printf 'repo = "https://10.0.2.2:%s"\nca = "/etc/chitin/test-ca.pem"\n' "$(cat "$REPO/port")" >"$O/etc/chitin/molt.toml"
(cd "$O" && find . -print0 | cpio --null --create --quiet --format=newc | gzip) >"$SMOKE_DIR/overlay.gz"
cat "$BUILD_DIR/initramfs.cpio.gz" "$SMOKE_DIR/overlay.gz" >"$SMOKE_DIR/initrd"

INITRD="$SMOKE_DIR/initrd" smoke_start qemu-run.sh
trap 'kill "$QEMU_PID" "$REPO_PID" 2>/dev/null || true; rm -rf "$SMOKE_DIR"' EXIT
cmd 'molt sync'
cmd 'molt list'
cmd 'molt install hello'
wait_text 'Enter to install'
keys $'\x1b[B' # down: 0.2.0 -> 0.1.0
wait_text '> 0.1.0'
keys $'\r'
cmd 'hello'
cmd 'molt install hello'
wait_text 'Enter to install' 3
keys q
cmd 'molt upgrade'
cmd 'hello'
cmd 'molt list | filter source == "remote" | show'
cmd 'molt remove hello'
cmd 'molt install -a hello'
cmd 'molt inspect hello'
smoke_stop

expect 'molt: index has 1 package\(s\)'
expect 'hello 0\.2\.0 \(available\)'
expect '.*<<  hello  >>'
expect 'hello package 0\.1\.0'
expect 'molt: cancelled'
expect 'molt: 1 package\(s\) upgraded'
expect 'hello package 0\.2\.0'
expect $'hello\t0\.2\.0\tremote'
expect 'molt: removed hello 0\.2\.0'
expect 'installed: 0\.2\.0 \(remote, stable\)'
smoke_end
