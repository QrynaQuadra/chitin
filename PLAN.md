# Chitin OS — Implementation Plan (Phases 1–3)

Executable checklist derived from `SPEC.md` (local). Work **stops at Phase boundaries** for review unless noted.

**Approval:** **approved — start Phase 1** (2026-12-12).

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

- [ ] `init`: `SIGCHLD` handler + non-blocking `waitpid` loop (zombie reap).
- [ ] `init`: spawn **`/bin/shell`**; keep restart loop on shell exit.
- [ ] `init`: set `PATH=/bin` (and documented env vars).
- [ ] Confirm `shell` meets SPEC minimum builtins for demo.

### 1.2 `crates/tools` scaffold

- [ ] Add workspace member `crates/tools` (stub bins optional for Phase 1 QEMU).

### 1.3 Kernel build

- [ ] `kernel/VERSION` — pin `6.6.y`.
- [ ] `scripts/build-kernel.sh`: fetch/configure/build → `build/vmlinuz`.
- [ ] QEMU defconfig: virtio blk/net, devtmpfs, **ext4** for Phase 3 disk.

### 1.4 Rootfs / initramfs

- [ ] `scripts/build-rootfs.sh`: `/bin/init`, `/bin/shell`, `/bin/sh` → `shell`, `/etc` skeleton.
- [ ] `scripts/build-initramfs.sh` → `build/initramfs.cpio.gz`.
- [ ] Phase 1 image **ramfs-only**; Phase 3 **ext4** + `switch_root` hooks documented.

### 1.5 QEMU (BIOS)

- [ ] `scripts/qemu-run.sh`: `-kernel build/vmlinuz -initrd … -append "rdinit=/bin/init …"`.
- [ ] `scripts/build-all.sh`: kernel + musl userspace + initramfs.
- [ ] **UEFI:** not in Phase 1 (Phase 3+).

### 1.6 Docs

- [ ] Update `README.md` WSL2 / script entry points.
- [ ] Optional: `docs/boot.md`.

**Phase 1 review gate:** QEMU demo; no BusyBox; sign-off before Phase 2 expansion.

---

## Phase 2 — Console distro

**Exit criteria:** `chitin>` with builtins + `/bin` tools; `ls -a`/`-l`; `mkdir`, `rm`, `uname`; `$VAR`, redirects, pipes; PATH exec for static binaries.

### 2.1 Shell builtins

- [~] REPL + `chitin> ` (in tree; verify against SPEC)
- [ ] `help`, `echo`, `clear`, `exit`, `cd`, `pwd`
- [ ] English errors, `chitin:` prefix

### 2.2 `crates/tools` binaries

- [ ] `ls` (+ `-a`, `-l`)
- [ ] `cat`, `mkdir`, `rm`, `uname`

### 2.3 Shell execution

- [ ] Builtin → PATH `/bin` → `execve` (Linux); host dev on Windows where possible
- [ ] `$VAR`, `>`, `>>`, `|`

### 2.4 Optional

- [ ] `cp`, `mv`, `wc`

### 2.5 Integration

- [ ] Full initramfs with tools; optional real-hardware smoke test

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
| `init` | Mounts + `/bin/sh` loop; SIGCHLD pending |
| `shell` | REPL + core builtins (local) |
| `molt` | Stub |
| `tools` | Not created |
| Scripts / kernel | Starting Phase 1 |

---

## Active sprint (Phase 1)

1. `init` zombie reap + `/bin/shell` + `PATH=/bin`
2. `kernel/VERSION` + `scripts/build-*.sh` + `qemu-run.sh`
3. First QEMU boot to `chitin>`