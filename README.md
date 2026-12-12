# Chitin OS

**A minimal, memory-safe Linux distribution userland written from scratch in Rust.**

[![Rust](https://img.shields.io/badge/language-Rust-orange.svg)](https://www.rust-lang.org/)
[![Target](https://img.shields.io/badge/target-x86__64--unknown--linux--musl-blue.svg)](#building)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](#license)

> No GNU coreutils. No BusyBox. Just the Linux kernel wrapped in a clean, static Rust userspace.

## Overview

Chitin OS is an experimental Linux distribution focused on replacing traditional C-based userland utilities with custom, modular Rust crates.

Like biological chitin, it is designed to be tough, lightweight, and protective — forming a thin, self-contained layer directly over the Linux kernel.

### Core Principles

- **Rust-First Userspace** — From PID 1 (`init`) to the interactive shell and package manager.
- **Static & Self-Contained** — Statically linked via `musl` with zero dynamic library dependencies.
- **Minimalist** — No bloated daemons or legacy abstractions; readable end-to-end.
- **Transparent** — Every critical system path is kept concise and auditable.

## Architecture

```text
+-------------------------------------------------------+
|  Layer 4: Userland Utilities     (shell, molt)        |
+-------------------------------------------------------+
|  Layer 3: PID 1 Init System      (crates/init)        |
+-------------------------------------------------------+
|  Layer 2: Linux Kernel           (vmlinuz)            |
+-------------------------------------------------------+
|  Layer 1: Hardware / Emulator    (QEMU x86_64)        |
+-------------------------------------------------------+
```

- **`init`** — The first userspace process (PID 1). Mounts virtual filesystems (`/proc`, `/sys`, `/dev`) and supervises the shell.
- **`shell`** — Custom interactive command-line shell *(in progress)*.
- **`molt`** — Lightweight, domain-themed package manager *(planned)*.

## Current Status

| Component        | Status      | Notes                                      |
| ---------------- | ----------- | ------------------------------------------ |
| Workspace        | Done        | Cargo workspace structured with 3 crates   |
| `init`           | Basic       | Core mounts + shell supervisor loop        |
| `shell`          | Early       | Crate initialized, awaiting implementation |
| `molt`           | Planned     | Crate initialized, awaiting implementation |
| initramfs + QEMU | Not Started | Boot pipeline scripts not implemented yet  |

## Repository Structure

```text
chitin/
├── Cargo.toml
├── crates/
│   ├── init/          # PID 1 init system
│   ├── shell/         # Interactive shell
│   └── molt/          # Package manager
└── scripts/           # Build, initramfs & QEMU boot scripts (planned)
```

## Building

### Prerequisites

- Rust toolchain (`rustup`)
- Static `musl` target for `x86_64`:

```bash
rustup target add x86_64-unknown-linux-musl
```

### Compile

```bash
git clone [https://github.com/](https://github.com/)<kullanici-adin>/chitin.git
cd chitin
cargo build --release --target x86_64-unknown-linux-musl
```

Compiled static binaries will be located at:

- `target/x86_64-unknown-linux-musl/release/init`
- `target/x86_64-unknown-linux-musl/release/shell`
- `target/x86_64-unknown-linux-musl/release/molt`

## Roadmap

### Phase 1 — Foundation
- [x] Set up Cargo workspace (`init`, `shell`, `molt`)
- [x] Basic PID 1 `init` (virtual filesystem mounts + process supervisor)
- [ ] Seamless `shell` spawning and signal handling in `init`
- [ ] `initramfs` packaging and QEMU boot script

### Phase 2 — Shell
- [ ] Interactive REPL loop (`chitin> `)
- [ ] Core builtins (`help`, `echo`, `clear`, `exit`)
- [ ] Filesystem navigation & inspection (`pwd`, `cd`, `ls`, `cat`)
- [ ] External binary execution (`fork`/`exec`)

### Phase 3 — Packaging (`molt`)
- [ ] Core CLI commands (`molt add`, `molt shed`, `molt list`)
- [ ] Minimal archive/package format & local repository support

## Contributing

Chitin OS is currently in early experimental development. Issues, feedback, and pull requests are welcome once the initial QEMU boot pipeline is operational.

## License

This project is licensed under the [MIT License](LICENSE).