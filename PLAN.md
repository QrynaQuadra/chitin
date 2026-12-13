# Chitin OS — Implementation Plan (Phases 1–3)

Executable checklist derived from `SPEC.md` (local). Work **stops at Phase boundaries** for review unless noted.

**Approval:** Phase 1–2 complete · **approved — start Phase 3** (2026-12-13) · **Phase 3 MVP code complete** (2026-12-13).

**Legend:** `[ ]` todo · `[~]` in progress · `[x]` done

**Pinned kernel:** Linux **6.6 LTS** (`kernel/VERSION`).

---

## Prerequisites (before Phase 1 coding)

- [x] Maintainer approves `SPEC.md` (local; gitignored).
- [ ] WSL2 available with: `rustup`, `musl` target, `build-essential`, `flex`, `bison`, `libelf-dev`, `libssl-dev`, `cpio`, `gzip`, `qemu-system-x86_64`.
- [x] Kernel line: **6.6 LTS** (patch in `kernel/VERSION`).

---

## Phase 1 — Boot foundation

**Exit criteria:** One command (from WSL) builds kernel + userspace + initramfs and starts QEMU; console shows Chitin banner, mounts, and **`chitin>`** from `/bin/shell`; `init` reaps zombies; `/bin/sh` → `/bin/shell`; cmdline includes **`rdinit=/bin/init`**.

### 1.1 Userspace alignment

- [x] `init`: `SIGCHLD` handler + non-blocking `waitpid` loop (zombie reap).
- [x] `init`: spawn **`/bin/shell`**; keep restart loop on shell exit.
- [x] `init`: set `PATH=/bin` (and documented env vars).
- [x] Confirm `shell` meets SPEC minimum builtins for demo.

### 1.2 `crates/tools` scaffold

- [x] Add workspace member `crates/tools` (stub bins optional for Phase 1 QEMU).

### 1.3 Kernel build

- [x] `kernel/VERSION` — pin `6.6.y`.
- [x] `scripts/build-kernel.sh`: fetch/configure/build → `build/vmlinuz`.
- [x] QEMU defconfig: virtio blk/net, devtmpfs, **ext4** for Phase 3 disk.

### 1.4 Rootfs / initramfs

- [x] `scripts/build-rootfs.sh`: `/bin/init`, `/bin/shell`, `/bin/sh` → `shell`, `/etc` skeleton.
- [x] `scripts/build-initramfs.sh` → `build/initramfs.cpio.gz`.
- [x] Phase 1 image **ramfs-only**; Phase 3 **ext4** + `switch_root` hooks documented.

### 1.5 QEMU (BIOS)

- [x] `scripts/qemu-run.sh`: `-kernel build/vmlinuz -initrd … -append "rdinit=/bin/init …"`.
- [x] `scripts/build-all.sh`: kernel + musl userspace + initramfs.
- [x] **UEFI:** not in Phase 1 (Phase 3+).

### 1.6 Docs

- [x] Update `README.md` WSL2 / script entry points.
- [ ] Optional: `docs/boot.md`.

**Phase 1 review gate:** QEMU demo; no BusyBox; sign-off before Phase 2 expansion — **signed off** (2026-12-13).

---

## Phase 2 — Console distro

**Exit criteria:** `chitin>` with builtins + `/bin` tools; `ls -a`/`-l`; `mkdir`, `rm`, `uname`; `$VAR`, redirects, pipes; PATH exec for static binaries.

### 2.1 Shell builtins

- [x] REPL + `chitin> `
- [x] `help`, `echo`, `clear`, `exit`, `cd`, `pwd`
- [x] English errors, `chitin:` prefix

### 2.2 `crates/tools` binaries

- [x] `ls` (+ `-a`, `-l`)
- [x] `cat`, `mkdir`, `rm`, `uname`

### 2.3 Shell execution

- [x] Builtin → PATH `/bin` → `execve` (Linux); host dev on Windows where possible
- [x] `$VAR`, `>`, `>>`, `|`

### 2.4 Optional

- [ ] `cp`, `mv`, `wc`

### 2.5 Integration

- [x] Full initramfs with tools; QEMU smoke (`scripts/qemu-smoke-phase2.sh`, 2026-12-13)

**Phase 2 review gate:** Console tools + shell features in QEMU; `qemu-smoke-phase2.sh` exit 0 — **signed off** (2026-12-13). Optional `cp`/`mv`/`wc` deferred.

---

## `libc` budget (Rust-first)

Tracked in **`docs/libc-budget.md`** (binary score on `/bin` musl artifacts). Phase 3 rule: **`molt` = std only**; new tools default std; **`chitin-net`** may add `libc` (document before merge).

---

## Phase 3 — System distro

**Exit criteria:** Local `.molt` via `molt add|shed|list|update|help`; optional **qcow2 ext4** persistence; **`chitin-net`** + supervisor; root-only, no login.

### 3.1 `molt`

- [x] `.molt` archive + `manifest.toml` (no hashes, no signing in MVP)
- [x] Registry `/var/lib/molt/`

### 3.2 Persistent disk

- [x] `scripts/build-disk.sh`: raw **ext4** image (`chitin-disk.img`)
- [x] Boot: **`root=`** + simple **`switch_root`** in `init` (see `docs/phase3-disk.md`)

### 3.3 Network

- [x] `/etc/chitin/network.toml`
- [x] **`/bin/chitin-net`** (`apply`; `libc` for ioctls)
- [x] Boot via `services.toml` (`chitin-net apply`)

### 3.4 `init` supervisor

- [x] `/etc/chitin/services.toml` — one-shot boot commands

### 3.5 Packaging

- [x] `docs/phase3-disk.md`; `scripts/build-example-molt.sh`; QEMU `scripts/qemu-smoke-phase3.sh`

**Phase 3 review gate:** `build-all.sh` + `qemu-smoke-phase2.sh` + `qemu-smoke-phase3.sh` — **QEMU smoke passed** (2026-12-13). Maintainer **sign-off** after repeating locally; optional disk boot via `docs/phase3-disk.md`.

---

## Post–Phase 3

- DHCP, NetworkManager-class stack, multi-user, remote `molt` repo, **UEFI**, Phases 4–5 GUI (see `README.md`).

---

## Development environments

| Work | Where |
|------|--------|
| Shell REPL, unit tests | Windows host (native Rust target) |
| musl release, initramfs, kernel, QEMU | **WSL2** |

---

## Current snapshot

| Area | State |
|------|--------|
| `init` | Phase 1 complete |
| `shell` + `tools` | **Phase 2 v1** complete (QEMU smoke) |
| `molt` + `chitin-net` | Phase 3 v1 smoke OK |
| Scripts / kernel | `vmlinuz`, disk + smoke scripts |
| `libc` binary score | **~22%** — see `docs/libc-budget.md` |

---

## Active sprint (post–Phase 3)

1. Maintainer **Phase 3 sign-off** (repeat smoke scripts)
2. Phase 4+ only after **`approved — start Phase 4`** (or equivalent)