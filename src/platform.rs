//! Window, pad and speaker through the system's own SDL2, loaded while running so
//! the same program works on desktops and on handheld firmwares without extras.
use crate::audio::Mixer;
use crate::layout::{self, Rect};
use crate::gfx::{self, Img};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const UP: u32 = 1;
pub const RIGHT: u32 = 2;
pub const DOWN: u32 = 4;
pub const LEFT: u32 = 8;
pub const OK: u32 = 16;
pub const BACK: u32 = 32;
pub const MENU: u32 = 64;
pub const AUTO: u32 = 128;
pub const MAP: u32 = 256;
pub const PGUP: u32 = 512;
pub const PGDN: u32 = 1024;
pub const DIRS: u32 = 15;
/// Small map on or off, the pause menu, and the two quick settings.
pub const MINI: u32 = 2048;
pub const PAUSE: u32 = 4096;
/// Puts a fight on hold.
pub const HALT: u32 = 32768;
pub const WALKRUN: u32 = 8192;
pub const FIGHTS: u32 = 16384;
/// The 2nd display's other page.
pub const PAGE: u32 = 65536;

#[cfg(not(windows))]
#[cfg_attr(not(target_os = "macos"), link(name = "dl"))]
extern "C" {
    fn dlopen(n: *const c_char, f: c_int) -> *mut c_void;
    fn dlsym(h: *mut c_void, n: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(n: *const c_char) -> *mut c_void;
    fn GetProcAddress(h: *mut c_void, n: *const c_char) -> *mut c_void;
}
/// SDL2's file names on this system.
#[cfg(not(windows))]
const SDL_NAMES: [&str; 3] = ["libSDL2-2.0.so.0", "libSDL2-2.0.so", "libSDL2.so"];
#[cfg(windows)]
const SDL_NAMES: [&str; 1] = ["SDL2.dll"];
#[cfg(not(windows))]
const NO_SDL: &str = "SDL2 isn't installed on this device (libSDL2-2.0.so.0)";
#[cfg(windows)]
const NO_SDL: &str = "SDL2.dll is missing: put it next to the program";
/// Opens a shared library by name (null if it isn't there).
unsafe fn open_lib(n: *const c_char) -> *mut c_void {
    #[cfg(not(windows))]
    return dlopen(n, 2);
    #[cfg(windows)]
    return LoadLibraryA(n);
}
/// One of its functions (null if it hasn't it).
unsafe fn lib_fn(h: *mut c_void, n: *const c_char) -> *mut c_void {
    #[cfg(not(windows))]
    {
        let p = dlsym(h, n);
        if p.is_null() {
            let _ = dlerror();
        }
        p
    }
    #[cfg(windows)]
    return GetProcAddress(h, n);
}

macro_rules! api { ($($n:ident: fn($($a:ty),*) $(-> $r:ty)?;)*) => {
    #[allow(non_snake_case)]
    struct Api { $($n: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
    impl Api {
        fn load() -> Result<Api, String> {
            let mut h = std::ptr::null_mut();
            for n in SDL_NAMES {
                let c = CString::new(n).unwrap();
                // SAFETY: loading the system's SDL2 by its usual name
                h = unsafe { open_lib(c.as_ptr()) };
                if !h.is_null() { break; }
            }
            if h.is_null() {
                return Err(NO_SDL.into());
            }
            $(
                // SAFETY: the name and signature come from the SDL2 headers
                let $n = unsafe {
                    let p = lib_fn(h, concat!("SDL_", stringify!($n), "\0").as_ptr().cast());
                    if p.is_null() { return Err(concat!("SDL2 is too old: no ", stringify!($n)).into()); }
                    std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($a),*) $(-> $r)?>(p)
                };
            )*
            Ok(Api { $($n,)* })
        }
    }
} }

type P = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy)]
struct Spec {
    freq: c_int,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    pad: u16,
    size: u32,
    cb: unsafe extern "C" fn(P, *mut u8, c_int),
    user: P,
}

