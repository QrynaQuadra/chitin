mod services;
mod shutdown;
mod switch_root;

use std::ffi::CString;
use std::fs;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};
use std::thread;
use std::time::Duration;

/// Wait for `child` while reaping every orphan PID 1 inherits. There is no SIGCHLD
/// handler: it raced with the wait and could take the child's status first.
fn supervise(child: Child) -> std::io::Result<ExitStatus> {
    loop {
        let mut status: libc::c_int = 0;
        let pid = unsafe { libc::waitpid(-1, &mut status, 0) };
        if pid == child.id() as libc::pid_t {
            return Ok(ExitStatus::from_raw(status));
        }
        if pid < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() != std::io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}

/// Start and supervise a program. init blocks its shutdown signals, and a child would
/// inherit that and never see SIGTERM.
fn run(cmd: &mut Command) -> std::io::Result<ExitStatus> {
    unsafe {
        cmd.pre_exec(|| {
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            Ok(())
        });
    }
    cmd.spawn().and_then(supervise)
}

/// The shell leads its own session with the console as controlling terminal; Ctrl-C needs that.
fn run_shell() -> std::io::Result<ExitStatus> {
    let mut cmd = Command::new("/bin/shell");
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            // 1: take the console even if a dead session still holds it.
            libc::ioctl(0, libc::TIOCSCTTY as _, 1);
            Ok(())
        });
    }
    run(&mut cmd)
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

fn main() {
    println!("\n====================================");
    println!("              Chitin OS                 ");
    println!("====================================\n");

    mount_fs("proc", "/proc", "proc");
    mount_fs("sysfs", "/sys", "sysfs");
    mount_fs("devtmpfs", "/dev", "devtmpfs");

    switch_root::maybe_switch_root(mount_fs);

    shutdown::watch();
    services::run_boot_services();

    std::env::set_var("PATH", "/bin");
    std::env::set_var("HOME", "/root");
    std::env::set_var("TERM", "linux");

    loop {
        println!("[ INFO ] Starting the shell...");

        match run_shell() {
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

    /// The old SIGCHLD handler lost about 1 in 200 exit codes here.
    #[test]
    fn supervise_keeps_exit_codes_and_reaps_orphans() {
        unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
        for i in 0..1000 {
            let code = i % 200;
            let script = format!("(exit 7) & (sleep 0 &) ; exit {code}");
            let child = Command::new("/bin/sh").args(["-c", &script]).spawn().unwrap();
            assert_eq!(supervise(child).unwrap().code(), Some(code));
        }
    }
}
