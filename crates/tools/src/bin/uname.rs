use std::env;
use std::fs;
use std::io;

fn read_sys(path: &str) -> io::Result<String> {
    let s = fs::read_to_string(path)?;
    Ok(s.trim().to_string())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let all = args.iter().any(|a| a == "-a");
    let show_s = args.is_empty() || args.iter().any(|a| a == "-s");
    let show_r = args.iter().any(|a| a == "-r");

    #[cfg(not(target_os = "linux"))]
    {
        let _ = tools::err("uname", "supported on Linux only");
        std::process::exit(1);
    }

    #[cfg(target_os = "linux")]
    {
        let sysname = read_sys("/proc/sys/kernel/ostype").unwrap_or_else(|_| "Linux".into());
        let kernel_release = read_sys("/proc/sys/kernel/osrelease").unwrap_or_default();
        let machine = read_sys("/proc/sys/kernel/arch")
            .unwrap_or_else(|_| env::consts::ARCH.to_string());
        let nodename = read_sys("/proc/sys/kernel/hostname").unwrap_or_else(|_| "(none)".into());
        let version = fs::read_to_string("/proc/version")
            .map(|l| l.lines().next().unwrap_or("").to_string())
            .unwrap_or_default();

        if all {
            println!("{sysname} {nodename} {kernel_release} {version} {machine}");
        } else {
            if show_s {
                println!("{sysname}");
            }
            if show_r {
                println!("{kernel_release}");
            }
        }
    }
}