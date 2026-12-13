# Chitin OS — Implementation Plan (Phases 1–3)

Executable checklist derived from `SPEC.md` (local). Work **stops at Phase boundaries** for review unless noted.

**Approval:** **approved — start Phase 1** (2026-12-12) · **approved — start Phase 2** (2026-12-13) · **Phase 2 v1 complete — tested & signed off** (2026-12-13).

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

## Phase 3 — System distro

**Exit criteria:** Local `.molt` via `molt add|shed|list|update|help`; optional **qcow2 ext4** persistence; **`chitin-net`** + supervisor; root-only, no login.

### 3.1 `molt`

- [ ] `.molt` archive + `manifest.toml` (no hashes, no signing in MVP)
- [ ] Registry `/var/lib/molt/`

### 3.2 Persistent disk

- [ ] `scripts/build-disk.sh`: qcow2 + **ext4**
- [ ] Boot: **`root=`** + simple **`switch_root`** (per SPEC)

### 3.3 Network

- [ ] `/etc/chitin/network.toml`
- [ ] **`/bin/chitin-net`** (single tool)
- [ ] Supervised from `init`

### 3.4 `init` supervisor

- [ ] `/etc/chitin/services.toml` — loopback + static net minimum

### 3.5 Packaging

- [ ] Disk install docs; example `.molt` package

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
| `molt` | Stub — Phase 3 next |
| Scripts / kernel | `vmlinuz` + initramfs with full `/bin` toolset |

---

## Active sprint (Phase 3 — not started until **approved — start Phase 3**)

1. `molt` MVP (`add`, `shed`, `list`, …)
2. Optional qcow2/ext4 persistent root
3. `chitin-net` + `init` service supervisor