api! {
    Init: fn(u32) -> c_int;
    InitSubSystem: fn(u32) -> c_int;
    GetError: fn() -> *const c_char;
    SetHint: fn(*const c_char, *const c_char) -> c_int;
    CreateWindow: fn(*const c_char, c_int, c_int, c_int, c_int, u32) -> P;
    SetWindowFullscreen: fn(P, u32) -> c_int;
    SetWindowBordered: fn(P, c_int);
    SetWindowSize: fn(P, c_int, c_int);
    GetWindowSize: fn(P, *mut c_int, *mut c_int);
    SetWindowPosition: fn(P, c_int, c_int);
    GetDesktopDisplayMode: fn(c_int, P) -> c_int;
    DestroyTexture: fn(P);
    CreateRenderer: fn(P, c_int, u32) -> P;
    GetRendererOutputSize: fn(P, *mut c_int, *mut c_int) -> c_int;
    CreateTexture: fn(P, u32, c_int, c_int, c_int) -> P;
    UpdateTexture: fn(P, P, *const c_void, c_int) -> c_int;
    RenderClear: fn(P) -> c_int;
    RenderCopy: fn(P, P, *const Rect, *const Rect) -> c_int;
    RenderPresent: fn(P);
    RenderReadPixels: fn(P, *const Rect, u32, P, c_int) -> c_int;
    PollEvent: fn(*mut u8) -> c_int;
    ShowCursor: fn(c_int) -> c_int;
    OpenAudioDevice: fn(*const c_char, c_int, *const Spec, *mut Spec, c_int) -> u32;
    PauseAudioDevice: fn(u32, c_int);
    NumJoysticks: fn() -> c_int;
    IsGameController: fn(c_int) -> c_int;
    GameControllerOpen: fn(c_int) -> P;
    JoystickOpen: fn(c_int) -> P;
    Quit: fn();
}

struct Screen {
    win: P,
    ren: P,
    tex: P,
    full: bool,
    /// The picture buffer's width.
    tex_w: i32,
    /// The 2nd display's picture buffer, once it is needed.
    under: P,
}

/// The screen widths offered, all 480 dots high: 4:3, 3:2 and 16:9.
pub const WIDTHS: [i32; 3] = [640, 720, 854];
/// Runs on a phone, tablet or Android handheld.
pub const PHONE: bool = cfg!(target_os = "android");
/// How the window is shown on a desktop.
pub const WINDOWED: u8 = 0;
pub const BORDERLESS: u8 = 1;
pub const FULLSCREEN: u8 = 2;

/// The screen settings, kept for every game in `saves/display.json`.
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize, Debug)]
#[serde(default)]
pub struct Display {
    /// 0..=2, an index into `WIDTHS`.
    pub size: u8,
    /// WINDOWED, BORDERLESS or FULLSCREEN.
    pub window: u8,
    /// The 2nd display: 0 off, 1 below, 2 to the right.
    pub second: u8,
    /// What it shows while walking (`second::MENU`, `MAP`).
    pub page: u8,
}
impl Default for Display {
    fn default() -> Self {
        Display { size: 0, window: WINDOWED, second: 0, page: 0 }
    }
}
impl Display {
    pub fn second(&self) -> layout::Second {
        [layout::Second::Off, layout::Second::Below, layout::Second::Right][self.second.min(2) as usize]
    }
    /// The width and height of all there is to show, in the pictures' dots.
    fn shape(&self) -> (i32, i32) {
        match self.second() {
            layout::Second::Off => (self.width(), 480),
            layout::Second::Below => (self.width().max(640), 960),
            layout::Second::Right => (1280, 480),
        }
    }
    /// (beside the 2nd display it is always 4:3)
    pub fn width(&self) -> i32 {
        if self.second() == layout::Second::Right {
            return WIDTHS[0];
        }
        WIDTHS[(self.size as usize).min(WIDTHS.len() - 1)]
    }
}

