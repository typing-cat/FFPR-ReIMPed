//! The way in on Android: SDL's activity loads this library and calls
//! `SDL_main` on a thread of its own (android/, docs/ANDROID.md).
use crate::gfx::{self, Img};
use crate::platform::Platform;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

extern "C" {
    fn dup2(a: c_int, b: c_int) -> c_int;
    fn dlopen(n: *const c_char, f: c_int) -> *mut c_void;
    fn dlsym(h: *mut c_void, n: *const c_char) -> *mut c_void;
}

/// What the activity is asked for (`MainActivity.java`).
const CHOOSE: u32 = 1;
const OPEN: u32 = 2;
const COPIED: u32 = 3;
pub const SAVES_OUT: u32 = 4;
pub const SAVES_IN: u32 = 5;
const SHAKE: u32 = 6;
/// What it answers.
const PICKED: i32 = 1;
const OPENED: i32 = 2;
const DONE: i32 = 3;
/// Said at any time: what the camera and the system's bars cover.
const KEEP_FREE: i32 = 4;

static COVERED: Mutex<(i32, i32, i32, i32)> = Mutex::new((0, 0, 0, 0));
/// At the left, top, right and bottom of the screen, in dots.
pub fn covered() -> (i32, i32, i32, i32) {
    *COVERED.lock().unwrap()
}

static HEARD: Mutex<Vec<[i32; 3]>> = Mutex::new(Vec::new());
static NEWS: Condvar = Condvar::new();
/// The files of the picked folder by game, with the activity's number for each.
static FILES: Mutex<Option<HashMap<PathBuf, HashMap<String, i32>>>> = Mutex::new(None);

fn ask(what: u32, about: i32) {
    // SAFETY: SDL2 is loaded (it started us); the signature is from SDL_system.h
    unsafe {
        let f = dlsym(dlopen(c"libSDL2.so".as_ptr(), 2), c"SDL_AndroidSendMessage".as_ptr());
        assert!(!f.is_null(), "SDL2 is too old");
        std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32, c_int) -> c_int>(f)(0x8000 + what, about);
    }
}
#[no_mangle]
extern "C" fn Java_io_github_typingcat_ffpr_MainActivity_tell(_env: *mut c_void, _class: *mut c_void, what: i32, a: i32, b: i32) {
    if what == KEEP_FREE {
        *COVERED.lock().unwrap() = (a >> 16, a & 0xffff, b >> 16, b & 0xffff);
        return;
    }
    HEARD.lock().unwrap().push([what, a, b]);
    NEWS.notify_all();
}
/// The little shake of a pressed key, if the phone's own settings allow it.
pub fn shake() {
    ask(SHAKE, 0);
}
/// Takes the answer of this kind, if it has come.
fn heard(what: i32) -> Option<[i32; 3]> {
    let mut all = HEARD.lock().unwrap();
    let k = all.iter().position(|h| h[0] == what)?;
    Some(all.remove(k))
}

/// The files' names in one of the picked games (`install.rs`).
pub fn names(dir: &Path) -> Option<Vec<String>> {
    FILES.lock().unwrap().as_ref()?.get(dir).map(|f| f.keys().cloned().collect())
}
pub fn open(file: &Path) -> Option<std::io::Result<File>> {
    use std::os::fd::FromRawFd;
    let gone = || std::io::Error::other("the chosen folder can't be read any more");
    let n = *FILES.lock().unwrap().as_ref()?.get(file.parent()?)?.get(file.file_name()?.to_str()?)?;
    ask(OPEN, n);
    let mut all = HEARD.lock().unwrap();
    loop {
        if let Some(k) = all.iter().position(|h| h[0] == OPENED && h[1] == n) {
            let fd = all.remove(k)[2];
            // SAFETY: the activity gave this file away, open
            return Some(if fd < 0 { Err(gone()) } else { Ok(unsafe { File::from_raw_fd(fd) }) });
        }
        let (a, late) = NEWS.wait_timeout(all, Duration::from_secs(60)).unwrap();
        if late.timed_out() {
            return Some(Err(gone()));
        }
        all = a;
    }
}

/// Shows an empty page behind the activity's own windows until it has answered;
/// false when the app is being closed.
fn wait(p: &mut Platform, what: i32) -> bool {
    let mut img = Img::zoned(p.width(), 480, 640);
    img.clear(0xff101830);
    img.text_c(320, 230, "FFPR-ReIMPed", gfx::GREY);
    while heard(what).is_none() {
        p.present(&img.px, None);
        if p.quit {
            return false;
        }
    }
    true
}

/// Lets the player choose where their games are: the games found there, as
/// folders for `install.rs`. Nothing when the app is being closed.
pub fn choose(p: &mut Platform, base: &Path) -> Option<Vec<(u8, PathBuf)>> {
    ask(CHOOSE, 0);
    if !wait(p, PICKED) {
        return None;
    }
    let mut all: HashMap<PathBuf, HashMap<String, i32>> = HashMap::new();
    let mut games = vec![];
    for l in std::fs::read_to_string(base.join("picked.txt")).unwrap_or_default().lines() {
        let mut l = l.splitn(3, '\t');
        let (Some(n), Some(k), Some(name)) = (l.next().and_then(|n| n.parse().ok()), l.next().and_then(|k| k.parse().ok()), l.next()) else { continue };
        let dir = PathBuf::from(format!("/picked/ff{n}"));
        if !all.contains_key(&dir) {
            games.push((n, dir.clone()));
        }
        all.entry(dir).or_default().insert(name.to_string(), k);
    }
    *FILES.lock().unwrap() = Some(all);
    games.sort();
    Some(games)
}
/// Everything is copied: what becomes of the original is asked.
pub fn copied(p: &mut Platform) {
    *FILES.lock().unwrap() = None;
    ask(COPIED, 0);
    wait(p, DONE);
}
/// Saves are written to a file of the player's, or taken from one.
pub fn saves(p: &mut Platform, which: u32) {
    ask(which, 0);
    wait(p, DONE);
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
