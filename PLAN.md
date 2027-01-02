# Chitin OS — Implementation Plan (through Phase 3.7)

Executable checklist derived from `SPEC.md` (local). Work **stops at phase boundaries** for review unless noted.

**Frozen baseline:** Phases **1–3 v1** = **boot + basic skeleton** (all signed off, 2026-12-13).

**Approval:** Phase 1–3 as above · **`approved — start Phase 3.5`** (2026-12-13): merged (2027-01-01) · **Phase 3.5.1** merged (2027-01-01) · **Phase 3.6** approved (2027-01-01) as **3.6a services → 3.6b language**, each its own PR · **Phase 3.7** approved (2027-01-02).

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
**Goal:** Console breadth, **object shell** (Envelope IR, data vs resource), **`.chi` scripts** (single shared language engine), **`molt` v2 + HTTPS VPS**.  
**Layer order:** **A ∥ B** (parallel) → **C** → **D**. Gate: each track **Definition of Done** + phase review.

**Constraints:** Rust-first; **`libc`** in `init` + `chitin-net` only (12.5% of `/bin`); language engine stays **in monorepo** (no separate GitHub repo until post–3.6).

**MVP north star (locked):** `ls | filter size > 1024 | show` (shell + `.chi` Track C); `.chi` uses **embedded pipelines only**; **`.chi`/`.kit`** only (no `.chsh`).

---

### Track A — `crates/tools` breadth (parallel with B)

**Definition of Done**

- [x] Listed **Tier-1** binaries build musl-static, ship in initramfs `/bin`, documented in SPEC.
- [x] Each tool: English errors, stable exit codes; **`ls --chitin`** JSONL Envelope (others optional `--chitin` later).
- [x] `scripts/build-userspace.sh` / `build-rootfs.sh` install new bins.
- [x] `scripts/test-host.sh` and `scripts/qemu-smoke-phase35-shell.sh` cover the tools.

**Tier-1 checklist (initial)**

- [x] `cp`, `mv`, `wc` (deferred from Phase 2)
- [x] `grep` (literal substring MVP)
- [x] `head`, `tail`
- [x] `find` (limited: `-maxdepth`, `-name` glob)

---

### Track B — Shell v2: IR, `$last`, object pipe (parallel with A)

**Definition of Done**

- [x] **Envelope IR** parser/serializer (JSONL); `kind` + `fields` + `children`; **data** pipe MVP (`ls --chitin`).
- [x] **`$last`:** session last-listing (**1-based**); holds the listing last **printed**.
- [x] **Shell verbs:** `filter`, `show`, `open`, `pick`, **`focus`/`back`** (directories).
- [x] **`open`:** index from **`$last`** (e.g. `open 1`); path arg passthrough.
- [x] **`pick`:** numeric indices and **`pick where`**.
- [x] **Object `|` pipeline:** `ls | filter … | show` (north star).
- [x] **`filter` / `show`** on IR streams (`size > N`, etc.).
- [x] `scripts/qemu-smoke-phase35-shell.sh` — exit 0 in WSL/QEMU (2027-01-01).

---

### Track C — Chitin Script (`.chi`) (after A+B stable)

**Definition of Done**

- [x] **Shared language engine** (lexer/parser/runtime) — same codebase will serve `.kit` in 3.6; lives in **monorepo**.
- [x] **`.chi`** scripts: shebang `#!/bin/chitin-sh`; driver **`/bin/chitin-sh`**.
- [x] MVP syntax: **`{ }`**, **`let`**, **`if`**, **`while`**, **`for`**, **`|`** (object + text); **object filtering** in scripts.
- [x] **Variable rules:** expression vs command/string (`$` / `${}`) per SPEC §10.5.1.
- [x] Core types + **`chitin:`** error model documented in `docs/chi.md`.
- [x] **No** `fn`, **no** `import`, **no** `.kit` execution — **Phase 3.6**.
- [x] Sample `examples/hello.chi`; smoke: `chitin-sh examples/hello.chi` exit 0 in QEMU.

---

### Track D — `molt` v2 + VPS (after C, or C minimal stub if maintainer OK)

**Definition of Done**

- [x] **CLI (official):** `install`, `remove`, `list`, `upgrade`, `sync`, `inspect`. **`shed`** = first-class alias for `remove`. **`add`** retained as **v1 compatibility alias** for `install`.
- [x] **`molt install -a <pkg>`** (or `--auto`): non-interactive install of **default / latest stable** from index.
- [x] **`molt install <pkg>`** (no `-a`): **TUI** version/snapshot picker (`<< {pkg} >>` header); **`crossterm`**, no new `libc` in `/bin`.
- [x] **VPS MVP:** static **HTTPS** `index.json` (+ per-package version metadata) and **`.molt`** artifact URLs; config **`/etc/chitin/molt.toml`** + env for base URL.
- [x] Local cache in `/var/lib/molt/cache/`, documented in `docs/molt.md`.
- [x] Registry records `source = local|remote` and chosen version/channel.
- [x] QEMU smoke `scripts/qemu-smoke-phase35-molt.sh`: `sync`, version picker, `upgrade`, `install -a` against a local HTTPS server.

### Phase 3 fixes made in 3.5 (2027-01-01)

- [x] `init`: no SIGCHLD handler; one `waitpid` loop supervises and reaps (exit codes could get lost).
- [x] `init`: stays on the initramfs when the root disk cannot be mounted.
- [x] `chitin-net`: address byte order, netmask and default route.
- [x] `molt`: keeps exec bits and symlinks, `remove` deletes files, unsafe paths refused, installs survive a power cut.

**Known limits:** `rustls-rustcrypto` is a pre-release; `molt` was not tested against a public HTTPS server.

