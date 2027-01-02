use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

/// Days since 1970-01-01 of a Gregorian date, and back (Howard Hinnant's algorithm).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn date(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

fn format(seconds: i64) -> String {
    let (year, month, day) = date(seconds.div_euclid(86_400));
    let time = seconds.rem_euclid(86_400);
    let (h, m, s) = (time / 3600, time / 60 % 60, time % 60);
    format!("{year:04}-{month:02}-{day:02} {h:02}:{m:02}:{s:02}")
}

/// Accepts exactly what `format` prints.
fn parse(text: &str) -> Option<i64> {
    let numbers: Vec<i64> = text.split(['-', ' ', ':']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [year, month, day, h, m, s] = numbers[..] else {
        return None;
    };
    let seconds = days(year, month, day) * 86_400 + h * 3600 + m * 60 + s;
    (format(seconds) == text).then_some(seconds)
}

#[cfg(unix)]
fn set_clock(seconds: i64) -> std::io::Result<()> {
    use rustix::time::{clock_settime, ClockId, Timespec};
    Ok(clock_settime(ClockId::Realtime, Timespec { tv_sec: seconds, tv_nsec: 0 })?)
}

#[cfg(not(unix))]
fn set_clock(_: i64) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    match args[..] {
        [] => println!("{} UTC", format(now)),
        // Seconds since 1970, for scripts that measure time.
        ["+%s"] => println!("{now}"),
        ["-s", text] => match parse(text) {
            Some(seconds) => {
                if let Err(e) = set_clock(seconds) {
                    tools::fail("date", format!("set the clock: {e}"));
                }
            }
            None => tools::fail("date", "expected \"YYYY-MM-DD HH:MM:SS\" (UTC)"),
        },
        _ => tools::fail("date", "usage: date [+%s | -s \"YYYY-MM-DD HH:MM:SS\"]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        for (seconds, text) in [
            (0, "1970-01-01 00:00:00"),
            (951_782_400, "2000-02-29 00:00:00"),
            (1_798_934_399, "2027-01-02 23:59:59"),
            (-1, "1969-12-31 23:59:59"),
            (4_107_542_400, "2100-03-01 00:00:00"),
        ] {
            assert_eq!(format(seconds), text);
            assert_eq!(parse(text), Some(seconds));
        }
        for bad in ["2027-02-29 00:00:00", "2027-01-02", "2027-1-2 00:00:00", "x", "2027-01-02 24:00:00"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
