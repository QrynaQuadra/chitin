# Chitin OS

**A full Linux distribution built in Rust — from PID 1 to a graphical desktop.**

[![Rust](https://img.shields.io/badge/language-Rust-orange.svg)](https://www.rust-lang.org/)
[![Target](https://img.shields.io/badge/target-x86__64--unknown--linux--musl-blue.svg)](#building)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](#license)

> Chitin is a complete distro vision: custom userspace today, packaging and system services next, and a GUI desktop on top. Development starts minimal (no GNU coreutils, no BusyBox) and grows in layers.

## Vision

Chitin OS is a **Linux distribution**, not a throwaway experiment. The long-term goal is an installable system you can use daily: networking, users, services, packages, and eventually a **graphical environment** with applications and settings.

The codebase today delivers **Phases 1–3 v1** — boot, minimal console, local **`molt`**, and static networking — as a **boot + basic skeleton**. **Phase 3.5** adds console breadth, **object-oriented shell** (IR + `open`/`pick`), **`.chi` scripting**, and **`molt` v2** with an HTTPS package index. Long-term direction: **tough, lightweight, and understandable**, like biological chitin over the kernel.

### Core Principles

- **Rust-first userspace** — Critical path from `init` through shell, tools, and packaging in auditable Rust crates.
- **Static and self-contained** — `musl` static binaries where practical; simple to ship in initramfs and root images.
- **Grow in layers** — Prove boot and console first, then system distro features, then graphics — without rewriting the core each time.
- **Transparent** — Prefer small, readable code over opaque legacy stacks.

## Architecture

Near-term stack (what we are building now):

```text
+-------------------------------------------------------+
|  Layer 4: Userland       (shell, molt, utilities)     |
+-------------------------------------------------------+
|  Layer 3: PID 1          (crates/init)                |
+-------------------------------------------------------+
|  Layer 2: Linux Kernel   (vmlinuz)                    |
+-------------------------------------------------------+
|  Layer 1: Hardware       (QEMU x86_64, then bare metal)|
+-------------------------------------------------------+
```

Long-term stack (distro + GUI):

```text
+-------------------------------------------------------+
|  Desktop & apps          (WM/DE, settings, browser…)  |
+-------------------------------------------------------+
|  Graphics & session      (Wayland/compositor, login)  |
+-------------------------------------------------------+
|  System distro           (molt, network, users, svc)  |
+-------------------------------------------------------+
|  Console userspace       (init, shell, core tools)    |
+-------------------------------------------------------+
|  Linux kernel + firmware                                |
+-------------------------------------------------------+
```

- **`init`** — PID 1: mounts virtual filesystems (`/proc`, `/sys`, `/dev`) and supervises the login shell.
- **`shell`** — Interactive Chitin shell (builtins, `PATH` exec, redirects, pipes; Phase 3.5 adds IR verbs and object pipes).
- **`tools`** — Static `/bin` utilities (`ls`, `cat`, `mkdir`, `rm`, `uname`; Tier-1 expansion in Phase 3.5).
- **`molt`** — Package manager (`.molt` archives, registry; Phase 3.5: v2 CLI + static HTTPS repo + install TUI).
- **`chitin-net`** — Static IP + loopback setup (`/etc/chitin/network.toml`).

## Current Status

| Component        | Status      | Notes                                      |
| ---------------- | ----------- | ------------------------------------------ |
| Workspace        | Done        | `init`, `shell`, `molt`, `tools`, `chitin-net` |
| `init`           | **Tested**  | Phase 1 + `switch_root` + boot `services.toml` |
| `shell` + `tools`| **Tested**  | Phase 2 v1 (2026-12-13) |
| `molt` + net     | **Signed off** | Phase 3 v1 milestone (2026-12-13); not wide-CLI beta |
| **Phase 3.5**    | **Merged** | Object shell, `.chi` scripts (`docs/chi.md`), `molt` v2 over HTTPS (`docs/molt.md`) |
| initramfs + QEMU | **Tested**  | `build-all.sh`; user **e1000** + `netdev user` in `qemu-run.sh` |
| GUI / desktop    | Planned     | Phase 4–5 (after Phase 3.5 review) |

## Repository Structure

```text
chitin/
├── Cargo.toml
├── crates/
│   ├── init/          # PID 1 init system
│   ├── shell/         # Interactive shell
│   ├── molt/          # Package manager
│   ├── chitin-net/    # Static network setup
│   └── tools/         # ls, cat, cp, mv, rm, grep, find, …
├── etc/chitin/        # network.toml, services.toml (→ rootfs)
├── docs/              # chi.md, molt.md, libc-budget.md, phase3-disk.md
├── kernel/
│   └── VERSION        # Pinned Linux 6.6 LTS patch
└── scripts/           # musl build, initramfs, kernel, QEMU (WSL2)
```

See **`PLAN.md`** for the phase checklist through **Phase 3.5** (tracks A–D). Detailed architecture lives in maintainer-local gitignored **`SPEC.md`** (Envelope IR, `.chi` / `.kit`, `molt` v2).

**Phase 3.5 north star:** `ls | filter size > 1024 | show` (interactive shell and `.chi` scripts).

## Building

### Prerequisites

- Rust (`rustup`), target: `x86_64-unknown-linux-musl`
- **WSL2** (recommended): `build-essential`, `flex`, `bison`, `libelf-dev`, `libssl-dev`, `cpio`, `gzip`, `curl`, `qemu-system-x86_64`

```bash
rustup target add x86_64-unknown-linux-musl
```

### Quick path (WSL2, from repo root)

```bash
chmod +x scripts/*.sh
./scripts/build-all.sh    # userspace + initramfs + kernel (6.6 LTS)
./scripts/qemu-run.sh     # BIOS QEMU, virtio e1000, rdinit=/bin/init
```

Kernel-only skip after first build: `SKIP_KERNEL=1 ./scripts/build-all.sh`

Smoke tests (WSL; each script should exit **0**):

```bash
./scripts/build-all.sh
./scripts/qemu-smoke-phase2.sh
./scripts/qemu-smoke-phase3.sh         # molt + chitin-net at boot
./scripts/qemu-smoke-phase35-shell.sh  # tools, object shell, .chi
./scripts/qemu-smoke-phase35-molt.sh   # molt over HTTPS (needs openssl, python3)
./scripts/qemu-smoke-phase35-disk.sh   # ext4 root disk
./scripts/qemu-smoke-phase351.sh       # Ctrl-C, ps, editing, reboot, poweroff
./scripts/qemu-smoke-phase36a.sh       # supervised services
./scripts/qemu-smoke-phase36b.sh       # functions and kits
./scripts/test-host.sh && ./scripts/test-molt.sh   # fast checks without QEMU
```

Optional **ext4 root disk** (see `docs/phase3-disk.md`). On `/mnt/c/...` clones, loop mount may require root:

```bash
wsl -u root ./scripts/build-disk.sh   # image under ~/.cache/chitin/ on drvfs
./scripts/qemu-run-disk.sh             # root=/dev/vda + initramfs switch_root
```

### Manual compile

```bash
cargo build --release --target x86_64-unknown-linux-musl
```

On **Windows**, use `cargo run -p shell` on the host for shell iteration; musl + QEMU stay on WSL2/Linux.

## Roadmap

### Phase 1 — Boot foundation *(complete, tested)*

- [x] Cargo workspace (`init`, `shell`, `molt`, `tools`)
- [x] PID 1 `init` (mounts, zombie reaping, `/bin/shell` supervisor)
- [x] initramfs + kernel build scripts; QEMU boot to `chitin>`

### Phase 2 — Console distro v1 *(complete, tested, approved 2026-12-13)*

- [x] REPL (`chitin>`), builtins (`help`, `echo`, `clear`, `exit`, `cd`, `pwd`)
- [x] Static tools in `/bin`: `ls` (`-a`, `-l`), `cat`, `mkdir`, `rm`, `uname`
- [x] `PATH` execution, `$VAR`, redirects (`>`, `>>`), pipes (`|`)

### Phase 3 — System distro v1 *(signed off 2026-12-13; QEMU MVP scope)*

Frozen baseline **boot + basic skeleton** — not a daily-driver / wide CLI.

- [x] `molt` — `.molt` tar.gz, `add|shed|list|update|help`, registry `/var/lib/molt/`
- [x] `chitin-net apply` (boot via `services.toml`); QEMU **10.0.2.15** on `eth0`
- [x] ext4 disk scripts + `switch_root` in `init` (manual `qemu-run-disk.sh`)
- [x] **`libc` ~22%** of `/bin` bins — `docs/libc-budget.md` (`init`, `chitin-net` only)

### Phase 3.5 — Console usability, object shell, scripting & molt v2 *(merged 2027-01-01)*

**Tracks** (see `PLAN.md` Definition of Done):

| Track | Focus |
| ----- | ----- |
| **A ∥ B** | Tier-1 **`tools`** (`cp`, `mv`, `wc`, `grep`, `head`, `tail`, `find`, …) **parallel with** shell **Envelope IR**, verbs (`open`, `pick`, `focus`, `filter`, `show`), **object pipe** |
| **C** | **`.chi`** scripts (`#!/bin/chitin-sh`); data via **embedded pipelines only** (`let x = ls … \| filter …`) |
| **D** | **`molt` v2** (`install`, `remove`, `list`, `upgrade`, `sync`, `inspect`; `shed` alias), HTTPS **`index.json`** + `.molt` artifacts, interactive **`molt install <pkg>`** TUI (`crossterm`) |

**Deferred to Phase 3.6:** `fn` and **`.kit`** module import.

- [x] Track A — tools breadth + optional `--chitin` JSONL output
- [x] Track B — object shell + pipe semantics
- [x] Track C — Chitin Scripting MVP
- [x] Track D — remote packages + `molt` v2 CLI

**Constraints:** Rust-first; `libc` only in `init` + `chitin-net`.

### Phase 3.5.1 — Usability *(merged 2027-01-01)*

- [x] `poweroff`, `reboot` with a clean disk
- [x] Ctrl-C, line editing and history
- [x] `ps` objects, `kill`, `ps | filter name == "x" | kill`
- [x] `mv` across file systems

### Phase 3.6 — Services, then language

- [x] 3.6a: supervised services, `service list | filter state == "failed" | show` (`docs/services.md`, in review)
- [x] 3.6b: `fn`, `import`, `.kit` modules, object templates (`docs/chi.md`, in review)

### Phase 4 — Graphics foundation

- [ ] Display stack (e.g. Wayland) and session/login
- [ ] First graphical session booting under Chitin

### Phase 5 — Desktop Chitin

- [ ] Desktop environment or compositor + panel, file manager, settings
- [ ] Application packaging via `molt`
- [ ] Installer or live image for others to try

## Contributing

Chitin is in active development. **Phases 1–3 v1** are exercised via WSL2 `build-all.sh` and QEMU smoke scripts. **Phase 3.5** is specified in `PLAN.md` / local `SPEC.md`; **Phase 4+** follows Phase 3.5 review. Contributions welcome.

## License

This project is licensed under the [MIT License](LICENSE).
