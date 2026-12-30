//! The screen settings: how wide the picture is, the window, the 2nd display.
use super::platform::{other_screen, phone};
use crate::device::layout;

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
    /// The touch buttons: small, medium or large; the phone shakes a little
    /// when one is pressed.
    pub touch: u8,
    pub shake: bool,
    /// Where A, B, X and Y lie: as on Nintendo's pads (A at the right), or
    /// as on Xbox's (A at the bottom); the same both ways of holding it.
    pub xbox: bool,
    /// On a device with two screens: the 2nd display is on the other one.
    pub apart: bool,
    /// The picture keeps clear of the phone's camera; if not it begins at the
    /// very edge, and the camera's hole lies over it.
    pub clear: bool,
}
impl Default for Display {
    fn default() -> Self {
        Display { size: if phone() { 2 } else { 0 }, window: WINDOWED, second: 0, page: 0, touch: 1, shake: false, xbox: false, apart: true, clear: true }
    }
}
/// What is kept: a phone held upright has settings of its own.
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub(super) struct Kept {
    #[serde(flatten)]
    pub(super) across: Display,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) upright: Option<Display>,
}
impl Display {
    /// 4:3 with the 2nd display on.
    pub(super) fn upright() -> Display {
        Display { size: 0, second: 1, ..Display::default() }
    }
    /// The settings kept in this file, and those for a phone held upright.
    pub fn load(file: &std::path::Path) -> (Display, Display) {
        let k: Kept = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        (k.across, k.upright.unwrap_or(Self::upright()))
    }
    pub fn second(&self) -> layout::Second {
        if other_screen() {
            return if self.apart { layout::Second::Apart } else { layout::Second::Off };
        }
        [layout::Second::Off, layout::Second::Below, layout::Second::Right][self.second.min(2) as usize]
    }
    /// The width and height of all there is to show, in the pictures' dots.
    pub(super) fn shape(&self) -> (i32, i32) {
        match self.second() {
            layout::Second::Off | layout::Second::Apart => (self.width(), 480),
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
