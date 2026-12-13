# Chitin OS

**A full Linux distribution built in Rust — from PID 1 to a graphical desktop.**

[![Rust](https://img.shields.io/badge/language-Rust-orange.svg)](https://www.rust-lang.org/)
[![Target](https://img.shields.io/badge/target-x86__64--unknown--linux--musl-blue.svg)](#building)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](#license)

> Chitin is a complete distro vision: custom userspace today, packaging and system services next, and a GUI desktop on top. Development starts minimal (no GNU coreutils, no BusyBox) and grows in layers.

## Vision

Chitin OS is a **Linux distribution**, not a throwaway experiment. The long-term goal is an installable system you can use daily: networking, users, services, packages, and eventually a **graphical environment** with applications and settings.

The codebase today is early — boot, console, and packaging foundations — but the product direction is fixed: **tough, lightweight, and understandable**, like biological chitin over the kernel.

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
- **`shell`** — Interactive Chitin shell (builtins, `PATH` exec, redirects, pipes).
- **`tools`** — Static `/bin` utilities (`ls`, `cat`, `mkdir`, `rm`, `uname`).
- **`molt`** — Package manager for Chitin *(planned)*.

## Current Status

| Component        | Status      | Notes                                      |
| ---------------- | ----------- | ------------------------------------------ |
| Workspace        | Done        | `init`, `shell`, `molt`, `tools` |
| `init`           | **Tested**  | Phase 1 complete — QEMU-verified |
| `shell` + `tools`| **Tested**  | **Phase 2 v1** — console distro approved (2026-12-13); see smoke below |
| `molt`           | Planned     | Phase 3 |
| initramfs + QEMU | **Tested**  | `build-all.sh` → `qemu-run.sh`; `scripts/qemu-smoke-phase2.sh` |
| GUI / desktop    | Planned     | Phase 4–5 |

## Repository Structure

```text
chitin/
├── Cargo.toml
├── crates/
│   ├── init/          # PID 1 init system
│   ├── shell/         # Interactive shell
│   ├── molt/          # Package manager
│   └── tools/         # ls, cat, mkdir, rm, uname
├── kernel/
│   └── VERSION        # Pinned Linux 6.6 LTS patch
└── scripts/           # musl build, initramfs, kernel, QEMU (WSL2)
```

See **`PLAN.md`** for phase checklist (local architecture details in gitignored `SPEC.md`).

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
./scripts/qemu-run.sh     # BIOS QEMU, rdinit=/bin/init
```

Kernel-only skip after first build: `SKIP_KERNEL=1 ./scripts/build-all.sh`

Phase 2 console smoke (WSL):

```bash
SKIP_KERNEL=1 ./scripts/build-all.sh
./scripts/qemu-smoke-phase2.sh   # exit 0 = Phase 2 v1 checks passed
```

### Manual compile

```bash
cargo build --release --target x86_64-unknown-linux-musl
```

On **Windows**, use `cargo run -p shell` on the host for shell iteration; musl + QEMU stay on WSL2/Linux.

## Roadmap

### Phase 1 — Boot foundation *(complete, tested)*

- [x] Cargo workspace (`init`, `shell`, `molt`, `tools`)
- [x] PID 1 `init` (mounts, SIGCHLD reap, `/bin/shell` supervisor)
- [x] initramfs + kernel build scripts; QEMU boot to `chitin>`

### Phase 2 — Console distro v1 *(complete, tested, approved 2026-12-13)*

- [x] REPL (`chitin>`), builtins (`help`, `echo`, `clear`, `exit`, `cd`, `pwd`)
- [x] Static tools in `/bin`: `ls` (`-a`, `-l`), `cat`, `mkdir`, `rm`, `uname`
- [x] `PATH` execution, `$VAR`, redirects (`>`, `>>`), pipes (`|`)
- [ ] Optional later: `cp`, `mv`, `wc`

### Phase 3 — System distro (`molt` and services)

- [ ] `molt` CLI (`molt add`, `molt shed`, `molt list`)
- [ ] Minimal package format and local repository
- [ ] Users, networking, and a simple service model

### Phase 4 — Graphics foundation

- [ ] Display stack (e.g. Wayland) and session/login
- [ ] First graphical session booting under Chitin

### Phase 5 — Desktop Chitin

- [ ] Desktop environment or compositor + panel, file manager, settings
- [ ] Application packaging via `molt`
- [ ] Installer or live image for others to try

## Contributing

Chitin is in active development. **Phase 1** (boot) and **Phase 2 v1** (console) are tested in QEMU on WSL2; next focus is **Phase 3** (`molt`, disk, networking). Contributions welcome.

## License

This project is licensed under the [MIT License](LICENSE).
