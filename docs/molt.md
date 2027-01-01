# molt v2

```text
molt sync                 fetch index.json over HTTPS
molt list                 installed and available packages
molt install <pkg>        pick a version (Up/Down, Enter, Esc)
molt install -a <pkg>     install the default version
molt install <file.molt>  install a local file
molt upgrade [pkg]        move remote packages to their default version
molt remove <pkg>         delete the package and its files
molt inspect <pkg|file>
```

`add`, `shed` and `update` still work as aliases.

## Repository

Any static HTTPS host. Set `repo` in `/etc/chitin/molt.toml` or the variable `CHITIN_MOLT_REPO`.

```json
{"packages": [{
  "name": "hello", "default": "0.2.0",
  "versions": [
    {"version": "0.2.0", "channel": "stable", "artifact": "/packages/hello-0.2.0.molt"}
  ]
}]}
```

Never change a published file: clients cache it by version. Packages are not signed, so whoever controls the server controls what is installed.

With a self-signed server, set `ca` in `molt.toml` to its CA file; then only that CA is trusted.

## Files

| Path | Content |
|------|---------|
| `/var/lib/molt/<pkg>.toml` | version, `source` (`local` or `remote`), channel |
| `/var/lib/molt/<pkg>.files` | files the package owns |
| `/var/lib/molt/index.json`, `cache/` | last index and downloaded packages |

molt checks the whole archive before it writes. It refuses paths with `..`, files that belong to something else, hard links, devices, and setuid bits. Packages installed by the Phase 3 molt have no file list, so removing them only forgets them.

## TLS

Pure Rust (`rustls` with `rustls-rustcrypto`), no C code. That crypto provider is a pre-release, and its authors advise against production use.

Tests: `scripts/test-molt.sh` (host) and `scripts/qemu-smoke-phase35-molt.sh` (QEMU).