pub struct Platform {
    api: Option<Api>,
    scr: Option<Screen>,
    pub held: u32,
    pub hit: u32,
    stick: u32,
    pub quit: bool,
    next: Instant,
    /// run as fast as possible (tests)
    pub unthrottled: bool,
    pub mixer: Arc<Mutex<Mixer>>,
    _mix: Box<Arc<Mutex<Mixer>>>,
    pub joy_only: bool,
    repeat: [u8; 4],
    shown: u64,
    /// The last button came from a pad, so the screens show pad buttons.
    pub pad_used: bool,
    /// Which button does what, as the player set it.
    pub binds: crate::buttons::Binds,
    /// A settings page waits for a button; the one pressed: a key or not,
    /// and its number.
    pub listens: bool,
    pub heard: Option<(bool, u32)>,
    /// Screen size and window kind.
    pub display: Display,
    /// Where the two displays are on the glass, and where on the 2nd one a
    /// finger or the mouse has just pressed (0-639, 0-479).
    places: layout::Places,
    pub tap: Option<(i32, i32)>,
    /// The 2nd picture has to be handed over again.
    stale: bool,
    /// For so many pictures more the mouse's arrow shows.
    arrow: u32,
    /// Where the display settings are kept (none in test runs).
    pub display_file: Option<std::path::PathBuf>,
    /// Test runs only: the sound is written here (FFPR_WAV), a frame's worth
    /// each frame, to measure how loud it is.
    wav: Option<(std::fs::File, u32)>,
    tapped: bool,
    /// Android has put the app in the background: nothing is drawn, and the
    /// next look for buttons waits until it is back.
    away: bool,
    /// It has just gone there (the game saves then).
    pub leaving: bool,
    /// Test runs only (FFPR_GLASS=1080x2400:FILE.png): a window of that size,
    /// and what is on it, saved every second.
    glass: Option<((i32, i32), std::path::PathBuf)>,
}

/// What a camera or the system's bars cover at the left, top, right and
/// bottom of the screen (tests: FFPR_COVERED=0,110,0,0).
fn covered() -> (i32, i32, i32, i32) {
    #[cfg(target_os = "android")]
    return crate::android::covered();
    #[cfg(not(target_os = "android"))]
    {
        static ASKED: std::sync::OnceLock<(i32, i32, i32, i32)> = std::sync::OnceLock::new();
        *ASKED.get_or_init(|| {
            let v: Vec<i32> = std::env::var("FFPR_COVERED").unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
            if let [l, t, r, b] = v[..] { (l, t, r, b) } else { (0, 0, 0, 0) }
        })
    }
}

fn glass() -> Option<((i32, i32), std::path::PathBuf)> {
    let v = std::env::var("FFPR_GLASS").ok()?;
    let (size, file) = v.split_once(':')?;
    let (w, h) = size.split_once('x')?;
    Some(((w.parse().ok()?, h.parse().ok()?), file.into()))
}

unsafe extern "C" fn fill(user: P, out: *mut u8, len: c_int) {
    // SAFETY: SDL hands back the pointer given at opening, and `len` writable bytes
    let (m, o) = unsafe { (&*(user as *const Arc<Mutex<Mixer>>), std::slice::from_raw_parts_mut(out as *mut i16, len as usize / 2)) };
    if let Ok(mut m) = m.lock() {
        m.mix(o);
    } else {
        o.fill(0);
    }
}

