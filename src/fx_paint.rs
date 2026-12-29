//! Paints the triangles of the battle effects, each dot shaded the way the
//! original's one effect material does it.
use crate::fx::{Dye, Scene, PLAIN};
use crate::fx_lean::{self, How};
use crate::fx_quick::{floor, Extra, Lay, More, Quick, Second, Wane};
use crate::gfx::Img;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    pub c: [f32; 4],
}

/// A picture with smaller copies of itself, bottom row first.
pub struct Tex {
    levels: Vec<(i32, i32, Vec<u32>)>,
    smooth: bool,
    /// 0 repeats, 1 stops at the edge, 2 mirrors.
    wrap: [u8; 2],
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
    fn place(i: i32, n: i32, wrap: u8) -> i32 {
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
    fn at(&self, level: usize, u: f32, v: f32) -> u32 {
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
struct Place {
    by: [f32; 2],
    at: [f32; 2],
    on: [f32; 2],
}
#[inline(always)]
fn ceil(v: f32) -> i32 {
    let i = v as i32;
    i.saturating_add((v > i as f32) as i32)
}
/// One size of a picture, ready to be read.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    w: i32,
    h: i32,
    px: &'a [u32],
    wrap: [u8; 2],
    /// Both sides are powers of two and it repeats: cheap to wrap.
    even: bool,
}
impl Tex {
    /// The size that shows without skipping dots where so many of the
    /// picture's dots fall on one of the screen's.
    fn level(&self, texels: f32) -> usize {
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
fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let i = 256 - t;
    let lo = ((a & 0xff00ff) * i + (b & 0xff00ff) * t) >> 8 & 0xff00ff;
    let hi = ((a >> 8 & 0xff00ff) * i + (b >> 8 & 0xff00ff) * t) & 0xff00ff00;
    lo | hi
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blend {
    /// alpha, one
    Glow,
    /// one, one minus alpha
    Over,
    /// alpha, one minus alpha
    Mix,
    Any(u8, u8),
}
#[derive(Clone, Copy, PartialEq)]
enum Fade {
    Times,
    Dissolve,
    Subtract,
}

/// One material with all of its settings.
#[derive(Clone)]
pub struct Look {
    tex: Option<Arc<Tex>>,
    name: String,
    mask: Option<Arc<Tex>>,
    noise: Option<Arc<Tex>>,
    pub queue: i32,
    blend: Blend,
    keeps_alpha: bool,
    /// The alpha that is there gathers the cover, however the colour is laid.
    covers: bool,
    fade: Fade,
    pixel: f32,
    noise_scale: f32,
    noise_off: [f32; 2],
    noise_tile: [f32; 2],
    noise_run: [f32; 2],
    /// The picture is laid round a middle (`POLAR_ON`).
    polar: bool,
    /// Left for right (`_FlipX`).
    turned: bool,
    by_alpha: bool,
    scroll: bool,
    run: [f32; 2],
    off: [f32; 2],
    tile: [f32; 2],
    mask_scrolls: bool,
    mask_run: [f32; 2],
    mask_off: [f32; 2],
    mask_tile: [f32; 2],
    glow: f32,
    alpha: f32,
    edge: f32,
    keep: f32,
    rim: Option<(f32, f32, [f32; 3])>,
    cut: f32,
    steps: f32,
    alpha_steps: f32,
    premul: bool,
    /// The colour is held to full brightness before that.
    held: bool,
    ramp: Option<Ramp>,
    /// Nothing shows where the cover is zero.
    needs_cover: bool,
    clock: Option<f32>,
    cull: i32,
    rush: Option<Rush>,
}

/// Its brightness, running on with time, picks a colour from a strip
/// (`GRADIENT_TEX_ON`), and some of a set colour is mixed in.
#[derive(Clone)]
struct Ramp {
    strip: Arc<Tex>,
    by: f32,
    speed: f32,
    other: [f32; 3],
    at: f32,
}
/// The field rushing towards one point, whiter and clearer as it goes.
#[derive(Clone, Copy)]
struct Rush {
    to: [f32; 2],
    far: f32,
    white: f32,
    cover: f32,
}

type Load<'a> = dyn FnMut(&str, Option<&dyn Fn([u8; 4]) -> [u8; 4]>) -> Option<Arc<Tex>> + 'a;

impl Look {
    pub fn read(m: &Value, load: &mut Load) -> Look {
        let f = |k: &str, d: f32| m[k].as_f64().map_or(d, |v| v as f32);
        let two = |k: &str, d: f32| [f(&format!("{k}X"), d), f(&format!("{k}Y"), d)];
        let has = |k: &str| m["keys"].as_array().is_some_and(|a| a.iter().any(|v| v == k));
        let c = |k: &str| [0, 1, 2].map(|i| m[k][i].as_f64().unwrap_or(1.0) as f32);
        let (flat, grad) = (has("BASE_TO_ALPHA"), has("GRDIENT"));
        let (black, white) = (c("_GradientBlackColor"), c("_GradientWhiteColor"));
        // What only depends on the picture is worked out once.
        let bake = move |p: [u8; 4]| {
            let a = if flat { ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8 } else { p[3] };
            if grad {
                let t = p[0] as f32 / 255.0;
                let q = |i: usize| ((black[i] + (white[i] - black[i]) * t).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                [q(0), q(1), q(2), a]
            } else {
                [p[0], p[1], p[2], a]
            }
        };
        let blend = match (f("_Src", 5.0) as u8, f("_Dst", 10.0) as u8) {
            (5, 1) => Blend::Glow,
            (1, 10) => Blend::Over,
            (5, 10) => Blend::Mix,
            (a, b) => Blend::Any(a, b),
        };
        let mut pic = |k: &str, b: Option<&dyn Fn([u8; 4]) -> [u8; 4]>| m[k][0].as_str().and_then(|n| load(n, b));
        let queue = m["queue"].as_i64().unwrap_or(-1) as i32;
        Look {
            tex: pic("tex", Some(&bake)),
            name: m["tex"][0].as_str().unwrap_or("").to_string(),
            mask: if has("MASK") { pic("mask", None) } else { None },
            noise: if has("NOISE") { pic("noise", None) } else { None },
            queue: if queue < 0 { 3000 } else { queue },
            blend,
            keeps_alpha: f("_AlphaMask", 15.0) == 14.0,
            fade: if has("DISSOLVE") {
                Fade::Dissolve
            } else if has("SUBTRACT") {
                Fade::Subtract
            } else {
                Fade::Times
            },
            pixel: if has("PIXELATE") { f("_PixelScale", 32.0) } else { 0.0 },
            noise_scale: f("_NoiseScale", 0.0),
            noise_off: two("_NOffset", 0.0),
            noise_tile: two("_NTile", 1.0),
            noise_run: two("_NoiseScroll", 0.0),
            by_alpha: has("SCALE_WITH_ALPHA"),
            polar: has("POLAR"),
            turned: f("_FlipX", 0.0) > 0.5,
            scroll: has("SCROLL"),
            run: two("_BaseScroll", 0.0),
            off: two("_BaseOffset", 0.0),
            tile: two("_Tile", 1.0),
            mask_scrolls: has("MASK_SCROLL"),
            mask_run: two("_MaskScroll", 0.0),
            mask_off: two("_MOffset", 0.0),
            mask_tile: two("_MTile", 1.0),
            glow: 1.0 + f("_Emission", 0.0),
            alpha: 1.0 + f("_AEmission", 0.0),
            edge: f("_Edge", 1.0).max(1e-3),
            keep: f("_DissolveOffset", 1.0),
            rim: has("ALPHA_EDGE").then(|| (f("_AlphaEdgeMin", 0.0), f("_AlphaEdgeMax", 1.0), c("_AlphaEdgeColor"))),
            cut: if has("CUTOFF") { f("_CutOffThreshold", 0.0) } else { -1.0 },
            steps: if has("COLOR_REDUCTION") { f("_ColorReductionLevel", 8.0) } else { 0.0 },
            alpha_steps: if has("ALPHA_REDUCTION") { f("_AlphaReductionLevel", 8.0) } else { 0.0 },
            premul: has("PREMULTIPLYALPHA"),
            held: false,
            covers: false,
            ramp: if has("GRADIENT_TEX") {
                pic("ramp", None).map(|strip| Ramp { strip, by: f("_GradientTexBlend", 1.0), speed: f("_GradientTexSpeed", 0.0), other: black, at: 0.0 })
            } else {
                None
            },
            needs_cover: has("PREMULTIPLYALPHA") || matches!(blend, Blend::Glow | Blend::Mix),
            clock: (f("_BuiltInTime", 1.0) < 0.5).then(|| f("_ElapsedSec", 0.0)),
            cull: f("_Cull", 0.0) as i32,
            rush: m["own"].as_str().is_some_and(|k| k.ends_with("EffectBlur")).then(|| Rush {
                to: [f("_CenterX", 0.5), f("_CenterY", 0.5)],
                far: f("_EffectAmount", 0.0),
                white: f("_Whiteness", 0.0),
                cover: f("_Transparency", 1.0),
            }),
        }
    }
    /// Hides everything behind it.
    pub fn solid(&self) -> bool {
        matches!(self.blend, Blend::Any(_, 0))
    }
    /// Shows this picture instead of its own.
    /// Whether this is its own picture.
    pub fn has(&self, name: &str) -> bool {
        self.name == name
    }
    pub fn shows(&mut self, t: Arc<Tex>) {
        self.tex = Some(t);
    }
    pub fn other_side(&mut self) {
        self.cull = [0, 2, 1][self.cull.clamp(0, 2) as usize];
    }
    pub fn both_sides(&mut self) {
        self.cull = 0;
    }
    /// Settings changed by a clip, and where the running pictures are by now.
    pub fn set(&mut self, over: &[(String, f32)], t: f32) {
        for (k, v) in over {
            if let Some(r) = &mut self.rush {
                match k.as_str() {
                    "_CenterX" => r.to[0] = *v,
                    "_CenterY" => r.to[1] = *v,
                    "_EffectAmount" => r.far = *v,
                    "_Whiteness" => r.white = v.clamp(0.0, 1.0),
                    "_Transparency" => r.cover = v.clamp(0.0, 1.0),
                    _ => {}
                }
            }
            match k.as_str() {
                "_BaseOffsetX" => self.off[0] = *v,
                "_BaseOffsetY" => self.off[1] = *v,
                "_TileX" => self.tile[0] = *v,
                "_TileY" => self.tile[1] = *v,
                "_MOffsetX" => self.mask_off[0] = *v,
                "_MOffsetY" => self.mask_off[1] = *v,
                "_MTileX" => self.mask_tile[0] = *v,
                "_MTileY" => self.mask_tile[1] = *v,
                "_DissolveOffset" => self.keep = *v,
                "_Emission" => self.glow = 1.0 + *v,
                "_AEmission" => self.alpha = 1.0 + *v,
                "_CutOffThreshold" if self.cut >= 0.0 => self.cut = *v,
                "_NoiseScale" => self.noise_scale = *v,
                _ => {}
            }
        }
        let t = self.clock.unwrap_or(t);
        if let Some(r) = &mut self.ramp {
            r.at = (self.clock.unwrap_or(t) * r.speed / 20.0).fract();
        }
        for r in [&mut self.run, &mut self.mask_run, &mut self.noise_run] {
            *r = r.map(|v| (v * t).rem_euclid(1.0));
        }
        if !self.scroll {
            self.run = [0.0; 2];
        }
        if !self.mask_scrolls {
            self.mask_run = [0.0; 2];
        }
    }

    /// Drawn dot by dot, not to be blurred.
    pub fn is_sharp(&self) -> bool {
        self.tex.as_ref().is_some_and(|t| !t.smooth)
    }
    /// The same for a copy of the picture whose alpha gathers how much of what
    /// was there is hidden.
    pub fn for_change(&self) -> Look {
        let hides = matches!(self.blend, Blend::Over | Blend::Mix | Blend::Any(_, 10));
        Look { keeps_alpha: !hides, covers: hides, ..self.clone() }
    }
    pub fn is_rush(&self) -> bool {
        self.rush.is_some()
    }
    /// The same for a clear sheet that is laid over the picture afterwards, if
    /// that can come to the same: the sheet's alpha must be what is hidden.
    pub fn for_sheet(&self) -> Option<Look> {
        if self.rush.is_some() {
            return None;
        }
        let mut l = self.clone();
        match self.blend {
            Blend::Glow => l.keeps_alpha = true,
            // (what is there only gets lighter, by something of its own)
            Blend::Any(0 | 1 | 3 | 5 | 6 | 10, 1) => l.keeps_alpha = true,
            Blend::Over => l.keeps_alpha = false,
            // (only darkens)
            Blend::Any(0, 10) if self.ramp.is_none() && self.rim.is_none() => (l.blend, l.glow, l.keeps_alpha) = (Blend::Over, 0.0, false),
            Blend::Mix if !self.premul => (l.blend, l.premul, l.held, l.keeps_alpha) = (Blend::Over, true, true, false),
            _ => return None,
        }
        Some(l)
    }
    /// What `fx_quick` needs to know of it, if it can shade it: worked out once
    /// for all triangles of a batch.
    fn extra(&self) -> Option<Extra> {
        if self.ramp.is_some() || self.rush.is_some() {
            return None;
        }
        let part = |v: f32| (v.clamp(0.0, 60.0) * 256.0 + 0.5) as u32;
        let floors = |n: f32| (n > 0.0).then(|| Box::new(std::array::from_fn(|i| ((i as f32 / 255.0 * n + 1e-3).floor() / n * 255.0 + 0.5).min(255.0) as u8)));
        Some(Extra {
            by_alpha: self.by_alpha,
            // (at least 1: the lowest threshold still leaves out what is clear,
            // else Tiger's round outline is a white square: tests/cases/ff6/tiger)
            cut: ((self.cut.max(0.0) * 255.0 + 0.5) as u32).max((self.cut > 0.0) as u32),
            own: self.premul,
            held: self.held,
            covers: self.covers,
            any: if let Blend::Any(x, y) = self.blend { Some((x, y)) } else { None },
            wane: match self.fade {
                Fade::Times => Wane::Times,
                Fade::Subtract => Wane::Subtract,
                Fade::Dissolve => Wane::Dissolve(part(self.edge), part(self.keep)),
            },
            cover: part(self.alpha),
            rim: self.rim.map(|(lo, hi, e)| {
                let left = std::array::from_fn(|a| {
                    let t = ((a as f32 / 255.0 - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0);
                    (t * t * (3.0 - 2.0 * t) * 256.0 + 0.5) as u16
                });
                (Box::new(left), e.map(|v| (v.clamp(0.0, 16.0) * 255.0 + 0.5) as u32))
            }),
            steps: floors(self.steps),
            alpha_steps: floors(self.alpha_steps),
            pixel: self.pixel.max(0.0),
            polar: self.polar,
        })
    }
    /// The painter in whole numbers for one triangle.
    fn quick<'a>(&'a self, extra: &'a Extra, tex: &'a Tex, level: usize, same: bool) -> Quick<'a> {
        let lay = match (self.blend, self.premul) {
            (Blend::Glow, _) => Lay::Glow,
            (Blend::Over, true) => Lay::OverOwn,
            (Blend::Mix, _) => Lay::Mix,
            _ => Lay::Over,
        };
        let more = !same
            || self.held
            || self.covers
            || self.mask.is_some()
            || self.noise.is_some()
            || extra.cut > 0
            || extra.any.is_some()
            || self.premul && lay != Lay::OverOwn
            || extra.wane != Wane::Times
            || extra.rim.is_some()
            || extra.steps.is_some()
            || extra.alpha_steps.is_some()
            || extra.pixel > 0.0
            || extra.polar;
        let none = [(0.0, 0.0); 2];
        let more = more.then_some(More { extra, same, by_step: [0; 4], mask: None, noise: None, push: [(0, 0); 2], plain: none, to_dots: none });
        Quick { tex, level, lay, by: [0; 4], keeps: self.keeps_alpha, needs_cover: self.needs_cover, more }
    }
    /// What holds for a whole triangle: which size of each picture, how its
    /// places follow from the triangle's and how they go on along a row.
    /// Nothing if it can't be said in whole numbers.
    fn aim<'a>(&'a self, q: &mut Quick<'a>, by: f32, (ux, vx): (f32, f32), cs: &[(f32, f32); 4]) -> Option<[Place; 3]> {
        // Left for right.
        let ux = if self.turned { -ux } else { ux };
        let place = |tex: &Tex, level: usize, off: [f32; 2], tile: [f32; 2], late: [f32; 2]| {
            let (w, h, _) = &tex.levels[level];
            let (w, h) = (*w as f32 * 65536.0, *h as f32 * 65536.0);
            let by = [tile[0] * w, tile[1] * h];
            Place { by, at: [off[0] * by[0] + late[0] * w, off[1] * by[1] + late[1] * h], on: [ux * by[0], vx * by[1]] }
        };
        let none = Place { by: [0.0; 2], at: [0.0; 2], on: [0.0; 2] };
        let mut all = [place(q.tex, q.level, [self.run[0] + self.off[0], self.run[1] + self.off[1]], self.tile, [0.0; 2]), none, none];
        if self.tile.contains(&0.0) {
            return None;
        }
        if let Some(m) = &mut q.more {
            m.by_step = std::array::from_fn(|i| (cs[i].0 * if i < 3 { self.glow } else { 1.0 } * 256.0 * 4096.0) as i32);
            m.to_dots = [(all[0].by[0], all[0].by[1]), (all[0].at[0], all[0].at[1])];
            let k = self.noise_scale / 510.0;
            m.push[0] = ((k * all[0].by[0]) as i32, (k * all[0].by[1]) as i32);
            let level = |t: &Tex, tile: [f32; 2]| t.level(by * (tile[0] * tile[1]).abs() * (t.levels[0].0 * t.levels[0].1) as f32);
            let second = |tex, level, p: &Place| Some(Second { tex, level, at: (0, 0), step: (p.on[0] as i32, p.on[1] as i32), by: p.by });
            if let Some(t) = &self.mask {
                let n = level(t, self.mask_tile);
                all[1] = place(t, n, [self.mask_run[0] + self.mask_off[0], self.mask_run[1] + self.mask_off[1]], self.mask_tile, [0.0; 2]);
                m.push[1] = ((k * all[1].by[0]) as i32, (k * all[1].by[1]) as i32);
                m.mask = second(t, n, &all[1]);
            }
            if let Some(t) = &self.noise {
                let n = level(t, self.noise_tile);
                all[2] = place(t, n, self.noise_off, self.noise_tile, self.noise_run);
                m.noise = second(t, n, &all[2]);
            }
            if m.push.iter().any(|p| p.0.abs().max(p.1.abs()) > 4_000_000) {
                return None;
            }
        }
        Some(all)
    }
    /// The beginning of a row of `n` dots; nothing if it lies too far out.
    #[inline(always)]
    fn start(&self, q: &mut Quick, all: &[Place; 3], n: usize, (u, v): (f32, f32), (ux, vx): (f32, f32), c: &[f32; 4]) -> Option<((i32, i32), (i32, i32))> {
        let n = n as f32;
        let (u, ux) = if self.turned { (1.0 - u, -ux) } else { (u, ux) };
        let from = |p: &Place| {
            let (x, y) = (u * p.by[0] + p.at[0], v * p.by[1] + p.at[1]);
            let far = |s: f32, by: f32| s.abs().max((s + by * n).abs()) < 1.0e9;
            (far(x, p.on[0]) && far(y, p.on[1])).then_some((floor(x), floor(y)))
        };
        // (the cover's own share comes later where there is more to do)
        let shares = [self.glow, self.glow, self.glow, if q.more.is_some() { 1.0 } else { self.alpha }];
        q.by = std::array::from_fn(|i| ((c[i] * shares[i]).clamp(0.0, if i == 3 { 16.0 } else { 1900.0 }) * 256.0 + 0.5) as u32);
        let first = from(&all[0])?;
        if let Some(m) = &mut q.more {
            m.plain = [(u, v), (ux, vx)];
            if let Some(s) = &mut m.mask {
                s.at = from(&all[1])?;
            }
            if let Some(s) = &mut m.noise {
                s.at = from(&all[2])?;
            }
        }
        Some((first, (all[0].on[0] as i32, all[0].on[1] as i32)))
    }
    /// Colour and cover of one dot, or nothing.
    #[inline(always)]
    fn shade<const PLAIN: bool>(&self, tex: &Tex, level: usize, mut u: f32, mut v: f32, c: &[f32; 4]) -> Option<[f32; 4]> {
        let mut veil = 1.0;
        if !PLAIN {
            if self.turned {
                u = 1.0 - u;
            }
            if self.pixel > 0.0 {
                u = (u * self.pixel).floor() / self.pixel;
                v = (v * self.pixel).floor() / self.pixel;
            }
            if let Some(n) = &self.noise {
                let s =
                    n.at(0, (u + self.noise_off[0]) * self.noise_tile[0] + self.noise_run[0], (v + self.noise_off[1]) * self.noise_tile[1] + self.noise_run[1]);
                let k = self.noise_scale * if self.by_alpha { 1.0 - c[3] } else { 1.0 };
                u += ((s >> 16 & 255) as f32 / 255.0 - 0.5) * k;
                v += ((s >> 8 & 255) as f32 / 255.0 - 0.5) * k;
            }
            if let Some(m) = &self.mask {
                let s = m.at(0, (u + self.mask_run[0] + self.mask_off[0]) * self.mask_tile[0], (v + self.mask_run[1] + self.mask_off[1]) * self.mask_tile[1]);
                veil = (s >> 16 & 255) as f32 / 255.0;
                if veil == 0.0 && self.needs_cover {
                    return None;
                }
            }
        }
        if !PLAIN && self.polar {
            // round and outward instead of across and up
            let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            (u, v) = (y.atan2(x) / std::f32::consts::TAU + 0.5, x.hypot(y));
        }
        let s = tex.at(level, (u + self.run[0] + self.off[0]) * self.tile[0], (v + self.run[1] + self.off[1]) * self.tile[1]);
        const K: f32 = 1.0 / 255.0;
        let mut a = (s >> 24) as f32 * K * veil * self.alpha;
        let mut rgb = [(s >> 16 & 255) as f32 * K, (s >> 8 & 255) as f32 * K, (s & 255) as f32 * K];
        if let Some(r) = &self.ramp {
            let s = r.strip.dot(rgb[0] + r.at, 0.5);
            rgb = std::array::from_fn(|i| r.other[i] + (s[i] - r.other[i]) * r.by);
        }
        if let Some((lo, hi, e)) = self.rim {
            let t = ((a - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0);
            let k = t * t * (3.0 - 2.0 * t);
            rgb = std::array::from_fn(|i| e[i] + (rgb[i] - e[i]) * k);
        }
        a = match self.fade {
            Fade::Times => a * c[3],
            Fade::Subtract => (a - (1.0 - c[3])).clamp(0.0, 1.0),
            Fade::Dissolve => {
                let t = ((a - (1.0 - c[3])) / (c[3] * self.edge).max(1e-4)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t) * self.keep
            }
        };
        if a < self.cut || (a <= 0.002 && self.needs_cover) {
            return None;
        }
        for i in 0..3 {
            rgb[i] *= c[i] * self.glow;
        }
        if self.steps > 0.0 {
            rgb = rgb.map(|v| (v * self.steps).floor() / self.steps);
        }
        if self.alpha_steps > 0.0 {
            a = (a * self.alpha_steps).floor() / self.alpha_steps;
        }
        if self.premul {
            rgb = rgb.map(|v| if self.held { v.min(1.0) * a.min(1.0) } else { v * a });
        }
        Some([rgb[0], rgb[1], rgb[2], a])
    }
}

/// Any way of laying a dot over another: what each of the two is taken by
/// (Unity's numbers).
pub fn lay_any([r, g, b, a]: [u32; 4], o: u32, (x, y): (u8, u8)) -> u32 {
    let (dr, dg, db, da) = (o >> 16 & 255, o >> 8 & 255, o & 255, o >> 24);
    let m = |x: u32, y: u32| (x * y + 127) / 255;
    let k = |f: u8, s: u32, d: u32| match f {
        0 => 0,
        1 => 255,
        2 => d,
        3 => s,
        4 => 255 - d,
        5 | 9 => a,
        6 => 255 - s,
        7 => da,
        8 => 255 - da,
        _ => 255 - a,
    };
    let f = |s: u32, d: u32| (m(s, k(x, s, d)) + m(d, k(y, s, d))).min(255);
    f(a, da) << 24 | f(r, dr) << 16 | f(g, dg) << 8 | f(b, db)
}

/// Lays one shaded dot over what is there. Alpha is kept for the layers.
#[inline(always)]
fn put(d: &mut u32, s: [f32; 4], b: Blend, keeps: bool) {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let (r, g, bl, a) = (q(s[0]), q(s[1]), q(s[2]), q(s[3]));
    let o = *d;
    let (dr, dg, db, da) = (o >> 16 & 255, o >> 8 & 255, o & 255, o >> 24);
    let m = |x: u32, y: u32| (x * y + 127) / 255;
    let (nr, ng, nb, na) = match b {
        Blend::Glow => (m(r, a) + dr, m(g, a) + dg, m(bl, a) + db, m(a, a) + da),
        Blend::Over => {
            let i = 255 - a;
            (r + m(dr, i), g + m(dg, i), bl + m(db, i), a + m(da, i))
        }
        Blend::Mix => {
            let i = 255 - a;
            (m(r, a) + m(dr, i), m(g, a) + m(dg, i), m(bl, a) + m(db, i), m(a, a) + m(da, i))
        }
        Blend::Any(x, y) => {
            let n = lay_any([r, g, bl, a], o, (x, y));
            *d = if keeps { n & 0x00ff_ffff | o & 0xff00_0000 } else { n };
            return;
        }
    };
    let na = if keeps { da } else { na.min(255) };
    *d = na << 24 | nr.min(255) << 16 | ng.min(255) << 8 | nb.min(255);
}

/// Paints the rows `y0..` of a picture `w` dots wide that `dst` holds, all of
/// them or only some columns.
fn rows(scene: &Scene, dst: &mut [u32], w: usize, y0: i32, ox: f32) {
    rows_in(scene, dst, w, y0, ox, 0..w as i32);
}
fn rows_in(scene: &Scene, dst: &mut [u32], w: usize, y0: i32, ox: f32, cols: std::ops::Range<i32>) {
    let y1 = y0 + (dst.len() / w) as i32;
    for b in &scene.batches {
        let Some(tex) = b.look.tex.clone() else { continue };
        if let Some(r) = &b.look.rush {
            rush(r, &tex, dst, w, y0, y1);
            continue;
        }
        let extra = b.look.extra();
        let plain = !b.look.polar && !b.look.turned && b.look.pixel <= 0.0 && b.look.noise.is_none() && b.look.mask.is_none() && b.look.ramp.is_none();
        for t in &scene.tris[b.tris.clone()] {
            // (thousands of small ones: most aren't in these rows)
            let y = t.map(|i| scene.v[i as usize].y);
            if y[0].max(y[1]).max(y[2]) < y0 as f32 || y[0].min(y[1]).min(y[2]) > y1 as f32 {
                continue;
            }
            let p = t.map(|i| {
                let mut v = scene.v[i as usize];
                v.x += ox;
                v
            });
            if plain {
                tri::<true>(&b.look, &tex, p, dst, w, (y0, y1), &cols, extra.as_ref());
            } else {
                tri::<false>(&b.look, &tex, p, dst, w, (y0, y1), &cols, extra.as_ref());
            }
        }
    }
}

/// Eight copies of the field, each a little nearer to the point it rushes to,
/// laid together over the whole screen.
fn rush(r: &Rush, tex: &Tex, dst: &mut [u32], w: usize, y0: i32, y1: i32) {
    let cover = (r.cover * 256.0) as u32;
    if cover == 0 {
        return;
    }
    let (tw, th, px) = &tex.levels[0];
    let near: [f32; 8] = std::array::from_fn(|i| 1.0 - r.far * (i + 1) as f32 / 8.0);
    let at = |k: usize, i: f32, all: f32, n: i32, to: f32| ((((i + 0.5) / all - to) * near[k] + to) * n as f32).clamp(0.0, n as f32 - 1.0) as usize;
    let cols: [Vec<u32>; 8] = std::array::from_fn(|k| (0..w).map(|x| at(k, x as f32, w as f32, *tw, r.to[0]) as u32).collect());
    let white = (r.white * 256.0) as u32;
    // The screen is as tall as a whole number of these rows.
    let all = w as f32 * 0.75;
    for y in y0..y1 {
        let line = &mut dst[(y - y0) as usize * w..][..w];
        let rows: [&[u32]; 8] = std::array::from_fn(|k| {
            let v = at(k, all - 1.0 - y as f32, all, *th, r.to[1]);
            &px[v * *tw as usize..][..*tw as usize]
        });
        for (x, d) in line.iter_mut().enumerate() {
            let (mut rb, mut g) = (0, 0);
            for k in 0..8 {
                let c = rows[k][cols[k][x] as usize];
                rb += c & 0xff00ff;
                g += c >> 8 & 0xff;
            }
            let c = (rb >> 3 & 0xff00ff) | (g >> 3) << 8;
            *d = 0xff000000 | lerp(*d, lerp(c, 0xffffff, white), cover) & 0xffffff;
        }
    }
}

fn tri<const PLAIN: bool>(
    l: &Look,
    tex: &Tex,
    mut p: [V; 3],
    dst: &mut [u32],
    w: usize,
    (y0, y1): (i32, i32),
    cols: &std::ops::Range<i32>,
    extra: Option<&Extra>,
) {
    let det = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
    if det.abs() < 1e-3 || !det.is_finite() || (l.cull == 2 && det < 0.0) || (l.cull == 1 && det > 0.0) {
        return;
    }
    let top = p[0].y.min(p[1].y).min(p[2].y);
    let low = p[0].y.max(p[1].y).max(p[2].y);
    let (ya, yb) = (ceil(top - 0.5).max(y0), ceil(low - 0.5).min(y1));
    if ya >= yb {
        return;
    }
    // how every value changes along x and y
    let k = 1.0 / det;
    let slope = |a: f32, b: f32, c: f32| {
        let (b, c) = (b - a, c - a);
        ((b * (p[2].y - p[0].y) - c * (p[1].y - p[0].y)) * k, (c * (p[1].x - p[0].x) - b * (p[2].x - p[0].x)) * k)
    };
    let (ux, uy) = slope(p[0].u, p[1].u, p[2].u);
    let (vx, vy) = slope(p[0].v, p[1].v, p[2].v);
    let same = p[0].c == p[1].c && p[0].c == p[2].c;
    let cs: [(f32, f32); 4] = if same { [(0.0, 0.0); 4] } else { std::array::from_fn(|i| slope(p[0].c[i], p[1].c[i], p[2].c[i])) };
    let (tw, th, _) = &tex.levels[0];
    let texels = ((ux * vy - uy * vx) * l.tile[0] * l.tile[1]).abs() * (*tw * *th) as f32;
    // Pictures shown in coarse squares keep their full contrast.
    let level = if l.pixel > 0.0 { 0 } else { tex.level(texels) };
    let by = (ux * vy - uy * vx).abs();
    let o = p[0];
    let mut quick = extra.map(|x| l.quick(x, tex, level, same));
    let aim = quick.as_mut().and_then(|q| l.aim(q, by, (ux, vx), &cs));
    p.sort_by(|a, b| a.y.total_cmp(&b.y));
    let edge = |a: &V, b: &V, y: f32| a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y));
    for y in ya..yb {
        let yc = y as f32 + 0.5;
        let a = edge(&p[0], &p[2], yc);
        let b = if yc < p[1].y { edge(&p[0], &p[1], yc) } else { edge(&p[1], &p[2], yc) };
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        let (xa, xb) = (ceil(a - 0.5).max(cols.start), ceil(b - 0.5).min(cols.end));
        if xa >= xb {
            continue;
        }
        let (dx, dy) = (xa as f32 + 0.5 - o.x, yc - o.y);
        let (mut u, mut v) = (o.u + ux * dx + uy * dy, o.v + vx * dx + vy * dy);
        let mut c: [f32; 4] = std::array::from_fn(|i| o.c[i] + cs[i].0 * dx + cs[i].1 * dy);
        let at = (y - y0) as usize * w;
        if let (Some(q), Some(aim)) = (&mut quick, &aim) {
            if let Some((from, step)) = l.start(q, aim, (xb - xa) as usize, (u, v), (ux, vx), &c) {
                q.row(&mut dst[at + xa as usize..at + xb as usize], from, step);
                continue;
            }
        }
        for d in &mut dst[at + xa as usize..at + xb as usize] {
            if let Some(s) = l.shade::<PLAIN>(tex, level, u, v, &c) {
                let was = *d >> 24;
                put(d, s, l.blend, l.keeps_alpha);
                if l.covers {
                    *d = *d & 0x00ff_ffff | crate::fx_quick::cover((s[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u32, was) << 24;
                }
            }
            u += ux;
            v += vx;
            if !same {
                for i in 0..4 {
                    c[i] += cs[i].0;
                }
            }
        }
    }
}

/// A strip of the picture: its first row, its dots, and those of the sheet apart.
type Strip<'a> = (usize, &'a mut [u32], Option<&'a mut [u32]>);

/// How many dots a scene touches, roughly.
fn load(s: &Scene) -> f32 {
    s.batches.iter().map(|b| dots(s, b)).sum()
}
pub fn dots(s: &Scene, b: &crate::fx::Batch) -> f32 {
    s.tris[b.tris.clone()]
        .iter()
        .map(|t| {
            let p = t.map(|i| s.v[i as usize]);
            (((p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y)) * 0.5).abs().min(76800.0)
        })
        .sum()
}

/// Paints a scene onto the picture; `apart` first gathers it on a sheet of its
/// own, which is then laid over the picture as the original does.
pub fn paint(scene: &Scene, dst: &mut Img, apart: Option<&mut Vec<u32>>) {
    if scene.batches.is_empty() {
        return;
    }
    let dots = load(scene);
    let rush = apart.is_some() && scene.batches.iter().any(|b| b.look.is_rush());
    let size = if rush { 1 } else { fx_lean::size(dots) };
    let t0 = std::time::Instant::now();
    if size == 1 {
        paint_full(scene, dst, apart, dots);
    } else {
        paint_lean(scene, dst, apart.is_some(), size);
    }
    fx_lean::took(size, dots, t0.elapsed().as_secs_f32() * 1000.0);
}
/// The same with what has the most dots painted `n` times smaller.
fn paint_lean(scene: &Scene, dst: &mut Img, apart: bool, n: usize) {
    let (w, h, ox) = (dst.w as usize, dst.h as usize, dst.ox as f32);
    // (a sheet of its own is small as a whole)
    for (run, how) in fx_lean::runs(scene, apart) {
        if how == How::Sharp {
            let part = Scene { v: scene.v.clone(), tris: scene.tris.clone(), batches: scene.batches[run].to_vec(), ..Default::default() };
            paint_full(&part, dst, None, load(&part));
            continue;
        }
        let part = fx_lean::shrunk(scene, run, n, ox, if apart { None } else { Some(how) });
        let mut sheet = Img::new((w / n + 2) as i32, (h / n + 2) as i32);
        sheet.ox = 0;
        if how == How::Change {
            let sw = sheet.w as usize;
            for (i, p) in sheet.px.iter_mut().enumerate() {
                *p = dst.px[(i / sw * n + n / 2).min(h - 1) * w + (i % sw * n + n / 2).min(w - 1)] & 0x00ff_ffff;
            }
        }
        let was = if how == How::Change { sheet.px.clone() } else { vec![] };
        paint_full(&part, &mut sheet, None, load(&part));
        if how == How::Sheet {
            enlarge(&sheet.px, n, &mut dst.px, w, |d, s| crate::fx_quick::lay_ready(d, s, false));
            continue;
        }
        let less = |a: u32, b: u32| (0..3).map(|i| (a >> (8 * i) & 255).saturating_sub(b >> (8 * i) & 255) << (8 * i)).sum::<u32>();
        // What is still seen of the picture, and what came to it or went.
        let left = |s: u32, w: u32| (0..3).map(|i| (((w >> (8 * i) & 255) * (255 - (s >> 24)) + 127) / 255) << (8 * i)).sum::<u32>();
        let more: Vec<u32> = sheet.px.iter().zip(&was).map(|(s, w)| s & 0xff00_0000 | less(*s, left(*s, *w))).collect();
        let gone: Vec<u32> = sheet.px.iter().zip(&was).map(|(s, w)| less(left(*s, *w), *s)).collect();
        if more.iter().any(|p| *p != 0) {
            enlarge(&more, n, &mut dst.px, w, |d, s| crate::fx_quick::lay_ready(d, s, false));
        }
        if gone.iter().any(|p| *p != 0) {
            enlarge(&gone, n, &mut dst.px, w, |d, s| *d = *d & 0xff00_0000 | less(*d, s));
        }
    }
}
fn paint_full(scene: &Scene, dst: &mut Img, apart: Option<&mut Vec<u32>>, dots: f32) {
    let (w, h) = (dst.w as usize, dst.h as usize);
    // Effects are placed in the middle zone of a wider picture.
    let ox = dst.ox as f32;
    let hands = if dots > 6000.0 { crate::crew::hands() } else { 1 };
    // Low strips, handed out in turn, keep all helpers busy.
    let tall = if hands == 1 { h } else { (h / 15).clamp(3, STRIP) };
    let done = |d: &mut [u32], sheet: Option<&mut [u32]>, y: usize| match sheet {
        None => rows(scene, d, w, y as i32, ox),
        Some(s) => {
            s.fill(0);
            rows(scene, s, w, y as i32, ox);
            for (d, s) in d.iter_mut().zip(s.iter()) {
                if *s != 0 {
                    put_sheet(d, *s);
                }
            }
        }
    };
    let mut parts: Vec<Strip> = vec![];
    match apart {
        None => parts.extend(dst.px.chunks_mut(tall * w).enumerate().map(|(i, d)| (i * tall, d, None))),
        Some(s) => {
            s.resize(w * h, 0);
            parts.extend(dst.px.chunks_mut(tall * w).zip(s.chunks_mut(tall * w)).enumerate().map(|(i, (d, s))| (i * tall, d, Some(s))));
        }
    }
    if hands == 1 {
        for (y, d, s) in parts {
            done(d, s, y);
        }
        return;
    }
    let work = std::sync::Mutex::new(parts);
    let run = || loop {
        let Some((y, d, s)) = work.lock().unwrap().pop() else { break };
        done(d, s, y);
    };
    crate::crew::all(&run);
}
/// Films a scene anew on a sheet, but only these columns and rows of it.
pub fn paint_only(scene: &Scene, dst: &mut Img, [cols, lines]: &[Vec<std::ops::Range<i32>>; 2]) {
    let w = dst.w as usize;
    let line = |y: i32| lines.iter().any(|r| r.contains(&y));
    crate::water::strips(&mut dst.px, w, |y0, part| {
        // (a strip is cut where rows begin or end that nobody sees)
        let n = (part.len() / w) as i32;
        let mut y = 0;
        while y < n {
            let end = (y..n).find(|k| line(y0 + k) != line(y0 + y)).unwrap_or(n);
            if line(y0 + y) {
                let part = &mut part[y as usize * w..end as usize * w];
                for c in cols {
                    part.chunks_mut(w).for_each(|r| r[c.start as usize..c.end as usize].fill(0));
                    rows_in(scene, part, w, y0 + y, 0.0, c.clone());
                }
            }
            y = end;
        }
    });
}
/// So many rows are painted at a time by one of the helpers.
pub const STRIP: usize = 16;
/// Adds a scene to a square sheet `size` dots wide, whose middle is
/// the scene's and which shows `half` units each way.
pub fn film(scene: &mut Scene, px: &mut [u32], size: usize, half: f32) {
    let (k, mid) = (size as f32 / 2.0 / half, size as f32 / 2.0);
    for v in &mut scene.v {
        (v.x, v.y) = ((v.x - crate::fx::MIDDLE.0) * k + mid, (v.y - crate::fx::MIDDLE.1) * k + mid);
    }
    if !scene.batches.is_empty() {
        crate::water::strips(px, size, |y0, part| rows(scene, part, size, y0, 0.0));
    }
}
/// Paints a scene in which some pieces are veils larger than the view, hardly
/// there and without any edge (FFVI's falling snow: 250 of them): those are
/// painted at a quarter of the size and enlarged smoothly.
pub fn paint_veiled(scene: &Scene, dst: &mut Img) {
    let broad = |t: &[u32; 3]| {
        let p = t.map(|i| scene.v[i as usize]);
        ((p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y)).abs() > 20_000.0
    };
    let mut parts = [Scene::default(), Scene::default()];
    for (k, part) in parts.iter_mut().enumerate() {
        let size = if k == 0 { 0.25 } else { 1.0 };
        part.v = scene.v.iter().map(|v| V { x: v.x * size, y: v.y * size, ..*v }).collect();
        for b in &scene.batches {
            let from = part.tris.len();
            part.tris.extend(scene.tris[b.tris.clone()].iter().filter(|t| broad(t) == (k == 0)));
            if part.tris.len() > from {
                part.batches.push(crate::fx::Batch { look: b.look.clone(), tris: from..part.tris.len(), key: b.key });
            }
        }
    }
    let [far, near] = parts;
    if !far.batches.is_empty() {
        let (w, h) = (dst.w as usize, dst.h as usize);
        let (sw, sh) = (w / 4 + 2, h / 4 + 2);
        let mut small = vec![0u32; sw * sh];
        rows(&far, &mut small, sw, 0, dst.ox as f32 / 4.0);
        enlarge(&small, 4, &mut dst.px, w, |d, s| crate::fx_quick::lay_ready(d, s, false));
    }
    paint(&near, dst, Some(&mut Vec::new()));
}
/// Lays a sheet painted `n` times smaller over a picture, smoothly.
fn enlarge(small: &[u32], n: usize, dst: &mut [u32], w: usize, lay: impl Fn(&mut u32, u32) + Sync) {
    let sw = w / n + 2;
    // Dot middles: a small dot's lies in the middle of its own.
    let place = |i: usize| {
        let f = (i * 2 + 1).saturating_sub(n);
        (f / (2 * n), (f % (2 * n) * 128 / n) as u32)
    };
    crate::water::strips(dst, w, |y0, part| {
        let mut line = vec![0u32; sw];
        for (j, row) in part.chunks_mut(w).enumerate() {
            let (y, ky) = place(y0 as usize + j);
            let (up, low) = (&small[y * sw..][..sw], &small[(y + 1) * sw..][..sw]);
            let mut any = false;
            for ((l, a), b) in line.iter_mut().zip(up).zip(low) {
                *l = lerp(*a, *b, ky);
                any |= *l != 0;
            }
            if !any {
                continue;
            }
            for (x, d) in row.iter_mut().enumerate() {
                let (x, kx) = place(x);
                let (a, b) = (line[x], line[x + 1]);
                let c = if a == b { a } else { lerp(a, b, kx) };
                if c != 0 {
                    lay(d, c);
                }
            }
        }
    });
}
/// Films a scene on an empty sheet. Pictures that are drawn two and a half
/// times as large as they are, or more, have nothing finer to show: many of them over
/// one another are painted at a quarter of the size and enlarged.
pub fn paint_film(scene: &Scene, dst: &mut Img) {
    let (w, h) = (dst.w as usize, dst.h as usize);
    let soft = |b: &crate::fx::Batch| {
        let l = &b.look;
        let adds = match l.blend {
            Blend::Glow => true,
            Blend::Over => false,
            _ => return None,
        };
        if l.keeps_alpha || l.rush.is_some() || l.rim.is_some() || l.cut > 0.0 || l.pixel > 0.0 || l.steps > 0.0 || l.alpha_steps > 0.0 {
            return None;
        }
        // Dots on the screen, and how many of each picture's lie under them.
        let (mut all, mut of) = (0.0, [0.0; 3]);
        let pics = [(&l.tex, l.tile), (&l.mask, l.mask_tile), (&l.noise, l.noise_tile)];
        if pics.iter().any(|(t, _)| t.as_ref().is_some_and(|t| !t.smooth)) {
            return None;
        }
        for t in &scene.tris[b.tris.clone()] {
            let p = t.map(|i| scene.v[i as usize]);
            let half = |a: f32, b: f32, c: f32, d: f32| (a * d - b * c).abs() * 0.5;
            all += half(p[1].x - p[0].x, p[1].y - p[0].y, p[2].x - p[0].x, p[2].y - p[0].y);
            let part = half(p[1].u - p[0].u, p[1].v - p[0].v, p[2].u - p[0].u, p[2].v - p[0].v);
            for (n, (t, tile)) in of.iter_mut().zip(&pics) {
                *n += t.as_ref().map_or(0.0, |t| part * (tile[0] * tile[1]).abs() * (t.levels[0].0 * t.levels[0].1) as f32);
            }
        }
        if of.iter().any(|n| n * 7.0 > all) {
            return None;
        }
        (all > 20_000.0).then_some(adds)
    };
    let kinds: Vec<Option<bool>> = scene.batches.iter().map(soft).collect();
    // (the film keeps its cover: smaller only as a whole)
    let all = load(scene);
    let size = fx_lean::size(all);
    let t0 = std::time::Instant::now();
    if size > 1 {
        paint_lean(scene, dst, true, size);
        return fx_lean::took(size, all, t0.elapsed().as_secs_f32() * 1000.0);
    }
    let mut from = 0;
    while from < kinds.len() {
        let to = (from..kinds.len()).find(|k| kinds[*k] != kinds[from]).unwrap_or(kinds.len());
        let size = if kinds[from].is_some() { 0.25 } else { 1.0 };
        let part = Scene {
            v: scene.v.iter().map(|v| V { x: v.x * size, y: v.y * size, ..*v }).collect(),
            tris: scene.tris.clone(),
            batches: scene.batches[from..to].to_vec(),
            ..Default::default()
        };
        if let Some(adds) = kinds[from] {
            let mut small = Img::new((w / 4 + 2) as i32, (h / 4 + 2) as i32);
            small.ox = 0;
            paint_full(&part, &mut small, None, load(&part));
            enlarge(&small.px, 4, &mut dst.px, w, |d, s| crate::fx_quick::lay_ready(d, s, adds));
        } else {
            paint_full(&part, dst, None, load(&part));
        }
        from = to;
    }
    fx_lean::took(1, all, t0.elapsed().as_secs_f32() * 1000.0);
}
#[inline(always)]
pub fn put_sheet(d: &mut u32, s: u32) {
    let i = 256 - ((s >> 24) + (s >> 31));
    let o = *d;
    let rb = (((o & 0xff00ff) * i) >> 8) & 0xff00ff;
    let g = (((o & 0xff00) * i) >> 8) & 0xff00;
    let add = |sh: u32| (((rb | g) >> sh & 255) + (s >> sh & 255)).min(255) << sh;
    *d = 0xff000000 | add(16) | add(8) | add(0);
}

/// Colours every dot of a picture that isn't clear.
pub fn dye(px: &mut [u32], k: &Dye) {
    if *k == PLAIN {
        return;
    }
    // After the first step each colour only depends on its own value.
    let t: [[u32; 256]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|v| {
            let c = (v as f32 / 255.0 - k.invert).abs() * k.mul[i] + k.add[i];
            (c.clamp(0.0, 1.0) * 255.0) as u32
        })
    });
    let run: Option<Vec<[f32; 3]>> = (k.run.3 > 0.0).then(|| {
        (0..256)
            .map(|v| {
                let f = (v as f32 / 255.0 + k.run.2).rem_euclid(1.0);
                std::array::from_fn(|i| (k.run.0[i] + (k.run.1[i] - k.run.0[i]) * f) * 255.0)
            })
            .collect()
    });
    let alpha = (k.mul[3].clamp(0.0, 1.0) * 256.0) as u32;
    let rim = [0, 1, 2].map(|i| (k.rim[i].clamp(0.0, 1.0) * 255.0) as u32);
    let rim_by = (k.rim[3].clamp(0.0, 1.0) * 255.0) as u32;
    for p in px {
        let c = *p;
        let a = c >> 24;
        if a == 0 {
            continue;
        }
        let mut q = [c >> 16 & 255, c >> 8 & 255, c & 255];
        // the original draws every outline in this one dark grey
        if q.iter().all(|v| v.abs_diff(24) < 3) {
            if rim_by > 0 {
                q = [0, 1, 2].map(|i| (q[i] * (255 - rim_by) + rim[i] * rim_by) / 255);
            }
        } else if k.hollow {
            *p = 0;
            continue;
        }
        if let Some(r) = &run {
            let to = r[((q[0] * 56 + q[1] * 181 + q[2] * 18) >> 8).min(255) as usize];
            q = [0, 1, 2].map(|i| (q[i] as f32 + (to[i] - q[i] as f32) * k.run.3).clamp(0.0, 255.0) as u32);
        }
        *p = ((a * alpha) >> 8) << 24 | t[0][q[0] as usize] << 16 | t[1][q[1] as usize] << 8 | t[2][q[2] as usize];
    }
}
/// Takes away the dots a picture is brightest at first (`Dissolve`).
pub fn melt(im: &mut Img, by: &Tex, left: f32) {
    let (w, h) = (im.w, im.h);
    for (i, p) in im.px.iter_mut().enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        if by.grey((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32) > left {
            *p = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The whole-number shading (`fx_quick`) against the plain one.
    #[test]
    fn quick_is_the_same() {
        let mut seed = 7u32;
        let mut dice = move |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 12) % n
        };
        let (mut worst, mut lean_most) = ((0.0, String::new()), (0.0, String::new()));
        for round in 0..400 {
            let mut pic = |smooth: bool, wrap: u8| {
                let (w, h) = ([16, 32, 48][dice(3) as usize], [16, 32][dice(2) as usize]);
                // soft, as the real ones are
                let (a, b, c) = (dice(9) as f32, dice(9) as f32, dice(9) as f32);
                let px = (0..w * h)
                    .map(|i| {
                        let (x, y) = ((i % w) as f32 / w as f32 * 6.28, (i / w) as f32 / h as f32 * 6.28);
                        let f = |p: f32| ((p + x + y.sin()).sin() * 120.0 + 128.0) as u32;
                        f(a) << 24 | f(b) << 16 | f(c) << 8 | f(a + b)
                    })
                    .collect();
                Arc::new(Tex { levels: vec![(w, h, px)], smooth, wrap: [wrap; 2] })
            };
            let (t, m, n) = (pic(round % 2 == 0, (round % 3) as u8), pic(true, 0), pic(true, 0));
            let mut keys = vec![];
            for k in [
                "MASK",
                "NOISE",
                "SCALE_WITH_ALPHA",
                "PREMULTIPLYALPHA",
                "SCROLL",
                "MASK_SCROLL",
                "CUTOFF",
                "PIXELATE",
                "ALPHA_EDGE",
                "COLOR_REDUCTION",
                "ALPHA_REDUCTION",
                "DISSOLVE",
                "SUBTRACT",
                "POLAR",
            ] {
                if dice(4) == 0 {
                    keys.push(k);
                }
            }
            let (src, dst) = [(5, 1), (1, 10), (5, 10), (3, 1), (2, 1), (0, 6)][dice(6) as usize];
            let mut f = |lo: f32, hi: f32| lo + (hi - lo) * dice(1000) as f32 / 1000.0;
            let look = json!({"tex": ["t"], "mask": ["m"], "noise": ["n"], "keys": keys, "_Src": src, "_Dst": dst, "_NoiseScale": f(0.0, 0.3), "_TileX": f(0.5, 2.0), "_TileY": f(0.5, 2.0),
                "_BaseScrollX": f(-1.0, 1.0), "_MaskScrollY": f(-1.0, 1.0), "_NTileX": f(0.5, 2.0), "_NoiseScrollX": f(-1.0, 1.0), "_MOffsetX": f(-1.0, 1.0), "_Emission": f(0.0, 2.5), "_CutOffThreshold": f(0.0, 0.2), "_AEmission": f(0.0, 2.0), "_FlipX": (round % 7 == 0) as u8, "_AlphaEdgeMin": f(0.0, 0.3), "_AlphaEdgeMax": f(0.4, 1.0), "_AlphaEdgeColor": [f(0.0, 1.0), f(0.0, 1.0), f(0.0, 2.0)], "_Edge": f(0.3, 1.0)});
            let mut l = Look::read(&look, &mut |k, _| {
                Some(
                    [&t, &m, &n][match k {
                        "t" => 0,
                        "m" => 1,
                        _ => 2,
                    }]
                    .clone(),
                )
            });
            l.set(&[], f(0.0, 5.0));
            let one = [f(0.2, 1.0), f(0.2, 1.0), f(0.2, 1.0), if round % 5 == 0 { f(0.02, 0.1) } else { f(0.2, 1.0) }];
            let mut v = || V {
                x: f(-20.0, 84.0),
                y: f(-20.0, 84.0),
                u: f(-1.0, 2.0),
                v: f(-1.0, 2.0),
                c: if round % 4 == 0 { [f(0.0, 1.0), f(0.0, 1.0), f(0.0, 1.0), f(0.0, 1.0)] } else { one },
            };
            let p = [v(), v(), v()];
            let paint = |slowly: bool| {
                let extra = if slowly { None } else { l.extra() };
                let mut d: Vec<u32> = (0..64 * 64u32).map(|i| 0xff00_0000 | i.wrapping_mul(0x010203) & 0x7f7f7f).collect();
                tri::<false>(&l, &t, p, &mut d, 64, (0, 64), &(0..64), extra.as_ref());
                d
            };
            let (a, b) = (paint(true), paint(false));
            let off = |s: u32| a.iter().zip(&b).map(|(a, b)| (a >> s & 255).abs_diff(b >> s & 255)).sum::<u32>() as f32;
            // Many thin layers lie over one another: none may lean to one side.
            let lean = |s: u32| a.iter().zip(&b).map(|(a, b)| (a >> s & 255) as i32 - (b >> s & 255) as i32).sum::<i32>().abs() as f32 / a.len() as f32;
            let leans = lean(0).max(lean(8)).max(lean(16));
            // (light squared shows the mask's smaller copies more)
            if leans > lean_most.0 && !matches!(l.blend, Blend::Any(..)) && !l.polar && l.pixel == 0.0 && l.steps == 0.0 && l.alpha_steps == 0.0 && l.cut == 0.0
            {
                lean_most = (leans, format!("{round} {} {look}", p[0].c[3]));
            }
            let mean = (off(0) + off(8) + off(16) + off(24)) / 4.0 / a.len() as f32;
            // (at the border of a square or a step the next one may be picked)
            let mean = if l.polar || l.pixel > 0.0 || l.steps > 0.0 || l.alpha_steps > 0.0 { mean / 5.0 } else { mean };
            if mean > worst.0 {
                worst = (mean, format!("{round} {look}"));
            }
        }
        // (sharp pictures may pick the dot beside, right on its edge)
        assert!(lean_most.0 < 0.35, "leans by {lean_most:?}");
        assert!(worst.0 < 0.6, "off by {} on average: {}", worst.0, worst.1);
    }

    /// Laid on a clear sheet first, a piece comes to the same as laid directly.
    #[test]
    fn a_sheet_is_the_same() {
        let px = (0..32 * 32u32).map(|i| (i * 7 % 256) << 24 | (i * 5 % 256) << 16 | (i * 3 % 256) << 8 | (i * 11 % 256)).collect();
        let t = Arc::new(Tex { levels: vec![(32, 32, px)], smooth: false, wrap: [0; 2] });
        for (src, dst) in [(5, 1), (1, 10), (5, 10), (1, 1), (3, 1), (6, 1), (10, 1), (0, 1), (0, 10)] {
            for (k, bright) in [(0, 0.5), (1, 1.0), (2, 3.0)] {
                let l = Look::read(&json!({"tex": ["t"], "_Src": src, "_Dst": dst, "_Emission": bright, "keys": []}), &mut |_, _| Some(t.clone()));
                let v = |x: f32, y: f32| V { x, y, u: x / 32.0, v: y / 32.0, c: [0.9, 0.6, 0.3, [1.0, 0.7, 0.3][k]] };
                let p = [v(0.0, 0.0), v(64.0, 0.0), v(0.0, 64.0)];
                let back = |i: u32| 0xff00_0000 | i.wrapping_mul(0x01_0b07) & 0x7f7f7f;
                let mut direct: Vec<u32> = (0..32 * 32).map(back).collect();
                let bare = direct.clone();
                tri::<false>(&l, &t, p, &mut direct, 32, (0, 32), &(0..32), l.extra().as_ref());
                let s = l.for_sheet().expect("it can be laid on a sheet");
                for slowly in [false, true] {
                    let mut sheet = vec![0; 32 * 32];
                    let extra = if slowly { None } else { s.extra() };
                    tri::<false>(&s, &t, p, &mut sheet, 32, (0, 32), &(0..32), extra.as_ref());
                    let mut to = bare.clone();
                    to.iter_mut().zip(sheet).for_each(|(d, s)| crate::fx_quick::lay_ready(d, s, false));
                    let far =
                        (0..32 * 32).map(|i| [0, 8, 16].map(|c| (direct[i] >> c & 255).abs_diff(to[i] >> c & 255)).into_iter().max().unwrap()).max().unwrap();
                    assert!(far <= 3, "({src}, {dst}) at {bright}: {far} off, slowly {slowly}");
                }
            }
        }
    }
    /// How long a dot of each kind takes: `cargo test --profile fast dot_pace -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn dot_pace() {
        let pic = |smooth: bool, n: i32| {
            Arc::new(Tex { levels: vec![(n, n, (0..n * n).map(|i| (i as u32).wrapping_mul(2_654_435_761) | 0x4000_0000).collect())], smooth, wrap: [0; 2] })
        };
        for (name, smooth, keys, flags) in [
            ("sharp picture", false, vec![], (5, 1)),
            ("soft picture", true, vec![], (5, 1)),
            ("soft, masked", true, vec!["MASK"], (5, 1)),
            ("sharp, masked, pushed", false, vec!["MASK", "NOISE"], (5, 1)),
            ("soft, masked, pushed", true, vec!["MASK", "NOISE"], (5, 1)),
            ("the same, clear first", true, vec!["MASK", "NOISE", "PREMULTIPLYALPHA"], (1, 10)),
            ("rim, coarse, steps", false, vec!["MASK", "NOISE", "PIXELATE", "ALPHA_EDGE", "COLOR_REDUCTION"], (1, 10)),
            ("dissolving, pushed", true, vec!["NOISE", "DISSOLVE"], (5, 10)),
            ("polar, pushed", true, vec!["NOISE", "POLAR"], (5, 1)),
        ] {
            let (t, m) = (pic(smooth, 256), pic(smooth, 256));
            let l = Look::read(
                &json!({"tex": ["t"], "mask": ["m"], "noise": ["m"], "keys": keys, "_Src": flags.0, "_Dst": flags.1, "_NoiseScale": 0.1}),
                &mut |k, _| Some(if k == "t" { t.clone() } else { m.clone() }),
            );
            let v = |x: f32, y: f32| V { x, y, u: x / 256.0, v: y / 256.0, c: [0.9, 0.8, 0.7, 0.6] };
            let mut d = vec![0xff20_3040u32; 320 * 240];
            let time = |slow: bool, d: &mut [u32]| {
                let extra = if slow { None } else { l.extra() };
                let n = if slow { 10 } else { 100 };
                let t0 = std::time::Instant::now();
                for _ in 0..n {
                    tri::<false>(&l, &t, [v(0.0, 0.0), v(640.0, 0.0), v(0.0, 480.0)], d, 320, (0, 240), &(0..320), extra.as_ref());
                }
                t0.elapsed().as_nanos() as f32 / n as f32 / d.len() as f32
            };
            println!("{name:24} {:5.1} ns a dot, {:5.1} in floating point", time(false, &mut d), time(true, &mut d));
        }
    }
}
