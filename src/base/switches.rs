//! What tests and tools ask of the program through its environment: every
//! `FFPR_…` there is, each read once. How they are used: `tools/README.md`.
use std::ffi::OsString;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::OnceLock;

pub struct Switches {
    // ---- where and what to play
    /// `HOME`: the folder of gamedata and saves, instead of the program's own.
    pub home: Option<PathBuf>,
    /// `TOUR`: a file of orders, played without a window.
    pub tour: Option<PathBuf>,
    /// `STORY`: the story robot plays so many frames.
    pub story: Option<u64>,
    /// `SEED`: other dice for the robot or a tour.
    pub seed: Option<u64>,
    /// `PATIENCE`: how many tries without anything new before the robot gives up.
    pub patience: Option<u32>,
    /// `SAVES_OK`: a tour may save, in a folder of its own.
    pub saves_ok: bool,
    // ---- what is told
    /// `TRACE`: scripts, blows, choices, and whatever isn't handled.
    pub trace: bool,
    /// `TRACE_SE`: each sound asked for.
    pub trace_se: bool,
    /// `OPS`: each command of a script.
    pub ops: bool,
    /// `COVER`: the lines the monsters' scripts read (`aicover.py`).
    pub cover: bool,
    /// `TEST_LOG`: where the self-test is.
    pub test_log: bool,
    /// `WATCH`: looks for what is never right; if it names a folder, pictures of it go there.
    pub watch: Option<PathBuf>,
    /// `DIGEST`: a checksum of all pictures; `each`: one for every picture.
    pub digest: Option<String>,
    /// `PACE`: how long the pictures take to work out.
    pub pace: bool,
    // ---- what is kept
    /// `SHOTS`, `TEST_SHOTS`: folders for the pictures of a tour, of the self-test.
    pub shots: Option<PathBuf>,
    pub test_shots: Option<PathBuf>,
    /// `FRAMES`: `FOLDER:10,20`, these pictures of a run with `DIGEST=each`.
    pub frames: Option<String>,
    /// `WAV`: a file for all that is heard.
    pub wav: Option<PathBuf>,
    /// `CHOOSER_SHOT`: a picture of the choosing screen, `CHOOSER_POS` along.
    pub chooser_shot: Option<PathBuf>,
    pub chooser_pos: Option<f32>,
    // ---- the screen
    /// `SIZE`: 0 to 2, how wide the picture is.
    pub size: Option<usize>,
    /// `SECOND`: 1 or 2, the 2nd display below or on the right.
    pub second: Option<u8>,
    /// `APART`: as if the device had another screen.
    pub apart: bool,
    /// `TOUCH`: touch buttons, with the mouse as finger.
    pub touch: bool,
    /// `TURN`: the phone turns every so many pictures.
    pub turn: u64,
    /// `GLASS`: `1080x2400:FILE.png`, a window of that size and a picture of it every second.
    pub glass: Option<String>,
    /// `COVERED`: what the camera and bars cover: left, top, right, bottom.
    pub covered: Option<(i32, i32, i32, i32)>,
    /// `LEAN`: 1 to 4, effects painted at a part of their size.
    pub lean: Option<usize>,
}

/// The switches as the program was started.
pub fn get() -> &'static Switches {
    static ALL: OnceLock<Switches> = OnceLock::new();
    ALL.get_or_init(|| Switches {
        home: path("HOME"),
        tour: path("TOUR"),
        story: number("STORY"),
        seed: number("SEED"),
        patience: number("PATIENCE"),
        saves_ok: is_set("SAVES_OK"),
        trace: is_set("TRACE"),
        trace_se: is_set("TRACE_SE"),
        ops: is_set("OPS"),
        cover: is_set("COVER"),
        test_log: is_set("TEST_LOG"),
        watch: path("WATCH"),
        digest: words("DIGEST"),
        pace: is_set("PACE"),
        shots: path("SHOTS"),
        test_shots: path("TEST_SHOTS"),
        frames: words("FRAMES"),
        wav: path("WAV"),
        chooser_shot: path("CHOOSER_SHOT"),
        chooser_pos: number("CHOOSER_POS"),
        size: number("SIZE"),
        second: number("SECOND"),
        apart: is_set("APART"),
        touch: is_set("TOUCH"),
        turn: number("TURN").unwrap_or(0),
        glass: words("GLASS"),
        covered: words("COVERED").and_then(|s| corners(&s)),
        lean: number("LEAN"),
    })
}
/// The player's own folder.
pub fn user_home() -> PathBuf {
    std::env::var_os("HOME").unwrap_or_default().into()
}

fn raw(name: &str) -> Option<OsString> {
    std::env::var_os(format!("FFPR_{name}"))
}
fn is_set(name: &str) -> bool {
    raw(name).is_some()
}
fn path(name: &str) -> Option<PathBuf> {
    raw(name).map(PathBuf::from)
}
fn words(name: &str) -> Option<String> {
    raw(name)?.into_string().ok()
}
fn corners(s: &str) -> Option<(i32, i32, i32, i32)> {
    let v: Vec<i32> = s.split(',').filter_map(|n| n.parse().ok()).collect();
    let [l, t, r, b] = v[..] else { return None };
    Some((l, t, r, b))
}
fn number<T: FromStr>(name: &str) -> Option<T> {
    words(name)?.parse().ok()
}

/// Prints a line for whoever asked: `note!(trace: "…")`, `note!(tour: "…")`.
#[macro_export]
macro_rules! note {
    (tour: $($what:tt)*) => {
        if $crate::base::switches::get().tour.is_some() {
            eprintln!($($what)*);
        }
    };
    ($switch:ident: $($what:tt)*) => {
        if $crate::base::switches::get().$switch {
            eprintln!($($what)*);
        }
    };
}
