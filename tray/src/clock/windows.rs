use super::{Date, SECONDS_PER_DAY};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

pub fn today() -> Date {
    let local = local_time();
    Date::new(
        i32::from(local.wYear),
        u32::from(local.wMonth),
        u32::from(local.wDay),
    )
    .unwrap_or(Date::EPOCH)
}

pub fn utc_offset() -> i64 {
    let difference = seconds(&local_time()) - seconds(&utc_time());
    (difference + 30).div_euclid(60) * 60
}

fn local_time() -> SYSTEMTIME {
    let mut time = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    time
}

fn utc_time() -> SYSTEMTIME {
    let mut time = SYSTEMTIME::default();
    unsafe { GetSystemTime(&mut time) };
    time
}

fn seconds(time: &SYSTEMTIME) -> i64 {
    let days = Date::new(
        i32::from(time.wYear),
        u32::from(time.wMonth),
        u32::from(time.wDay),
    )
    .map_or(0, Date::days_from_epoch);
    days * SECONDS_PER_DAY
        + i64::from(time.wHour) * 3_600
        + i64::from(time.wMinute) * 60
        + i64::from(time.wSecond)
}
