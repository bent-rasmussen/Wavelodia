//! The calendar, and what the clocks here show.
use std::time::{SystemTime, UNIX_EPOCH};

pub const DAY: i64 = 86_400;

/// Year, month and day of a day since 1970.
pub fn date(day: i64) -> (i64, u32, u32) {
    // Years begin in March here, so that the odd day comes last. An era is 400 years.
    let z = day + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (year + era * 400 + i64::from(month <= 2), month as u32, (of_year - (153 * m + 2) / 5 + 1) as u32)
}

/// The other way.
pub fn of(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let (era, of_era) = (y.div_euclid(400), y.rem_euclid(400));
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// What clocks here showed then, also as seconds since 1970. In summer that was an hour more.
#[cfg(windows)]
pub fn local(utc: i64) -> i64 {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Time {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milli: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, utc: *const Time, local: *mut Time) -> i32;
    }
    let ((y, m, d), s) = (date(utc.div_euclid(DAY)), utc.rem_euclid(DAY));
    let there = Time { year: y.clamp(1601, 9999) as u16, month: m as u16, day: d as u16, hour: (s / 3600) as u16, minute: (s / 60 % 60) as u16, second: (s % 60) as u16, ..Time::default() };
    let mut here = Time::default();
    // SAFETY: both are as long as Windows expects, and no zone means the one that is set.
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &there, &mut here) } == 0 {
        return utc;
    }
    of(here.year.into(), here.month.into(), here.day.into()) * DAY + i64::from(here.hour) * 3600 + i64::from(here.minute) * 60 + i64::from(here.second)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn local(utc: i64) -> i64 {
    use std::ffi::{c_char, c_int, c_long};
    #[repr(C)]
    struct Time {
        parts: [c_int; 9],
        east: c_long,
        zone: *const c_char,
    }
    unsafe extern "C" {
        fn localtime_r(time: *const c_long, out: *mut Time) -> *mut Time;
    }
    let mut here = Time { parts: [0; 9], east: 0, zone: std::ptr::null() };
    // SAFETY: this is `struct tm` as the C libraries of both have it, and it is only written to here.
    let known = c_long::try_from(utc).is_ok_and(|t| !unsafe { localtime_r(&t, &mut here) }.is_null());
    if known { utc + i64::from(here.east) } else { utc }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn local(utc: i64) -> i64 {
    utc
}

pub fn today() -> i64 {
    local(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)).div_euclid(DAY)
}

/// Date and time here, and how far that is from the time in Greenwich: `2026-12-28T02:15:07+01:00`.
pub(crate) fn now() -> String {
    written(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64), local)
}

fn written(utc: i64, local: impl Fn(i64) -> i64) -> String {
    let here = local(utc);
    let ((y, m, d), s, off) = (date(here.div_euclid(DAY)), here.rem_euclid(DAY), (here - utc) / 60);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}{}{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, if off < 0 { '-' } else { '+' }, off.abs() / 60, off.abs() % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_with_its_distance_from_greenwich() {
        let utc = of(2026, 12, 28) * DAY + 23 * 3600 + 15 * 60 + 7;
        assert_eq!([0, 3600, -12_600].map(|off| written(utc, |t| t + off)), ["2026-12-28T23:15:07+00:00", "2026-12-29T00:15:07+01:00", "2026-12-28T19:45:07-03:30"]);
        assert_eq!(now().len(), 25);
    }
}
