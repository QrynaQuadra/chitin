use std::ffi::CString;
use std::fs;
use std::process::Command;
use std::thread;
use std::time::Duration;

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

    mount_fs("proc", "/proc", "proc");
    mount_fs("sysfs", "/sys", "sysfs");
    mount_fs("devtmpfs", "/dev", "devtmpfs");

    std::env::set_var("PATH", "/bin:/usr/bin:/sbin:/usr/sbin");
    std::env::set_var("HOME", "/root");
    std::env::set_var("TERM", "linux");

    loop {
        println!("[ INFO ] Starting the shell...");

        match Command::new("/bin/sh").status() {
            Ok(status) => {
                println!("[INFO] Shell terminated ({}). Restarting...", status);
            }
            Err(e) => {
                eprintln!("[ERR] Could not start /bin/sh: {}", e);
                eprintln!("[INFO] Will be retried in 3 seconds...");
                thread::sleep(Duration::from_secs(3));
            }
        }
    }
}
