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
| 3 complete | 9 | `init`, `chitin-net` | **22%** | `tools`/`shell`/`molt` = `std` only |

**Rules:** new tools default **`std` only**; justify new `libc` in this file before merge.

## Workspace crates

| Crate | `libc`? | Role |
|-------|---------|------|
| `init` | Yes | mount, signals, `chroot`/`exec` for switch_root |
| `chitin-net` | Yes | `SIOCSIF*` ioctls |
| `shell`, `molt`, `tools` | No | `std` / pure Rust deps (`tar`, `flate2`) |

Kernel and host build scripts are out of scope.