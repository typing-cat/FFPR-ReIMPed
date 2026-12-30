//! The way in on Android: SDL's activity loads this library and calls
//! `SDL_main` on a thread of its own (android/, docs/ANDROID.md).
use crate::base::{install, switches};
use crate::device::platform::Platform;
use crate::draw::gfx::{self, Img};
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
const SHARE: u32 = 7;
/// What it answers.
const PICKED: i32 = 1;
const OPENED: i32 = 2;
const DONE: i32 = 3;
/// Said at any time: what the camera and the system's bars cover.
const KEEP_FREE: i32 = 4;
/// There is another screen, or none any more; a touch on it (640x480).
const OTHER: i32 = 5;
const TAP: i32 = 6;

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
    if what == OTHER {
        crate::device::platform::OTHER_SCREEN.store(a != 0, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    if what == TAP {
        *TAPPED.lock().unwrap() = Some((a, b));
        return;
    }
    HEARD.lock().unwrap().push([what, a, b]);
    NEWS.notify_all();
}
/// Hands the speed test's result to another app of the player's choice.
pub fn share() {
    ask(SHARE, 0);
}
/// The little shake of a pressed key, if the phone's own settings allow it.
pub fn shake() {
    ask(SHAKE, 0);
}
#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(w: *mut c_void);
    fn ANativeWindow_setBuffersGeometry(w: *mut c_void, wide: i32, high: i32, format: i32) -> i32;
    fn ANativeWindow_lock(w: *mut c_void, out: *mut Buffer, dirty: *mut c_void) -> i32;
    fn ANativeWindow_unlockAndPost(w: *mut c_void) -> i32;
}
/// `ANativeWindow_Buffer` (android/native_window.h).
#[repr(C)]
struct Buffer {
    w: i32,
    h: i32,
    stride: i32,
    format: i32,
    bits: *mut u32,
    more: [u32; 6],
}
/// The other screen's surface (`OtherScreen.java`), and whether it still
/// waits for its first picture.
struct Below(*mut c_void, bool);
// SAFETY: a native window may be used by any thread; the lock lets one at a time
unsafe impl Send for Below {}
static BELOW: Mutex<Below> = Mutex::new(Below(std::ptr::null_mut(), false));
static TAPPED: Mutex<Option<(i32, i32)>> = Mutex::new(None);
/// Where the other screen has just been touched.
pub fn tapped() -> Option<(i32, i32)> {
    TAPPED.lock().unwrap().take()
}
#[no_mangle]
extern "C" fn Java_io_github_typingcat_ffpr_OtherScreen_surface(env: *mut c_void, _class: *mut c_void, surface: *mut c_void) {
    let mut b = BELOW.lock().unwrap();
    // SAFETY: Java hands over a live surface or null; the old window is let go once
    unsafe {
        if !b.0.is_null() {
            ANativeWindow_release(b.0);
        }
        let w = if surface.is_null() { std::ptr::null_mut() } else { ANativeWindow_fromSurface(env, surface) };
        if !w.is_null() {
            // (each dot four times: enlarged further it stays sharp; 2: RGBX)
            ANativeWindow_setBuffersGeometry(w, 1280, 960, 2);
        }
        *b = Below(w, !w.is_null());
    }
}
/// Shows the 2nd display's picture (640x480) on the other screen.
pub fn show_below(px: &[u32], changed: bool) {
    let mut b = BELOW.lock().unwrap();
    if b.0.is_null() || !(changed || b.1) || px.len() != 640 * 480 {
        return;
    }
    let mut to = Buffer { w: 0, h: 0, stride: 0, format: 0, bits: std::ptr::null_mut(), more: [0; 6] };
    // SAFETY: the window is alive while the lock is held; only rows within what it lent are written
    unsafe {
        if ANativeWindow_lock(b.0, &mut to, std::ptr::null_mut()) != 0 {
            b.1 = true;
            return;
        }
        if !to.bits.is_null() && to.w >= 1280 && to.h >= 960 && to.stride >= 1280 {
            for (y, row) in px.chunks_exact(640).enumerate() {
                let two = std::slice::from_raw_parts_mut(to.bits.add(y * 2 * to.stride as usize), to.stride as usize + 1280);
                let (a, b) = two.split_at_mut(to.stride as usize);
                for (q, &c) in a.chunks_exact_mut(2).zip(row) {
                    q.fill(0xff00_0000 | (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff);
                }
                b.copy_from_slice(&a[..1280]);
            }
        }
        ANativeWindow_unlockAndPost(b.0);
    }
    b.1 = false;
}
/// Takes the answer of this kind, if it has come.
fn heard(what: i32) -> Option<[i32; 3]> {
    let mut all = HEARD.lock().unwrap();
    let k = all.iter().position(|h| h[0] == what)?;
    Some(all.remove(k))
}

/// The files' names in one of the picked games (`base/install.rs`).
fn names(dir: &Path) -> Option<Vec<String>> {
    FILES.lock().unwrap().as_ref()?.get(dir).map(|f| f.keys().cloned().collect())
}
fn open(file: &Path) -> Option<std::io::Result<File>> {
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
/// folders for `base/install.rs`. Nothing when the app is being closed; no games
/// when `old` ones are there and the player goes on with those.
pub fn choose(p: &mut Platform, base: &Path, old: bool) -> Option<Vec<(u8, PathBuf)>> {
    ask(CHOOSE, i32::from(old));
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
    let Some(home) = &switches::get().home else { return };
    if let Ok(f) = std::fs::File::create(home.join("log.txt")) {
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
    let _ = install::KEEPER.set(install::Keeper { names, open });
    // SAFETY: SDL's promise
    let args = (0..argc as usize).map(|i| unsafe { CStr::from_ptr(*argv.add(i)) }.to_string_lossy().into_owned()).collect();
    crate::run_with(args);
    0
}
