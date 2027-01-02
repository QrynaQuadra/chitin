#!/usr/bin/env bash
# build-example-molt.sh [name] [version] [output]
set -euo pipefail
source "$(dirname "$0")/common.sh"

NAME="${1:-hello}"
VERSION="${2:-0.1.0}"
OUT="${3:-$BUILD_DIR/example-hello.molt}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$STAGE/etc/chitin/snippets" "$STAGE/bin"
cat >"$STAGE/manifest.toml" <<EOF
name = "$NAME"
version = "$VERSION"
description = "Example Chitin package"
EOF
echo "installed-by=molt-example" >"$STAGE/etc/chitin/snippets/$NAME.txt"
printf '#!/bin/chitin-sh\necho "%s package %s"\n' "$NAME" "$VERSION" >"$STAGE/bin/$NAME"
chmod 755 "$STAGE/bin/$NAME"

tar czf "$OUT" -C "$STAGE" manifest.toml etc bin
echo "[chitin] Example package: $OUT"
