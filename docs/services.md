# Services

init starts the services in `/etc/chitin/services.toml` at boot and keeps them running.

```toml
[[service]]
name = "klog"
command = "/bin/cat /proc/kmsg"
restart = "on-failure"
```

- `command` is split at spaces; there is no quoting. Use a `.chi` script for anything longer.
- The program must stay in the foreground. It gets no input, and its output goes to `/var/log/<name>.log`.
- `restart`: `on-failure` (default), `always` or `never`. init waits 1, 2, 4, 8 and 16 seconds between tries, then gives up. After 60 good seconds it counts from zero.

`[[oneshot]]` entries run once, in order, before the services.

## Commands

```text
service list
service start klog
service stop klog
service restart klog
service list | filter state == "failed" | show
service list | filter state == "failed" | service restart
```

Fields: `name`, `state`, `pid`, `restarts`, `command`, `ref`.
States: `running`, `stopping`, `waiting` (crashed, will restart), `stopped`, `failed`.

Changes in `services.toml` count from the next `service` command; a running service needs `service restart`. To keep a service from starting at boot, remove its entry.

`stop` sends SIGTERM to the service and its helpers, and SIGKILL after 5 seconds.

When a log passes 1 MB, its last 1 MB moves to `/var/log/<name>.log.1` and the log starts again. Lines written at that moment may get lost. Without a root disk, logs use memory.
