//! The way in on Android: SDL's activity loads this library and calls
//! `SDL_main` on a thread of its own (android/, docs/ANDROID.md).
use std::ffi::{c_char, c_int, CStr};

extern "C" {
    fn dup2(a: c_int, b: c_int) -> c_int;
}

/// What would go to the terminal goes to `log.txt` in the app's folder.
fn log_to_file() {
    use std::os::fd::IntoRawFd;
    let Some(home) = std::env::var_os("FFPR_HOME") else { return };
    if let Ok(f) = std::fs::File::create(std::path::Path::new(&home).join("log.txt")) {
        let fd = f.into_raw_fd();
        // SAFETY: an open file takes the place of the two output streams
        unsafe {
            dup2(fd, 1);
            dup2(fd, 2);
        }
    }
}

/// # Safety
/// Called once by SDL, with `argc` strings.
#[no_mangle]
pub unsafe extern "C" fn SDL_main(argc: c_int, argv: *const *const c_char) -> c_int {
    log_to_file();
    // SAFETY: SDL's promise
    let args = (0..argc as usize).map(|i| unsafe { CStr::from_ptr(*argv.add(i)) }.to_string_lossy().into_owned()).collect();
    crate::run_with(args);
    0
}
