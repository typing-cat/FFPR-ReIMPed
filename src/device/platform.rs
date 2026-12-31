//! Window, pad and speaker through the system's own SDL2, loaded while running so
//! the same program works on desktops and on handheld firmwares without extras.
mod events;
mod glass;

pub use super::display::*;
use crate::base::switches;
use crate::device::audio::Mixer;
use crate::device::layout::{self, Rect};
use crate::device::touch::{self, Touch};
use crate::draw::gfx::{self, Img};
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
        // (SDL's own names)
        #[allow(non_snake_case)]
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
    SetRenderTarget: fn(P, P) -> c_int;
    SetTextureBlendMode: fn(P, c_int) -> c_int;
    SetTextureAlphaMod: fn(P, u8) -> c_int;
    SetTextureColorMod: fn(P, u8, u8, u8) -> c_int;
    RenderReadPixels: fn(P, *const Rect, u32, P, c_int) -> c_int;
    PollEvent: fn(*mut u8) -> c_int;
    ShowCursor: fn(c_int) -> c_int;
    OpenAudioDevice: fn(*const c_char, c_int, *const Spec, *mut Spec, c_int) -> u32;
    PauseAudioDevice: fn(u32, c_int);
    NumJoysticks: fn() -> c_int;
    IsGameController: fn(c_int) -> c_int;
    GameControllerOpen: fn(c_int) -> P;
    JoystickOpen: fn(c_int) -> P;
    JoystickInstanceID: fn(P) -> i32;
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
    /// Phones: each display enlarged by a whole number, and that number.
    large: [(P, i32, i32); 2],
    /// The touch buttons' pictures, in the order of `Touch::buttons`.
    keys: Vec<P>,
}

/// The device has another screen (`OtherScreen.java`; tests: FFPR_APART=1).
pub static OTHER_SCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn other_screen() -> bool {
    OTHER_SCREEN.load(std::sync::atomic::Ordering::Relaxed)
}
/// Runs on a phone, or is to act like one (tests: FFPR_TOUCH=1, the mouse is
/// the finger).
pub fn phone() -> bool {
    PHONE || switches::get().touch
}

/// What SDL's own thread is handed: a place that stays where it is, pointing at the mixer.
type Mixing = Arc<Mutex<Mixer>>;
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
    _mix: Box<Mixing>,
    /// The connected devices whose layout SDL doesn't know: their buttons are
    /// taken by number.
    raw: Vec<i32>,
    repeat: [u8; 4],
    shown: u64,
    /// The last button came from a pad, so the screens show pad buttons.
    pub pad_used: bool,
    /// Which button does what, as the player set it.
    pub binds: crate::device::binds::Binds,
    /// A settings page waits for a button; the one pressed: a key or not,
    /// and its number.
    pub listens: bool,
    pub heard: Option<(bool, u32)>,
    /// Screen size and window kind.
    pub display: Display,
    /// The settings for the phone's other direction, and whether it is held
    /// upright now.
    pub other: Display,
    pub upright: bool,
    touch: Touch,
    /// What the fingers hold of the buttons.
    fingers: u32,
    /// Where the two displays are on the glass, and where on the 2nd one a
    /// finger or the mouse has just pressed (0-639, 0-479).
    places: layout::Places,
    glass_size: (i32, i32),
    /// Android: the device's other screen shows something.
    #[cfg(target_os = "android")]
    lit: bool,
    /// The last button was one on the glass.
    touched: bool,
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

/// The desktop's size, when SDL can tell.
fn desktop_size(api: &Api) -> Option<(i32, i32)> {
    let mut mode = [0i32; 8];
    // SAFETY: the buffer is larger than SDL_DisplayMode (24 bytes)
    let ok = unsafe { (api.GetDesktopDisplayMode)(0, mode.as_mut_ptr().cast()) } == 0 && mode[1] > 0 && mode[2] > 0;
    ok.then_some((mode[1], mode[2]))
}

