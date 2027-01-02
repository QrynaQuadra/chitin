# Phase 3 — persistent ext4 disk (optional)

## Build disk image

From WSL repo root (after `build-rootfs.sh`):

```bash
./scripts/build-disk.sh
```

On **drvfs** (`/mnt/c/...`), loop mounts often fail — the script stores the image under **`$HOME/.cache/chitin/chitin-disk.img`** (or set `DISK_IMG`). If mount still fails, use:

```bash
wsl -u root ./scripts/build-disk.sh
```

## QEMU with initramfs + root disk

```bash
./scripts/build-all.sh
./scripts/build-disk.sh
./scripts/qemu-run-disk.sh
```

Kernel cmdline includes `root=/dev/vda`. PID 1 in the **initramfs** mounts the virtio disk on `/mnt`, remounts virtual fs, **`chroot`**, and **`exec /bin/init`** on the persistent root.

`qemu-run.sh` / `qemu-run-disk.sh` attach **user netdev + e1000** (QEMU's DHCP server gives `10.0.2.15`).

## Packages & network

```bash
./scripts/build-example-molt.sh
```

`example-hello.molt` is baked into initramfs at `/var/lib/molt/example-hello.molt`.

In the shell: `molt add /var/lib/molt/example-hello.molt`, `molt list`, `molt shed hello`.

Boot applies **`chitin-net apply`** from `/etc/chitin/services.toml` (lo and a static address); the `dhcp` service does the rest (`docs/network.md`).