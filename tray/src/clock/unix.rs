use super::{Clock, Date, SystemClock, SECONDS_PER_DAY};

pub fn today() -> Date {
    let local = SystemClock.now() as i64 + utc_offset();
    Date::from_days(local.div_euclid(SECONDS_PER_DAY))
}

pub fn utc_offset() -> i64 {
    let now = SystemClock.now() as i64;
    let mut local = unsafe { std::mem::zeroed::<libc::tm>() };
    if unsafe { libc::localtime_r(&now, &mut local) }.is_null() {
        return 0;
    }
    local.tm_gmtoff
}
