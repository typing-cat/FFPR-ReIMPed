//! How a part of an effect is painted: what its material says of blending,
//! colours, sheets and melting.
use super::tex::*;
use crate::fx::quick::{floor, Extra, Lay, More, Quick, Second, Wane};
use serde_json::Value;
use std::sync::Arc;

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
pub(super) enum Fade {
    Times,
    Dissolve,
    Subtract,
}

/// One material with all of its settings.
#[derive(Clone)]
pub struct Look {
    pub(super) tex: Option<Arc<Tex>>,
    pub(super) name: String,
    pub(super) mask: Option<Arc<Tex>>,
    pub(super) noise: Option<Arc<Tex>>,
    pub queue: i32,
    pub(super) blend: Blend,
    pub(super) keeps_alpha: bool,
    /// The alpha that is there gathers the cover, however the colour is laid.
    pub(super) covers: bool,
    pub(super) fade: Fade,
    pub(super) pixel: f32,
    pub(super) noise_scale: f32,
    pub(super) noise_off: [f32; 2],
    pub(super) noise_tile: [f32; 2],
    pub(super) noise_run: [f32; 2],
    /// The picture is laid round a middle (`POLAR_ON`).
    pub(super) polar: bool,
    /// Left for right (`_FlipX`).
    pub(super) turned: bool,
    pub(super) by_alpha: bool,
    pub(super) scroll: bool,
    pub(super) run: [f32; 2],
    pub(super) off: [f32; 2],
    pub(super) tile: [f32; 2],
    pub(super) mask_scrolls: bool,
    pub(super) mask_run: [f32; 2],
    pub(super) mask_off: [f32; 2],
    pub(super) mask_tile: [f32; 2],
    pub(super) glow: f32,
    pub(super) alpha: f32,
    pub(super) edge: f32,
    pub(super) keep: f32,
    pub(super) rim: Option<(f32, f32, [f32; 3])>,
    pub(super) cut: f32,
    pub(super) steps: f32,
    pub(super) alpha_steps: f32,
    pub(super) premul: bool,
    /// The colour is held to full brightness before that.
    pub(super) held: bool,
    pub(super) ramp: Option<Ramp>,
    /// Nothing shows where the cover is zero.
    pub(super) needs_cover: bool,
    pub(super) clock: Option<f32>,
    pub(super) cull: i32,
    pub(super) rush: Option<Rush>,
}

/// Its brightness, running on with time, picks a colour from a strip
/// (`GRADIENT_TEX_ON`), and some of a set colour is mixed in.
#[derive(Clone)]
pub(super) struct Ramp {
    pub(super) strip: Arc<Tex>,
    pub(super) by: f32,
    pub(super) speed: f32,
    pub(super) other: [f32; 3],
    pub(super) at: f32,
}
/// The field rushing towards one point, whiter and clearer as it goes.
#[derive(Clone, Copy)]
pub(super) struct Rush {
    pub(super) to: [f32; 2],
    pub(super) far: f32,
    pub(super) white: f32,
    pub(super) cover: f32,
}

pub(super) type Load<'a> = dyn FnMut(&str, Option<&dyn Fn([u8; 4]) -> [u8; 4]>) -> Option<Arc<Tex>> + 'a;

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
    pub(super) fn extra(&self) -> Option<Extra> {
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
    pub(super) fn quick<'a>(&'a self, extra: &'a Extra, tex: &'a Tex, level: usize, same: bool) -> Quick<'a> {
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
    pub(super) fn aim<'a>(&'a self, q: &mut Quick<'a>, by: f32, (ux, vx): (f32, f32), cs: &[(f32, f32); 4]) -> Option<[Place; 3]> {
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
    pub(super) fn start(
        &self,
        q: &mut Quick,
        all: &[Place; 3],
        n: usize,
        (u, v): (f32, f32),
        (ux, vx): (f32, f32),
        c: &[f32; 4],
    ) -> Option<((i32, i32), (i32, i32))> {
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
    pub(super) fn shade<const PLAIN: bool>(&self, tex: &Tex, level: usize, mut u: f32, mut v: f32, c: &[f32; 4]) -> Option<[f32; 4]> {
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
