use std::ffi::CString;
use std::fs;
use std::io::Read;

const MOUNT_POINT: &str = "/mnt";

pub fn maybe_switch_root(mount_fs: fn(&str, &str, &str) -> bool) {
    if !on_initramfs() {
        return;
    }
    let Some(root_dev) = root_from_cmdline() else {
        return;
    };

    println!("[ INFO ] Switching root to {root_dev} ...");
    let _ = fs::create_dir_all(MOUNT_POINT);
    if !mount_fs(&root_dev, MOUNT_POINT, "ext4") {
        eprintln!("[ WARN ] No root disk; staying on the initramfs");
        return;
    }

    mount_fs("proc", &format!("{MOUNT_POINT}/proc"), "proc");
    mount_fs("sysfs", &format!("{MOUNT_POINT}/sys"), "sysfs");
    mount_fs("devtmpfs", &format!("{MOUNT_POINT}/dev"), "devtmpfs");

    let c_mnt = CString::new(MOUNT_POINT).expect("path");
    if unsafe { libc::chroot(c_mnt.as_ptr()) } != 0 {
        eprintln!(
            "[ WARN ] chroot failed: {}",
            std::io::Error::last_os_error()
        );
        return;
    }
    let c_slash = CString::new("/").unwrap();
    if unsafe { libc::chdir(c_slash.as_ptr()) } != 0 {
        eprintln!(
            "[ WARN ] chdir / failed: {}",
            std::io::Error::last_os_error()
        );
        return;
    }

    let c_init = CString::new("/bin/init").unwrap();
    let argv = [c_init.as_ptr(), std::ptr::null::<libc::c_char>()];
    unsafe {
        libc::execv(c_init.as_ptr(), argv.as_ptr());
    }
    eprintln!(
        "[ ERR ] exec /bin/init after switch_root: {}",
        std::io::Error::last_os_error()
    );
}

fn on_initramfs() -> bool {
    let Ok(text) = fs::read_to_string("/proc/mounts") else {
        return true;
    };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let _dev = parts.next();
        let mount = parts.next();
        let fstype = parts.next();
        if mount == Some("/") {
            return matches!(fstype, Some("rootfs") | Some("ramfs") | Some("tmpfs"));
        }
    }
    true
}

fn root_from_cmdline() -> Option<String> {
    let mut buf = String::new();
    fs::File::open("/proc/cmdline")
        .ok()?
        .read_to_string(&mut buf)
        .ok()?;
    for token in buf.split('\0').flat_map(|s| s.split_whitespace()) {
        if let Some(dev) = token.strip_prefix("root=") {
            return Some(dev.to_string());
        }
    }
    None
}