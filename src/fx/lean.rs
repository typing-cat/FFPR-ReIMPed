//! Keeps effects within the time a picture has. Where a machine can't paint
//! all of an effect's dots, the pieces with the most of them are painted on a
//! sheet of a half, a third or a quarter of the size and enlarged smoothly;
//! small, sharp pieces keep the full size. A fast machine never does this, and
//! neither does a run without a player, whose pictures must not depend on the
//! clock (`FFPR_LEAN=1..4` sets the size for one).
use crate::fx::paint::V;
use crate::fx::{Batch, Scene};
use std::cell::RefCell;

/// Milliseconds of a picture's 16.7 that effects may take (`estimated`: the
/// rest of a fight takes about a third).
const TIME: f32 = 9.0;
/// Pieces with fewer dots than this stay sharp; drawn ones (an esper) with
/// fewer than half a screen.
const SMALL: f32 = 5000.0;
const DRAWN: f32 = 40_000.0;
/// Scenes with fewer dots are cheap at any size, and tell nothing about the
/// machine.
const TELLING: f32 = 10_000.0;

struct Judge {
    /// Milliseconds a dot of the full size takes, by the size it is painted at.
    rate: [f32; 5],
    /// All effects' dots in the picture before and so far in this one.
    before: f32,
    so_far: f32,
    size: usize,
    fixed: Option<usize>,
}
thread_local! {
    static JUDGE: RefCell<Judge> = RefCell::new(Judge::new(match std::env::var("FFPR_LEAN") {
        Ok(v) => Some(v.parse().unwrap_or(1).clamp(1, 4)),
        Err(_) => Some(1),
    }));
}
impl Judge {
    fn new(fixed: Option<usize>) -> Judge {
        Judge { rate: [0.0; 5], before: 0.0, so_far: 0.0, size: 1, fixed }
    }
    fn size(&mut self, dots: f32) -> usize {
        self.so_far += dots;
        if dots < TELLING {
            return 1;
        }
        if let Some(n) = self.fixed {
            return n;
        }
        let all = self.before.max(self.so_far);
        // Back to a finer size only when it surely fits.
        let fits = |n: usize| all * self.rate[n] <= if n < self.size { TIME * 0.7 } else { TIME };
        self.size = (1..4).find(|&n| fits(n)).unwrap_or(4);
        self.size
    }
    fn took(&mut self, size: usize, dots: f32, ms: f32) {
        if dots < TELLING {
            return;
        }
        let now = ms / dots;
        let r = &mut self.rate;
        r[size] = if r[size] == 0.0 { now } else { r[size] + (now - r[size]) * 0.2 };
        // What was never tried is guessed from this one, a little worse than
        // the dots alone would make it.
        for n in 1..5 {
            if r[n] == 0.0 {
                r[n] = r[size] * (size * size) as f32 / (n * n) as f32 * if n > size { 1.3 } else { 1.0 };
            }
        }
    }
    fn next(&mut self) {
        self.before = std::mem::take(&mut self.so_far);
        if self.before == 0.0 {
            self.size = 1;
        }
    }
}
/// From here on a slow machine may paint smaller (someone is playing).
pub fn free() {
    if std::env::var_os("FFPR_LEAN").is_none() {
        JUDGE.with_borrow_mut(|j| j.fixed = None);
    }
}
/// Told to paint smaller (`FFPR_LEAN`), or free to: `None`.
pub fn told() -> Option<bool> {
    JUDGE.with_borrow(|j| j.fixed.map(|n| n > 1))
}
/// The picture is done.
pub fn next() {
    JUDGE.with_borrow_mut(|j| j.next());
}
/// At which part of its size a scene with so many dots is to be painted.
pub fn size(dots: f32) -> usize {
    JUDGE.with_borrow_mut(|j| j.size(dots))
}
pub fn took(size: usize, dots: f32, ms: f32) {
    JUDGE.with_borrow_mut(|j| j.took(size, dots, ms));
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    /// At full size.
    Sharp,
    /// On a clear sheet, which is then laid over the picture.
    Sheet,
    /// On a small copy of the picture, whose change is then added to it: ways
    /// of laying down that depend on what is there, such as a tint.
    Change,
}
/// The scene cut into runs, back to front, and how each is painted.
/// `whole`: all of it on a sheet.
pub fn runs(scene: &Scene, whole: bool) -> Vec<(std::ops::Range<usize>, How)> {
    let small = |b: &Batch, least: f32, drawn: f32| {
        if whole {
            How::Sheet
        } else if crate::fx::paint::dots(scene, b) <= if b.look.is_sharp() { least.max(drawn) } else { least } || b.look.is_rush() {
            How::Sharp
        } else if b.look.for_sheet().is_some() {
            How::Sheet
        } else {
            How::Change
        }
    };
    let cut = |least: f32, drawn: f32| {
        let mut out: Vec<(std::ops::Range<usize>, How)> = vec![];
        for (i, b) in scene.batches.iter().enumerate() {
            let s = small(b, least, drawn);
            match out.last_mut() {
                Some((r, was)) if *was == s => r.end = i + 1,
                _ => out.push((i..i + 1, s)),
            }
        }
        out
    };
    // Every sheet costs a pass over the screen.
    let few = |r: &[(_, How)]| r.iter().filter(|r| r.1 != How::Sharp).count() <= 3;
    let (fine, plain) = (cut(SMALL, DRAWN), cut(0.0, DRAWN));
    if few(&fine) {
        fine
    } else if few(&plain) {
        plain
    } else {
        cut(0.0, 0.0)
    }
}
/// These pieces, `n` times smaller, to be painted on a sheet of their own (`how`) or as they are.
pub fn shrunk(scene: &Scene, run: std::ops::Range<usize>, n: usize, ox: f32, how: Option<How>) -> Scene {
    let k = 1.0 / n as f32;
    let mut out = Scene { v: scene.v.iter().map(|v| V { x: (v.x + ox) * k, y: v.y * k, ..*v }).collect(), ..Default::default() };
    for b in &scene.batches[run] {
        let from = out.tris.len();
        out.tris.extend_from_slice(&scene.tris[b.tris.clone()]);
        let look = match how {
            Some(How::Sheet) => b.look.for_sheet().unwrap_or_else(|| b.look.clone()),
            Some(How::Change) => b.look.for_change(),
            _ => b.look.clone(),
        };
        out.batches.push(Batch { look, tris: from..out.tris.len(), key: b.key });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A slow machine settles on a size that fits, a fast one stays sharp.
    #[test]
    fn fits_the_time() {
        for (ns, dots, want) in [(5.0, 900_000.0, 1), (25.0, 900_000.0, 2), (120.0, 900_000.0, 4), (120.0, 50_000.0, 1)] {
            let mut j = Judge::new(None);
            let mut n = 0;
            for _ in 0..20 {
                n = j.size(dots);
                j.took(n, dots, dots * ns / 1e6 / (n * n) as f32);
                j.next();
            }
            assert_eq!(n, want, "{ns} ns, {dots} dots");
        }
    }
}
