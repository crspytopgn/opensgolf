//! The day by the player's own clock and time zone, as their computer shows it, for what the port shows only on some days
//! of the real year (fx_fireworks.rs). Only for show: the simulation never reads it.

/// Today's month (1 to 12) and day of the month, None when the system doesn't say. SG_TODAY=MMDD stands in for it (test
/// hook).
pub fn month_day() -> Option<(u32, u32)> {
    let hook = std::env::var("SG_TODAY").ok().and_then(|v| v.parse::<u32>().ok()).map(|v| (v / 100, v % 100));
    hook.or_else(system).filter(|&(m, d)| (1..=12).contains(&m) && (1..=31).contains(&d))
}

/// New Year's Eve and New Year's Day.
pub fn new_year((month, day): (u32, u32)) -> bool {
    matches!((month, day), (12, 31) | (1, 1))
}

#[cfg(unix)]
fn system() -> Option<(u32, u32)> {
    use std::ffi::{c_int, c_long};
    // C's `struct tm`: nine ints on every system, then a few fields more on most, which the spare room holds
    #[repr(C)]
    struct Tm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        rest: [c_int; 4],
        spare: [u64; 8],
    }
    extern "C" {
        fn localtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as c_long;
    let mut t = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, rest: [0; 4], spare: [0; 8] };
    // SAFETY: `now` and `t` live for the call, and `t` is at least as large as the system's own struct
    let ok = unsafe { !localtime_r(&now, &mut t).is_null() };
    ok.then_some((t.mon as u32 + 1, t.mday as u32))
}

#[cfg(windows)]
fn system() -> Option<(u32, u32)> {
    #[link(name = "kernel32")]
    extern "system" {
        /// Fills a SYSTEMTIME: year, month, day of the week, day, hour, minute, second, milliseconds.
        fn GetLocalTime(out: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SAFETY: SYSTEMTIME is eight 16-bit numbers, and `t` lives for the call
    unsafe { GetLocalTime(&mut t) };
    Some((u32::from(t[1]), u32::from(t[3])))
}

#[cfg(target_arch = "wasm32")]
fn system() -> Option<(u32, u32)> {
    #[link(wasm_import_module = "env")]
    extern "C" {
        /// Today in the browser's time zone, the month times 100 plus the day (web/opensgolf.js).
        fn sg_today() -> u32;
    }
    // SAFETY: no arguments
    let v = unsafe { sg_today() };
    Some((v / 100, v % 100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_says_what_day_it_is() {
        let (m, d) = system().unwrap();
        assert!((1..=12).contains(&m) && (1..=31).contains(&d), "{m} {d}");
    }

    #[test]
    fn new_year_is_two_days() {
        let days = (1..=12).flat_map(|m| (1..=31).map(move |d| (m, d))).filter(|&t| new_year(t)).collect::<Vec<_>>();
        assert_eq!(days, [(1, 1), (12, 31)]);
    }
}
