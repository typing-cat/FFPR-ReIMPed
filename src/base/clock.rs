//! The clock on the wall.

/// The C library's broken-down time: what every system has in common of it.
#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    rest: [i32; 8],
}
extern "C" {
    #[cfg_attr(windows, link_name = "_localtime64")]
    fn localtime(t: *const i64) -> *const Tm;
}
/// "02/27/2025 21:54" or "03/28/2022 0:20", by the clock on the wall.
pub fn local_time(at: i64) -> String {
    // SAFETY: `localtime` returns null or its own static record, which starts
    // with these six numbers everywhere; it is read at once, on one thread.
    unsafe {
        match localtime(&at).as_ref() {
            Some(t) => format!("{:02}/{:02}/{} {}:{:02}", t.mon + 1, t.mday, t.year + 1900, t.hour, t.min),
            None => String::new(),
        }
    }
}
