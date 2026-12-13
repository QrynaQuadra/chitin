mod services;
mod switch_root;

use std::ffi::CString;
use std::fs;
use std::process::Command;
use std::thread;
use std::time::Duration;

extern "C" fn on_sigchld(_: libc::c_int) {
    reap_zombies();
}

fn install_sigchld_handler() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_sigchld as *const () as usize;
        sa.sa_flags = libc::SA_RESTART | libc::SA_NOCLDSTOP;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGCHLD, &sa, std::ptr::null_mut());
    }
}

fn reap_zombies() {
    loop {
        let mut status: libc::c_int = 0;
        let pid = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
        if pid <= 0 {
            break;
        }
    }
}

fn mount_fs(source: &str, target: &str, fstype: &str) {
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
}

fn main() {
    println!("\n====================================");
    println!("              Chitin OS                 ");
    println!("====================================\n");

    install_sigchld_handler();

    mount_fs("proc", "/proc", "proc");
    mount_fs("sysfs", "/sys", "sysfs");
    mount_fs("devtmpfs", "/dev", "devtmpfs");

    switch_root::maybe_switch_root(mount_fs);

    services::run_boot_services();

    std::env::set_var("PATH", "/bin");
    std::env::set_var("HOME", "/root");
    std::env::set_var("TERM", "linux");

    loop {
        println!("[ INFO ] Starting the shell...");

        match Command::new("/bin/shell").status() {
            Ok(status) => {
                reap_zombies();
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