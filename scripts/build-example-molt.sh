#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"

STAGE="$BUILD_DIR/example-molt"
OUT="$BUILD_DIR/example-hello.molt"
NAME="${1:-hello}"

rm -rf "$STAGE"
mkdir -p "$STAGE/etc/chitin/snippets"
cat >"$STAGE/manifest.toml" <<EOF
name = "$NAME"
version = "0.1.0"
description = "Example Chitin package"
EOF
echo "installed-by=molt-example" >"$STAGE/etc/chitin/snippets/$NAME.txt"

(
  cd "$STAGE"
  tar czf "$OUT" manifest.toml etc
)
echo "[chitin] Example package: $OUT"
ls -lh "$OUT"