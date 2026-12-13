# Chitin OS — Implementation Plan (through Phase 3.5)

Executable checklist derived from `SPEC.md` (local). Work **stops at phase boundaries** for review unless noted.

**Frozen baseline:** Phases **1–3 v1** = **boot + basic skeleton** (all signed off, 2026-12-13).

**Approval:** Phase 1–3 as above · **Phase 3.5 design** — decisions recorded (2026-12-13); **coding starts only after `approved — start Phase 3.5`**.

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

**Phase 3 review gate:** `build-all.sh` + `qemu-smoke-phase2.sh` + `qemu-smoke-phase3.sh` — **signed off** (maintainer, 2026-12-13). Scope = PLAN Phase 3 MVP (not full “beta distro” / wide CLI). Optional disk: `docs/phase3-disk.md`.

---

## Post–Phase 3 (Phases 1–3 complete)

- DHCP, NetworkManager-class stack, multi-user, **UEFI**, Phases 4–5 GUI (see `README.md`).  
- **Remote `molt` / VPS** → Phase **3.5** track **D** (below).

---

## Phase 3.5 — Console Usability, Object Shell, Scripting & molt v2

**Short name:** Phase 3.5.  
**Goal:** Usable console breadth, **object-oriented terminal** (IR + verbs), **Chitin Scripting** (`.chsh`), **`molt` v2 + static HTTPS VPS**.  
**Layer order:** **A ∥ B** (parallel) → **C** → **D**. Gate: each track’s **Definition of Done** + phase review before the next track expands.

**Constraints:** Rust-first; **`libc` binary score ~22%`** — only `init` + `chitin-net` use `libc`; new `/bin` tools and `molt` TUI stay **`std` + approved Rust crates** (e.g. `crossterm` on `molt` only).

---

### Track A — `crates/tools` breadth (parallel with B)

**Definition of Done**

- [ ] Listed **Tier-1** binaries build musl-static, ship in initramfs `/bin`, documented in SPEC.
- [ ] Each tool: English errors, stable exit codes; **optional machine line** (`--chitin` or env) emitting **one JSONL Envelope per line** where applicable (see SPEC §10).
- [ ] `scripts/build-userspace.sh` / `build-rootfs.sh` install new bins.
- [ ] QEMU smoke extended or `docs/phase35-tools.md` checklist passes on WSL.

**Tier-1 checklist (initial)**

- [ ] `cp`, `mv`, `wc` (deferred from Phase 2)
- [ ] `grep` (basic regex/fgrep MVP)
- [ ] `head`, `tail`
- [ ] `find` (limited: depth, name glob)

---

### Track B — Shell v2: IR, context, object pipe (parallel with A)

**Definition of Done**

- [ ] **Envelope IR** parser/serializer in shell (JSONL on wire); `kind` + `fields` + `children` per SPEC §10.
- [ ] **Shell verbs:** `open`, `pick`, `focus`, `filter`, `show` (A+C hybrid: classic `ls`/`cat`/… names unchanged).
- [ ] **`open`:** `open 2`, `open 2-4`, `open 2,5` from **LastListing**; `open <path>`; works with focus stack (`focus`, `back` or documented equivalent).
- [ ] **`pick`:** `pick 2 4`, `pick where <expr>` — stores **session selection** for subsequent commands.
- [ ] **LastListing** ring updated by listing producers (`ls`, `molt list`, … as implemented).
- [ ] **Single `|` pipe:** left-to-right type inference — **object → object** native; **object → external** serializes to **text/JSONL** (documented field default); **text → object** only via explicit `filter`/`parse` path (no silent magic).
- [ ] Object-aware builtins: at minimum `filter`, `show` on IR stream.
- [ ] `scripts/qemu-smoke-phase35-shell.sh` (or extend phase3) — exit 0: listing → `pick` → `open`, object pipe `ls | filter … | show`.

---

### Track C — Chitin Scripting (`.chsh`) (after A+B stable)

**Definition of Done**

- [ ] **`.chsh`** scripts: shebang `#!/bin/chitin-sh`; executed by shell or `/bin/chitin-sh` driver (name TBD at implementation).
- [ ] Syntax: **`{ }` blocks**, **`let`**, **`if`**, **`while`**, **`for`**, pipes (object + text rules from Track B).
- [ ] **No** `fn` or `.kit` import — deferred to **Phase 3.6**.
- [ ] At least one sample script in `examples/` or `docs/` run in QEMU.
- [ ] Smoke: `chitin-sh examples/hello.chsh` exit 0.

---

### Track D — `molt` v2 + VPS (after C, or C minimal stub if maintainer OK)

**Definition of Done**

- [ ] **CLI (official):** `install`, `remove`, `list`, `upgrade`, `sync`, `inspect`. **`shed`** = first-class alias for `remove`. **`add`** retained as **v1 compatibility alias** for `install`.
- [ ] **`molt install -a <pkg>`** (or `--auto`): non-interactive install of **default / latest stable** from index.
- [ ] **`molt install <pkg>`** (no `-a`): **TUI** version/snapshot picker (`<< {pkg} >>` header); **`crossterm`**, no new `libc` in `/bin`.
- [ ] **VPS MVP:** static **HTTPS** `index.json` (+ per-package version metadata) and **`.molt`** artifact URLs; config **`/etc/chitin/molt.toml`** + env for base URL.
- [ ] Local cache dir documented (e.g. under `/var/lib/molt/` or `~/.cache`).
- [ ] Registry records `source = local|remote` and chosen version/channel.
- [ ] QEMU smoke: `molt sync` (or mock static server), `molt install -a` / interactive path documented.

**Phase 3.5 review gate:** Tracks A–D DoD met (or explicitly deferred items listed); maintainer sign-off; **`libc` budget** re-checked in `docs/libc-budget.md`.

---

## Phase 3.6 (placeholder — design only)

- **`fn`**, **`.kit` modules**, import/load semantics — not in Phase 3.5 MVP.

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
| `molt` + `chitin-net` | **Phase 3 v1 signed off** |
| **Phase 3.5** | **Design approved** — await **`approved — start Phase 3.5`** for code |
| Scripts / kernel | Unchanged unless Phase 3.5 needs new smoke scripts |
| `libc` binary score | **~22%** target held through 3.5 |

---

## Active sprint (Phase 3.5 — design done, implementation gated)

1. Maintainer **`approved — start Phase 3.5`** → begin **Track A ∥ B**
2. After A+B DoD → **Track C** → **Track D**
3. Phase 4+ only after Phase 3.5 review gate + **`approved — start Phase 4`**