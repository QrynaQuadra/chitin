mod config;
mod control;
mod services;
mod shutdown;
mod switch_root;

use std::ffi::CString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::Duration;

use services::{Services, Settings};

/// Wait until some child is dead, but leave it to be collected.
fn next_dead_child() -> std::io::Result<i32> {
    loop {
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let flags = libc::WEXITED | libc::WNOWAIT;
        if unsafe { libc::waitid(libc::P_ALL, 0, &mut info, flags) } == 0 {
            return Ok(unsafe { info.si_pid() });
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Wait for `child` while reaping services and every orphan PID 1 inherits. There is no
/// SIGCHLD handler: it raced with the wait and could take the child's status first.
fn supervise(mut child: Child, services: &Services) -> std::io::Result<ExitStatus> {
    loop {
        let pid = next_dead_child()?;
        if pid == child.id() as i32 {
            return child.wait();
        }
        services.reap(pid);
    }
}

/// init blocks its shutdown signals. A child would inherit that and never see SIGTERM.
fn unblock_signals(cmd: &mut Command) {
    unsafe {
        cmd.pre_exec(|| {
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            Ok(())
        });
    }
}

/// Start a program and wait for its end.
fn run(cmd: &mut Command, services: &Services) -> std::io::Result<ExitStatus> {
    unblock_signals(cmd);
    supervise(cmd.spawn()?, services)
}

fn run_oneshot(parts: &[String], services: &Services) {
    println!("[ INFO ] Service: {}", parts.join(" "));
    match run(Command::new(&parts[0]).args(&parts[1..]), services) {
        Ok(s) if s.success() => println!("[ OK ] Service finished"),
        Ok(s) => eprintln!("[ WARN ] Service exit: {s}"),
        Err(e) => eprintln!("[ WARN ] Service failed: {e}"),
    }
}

/// The shell leads its own session with the console as controlling terminal; Ctrl-C needs that.
fn run_shell(services: &Services) -> std::io::Result<ExitStatus> {
    let mut cmd = Command::new("/bin/shell");
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            // 1: take the console even if a dead session still holds it.
            libc::ioctl(0, libc::TIOCSCTTY as _, 1);
            Ok(())
        });
    }
    run(&mut cmd, services)
}

fn mount_fs(source: &str, target: &str, fstype: &str) -> bool {
    let _ = fs::create_dir_all(target);
    let c_source = CString::new(source).unwrap();
    let c_target = CString::new(target).unwrap();
    let c_fstype = CString::new(fstype).unwrap();

    let res = unsafe {
        libc::mount(
            c_source.as_ptr(),
            c_target.as_ptr(),
            c_fstype.as_ptr(),
            0,
            std::ptr::null(),
        )
    };

    if res == 0 {
        println!("[ OK ] Mounted {} --> {}", fstype, target);
    } else {
        let err = std::io::Error::last_os_error();
        eprintln!("[ WARN ] Failed to mount {}: {}", target, err);
    }
    res == 0
}

/// The first line of `/etc/hostname`, or `chitin`.
fn set_hostname() {
    let text = fs::read_to_string("/etc/hostname").unwrap_or_default();
    let name = text.lines().next().unwrap_or("").trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    let name = if !name.is_empty() && name.len() <= 64 && name.chars().all(plain) {
        name
    } else {
        "chitin"
    };
    if unsafe { libc::sethostname(name.as_ptr().cast(), name.len()) } != 0 {
        eprintln!("[ WARN ] Host name: {}", std::io::Error::last_os_error());
    }
}

fn main() {
    println!("\n====================================");
    println!("              Chitin OS                 ");
    println!("====================================\n");

    mount_fs("proc", "/proc", "proc");
    mount_fs("sysfs", "/sys", "sysfs");
    mount_fs("devtmpfs", "/dev", "devtmpfs");

    switch_root::maybe_switch_root(mount_fs);

    // Before the first thread and the first program.
    std::env::set_var("PATH", "/bin");
    std::env::set_var("HOME", "/root");
    std::env::set_var("TERM", "linux");

    set_hostname();
    // Programs inside terminal windows and SSH need pseudo terminals.
    mount_fs("devpts", "/dev/pts", "devpts");
    // What belongs to this boot only must not stay on a root disk.
    if mount_fs("tmpfs", "/run", "tmpfs") {
        let _ = fs::set_permissions("/run", fs::Permissions::from_mode(0o755));
    }

    shutdown::watch();
    let services = Services::new(Settings {
        config: "/etc/chitin/services.toml".into(),
        logs: "/var/log".into(),
        pause: Duration::from_secs(1),
        patience: Duration::from_secs(5),
        log_limit: 1 << 20,
    });
    let (config, errors) = services.read_config();
    for e in errors {
        eprintln!("[ WARN ] {e}");
    }
    for command in &config.oneshots {
        run_oneshot(command, &services);
    }
    services.start_all();
    let logs = services.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(10));
        logs.rotate_logs();
    });
    if let Err(e) = control::listen(Path::new("/run/chitin/init.sock"), services.clone()) {
        eprintln!("[ WARN ] No service control: {e}");
    }

    loop {
        println!("[ INFO ] Starting the shell...");

        match run_shell(&services) {
            Ok(status) => {
                shutdown::hold_if_stopping();
                println!("[ INFO ] Shell terminated ({status}). Restarting...");
            }
            Err(e) => {
                eprintln!("[ ERR ] Could not start /bin/shell: {e}");
                eprintln!("[ INFO ] Will be retried in 3 seconds...");
                thread::sleep(Duration::from_secs(3));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Tests that reap children would steal them from each other.
    pub static CHILDREN: Mutex<()> = Mutex::new(());

    /// The old SIGCHLD handler lost about 1 in 200 exit codes here.
    #[test]
    fn supervise_keeps_exit_codes_and_reaps_orphans() {
        let _only = CHILDREN.lock().unwrap_or_else(|e| e.into_inner());
        let services = Services::new(Settings {
            config: "/nonexistent".into(),
            logs: "/nonexistent".into(),
            pause: Duration::ZERO,
            patience: Duration::ZERO,
            log_limit: 0,
        });
        unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
        for i in 0..1000 {
            let code = i % 200;
            let script = format!("(exit 7) & (sleep 0 &) ; exit {code}");
            let child = Command::new("/bin/sh").args(["-c", &script]).spawn().unwrap();
            assert_eq!(supervise(child, &services).unwrap().code(), Some(code));
        }
    }
}
