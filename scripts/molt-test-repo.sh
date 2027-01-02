#!/usr/bin/env bash
# Throwaway HTTPS package repository for tests: molt-test-repo.sh <dir> <ec|rsa>
# Writes ca.pem and port into <dir>, then serves <dir>/www until killed.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
DIR="$1"
KEY=(-newkey rsa:2048)
[[ "$2" == ec ]] && KEY=(-newkey ec -pkeyopt ec_paramgen_curve:prime256v1)

mkdir -p "$DIR/www/packages"
for v in 0.1.0 0.2.0 snapshot-1; do
  "$HERE/build-example-molt.sh" hello "$v" "$DIR/www/packages/hello-$v.molt" >/dev/null
done
cat >"$DIR/www/index.json" <<'EOF'
{"packages": [{"name": "hello", "default": "0.2.0", "versions": [
  {"version": "0.2.0", "channel": "stable", "artifact": "/packages/hello-0.2.0.molt"},
  {"version": "0.1.0", "channel": "stable", "artifact": "/packages/hello-0.1.0.molt"},
  {"version": "snapshot-1", "channel": "snapshot", "artifact": "/packages/hello-snapshot-1.molt"}
]}]}
EOF

cd "$DIR"
openssl req -x509 "${KEY[@]}" -nodes -keyout ca.key -out ca.pem -days 2 -subj "/CN=Chitin test CA" 2>/dev/null
openssl req "${KEY[@]}" -nodes -keyout srv.key -out srv.csr -subj "/CN=chitin-test" 2>/dev/null
# 10.0.2.2 is the build host as seen from QEMU user networking.
openssl x509 -req -in srv.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out srv.pem -days 2 \
  -extfile <(printf 'subjectAltName=IP:127.0.0.1,IP:10.0.2.2\nbasicConstraints=CA:FALSE') 2>/dev/null

exec python3 - <<'EOF'
import functools, http.server, os, ssl
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory="www")
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain("srv.pem", "srv.key")
server.socket = context.wrap_socket(server.socket, server_side=True)
with open("port.tmp", "w") as f:
    f.write(str(server.server_port))
os.rename("port.tmp", "port")
server.serve_forever()
EOF