impl Platform {
    pub fn headless() -> Platform {
        let mixer = Arc::new(Mutex::new(Mixer::new(44100)));
        Platform { api: None, scr: None, held: 0, hit: 0, stick: 0, quit: false, next: Instant::now(), unthrottled: true, _mix: Box::new(mixer.clone()), mixer, joy_only: false, repeat: [0; 4], binds: Default::default(), listens: false, heard: None, shown: 0, pad_used: cfg!(target_arch = "aarch64"), display: Display::default(), places: Default::default(), tap: None, stale: true, arrow: 0, display_file: None, tapped: false, away: false, leaving: false, glass: glass(), wav: std::env::var_os("FFPR_WAV").and_then(|f| std::fs::File::create(f).ok()).map(|f| (f, 0)) }
    }

    /// The width pictures are drawn at.
    pub fn width(&self) -> i32 {
        self.display.width()
    }
    /// Changes the screen settings, now and for next time.
    pub fn set_display(&mut self, d: Display) {
        let was = self.display;
        self.display = d;
        if let Some(f) = &self.display_file {
            if let Ok(t) = serde_json::to_vec_pretty(&d) {
                let _ = std::fs::write(f, t);
            }
        }
        if d.window != was.window {
            self.apply_window();
        }
        if d.shape() != was.shape() {
            if let (Some(api), Some(s)) = (&self.api, &self.scr) {
                Self::fit_window(api, s, was.shape(), d.shape());
            }
        }
    }
    /// Where the 2nd display goes.
    pub fn second(&self) -> layout::Second {
        self.display.second()
    }
    /// A framed window takes the shape of what it shows, and keeps the size of
    /// the dots if the desktop has room for that.
    fn fit_window(api: &Api, s: &Screen, was: (i32, i32), now: (i32, i32)) {
        if s.full || PHONE {
            return;
        }
        // SAFETY: the window is alive; the buffer is larger than SDL_DisplayMode (24 bytes)
        unsafe {
            let (mut ww, mut wh) = (0, 0);
            (api.GetWindowSize)(s.win, &mut ww, &mut wh);
            let mut nh = wh.max(240) * now.1 / was.1;
            if Self::two(now) {
                nh = Self::room(api, now).map_or(nh, |r| nh.min(r));
            }
            (api.SetWindowSize)(s.win, nh * now.0 / now.1, nh);
            (api.SetWindowPosition)(s.win, 0x2fff0000, 0x2fff0000);
        }
    }
    /// Shows the window as the settings say: framed, borderless or full screen.
    fn apply_window(&mut self) {
        let (Some(api), Some(s)) = (&self.api, &mut self.scr) else { return };
        s.full = self.display.window == FULLSCREEN;
        // SAFETY: the window is alive
        unsafe {
            (api.SetWindowFullscreen)(s.win, if s.full { 0x1001 } else { 0 });
            (api.SetWindowBordered)(s.win, (self.display.window == WINDOWED) as c_int);
        }
    }
    /// The shape of two displays.
    fn two(shape: (i32, i32)) -> bool {
        shape.1 > 480 || shape.0 > WIDTHS[2]
    }
    /// How high a window of this shape can be on the desktop, less a tenth
    /// for the desktop's own bars.
    fn room(api: &Api, shape: (i32, i32)) -> Option<i32> {
        let mut mode = [0i32; 8];
        // SAFETY: the buffer is larger than SDL_DisplayMode (24 bytes)
        let ok = unsafe { (api.GetDesktopDisplayMode)(0, mode.as_mut_ptr().cast()) } == 0 && mode[1] > 0 && mode[2] > 0;
        ok.then(|| (mode[2] * 9 / 10).min(mode[1] * 9 / 10 * shape.1 / shape.0))
    }
    /// Makes the picture buffer `w` wide.
    fn resize(api: &Api, s: &mut Screen, w: i32) {
        // SAFETY: renderer and window are alive; the old texture is not used again
        unsafe {
            let tex = (api.CreateTexture)(s.ren, 0x16362004, 1, w, 480);
            if tex.is_null() {
                return;
            }
            (api.DestroyTexture)(s.tex);
            s.tex = tex;
            s.tex_w = w;
        }
    }

