use std::env;
use std::time::Duration;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let time = match args.as_slice() {
        [text] => text.parse().ok().and_then(|s| Duration::try_from_secs_f64(s).ok()),
        _ => None,
    };
    match time {
        Some(time) => std::thread::sleep(time),
        None => tools::fail("sleep", "usage: sleep seconds (0.5 is fine)"),
    }
}
