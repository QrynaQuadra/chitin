use std::env;
use std::ffi::CStr;
use std::io::{self, Write};

#[repr(C)]
struct Utsname {
    sysname: [libc::c_char; 65],
    nodename: [libc::c_char; 65],
    release: [libc::c_char; 65],
    version: [libc::c_char; 65],
    machine: [libc::c_char; 65],
    domainname: [libc::c_char; 65],
}

fn field(bytes: &[libc::c_char]) -> &str {
    unsafe {
        CStr::from_ptr(bytes.as_ptr())
            .to_str()
            .unwrap_or("")
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let all = args.iter().any(|a| a == "-a");
    let kernel = args.is_empty() || args.iter().any(|a| a == "-s");
    let release = args.iter().any(|a| a == "-r");

    #[cfg(not(unix))]
    {
        let _ = tools::err("uname", "not supported on this platform");
        std::process::exit(1);
    }

    #[cfg(unix)]
    {
        let mut uts = Utsname {
            sysname: [0; 65],
            nodename: [0; 65],
            release: [0; 65],
            version: [0; 65],
            machine: [0; 65],
            domainname: [0; 65],
        };
        if unsafe { libc::uname(&mut uts as *mut _ as *mut libc::utsname) } != 0 {
            let _ = tools::err("uname", "system call failed");
            std::process::exit(1);
        }
        let stdout = io::stdout();
        let mut out = stdout.lock();
        if all {
            let _ = writeln!(
                out,
                "{} {} {} {} {}",
                field(&uts.sysname),
                field(&uts.nodename),
                field(&uts.release),
                field(&uts.version),
                field(&uts.machine),
            );
        } else {
            if kernel {
                let _ = writeln!(out, "{}", field(&uts.sysname));
            }
            if release {
                let _ = writeln!(out, "{}", field(&uts.release));
            }
        }
    }
}