    pub fn open(full: bool, quiet: bool, display: Display) -> Result<Platform, String> {
        let api = Api::load()?;
        let mut p = Platform::headless();
        p.display = display;
        let full = PHONE || full || display.window == FULLSCREEN;
        p.unthrottled = false;
        // SAFETY: plain SDL calls on the main thread, with checked results
        unsafe {
            let hint = |a: &str, b: &str| {
                let (a, b) = (CString::new(a).unwrap(), CString::new(b).unwrap());
                (api.SetHint)(a.as_ptr(), b.as_ptr());
            };
            hint("SDL_RENDER_SCALE_QUALITY", "0");
            // Android's Back is a key like others
            hint("SDL_ANDROID_TRAP_BACK_BUTTON", "1");
            // (or tilting the phone walks)
            hint("SDL_ACCELEROMETER_AS_JOYSTICK", "0");
            hint("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "0");
            if quiet {
                hint("SDL_WINDOW_NO_ACTIVATION_WHEN_SHOWN", "1");
                hint("SDL_WINDOW_ACTIVATE_WHEN_SHOWN", "0");
            }
            let err = || CStr::from_ptr((api.GetError)()).to_string_lossy().into_owned();
            if (api.Init)(0x20) != 0 {
                return Err(format!("can't open a screen: {}", err()));
            }
            let t = CString::new("FFPR-ReIMPed").unwrap();
            // Full screen, or a window that can be resized (and borderless).
            let flags = if full { 0x1001 } else { 0x20 | if display.window == BORDERLESS { 0x10 } else { 0 } };
            let (w, h) = (display.width(), 480);
            let mut size = display.shape();
            if let Some(r) = Self::room(&api, size).filter(|&r| Self::two(size) && r < size.1) {
                size = (size.0 * r / size.1, r);
            }
            let size = p.glass.as_ref().map_or(size, |g| g.0);
            let win = (api.CreateWindow)(t.as_ptr(), 0x2fff0000, 0x2fff0000, size.0, size.1, flags | 4);
            if win.is_null() {
                return Err(format!("can't open a window: {}", err()));
            }
            let mut ren = (api.CreateRenderer)(win, -1, 2 | 4);
            if ren.is_null() {
                ren = (api.CreateRenderer)(win, -1, 1);
            }
            if ren.is_null() {
                return Err(format!("can't draw to the window: {}", err()));
            }
            let tex = (api.CreateTexture)(ren, 0x16362004, 1, w, h);
            if tex.is_null() {
                return Err(format!("can't make the picture buffer: {}", err()));
            }
            (api.ShowCursor)(0);
            p.scr = Some(Screen { win, ren, tex, full, tex_w: w, under: std::ptr::null_mut() });
            if !quiet {
                (api.InitSubSystem)(0x2000 | 0x200);
                for i in 0..(api.NumJoysticks)() {
                    p.open_pad(&api, i);
                }
                if (api.InitSubSystem)(0x10) == 0 {
                    let mut s = Spec { freq: 44100, format: 0x8010, channels: 2, silence: 0, samples: 1024, pad: 0, size: 0, cb: fill, user: &*p._mix as *const _ as P };
                    let mut got = s;
                    s.pad = 0;
                    let d = (api.OpenAudioDevice)(std::ptr::null(), 0, &s, &mut got, 0);
                    if d != 0 {
                        (api.PauseAudioDevice)(d, 0);
                    }
                }
            }
        }
        p.api = Some(api);
        p.next = Instant::now();
        Ok(p)
    }

    unsafe fn open_pad(&mut self, api: &Api, i: c_int) {
        // SAFETY: index comes from SDL itself
        unsafe {
            if (api.IsGameController)(i) != 0 {
                (api.GameControllerOpen)(i);
            } else {
                self.joy_only = true;
                (api.JoystickOpen)(i);
            }
        }
    }

    fn set(&mut self, b: u32, on: bool) {
        if on {
            self.hit |= b & !self.held;
            self.held |= b;
        } else {
            self.held &= !b;
        }
    }

    /// Shows the picture, waits for the next 60th of a second and reads the buttons.
    /// `under` is the 2nd display's picture (640x480), if there is one, and
    /// whether it differs from the last; without one its place stays dark.
    pub fn present(&mut self, px: &[u32], under: Option<(&[u32], bool)>) {
        (self.hit, self.tapped, self.tap) = (0, false, None);
        self.stale |= under.is_none_or(|u| u.1);
        if let Some((f, n)) = &mut self.wav {
            use std::io::{Seek, SeekFrom, Write};
            let mut buf = [0i16; 735 * 2];
            self.mixer.lock().unwrap().mix(&mut buf);
            *n += buf.len() as u32 * 2;
            let mut head = Vec::with_capacity(44);
            for (tag, v) in [(b"RIFF", 36 + *n), (b"WAVE", 0)] {
                head.extend_from_slice(tag);
                if tag == b"RIFF" {
                    head.extend_from_slice(&v.to_le_bytes());
                }
            }
            head.extend_from_slice(b"fmt ");
            for v in [16u32, 0x0002_0001, 44100, 44100 * 4, 0x0010_0004] {
                head.extend_from_slice(&v.to_le_bytes());
            }
            head.extend_from_slice(b"data");
            head.extend_from_slice(&n.to_le_bytes());
            let body: Vec<u8> = buf.iter().flat_map(|v| v.to_le_bytes()).collect();
            let _ = f.seek(SeekFrom::Start(0)).and_then(|_| f.write_all(&head)).and_then(|_| f.seek(SeekFrom::End(0))).and_then(|_| f.write_all(&body));
        }
        let Some(api) = self.api.take() else { return };
        self.shown += 1;
        // Fast test runs only show every 30th picture, so the screen's refresh does not slow them.
        let show = !self.away && (!self.unthrottled || self.shown % 30 == 0);
        if let (Some(s), true) = (&mut self.scr, show) {
            let w = (px.len() / 480) as i32;
            if w != s.tex_w {
                Self::resize(&api, s, w);
            }
            // SAFETY: the texture is as wide as px, 480 rows of 32-bit pixels
            unsafe {
                debug_assert_eq!(px.len(), (s.tex_w * 480) as usize);
                (api.UpdateTexture)(s.tex, std::ptr::null_mut(), px.as_ptr().cast(), s.tex_w * 4);
                let mut screen = (0, 0);
                (api.GetRendererOutputSize)(s.ren, &mut screen.0, &mut screen.1);
                let second = self.display.second();
                let upright = PHONE && screen.1 > screen.0;
                let free = layout::clear_of(covered(), upright);
                let at = layout::places(&layout::Ask { screen, free, main_w: w, second, upright, ..Default::default() });
                self.places = at;
                (api.RenderClear)(s.ren);
                (api.RenderCopy)(s.ren, s.tex, std::ptr::null(), &at.main);
                if let (Some((px, _)), Some(to)) = (under.filter(|u| u.0.len() == 640 * 480), at.second) {
                    if s.under.is_null() {
                        s.under = (api.CreateTexture)(s.ren, 0x16362004, 1, 640, 480);
                        self.stale = true;
                    }
                    if !s.under.is_null() {
                        if std::mem::take(&mut self.stale) {
                            (api.UpdateTexture)(s.under, std::ptr::null_mut(), px.as_ptr().cast(), 640 * 4);
                        }
                        (api.RenderCopy)(s.ren, s.under, std::ptr::null(), &to);
                    }
                }
                if let Some((_, file)) = self.glass.as_ref().filter(|_| self.shown % 60 == 0) {
                    let mut px = vec![0u32; (screen.0 * screen.1) as usize];
                    (api.RenderReadPixels)(s.ren, std::ptr::null(), 0x16362004, px.as_mut_ptr().cast(), screen.0 * 4);
                    let px = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
                    let _ = crate::extract::write_png(file, &crate::unity::Image { w: screen.0 as usize, h: screen.1 as usize, px });
                }
                (api.RenderPresent)(s.ren);
            }
        }
        if !self.unthrottled {
            let step = Duration::from_nanos(16_666_667);
            self.next += step;
            let now = Instant::now();
            if self.next > now {
                std::thread::sleep(self.next - now);
            } else if now - self.next > step * 4 {
                self.next = now;
            }
        }
        if self.arrow > 0 {
            self.arrow -= 1;
            if self.arrow == 0 {
                // SAFETY: only hides the arrow
                unsafe { (api.ShowCursor)(0) };
            }
        }
        let mut e = [0u64; 16];
        // SAFETY: the event buffer is larger than SDL_Event (56 bytes)
        while unsafe { (api.PollEvent)(e.as_mut_ptr().cast()) } != 0 {
            let b = unsafe { std::slice::from_raw_parts(e.as_ptr() as *const u8, 128) };
            let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
            match u(0) {
                0x100 => self.quit = true,
                0x104 => {
                    (self.away, self.leaving) = (true, true);
                    (self.held, self.stick) = (0, 0);
                    break;
                }
                0x106 => self.away = false,
                // Android took the pictures away: they are made anew.
                0x2001 => {
                    if let Some(s) = &mut self.scr {
                        (s.tex_w, s.under) = (0, std::ptr::null_mut());
                    }
                }
                t @ (0x300 | 0x301) => {
                    let (sc, md) = (u(16), b[24] as u32 | (b[25] as u32) << 8);
                    let on = t == 0x300;
                    if on && b[13] == 0 && (sc == 68 || sc == 40 && md & 0x300 != 0) {
                        if let Some(s) = &mut self.scr {
                            s.full = !s.full;
                            // SAFETY: window is alive
                            unsafe { (api.SetWindowFullscreen)(s.win, if s.full { 0x1001 } else { 0 }) };
                        }
                        continue;
                    }
                    if on && b[13] == 0 && self.listens {
                        self.heard.get_or_insert((true, sc));
                        continue;
                    }
                    // (a key held down says so again and again)
                    if on && b[13] != 0 {
                        continue;
                    }
                    if let Some(k) = self.binds.key(sc) {
                        self.pad_used = false;
                        self.set(k, on);
                    }
                }
                // A double click on a borderless window fills the screen, and
                // another gives the window back.
                0x400 if !PHONE && self.display.second() != layout::Second::Off => {
                    if self.arrow == 0 {
                        // SAFETY: only shows the arrow
                        unsafe { (api.ShowCursor)(1) };
                    }
                    self.arrow = 180;
                }
                // (SDL makes a finger the mouse too)
                0x401 if b[16] == 1 && self.places.second.is_some_and(|r| r.has(u(20) as i32, u(24) as i32)) => {
                    let r = self.places.second.unwrap();
                    self.tap = Some(((u(20) as i32 - r.x) * 640 / r.w, (u(24) as i32 - r.y) * 480 / r.h));
                }
                0x401 if b[16] == 1 && b[18] == 2 && self.display.window == BORDERLESS => {
                    if let Some(s) = &mut self.scr {
                        s.full = !s.full;
                        // SAFETY: window is alive
                        unsafe { (api.SetWindowFullscreen)(s.win, if s.full { 0x1001 } else { 0 }) };
                    }
                }
                t @ (0x651 | 0x652) => {
                    if t == 0x651 && self.listens {
                        self.heard.get_or_insert((false, b[12] as u32));
                        continue;
                    }
                    let k = match b[12] {
                        n @ 0..=3 => self.binds.letter(n as u32),
                        6 => MENU | HALT,
                        4 => MINI | HALT,
                        9 => PGUP,
                        10 => PGDN,
                        8 => PAGE,
                        11 => UP,
                        12 => DOWN,
                        13 => LEFT,
                        14 => RIGHT,
                        _ => 0,
                    };
                    self.pad_used = true;
                    self.set(k, t == 0x651);
                }
                t @ (0x603 | 0x604) if self.joy_only => {
                    if t == 0x603 && self.listens {
                        self.heard.get_or_insert((false, b[12] as u32));
                        continue;
                    }
                    let n = b[12] as u32;
                    let k = if n < 4 { self.binds.letter(n) } else { [PGUP, PGDN, MINI | HALT, MENU | HALT].get(n as usize - 4).copied().unwrap_or(0) };
                    self.pad_used = true;
                    self.set(k, t == 0x603);
                }
                0x602 if self.joy_only => {
                    for d in [UP, RIGHT, DOWN, LEFT] {
                        self.set(d, b[13] as u32 & d != 0);
                    }
                }
                t @ (0x650 | 0x600) if t == 0x650 || self.joy_only => {
                    let (ax, v) = (b[12], i16::from_le_bytes([b[16], b[17]]));
                    if t == 0x650 && ax >= 4 {
                        // The triggers: left turns pages, right pauses.
                        self.set(if ax == 4 { PGUP } else { PAUSE | PGDN }, v > 14000);
                    }
                    if ax < 2 {
                        let (n, p) = if ax == 0 { (LEFT, RIGHT) } else { (UP, DOWN) };
                        for (d, on) in [(n, v < -14000), (p, v > 14000)] {
                            if on || self.stick & d != 0 {
                                self.set(d, on);
                                self.stick = if on { self.stick | d } else { self.stick & !d };
                            }
                        }
                    }
                }
                t @ (0x653 | 0x605) => {
                    let i = u(8) as c_int;
                    // SAFETY: index from SDL's own event
                    if unsafe { (api.IsGameController)(i) } != 0 || t == 0x605 {
                        unsafe { self.open_pad(&api, i) };
                    }
                }
                // (without touch buttons a tap only answers messages)
                0x700 => self.tapped = true,
                // A pad is gone: nobody lets go of what it held.
                0x654 | 0x606 => (self.held, self.stick) = (0, 0),
                _ => {}
            }
        }
        self.api = Some(api);
    }

    /// Says on the screen what went wrong, and waits until a button is
    /// pressed (without a player it only goes to the terminal).
    pub fn tell(&mut self, what: &str) {
        eprintln!("{what}");
        if self.api.is_none() || self.unthrottled {
            return;
        }
        let mut img = Img::zoned(self.width(), 480, 640);
        img.clear(0xff101830);
        let lines = gfx::wrap(what, 560);
        for (k, l) in lines.iter().enumerate() {
            img.text_c(320, 200 - lines.len() as i32 * 12 + k as i32 * 24, l, gfx::WHITE);
        }
        img.text_c(320, 400, "Press any button", gfx::GREY);
        loop {
            self.present(&img.px, None);
            if self.quit || self.hit != 0 || self.tapped {
                return;
            }
        }
    }
    /// Says what went wrong and ends the program.
    pub fn give_up(&mut self, what: &str) -> ! {
        self.tell(what);
        std::process::exit(1)
    }

    /// Presses plus auto-repeat for held directions, for moving through lists.
    pub fn menu_hits(&mut self) -> u32 {
        let mut h = self.hit;
        for i in 0..4 {
            let d = 1 << i;
            if self.held & d != 0 {
                self.repeat[i] = self.repeat[i].saturating_add(1);
                if self.repeat[i] >= 22 {
                    self.repeat[i] = 17;
                    h |= d;
                }
            } else {
                self.repeat[i] = 0;
            }
        }
        h
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        if let Some(a) = &self.api {
            // SAFETY: last use of SDL; stops the sound thread before the mixer goes away
            unsafe { (a.Quit)() };
        }
    }
}
