# Chitin OS

**A small Linux distribution with its own userspace, written from scratch in Rust.**

[![test](https://github.com/QrynaQuadra/chitin/actions/workflows/test.yml/badge.svg)](https://github.com/QrynaQuadra/chitin/actions/workflows/test.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

![Chitin after boot: listing large programs as objects, free disk space and a ping](docs/screenshot.png)

Chitin runs on the Linux kernel. Everything above it is its own: the first process, the shell, the file tools, the service manager, the network setup and the package manager. There is no systemd, no GNU coreutils and no BusyBox. All programs are static, and together they fit into a 10 MB boot image.

It boots to a text console in a virtual machine. It is not ready to be your main system: there are no user accounts yet, everything runs as root, and packages are not signed.

## What is different

**The shell passes objects, not only text.** You filter by name and size instead of cutting columns:

```text
ls /bin | filter size > 1MB | show
ps | filter name == "cat" | kill
service list | filter state == "failed" | service restart
```

Ordinary programs still get ordinary text, so `ls | grep conf` works as well.

**The same language is used for scripts.** Variables have types, and a mistake stops the script with its line number:

```text
#!/bin/chitin-sh
import fs

fn large(dir) { return fs.files(dir) | filter size > 1MB }

for f in large("/bin") { echo "${f.name}: ${f.size / 1KB} KB" }
```

## Try it

You need Linux, or Windows with WSL2. On Ubuntu:

```bash
sudo apt install build-essential gcc-12 flex bison bc libelf-dev libssl-dev cpio curl qemu-system-x86
rustup target add x86_64-unknown-linux-musl   # Rust itself: https://rustup.rs

git clone https://github.com/QrynaQuadra/chitin && cd chitin
./scripts/build-all.sh     # the kernel takes 10 to 60 minutes, only the first time
./scripts/qemu-run.sh
```

Type `help` at the `chitin>` prompt. `poweroff` ends the machine; so does Ctrl-A, then X.

Without a disk, every change is gone after a restart. For a disk that keeps them, see [docs/phase3-disk.md](docs/phase3-disk.md).

## What works today

| Area | |
|------|---|
| **Shell** | Object pipes, scripts, functions and modules, history, line editing, wildcards, Ctrl-C |
| **Files** | `ls` `cat` `cp` `mv` `rm` `mkdir` `ln` `chmod` `touch` `find` `grep` `head` `tail` `wc` |
| **Text editor** | `edit`, full screen |
| **System** | `ps` `kill` `date` `sleep` `df` `mount` `umount` `uname` `reboot` `poweroff` |
| **Services** | Start at boot, restart after a crash, logs in `/var/log` |
| **Network** | DHCP or a static address, `ping`; IPv4 over Ethernet |
| **Packages** | `molt` installs, upgrades and removes packages from an HTTPS repository |

## What is next

1. **Users and trust:** login, passwords, signed packages.
2. **Graphics:** a first graphical session.
3. **Desktop:** windows, a panel, settings, and an installer for real computers.

[PLAN.md](PLAN.md) has the full history and the checklist of every phase.

## Documentation

- [The shell and its language](docs/chi.md)
- [Services](docs/services.md)
- [Network](docs/network.md)
- [Packages](docs/molt.md)
- [Running from a disk](docs/phase3-disk.md)

## Working on Chitin

```text
crates/init         first process: mounts, services, shutdown
crates/shell        the shell and its language
crates/tools        file and system tools, the editor
crates/chitin-net   network setup and DHCP
crates/molt         package manager
etc, lib, examples  files that go into the image
kernel              pinned kernel version and checksum
scripts             build, QEMU and tests
```

```bash
./scripts/test-all.sh fast   # unit tests and checks without QEMU
./scripts/test-all.sh        # everything, including nine boots in QEMU
```

GitHub runs the full set for every pull request. The shell also runs on Windows for quick tries: `cargo run -p shell`.

Contributions are welcome. New tools use Rust's standard library or `rustix`; the `libc` crate stays in `init` and `chitin-net` ([why](docs/libc-budget.md)).

## License

[MIT](LICENSE)
