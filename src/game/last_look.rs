//! What the settings change about the finished picture (`PostProcessLite`,
//! case `picture-look`): brightness, and the "Classic" display with its
//! smoothed field, its colours drawn apart and every other line darker.

use crate::draw::gfx::Img;
use crate::draw::water::strips;
use crate::game::Game;

/// How far red and blue give way to the dot beside (`_ColorDiffuse`).
const APART: f32 = 0.7;
/// What is left of a dark line's light (`_InterlaceDarkness`); a line is a
/// 240th of the picture's height.
const DARK_LINE: f32 = 0.85;

/// `SetBrightness`: 50 leaves everything as it is.
fn factor(level: i32) -> f32 {
    let k = level.clamp(0, 100) as f32 / 50.0;
    if k > 1.0 {
        1.0 + (k - 1.0) * 1.5
    } else {
        0.25 + k * 0.75
    }
}

impl Game {
    /// The picture the player sees.
    pub fn picture(&self) -> &[u32] {
        if self.out.is_empty() {
            &self.hi.px
        } else {
            &self.out
        }
    }
    pub fn last_look(&mut self) {
        let mut out = std::mem::take(&mut self.out);
        if !self.look_of(&self.hi, &mut out) {
            out.clear();
        }
        self.out = out;
    }
    /// The same for any picture; false if it is shown as it is.
    pub fn look_of(&self, img: &Img, out: &mut Vec<u32>) -> bool {
        let (light, classic) = (factor(self.settings.brightness), self.settings.classic);
        if light == 1.0 && !classic {
            return false;
        }
        let table = |k: f32| -> [u8; 256] { std::array::from_fn(|c| (c as f32 * k).min(255.0) as u8) };
        let (plain, dark) = (table(light), table(light * if classic { DARK_LINE } else { 1.0 }));
        out.resize(img.px.len(), 0);
        let (from, w) = (&img.px, img.w as usize);
        strips(out, w, |y0, part| {
            for (k, row) in part.chunks_mut(w).enumerate() {
                let y = y0 as usize + k;
                let t = if y >> 1 & 1 == 1 { &dark } else { &plain };
                for (q, &p) in row.iter_mut().zip(&from[y * w..]) {
                    let c = |by: u32| (t[(p >> by & 255) as usize] as u32) << by;
                    *q = 0xff000000 | c(16) | c(8) | c(0);
                }
            }
        });
        true
    }
    /// The field or a fight at twice its size.
    pub fn enlarge(&mut self) {
        if self.settings.classic {
            soft(&self.lo, &mut self.hi)
        } else {
            self.lo.double_to(&mut self.hi)
        }
    }
}

/// Twice the size, smoothed; red comes mostly from a dot to the left and blue
/// from one to the right.
fn soft(lo: &Img, hi: &mut Img) {
    let (w, h) = (lo.w as usize, lo.h as usize);
    let split = |p: u32| [(p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32];
    strips(&mut hi.px, w * 2, |y0, part| {
        let mut line = vec![[0f32; 3]; w];
        for (k, row) in part.chunks_mut(w * 2).enumerate() {
            let y = y0 as usize + k;
            let near = y / 2;
            let other = if y & 1 == 0 { near.saturating_sub(1) } else { (near + 1).min(h - 1) };
            for (x, l) in line.iter_mut().enumerate() {
                let (a, b) = (split(lo.px[near * w + x]), split(lo.px[other * w + x]));
                *l = std::array::from_fn(|c| a[c] * 0.75 + b[c] * 0.25);
            }
            // Red and blue are moved before the smoothing across: the same.
            let at = |x: isize, c: usize| line[x.clamp(0, w as isize - 1) as usize][c];
            let moved = |x: isize| [at(x, 0) + (at(x - 1, 0) - at(x, 0)) * APART, at(x, 1), at(x, 2) + (at(x + 1, 2) - at(x, 2)) * APART];
            let (mut before, mut here) = (moved(-1), moved(0));
            for (x, two) in row.chunks_exact_mut(2).enumerate() {
                let next = moved(x as isize + 1);
                for (q, o) in two.iter_mut().zip([before, next]) {
                    let c = |c: usize| (here[c] * 0.75 + o[c] * 0.25) as u32;
                    *q = 0xff000000 | c(0) << 16 | c(1) << 8 | c(2);
                }
                (before, here) = (here, next);
            }
        }
    });
}
