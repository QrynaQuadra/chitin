#!/usr/bin/env bash
# molt against a local HTTPS repository, in a chroot on the build host (no QEMU, no root).
set -euo pipefail
source "$(dirname "$0")/common.sh"

BIN="$CARGO_TARGET_DIR/$TARGET/${PROFILE:-release}"
T="$(mktemp -d)"
PIDS=()
cleanup() {
  kill "${PIDS[@]}" 2>/dev/null || true
  rm -rf "$T"
}
trap cleanup EXIT
R="$T/root"
mkdir -p "$R/bin" "$R/etc/chitin" "$R/dev"
for b in molt shell ls cat; do install -m 0755 "$BIN/$b" "$R/bin/$b"; done
ln -s shell "$R/bin/chitin-sh"
for kind in ec rsa; do
  bash "$ROOT/scripts/molt-test-repo.sh" "$T/$kind" "$kind" 2>"$T/$kind.log" &
  PIDS+=($!)
done
for kind in ec rsa; do
  for _ in $(seq 100); do [[ -f "$T/$kind/port" ]] && break; sleep 0.1; done
  cp "$T/$kind/ca.pem" "$R/etc/$kind.pem"
done
FAIL=0

repo() { # <server> <trusted CA or none>
  echo "repo = \"https://127.0.0.1:$(cat "$T/$1/port")\"" >"$R/etc/chitin/molt.toml"
  [[ "$2" == none ]] || echo "ca = \"/etc/$2.pem\"" >>"$R/etc/chitin/molt.toml"
}
# check <name> <expected regex over the whole output> <expected code> <command…>
check() {
  local name="$1" want="$2" code=0 got
  got="$(unshare -r chroot "$R" "${@:4}" 2>&1 </dev/null)" || code=$?
  if [[ "$got" =~ ^($want)$ && "$code" == "$3" ]]; then
    echo "[ OK ] $name"
  else
    printf '[FAIL] %s (exit %s)\n--- expected\n%s\n--- got\n%s\n' "$name" "$code" "$want" "$got"
    FAIL=1
  fi
}

M=/bin/molt
repo ec none
check "unknown CA is refused" '.*[Cc]ertificate.*' 1 $M sync
repo ec rsa
check "wrong CA is refused" '.*[Cc]ertificate.*' 1 $M sync
check "nothing was saved" '\(no packages installed\)' 0 $M list
for kind in rsa ec; do
  repo $kind $kind
  check "sync over TLS ($kind)" 'molt: index has 1 package\(s\)' 0 $M sync
done
check "available package is listed" 'hello 0.2.0 \(available\)' 0 $M list
check "picker needs a terminal" 'molt: no terminal.*install -a hello' 1 $M install hello
check "install -a" $'molt: installing hello 0.2.0 \(stable\)\nmolt: installed hello 0.2.0' 0 $M install -a hello
check "package program runs" 'hello package 0.2.0' 0 /bin/hello
check "inspect" $'.*installed: 0.2.0 \(remote, stable\).*available: snapshot-1 \(snapshot\)' 0 $M inspect hello
check "molt list as objects" $'hello\t0.2.0\tremote' 0 /bin/shell -c 'molt list | filter source == "remote" | show'
check "remove" 'molt: removed hello 0.2.0' 0 $M remove hello
check "files are gone" '.*hello: No such.*' 1 /bin/ls /bin/hello
cp "$T/ec/www/packages/hello-0.1.0.molt" "$R/old.molt"
check "local install" 'molt: installed hello 0.1.0' 0 $M add /old.molt
check "upgrade leaves local packages" 'molt: 0 package\(s\) upgraded' 0 $M upgrade
check "shed" 'molt: removed hello 0.1.0' 0 $M shed hello
rm -rf "$R/var/lib/molt/cache"
mv "$T/ec/www/packages/hello-0.2.0.molt" "$T/ec/www/gone"
check "missing artifact" $'molt: installing.*\nmolt: download hello: .*404.*' 1 $M install -a hello
cp "$T/ec/www/packages/hello-0.1.0.molt" "$T/ec/www/packages/hello-0.2.0.molt"
check "wrong content is refused" $'molt: installing.*\nmolt: expected hello 0.2.0.*' 1 $M install -a hello
mv "$T/ec/www/gone" "$T/ec/www/packages/hello-0.2.0.molt"
check "and works after the repair" $'molt: installing.*\nmolt: installed hello 0.2.0' 0 $M install -a hello
exit "$FAIL"
