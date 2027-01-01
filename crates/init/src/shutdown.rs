//! `poweroff` (SIGUSR2) and `reboot` (SIGTERM): stop everything, save the disk, switch off.

use std::fs;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static STOPPING: AtomicBool = AtomicBool::new(false);

pub fn stopping() -> bool {
    STOPPING.load(Ordering::SeqCst)
}

/// Never returns once a shutdown has begun, so the main loop starts no new shell.
pub fn hold_if_stopping() {
    while stopping() {
        thread::park();
    }
}

/// Call before other threads exist: they must inherit the blocked signals.
pub fn watch() {
    let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGUSR2);
        libc::sigaddset(&mut set, libc::SIGTERM);
        // Blocked signals wait for sigwait; PID 1 would otherwise ignore them.
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
    }
    thread::spawn(move || {
        let mut signal = 0;
        while unsafe { libc::sigwait(&set, &mut signal) } != 0 {}
        shut_down(signal == libc::SIGTERM);
    });
}

fn shut_down(reboot: bool) {
    STOPPING.store(true, Ordering::SeqCst);
    // One write: the shell may print its prompt at the same moment.
    let what = if reboot { "Rebooting" } else { "Powering off" };
    print!("{}", format!("\n[ INFO ] {what}...\n"));
    unsafe {
        libc::kill(-1, libc::SIGTERM);
        // Stopped processes act on SIGTERM only when they run again.
        libc::kill(-1, libc::SIGCONT);
    }
    if !all_gone(Duration::from_secs(3)) {
        println!("[ WARN ] Killing processes that did not stop");
        unsafe { libc::kill(-1, libc::SIGKILL) };
        all_gone(Duration::from_secs(1));
    }
    unsafe { libc::sync() };
    let flags = libc::MS_REMOUNT | libc::MS_RDONLY;
    let none = std::ptr::null();
    if unsafe { libc::mount(none, c"/".as_ptr(), none, flags, none.cast()) } == 0 {
        println!("[ OK ] Root file system is read-only");
    } else {
        eprintln!("[ WARN ] Root stays writable: {}", io::Error::last_os_error());
    }
    let how = if reboot { libc::RB_AUTOBOOT } else { libc::RB_POWER_OFF };
    unsafe { libc::reboot(how) };
    eprintln!("[ ERR ] The kernel refused: {}", io::Error::last_os_error());
}

/// Wait until only init and kernel threads are left.
fn all_gone(limit: Duration) -> bool {
    let start = Instant::now();
    while user_processes() > 0 {
        if start.elapsed() > limit {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Kernel threads and zombies have no readable `exe` link.
fn user_processes() -> usize {
    let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
    entries
        .filter(|e| e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()).is_some_and(|pid| pid > 1))
        .filter(|e| fs::read_link(e.path().join("exe")).is_ok())
        .count()
}
