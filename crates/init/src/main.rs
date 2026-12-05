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