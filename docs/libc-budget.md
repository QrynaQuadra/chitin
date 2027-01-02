# Chitin userspace — `libc` budget (Rust-first)

Chitin targets a **Rust-first** musl userspace. The `libc` crate is allowed only where `std` cannot express the syscall/API cleanly (PID 1 mount/signals/switch_root, `chitin-net` ioctls).

## How we measure (maintainer snapshot)

| Metric | Definition |
|--------|------------|
| **Binary score** | Among **release musl binaries installed to `/bin`** in the initramfs image, count those built from a workspace crate that **lists `libc` in `Cargo.toml`**. |
| **Formula** | `libc_binaries / total_binaries` × 100% |

Update at each **phase review gate**.

| Phase | `/bin` count | `libc` crates → bins | **%** | Notes |
|-------|--------------|----------------------|-------|--------|
| 2 v1 | 8 | `init` + `tools` (5) | 75% | |
| 3 complete | 9 | `init`, `chitin-net` | 22% | `tools`/`shell`/`molt` = `std` only |
| 3.5 | 16 | `init`, `chitin-net` | **12.5%** | `sh` and `chitin-sh` are links to `shell` |
| 3.5.1 | 20 | `init`, `chitin-net` | **10%** | `shell`, `kill`, `poweroff`, `reboot` use `rustix` (raw system calls) |
| 3.6a | 21 | `init`, `chitin-net` | **9.5%** | `service` is `std` only |
| 3.7 | 31 | `init`, `chitin-net` | **6.5%** | `mount`, `umount`, `df`, `date`, `ping`, `edit` use `rustix` |

**Rules:** new tools default **`std` only**; justify new `libc` in this file before merge.

## Workspace crates

| Crate | `libc`? | Role |
|-------|---------|------|
| `init` | Yes | mount, signals, `chroot`/`exec` for switch_root |
| `chitin-net` | Yes | `SIOCSIF*` ioctls |
| `shell`, `molt`, `tools` | No | `std` / pure Rust deps (`molt`: `tar`, `flate2`, `serde_json`, `crossterm`, `ureq`, `rustls` with RustCrypto) |

The score counts direct dependencies. `molt` still has the `libc` crate (bindings only) in its tree through `tar`, `mio` and `getrandom`, but no C source is compiled: `cc`, `ring` and `aws-lc` must not appear in `cargo tree -p molt`.

Kernel and host build scripts are out of scope.