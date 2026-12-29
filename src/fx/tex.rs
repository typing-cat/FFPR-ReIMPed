//! The effects' pictures: how they are kept, and the dot at a place.
use crate::draw::gfx::Img;
use std::path::Path;

/// A picture with smaller copies of itself, bottom row first.
pub struct Tex {
    pub(super) levels: Vec<(i32, i32, Vec<u32>)>,
    pub(super) smooth: bool,
    /// 0 repeats, 1 stops at the edge, 2 mirrors.
    pub(super) wrap: [u8; 2],
}

impl Tex {
    /// How bright it is at a place, from the left and from the top.
    pub fn grey(&self, x: f32, y: f32) -> f32 {
        let (w, h, px) = &self.levels[0];
        let (x, y) = (((x * *w as f32) as i32).clamp(0, w - 1), (((1.0 - y) * *h as f32) as i32).clamp(0, h - 1));
        (px[(y * w + x) as usize] >> 8 & 255) as f32 / 255.0
    }
    pub fn size(&self) -> (i32, i32) {
        (self.levels[0].0, self.levels[0].1)
    }
    /// The dot at a place, from the left and from below; past the edge the
    /// picture goes on as it is set to.
    pub fn dot(&self, u: f32, v: f32) -> [f32; 4] {
        let (w, h, px) = &self.levels[0];
        let at = |q: f32, n: i32, how: u8| {
            let k = (q * n as f32).floor() as i32;
            match how {
                1 => k.clamp(0, n - 1),
                2 if k.div_euclid(n) % 2 != 0 => n - 1 - k.rem_euclid(n),
                _ => k.rem_euclid(n),
            }
        };
        let c = px[(at(v, *h, self.wrap[1]) * w + at(u, *w, self.wrap[0])) as usize];
        [16, 8, 0, 24].map(|s| (c >> s & 255) as f32 / 255.0)
    }
    pub fn load(p: &Path, smooth: bool, wrap: [u8; 2], bake: &dyn Fn([u8; 4]) -> [u8; 4]) -> Option<Tex> {
        let mut im = Img::load(p)?;
        im.flip_v();
        // Nothing on this screen needs more than this.
        while im.w > 512 || im.h > 512 {
            im = im.scaled(im.w / 2, im.h / 2);
        }
        let first: Vec<u32> = im
            .px
            .iter()
            .map(|c| {
                let [r, g, b, a] = bake([(c >> 16) as u8, (c >> 8) as u8, *c as u8, (c >> 24) as u8]);
                (a as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32
            })
            .collect();
        let mut levels = vec![(im.w, im.h, first)];
        while let Some((w, h, px)) = levels.last().filter(|l| l.0 >= 8 && l.1 >= 8) {
            let (w2, h2) = (w / 2, h / 2);
            let mut o = Vec::with_capacity((w2 * h2) as usize);
            for y in 0..h2 {
                for x in 0..w2 {
                    let at = |i: i32, j: i32| px[((y * 2 + j) * w + x * 2 + i) as usize];
                    let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                    let s = |sh: u32| ((four.iter().map(|c| c >> sh & 255).sum::<u32>() + 2) / 4) << sh;
                    o.push(s(24) | s(16) | s(8) | s(0));
                }
            }
            levels.push((w2, h2, o));
        }
        Some(Tex { levels, smooth, wrap })
    }
    /// A picture just made, sharp and without smaller copies.
    pub fn of(im: &Img) -> Tex {
        let mut im = im.clone();
        im.flip_v();
        Tex { levels: vec![(im.w, im.h, im.px)], smooth: false, wrap: [1, 1] }
    }
    #[inline(always)]
    pub(super) fn place(i: i32, n: i32, wrap: u8) -> i32 {
        if i >= 0 && i < n {
            return i;
        }
        match wrap {
            0 => i.rem_euclid(n),
            1 => i.clamp(0, n - 1),
            _ => {
                let k = i.rem_euclid(n * 2);
                if k < n {
                    k
                } else {
                    n * 2 - 1 - k
                }
            }
        }
    }
    #[inline(always)]
    pub(super) fn at(&self, level: usize, u: f32, v: f32) -> u32 {
        let (w, h, px) = &self.levels[level];
        let (w, h) = (*w, *h);
        if !self.smooth {
            let x = Self::place((u * w as f32).floor() as i32, w, self.wrap[0]);
            let y = Self::place((v * h as f32).floor() as i32, h, self.wrap[1]);
            return px[(y * w + x) as usize];
        }
        // 24.8 fixed point; the largest picture is 512 dots wide
        let (fx, fy) = ((u * (w * 256) as f32) as i32 - 128 - (u < 0.0) as i32, (v * (h * 256) as f32) as i32 - 128 - (v < 0.0) as i32);
        let (tx, ty) = ((fx & 255) as u32, (fy & 255) as u32);
        let (x, y) = (fx >> 8, fy >> 8);
        let (x0, x1) = (Self::place(x, w, self.wrap[0]), Self::place(x + 1, w, self.wrap[0]));
        let (y0, y1) = (Self::place(y, h, self.wrap[1]) * w, Self::place(y + 1, h, self.wrap[1]) * w);
        let (a, b, c, d) = (px[(y0 + x0) as usize], px[(y0 + x1) as usize], px[(y1 + x0) as usize], px[(y1 + x1) as usize]);
        if a == b && c == d && a == c {
            return a;
        }
        lerp(lerp(a, b, tx), lerp(c, d, tx), ty)
    }
}
/// How the places in a picture (65536ths of its dots) follow from those a
/// triangle names: times `by`, plus `at`; `on` from dot to dot.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) by: [f32; 2],
    pub(super) at: [f32; 2],
    pub(super) on: [f32; 2],
}
#[inline(always)]
pub(super) fn ceil(v: f32) -> i32 {
    let i = v as i32;
    i.saturating_add((v > i as f32) as i32)
}
/// One size of a picture, ready to be read.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) px: &'a [u32],
    pub(super) wrap: [u8; 2],
    /// Both sides are powers of two and it repeats: cheap to wrap.
    pub(super) even: bool,
}
impl Tex {
    /// The size that shows without skipping dots where so many of the
    /// picture's dots fall on one of the screen's.
    pub(super) fn level(&self, texels: f32) -> usize {
        ((texels.max(1.0).log2() * 0.5 + 0.2) as usize).min(self.levels.len() - 1)
    }
    pub fn smooth(&self) -> bool {
        self.smooth
    }
    pub fn picture(&self, level: usize) -> Picture<'_> {
        let (w, h, px) = &self.levels[level];
        assert!(px.len() == (w * h) as usize && !px.is_empty());
        Picture { w: *w, h: *h, px, wrap: self.wrap, even: self.wrap == [0, 0] && (w & (w - 1)) == 0 && (h & (h - 1)) == 0 }
    }
}
impl Picture<'_> {
    #[inline(always)]
    pub fn dot(&self, x: i32, y: i32) -> u32 {
        let (x, y) = if self.even { (x & (self.w - 1), y & (self.h - 1)) } else { (Tex::place(x, self.w, self.wrap[0]), Tex::place(y, self.h, self.wrap[1])) };
        self.px[(y * self.w + x) as usize]
    }
    /// Between four dots, at a place in 65536ths of a dot.
    #[inline(always)]
    pub fn between(&self, u: i32, v: i32) -> u32 {
        let (fx, fy) = ((u >> 8) - 128, (v >> 8) - 128);
        let (x, y, tx, ty) = (fx >> 8, fy >> 8, (fx & 255) as u32, (fy & 255) as u32);
        let (a, b, c, d) = if x >= 0 && y >= 0 && x + 1 < self.w && y + 1 < self.h {
            let i = (y * self.w + x) as usize;
            let (up, low) = (&self.px[i..i + 2], &self.px[i + self.w as usize..][..2]);
            (up[0], up[1], low[0], low[1])
        } else {
            (self.dot(x, y), self.dot(x + 1, y), self.dot(x, y + 1), self.dot(x + 1, y + 1))
        };
        if a == b && c == d && a == c {
            return a;
        }
        lerp(lerp(a, b, tx), lerp(c, d, tx), ty)
    }
}
#[inline(always)]
pub(super) fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let i = 256 - t;
    let lo = ((a & 0xff00ff) * i + (b & 0xff00ff) * t) >> 8 & 0xff00ff;
    let hi = ((a >> 8 & 0xff00ff) * i + (b >> 8 & 0xff00ff) * t) & 0xff00ff00;
    lo | hi
}