/// What a camera or the system's bars cover at the left, top, right and
/// bottom of the screen (tests: FFPR_COVERED=0,110,0,0).
fn covered() -> (i32, i32, i32, i32) {
    #[cfg(target_os = "android")]
    let by_itself = crate::device::android::covered();
    #[cfg(not(target_os = "android"))]
    let by_itself = (0, 0, 0, 0);
    switches::get().covered.unwrap_or(by_itself)
}

fn glass() -> Option<((i32, i32), std::path::PathBuf)> {
    let v = switches::get().glass.as_ref()?;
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
        Platform {
            #[cfg(target_os = "android")]
            lit: false,
            api: None,
            scr: None,
            held: 0,
            hit: 0,
            stick: 0,
            quit: false,
            next: Instant::now(),
            unthrottled: true,
            _mix: Box::new(mixer.clone()),
            mixer,
            raw: vec![],
            repeat: [0; 4],
            binds: Default::default(),
            listens: false,
            heard: None,
            shown: 0,
            pad_used: phone() || cfg!(target_arch = "aarch64"),
            display: Display::default(),
            other: Display::upright(),
            upright: false,
            touch: Touch::default(),
            fingers: 0,
            glass_size: (1, 1),
            touched: phone(),
            places: Default::default(),
            tap: None,
            stale: true,
            arrow: 0,
            display_file: None,
            tapped: false,
            away: false,
            leaving: false,
            glass: glass(),
            wav: switches::get().wav.as_ref().and_then(|f| std::fs::File::create(f).ok()).map(|f| (f, 0)),
        }
    }

    /// The width pictures are drawn at.
    pub fn width(&self) -> i32 {
        self.display.width()
    }
    /// Changes the screen settings, now and for next time.
    pub fn set_display(&mut self, d: Display) {
        let was = self.display;
        self.display = d;
        self.other.xbox = d.xbox;
        if let Some(f) = &self.display_file {
            let (across, up) = if self.upright { (self.other, d) } else { (d, self.other) };
            if let Ok(t) = serde_json::to_vec_pretty(&Kept { across, upright: phone().then_some(up) }) {
                let _ = std::fs::write(f, t);
            }
        }
        if d.window != was.window {
            self.apply_window();
        }
        if d.shape() != was.shape() {
            if let (Some(api), Some(s)) = (&self.api, &self.scr) {
                Self::fit_window(api, s, d.shape());
            }
        }
    }
    /// Where the 2nd display goes.
    pub fn second(&self) -> layout::Second {
        self.display.second()
    }
    /// A device whose only screen is 640x480: no room beside or below the game.
    pub fn small_screen(&self) -> bool {
        !other_screen() && self.api.as_ref().is_some_and(|api| desktop_size(api).is_some_and(|(w, h)| w <= 640 && h <= 480))
    }
    /// A framed window takes the shape of what it shows, at one dot a pixel
    /// unless the desktop is too small for two displays.
    fn fit_window(api: &Api, s: &Screen, now: (i32, i32)) {
        if s.full || PHONE {
            return;
        }
        let mut nh = now.1;
        if Self::two(now) {
            nh = Self::room(api, now).map_or(nh, |r| nh.min(r));
        }
        // SAFETY: the window is alive
        unsafe {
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
        desktop_size(api).map(|(w, h)| (h * 9 / 10).min(w * 9 / 10 * shape.1 / shape.0))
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

    pub fn open(full: bool, quiet: bool, mut display: Display) -> Result<Platform, String> {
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
            if PHONE {
                // (fingers are followed one by one)
                hint("SDL_TOUCH_MOUSE_EVENTS", "0");
            }
            hint("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "0");
            if quiet {
                hint("SDL_WINDOW_NO_ACTIVATION_WHEN_SHOWN", "1");
                hint("SDL_WINDOW_ACTIVATE_WHEN_SHOWN", "0");
            }
            let err = || CStr::from_ptr((api.GetError)()).to_string_lossy().into_owned();
            if (api.Init)(0x20) != 0 {
                return Err(format!("can't open a screen: {}", err()));
            }
            if !other_screen() && desktop_size(&api).is_some_and(|(w, h)| w <= 640 && h <= 480) {
                display.second = 0;
                p.display = display;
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
            p.scr = Some(Screen { win, ren, tex, full, tex_w: w, under: std::ptr::null_mut(), large: [(std::ptr::null_mut(), 0, 0); 2], keys: vec![] });
            if !quiet {
                (api.InitSubSystem)(0x2000 | 0x200);
                for i in 0..(api.NumJoysticks)() {
                    p.open_pad(&api, i);
                }
                if (api.InitSubSystem)(0x10) == 0 {
                    let mut s = Spec {
                        freq: 44100,
                        format: 0x8010,
                        channels: 2,
                        silence: 0,
                        samples: 1024,
                        pad: 0,
                        size: 0,
                        cb: fill,
                        user: &*p._mix as *const _ as P,
                    };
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
                let j = (api.JoystickOpen)(i);
                let id = if j.is_null() { -1 } else { (api.JoystickInstanceID)(j) };
                if id >= 0 && !self.raw.contains(&id) {
                    self.raw.push(id);
                }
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

    /// What is held counts no more until it is pressed again.
    pub fn let_go(&mut self) {
        self.touch.let_go();
        (self.held, self.fingers) = (0, 0);
    }
    /// The phone is turned (tests, without a screen).
    pub fn turn(&mut self) {
        std::mem::swap(&mut self.display, &mut self.other);
        self.upright ^= true;
    }
    /// The player uses the touch buttons: the screens show their names.
    pub fn on_glass(&self) -> bool {
        phone() && self.pad_used && self.touched
    }
    /// What a pad's button does (by SDL's numbers).
    fn pad_button(&self, n: u8) -> u32 {
        match n {
            0..=3 => self.binds.letter(n as u32),
            6 => MENU | HALT,
            4 => MINI | HALT,
            9 => PGUP,
            10 => PGDN,
            8 => PAGE,
            11 => UP,
            12 => DOWN,
            13 => LEFT,
            14 => RIGHT,
            touch::PAUSE => PAUSE | HALT,
            _ => 0,
        }
    }
    /// A finger comes down (0), is lifted (1) or moves (2).
    fn finger(&mut self, what: u32, id: i64, at: (i32, i32)) {
        match what {
            // (the 2nd display is touched beside a pad too)
            0 if !self.touched && self.places.second.is_some_and(|r| r.has(at.0, at.1)) => return self.tap_below(at),
            0 if !self.touched => {
                // (the buttons come back; the next touch presses)
                (self.pad_used, self.touched, self.tapped) = (true, true, true);
                return;
            }
            0 => {
                (self.pad_used, self.touched) = (true, true);
                if !self.touch.down(id, at) {
                    self.tapped = true;
                    self.tap_below(at);
                    return;
                }
                #[cfg(target_os = "android")]
                if self.display.shake {
                    crate::device::android::shake();
                }
            }
            1 => self.touch.up(id),
            _ => self.touch.moves(id, at),
        }
        if self.listens && what == 0 {
            // A settings page waits for a button: it does nothing else.
            if let Some(k) = self.touch.key_of(id) {
                self.heard.get_or_insert((false, k as u32));
            }
            self.touch.up(id);
        }
        let (dirs, keys) = self.touch.held();
        let now = keys.iter().fold(dirs, |a, &k| a | self.pad_button(k));
        let was = std::mem::replace(&mut self.fingers, now);
        self.set(was & !now, false);
        self.set(now & !was, true);
    }
    /// A finger or the mouse on the 2nd display.
    fn tap_below(&mut self, (x, y): (i32, i32)) {
        if let Some(r) = self.places.second.filter(|r| r.has(x, y)) {
            self.tap = Some(((x - r.x) * 640 / r.w, (y - r.y) * 480 / r.h));
        }
    }
    /// Puts a picture `w` by 480 on the glass. A phone's screen is seldom a
    /// whole number of times as wide: it is enlarged sharply by the next whole
    /// number and that made a little smaller, smoothly, so all dots look alike.
    unsafe fn show(api: &Api, s: &mut Screen, which: usize, tex: P, w: i32, to: &Rect) {
        // SAFETY: renderer and texture are alive; `large` was made for this renderer
        unsafe {
            if !phone() || to.w % w == 0 {
                (api.RenderCopy)(s.ren, tex, std::ptr::null(), to);
                return;
            }
            let k = (to.w + w - 1) / w;
            let (have, hw, hk) = s.large[which];
            if have.is_null() || (hw, hk) != (w, k) {
                if !have.is_null() {
                    (api.DestroyTexture)(have);
                }
                let smooth = |on: &CStr| (api.SetHint)(c"SDL_RENDER_SCALE_QUALITY".as_ptr(), on.as_ptr());
                smooth(c"1");
                s.large[which] = ((api.CreateTexture)(s.ren, 0x16362004, 2, w * k, 480 * k), w, k);
                smooth(c"0");
            }
            let large = s.large[which].0;
            if large.is_null() || (api.SetRenderTarget)(s.ren, large) != 0 {
                (api.RenderCopy)(s.ren, tex, std::ptr::null(), to);
                return;
            }
            (api.RenderCopy)(s.ren, tex, std::ptr::null(), std::ptr::null());
            (api.SetRenderTarget)(s.ren, std::ptr::null_mut());
            (api.RenderCopy)(s.ren, large, std::ptr::null(), to);
        }
    }
    /// The touch buttons' pictures, for where they are now.
    unsafe fn draw_keys(api: &Api, s: &mut Screen, buttons: &[touch::Button]) {
        // SAFETY: the old textures aren't used again; each new one is as large as its picture
        unsafe {
            for t in s.keys.drain(..) {
                (api.DestroyTexture)(t);
            }
            for b in buttons {
                let t = (api.CreateTexture)(s.ren, 0x16362004, 0, b.at.w.max(1), b.at.h.max(1));
                if !t.is_null() {
                    (api.UpdateTexture)(t, std::ptr::null_mut(), touch::picture(b).as_ptr().cast(), b.at.w.max(1) * 4);
                    (api.SetTextureBlendMode)(t, 1);
                }
                s.keys.push(t);
            }
        }
    }

    /// Shows the picture, waits for the next 60th of a second and reads the buttons.
    /// `under` is the 2nd display's picture (640x480), if there is one, and
    /// whether it differs from the last; without one its place stays dark.
    pub fn present(&mut self, px: &[u32], under: Option<(&[u32], bool)>) {
        (self.hit, self.tapped, self.tap) = (0, false, None);
        self.stale |= under.is_none_or(|u| u.1);
        self.write_wav();
        self.shown += 1;
        let Some(api) = self.api.take() else {
            // Tests: FFPR_TURN=97 turns the phone every 97 pictures.
            let n = switches::get().turn;
            if n > 0 && self.shown.is_multiple_of(n) {
                self.turn();
            }
            return;
        };
        // Fast test runs only show every 30th picture, so the screen's refresh does not slow them.
        let show = !self.away && (!self.unthrottled || self.shown.is_multiple_of(30));
        if let Some(mut s) = if show { self.scr.take() } else { None } {
            self.show_glass(&api, &mut s, px, under);
            self.scr = Some(s);
        }
        self.wait_turn();
        if self.arrow > 0 {
            self.arrow -= 1;
            if self.arrow == 0 {
                // SAFETY: only hides the arrow
                unsafe { (api.ShowCursor)(0) };
            }
        }
        self.read_events(&api);
        self.api = Some(api);
    }
    /// Tests: everything heard also goes into a file (`FFPR_WAV`).
    fn write_wav(&mut self) {
        let Some((f, n)) = &mut self.wav else { return };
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
    /// Waits for the next 60th of a second.
    fn wait_turn(&mut self) {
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