**Phase 3.5 review gate:** Tracks A–D DoD met (or deferred items listed); maintainer sign-off; **`libc` budget** in `docs/libc-budget.md`.

---

## Phase 3.5.1 — Usability

**Approved** by the maintainer on 2027-01-01, between 3.5 and 3.6.  
**Goal:** the console can stop a program, list processes and switch off safely.

**Definition of Done**

- [x] **`poweroff` / `reboot`:** init stops programs (SIGTERM, then SIGKILL after 3 s), syncs, makes the root read-only.
- [x] **Ctrl-C** ends the running pipeline, script or loop; the shell stays. Uses process groups through **`rustix`**.
- [x] **`ps`** makes `process` objects; **`kill`** takes pids, signals, or objects: `ps | filter name == "x" | kill`.
- [x] **Line editing and history** (`~/.chitin_history`, last 1000 lines loaded).
- [x] **`mv`** across file systems: copy, sync, rename, then delete the source.
- [x] Tests: `scripts/test-tty.py` (part of `test-host.sh`) and `scripts/qemu-smoke-phase351.sh`.

**Out of scope:** Tab completion, background jobs (`&`, `fg`, Ctrl-Z), text editor, DHCP.

---

## Phase 3.6a — Services

**Approved** 2027-01-01: services come before the language, because DHCP, login and the desktop need them.

**Definition of Done**

- [x] **`[[service]]`** in `/etc/chitin/services.toml`: `name`, `command`, `restart` (`on-failure`, `always`, `never`).
- [x] **init supervises:** restart with growing pauses, `failed` after 5 restarts in a row, whole process group stopped.
- [x] **Logs** in `/var/log/<name>.log`, with init's own notes.
- [x] **Control** over `/run/chitin/init.sock` (root only). `poweroff` and `reboot` stay on signals.
- [x] **`service list | start | stop | restart`**; list gives **resource objects**, pipes pass only `ref` (SPEC §10.2.1).
- [x] Tests: unit tests in `init`, `scripts/qemu-smoke-phase36a.sh`. Documented in `docs/services.md`.

**Out of scope:** dependencies between services, timers, log rotation, running as another user.

**Review gate:** lifted by the maintainer on 2027-01-01: 3.6b starts right after 3.6a; both are reviewed afterwards.

---

## Phase 3.6b — Chitin Kit Modules, Functions & Resource Objects

**Short name:** Phase 3.6b.  
**Depends on:** 3.6a.  
**Goal:** **`.kit`** modules, **`fn`**, **`object`** templates (data & resource), **`import`**, hardened resource references, standard kit libraries.

### 3.6.1 Language & modules

**Definition of Done**

- [x] **`fn`** definitions in `.kit`, `.chi` and the interactive shell.
- [x] **`object`** templates distinguishing **data** vs **resource** shapes; align with Envelope `kind` + `fields.ref` / capabilities.
- [x] **`import`** from a relative path, the importing file's directory (cwd in the interactive shell), and **`/lib/chitin/kits/`**.
- [x] Loader: **circular import** detection; **duplicate** module load cache; clear errors.
- [x] **Authority / isolation:** resource mutations require runtime checks; modules cannot bypass ref model.
- [x] `.kit` **not** runnable as standalone script (documented error).

### 3.6.2 Standard libraries & rootfs

**Definition of Done**

- [x] Ship initial **`.kit`** set under **`/lib/chitin/kits/`** (minimum: **`fs.kit`**, **`text.kit`** — extend if time).
- [x] `build-rootfs.sh` installs `/lib/chitin/kits/`; at least one `.chi` sample uses `import`.
- [x] Smoke: `scripts/qemu-smoke-phase36b.sh` runs `examples/import-demo.chi` in QEMU.

### 3.6.3 Resource objects (MVP)

**Definition of Done**

- [x] **Service** resource type and SPEC §10.2.1 behavior: done in 3.6a.

**Phase 3.6 review gate:** DoD above; maintainer sign-off; optional note on **external language repo** timeline (post–3.6).

---

## Phase 3.7 — Everyday use

**Approved** by the maintainer on 2027-01-02.  
**Goal:** work with files, text and the network without leaving Chitin, and have every change tested automatically.

**Definition of Done**

- [x] **Fixed:** endless `cp -r` through a link, `exit` losing the last status, `head`/`tail`/`grep` on damaged text, `find -name 'a*t'`.
- [x] **Shell:** `*` and `?`, `2>`, `2>>`, `2>&1`, `env`.
- [x] **Tools:** `rm -r`, `mkdir -p`, `chmod`, `ln`, `touch`, `sleep`, `date`, `df`, `mount`, `umount`.
- [x] **`edit`:** open, type, search, cut and paste lines, save.
- [x] **Network:** DHCP with renewal as a service, `ping`; static addresses still work (`docs/network.md`).
- [x] **System:** host name, `/dev/pts`, `/run` in memory, log rotation, Linux 6.6.167 with a checked source.
- [x] **Tests:** `scripts/test-all.sh` runs everything; GitHub Actions runs it for every PR.
- [x] **README** rewritten.

**Out of scope:** users, passwords and package signing (3.8), graphics (4), NVMe, UEFI, Tab completion, background jobs.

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
| **Phase 3.5** | Merged (PR #1) |
| **Phase 3.5.1** | Merged (PR #2) |
| **Phase 3.6a** | Merged (PR #3) |
| **Phase 3.6b** | Merged (PR #4) |
| **Phase 3.7** | Done, in review |
| Scripts / kernel | New smoke scripts as tracks land |
| `libc` binary score | **6.5%** (2 of 31) |

---

## Active sprint (design updated — implementation gated)

1. Review Phase 3.7; proposed next: 3.8 users, passwords and package signing
2. Phase 4+ needs **`approved — start Phase 4`**