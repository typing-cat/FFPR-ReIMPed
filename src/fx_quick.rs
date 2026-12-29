//! The common kind of effect dot in whole numbers: a picture in one colour,
//! laid down in one of the usual ways. `fx_paint` shades everything else.
use crate::fx_paint::Tex;

/// How a dot is laid over what is there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lay {
    /// alpha, one
    Glow,
    /// one, one minus alpha
    Over,
    /// the same, the colour first made as clear as its alpha says
    OverOwn,
    /// alpha, one minus alpha
    Mix,
}
pub struct Quick<'a> {
    pub tex: &'a Tex,
    pub level: usize,
    pub lay: Lay,
    /// Red, green, blue and cover, 256 being all of it.
    pub by: [u32; 4],
    /// The alpha that is there stays.
    pub keeps: bool,
    /// Nothing shows where the cover is zero.
    pub needs_cover: bool,
    /// What only some materials have.
    pub more: Option<More<'a>>,
}
/// A second picture laid over the same triangle.
#[derive(Clone, Copy)]
pub struct Second<'a> {
    pub tex: &'a Tex,
    pub level: usize,
    /// Its place at the row's first dot and how it goes on, as the first one's.
    pub at: (i32, i32),
    pub step: (i32, i32),
    /// How many of those a whole of the triangle's own places is.
    pub by: [f32; 2],
}
impl Second<'_> {
    /// Its place at a row's dot, read so far away from it (a coarse square's corner).
    #[inline(always)]
    fn place(&self, n: i32, away: (f32, f32)) -> (i32, i32) {
        (
            self.at.0.wrapping_add(self.step.0.wrapping_mul(n)).wrapping_add((away.0 * self.by[0]) as i32),
            self.at.1.wrapping_add(self.step.1.wrapping_mul(n)).wrapping_add((away.1 * self.by[1]) as i32),
        )
    }
}
/// What the cover does before a dot is laid down.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Wane {
    #[default]
    Times,
    Subtract,
    /// The edge (256ths) over which it goes, and how much is kept (256ths).
    Dissolve(u32, u32),
}
/// What one material needs beyond a picture in a colour; the same for all of
/// its triangles.
#[derive(Clone, Default)]
pub struct Extra {
    /// The clearer the dot, the more it is pushed (`SCALE_WITH_ALPHA`).
    pub by_alpha: bool,
    /// Dots below this cover are left out.
    pub cut: u32,
    /// The colour is first made as clear as its cover.
    pub own: bool,
    /// And held to full brightness before that.
    pub held: bool,
    /// The alpha there gathers the cover.
    pub covers: bool,
    /// Any other way of laying it down: what it and what is there are taken by.
    pub any: Option<(u8, u8)>,
    pub wane: Wane,
    /// 256ths of the cover before the colour's own.
    pub cover: u32,
    /// By the cover: how much of the picture's colour is left (of 256) beside this one.
    pub rim: Option<(Box<[u16; 256]>, [u32; 3])>,
    /// Colour and cover in few steps, from values up to twice the full.
    pub steps: Option<Box<[u8; 512]>>,
    pub alpha_steps: Option<Box<[u8; 512]>>,
    /// Shown in so many coarse squares.
    pub pixel: f32,
    /// Laid round a middle.
    pub polar: bool,
}
#[derive(Clone, Copy)]
pub struct More<'a> {
    pub extra: &'a Extra,
    /// The colour stays the same all over the triangle.
    pub same: bool,
    /// How the colour changes from dot to dot (4096ths of `by`).
    pub by_step: [i32; 4],
    /// Its red is the cover's share.
    pub mask: Option<Second<'a>>,
    /// Its red and green push the places of the others about.
    pub noise: Option<Second<'a>>,
    /// How far, for the picture and for the mask (for one step of 510).
    pub push: [(i32, i32); 2],
    /// Where in the picture before anything is done to it, and its change.
    pub plain: [(f32, f32); 2],
    /// From there to the first picture's dots: times this, plus that.
    pub to_dots: [(f32, f32); 2],
}

/// Two values side by side, each times something up to 255, over 255.
#[inline(always)]
fn over_255(t: u32) -> u32 {
    let t = t + 0x0080_0080;
    (t + (t >> 8 & 0x00ff_00ff)) >> 8 & 0x00ff_00ff
}
/// A value times `k` 256ths, made as clear as `a` says, at most 255.
#[inline(always)]
fn clear(v: u32, k: u32, a: u32) -> u32 {
    ((((v * k + 128) >> 8) * a + 127) / 255).min(255)
}
/// Two sums side by side, neither above 255.
#[inline(always)]
fn full(x: u32) -> u32 {
    let o = x & 0x0100_0100;
    (x | (o - (o >> 8))) & 0x00ff_00ff
}

/// Lays a dot that is already as clear as it should be over another, or adds
/// its light.
#[inline(always)]
pub fn lay_ready(d: &mut u32, s: u32, adds: bool) {
    let i = if adds { 255 } else { 255 - (s >> 24) };
    let (rb, ag) = (*d & 0x00ff_00ff, *d >> 8 & 0x00ff_00ff);
    *d = full((s & 0x00ff_00ff) + over_255(rb * i)) | full((s >> 8 & 0x00ff_00ff) + over_255(ag * i)) << 8;
}

impl Quick<'_> {
    /// Paints a row; `at` and `step` are the place in the picture and how it
    /// goes on from dot to dot, in 65536ths of its dots.
    pub fn row(&self, dst: &mut [u32], at: (i32, i32), step: (i32, i32)) {
        if let Some(more) = &self.more {
            return self.rich(more, dst, at, step);
        }
        match (self.tex.smooth(), self.lay) {
            (true, Lay::Glow) => self.run::<true, 0>(dst, at, step),
            (true, Lay::Over) => self.run::<true, 1>(dst, at, step),
            (true, Lay::OverOwn) => self.run::<true, 2>(dst, at, step),
            (true, Lay::Mix) => self.run::<true, 3>(dst, at, step),
            (false, Lay::Glow) => self.run::<false, 0>(dst, at, step),
            (false, Lay::Over) => self.run::<false, 1>(dst, at, step),
            (false, Lay::OverOwn) => self.run::<false, 2>(dst, at, step),
            (false, Lay::Mix) => self.run::<false, 3>(dst, at, step),
        }
    }
    #[inline(always)]
    fn run<const SMOOTH: bool, const LAY: u8>(&self, dst: &mut [u32], (mut u, mut v): (i32, i32), (du, dv): (i32, i32)) {
        let pic = self.tex.picture(self.level);
        let [kr, kg, kb, ka] = self.by;
        let white = kr == 256 && kg == 256 && kb == 256 && ka <= 256;
        for d in dst {
            let s = if SMOOTH { pic.between(u, v) } else { pic.dot(u >> 16, v >> 16) };
            u = u.wrapping_add(du);
            v = v.wrapping_add(dv);
            if s == 0 {
                continue;
            }
            let whole = (((s >> 24) * ka + 128) >> 8).min(2040);
            let a = whole.min(255);
            if a == 0 && self.needs_cover {
                continue;
            }
            let (rb, g) = if white {
                (s & 0x00ff_00ff, s >> 8 & 255)
            } else {
                if LAY == 2 {
                    // (made clearer before it is held to full brightness)
                    (clear(s >> 16 & 255, kr, whole) << 16 | clear(s & 255, kb, whole), clear(s >> 8 & 255, kg, whole))
                } else {
                    (one(s >> 16 & 255, kr) << 16 | one(s & 255, kb), one(s >> 8 & 255, kg))
                }
            };
            let ag = a << 16 | g;
            let (drb, dag) = (*d & 0x00ff_00ff, *d >> 8 & 0x00ff_00ff);
            let i = 255 - a;
            let (nrb, nag) = match LAY {
                0 => (drb + over_255(rb * a), dag + over_255(ag * a)),
                1 => (rb + over_255(drb * i), ag + over_255(dag * i)),
                2 if white => (over_255(rb * a) + over_255(drb * i), (a << 16 | over_255(g * a)) + over_255(dag * i)),
                2 => (rb + over_255(drb * i), ag + over_255(dag * i)),
                _ => (over_255(rb * a) + over_255(drb * i), over_255(ag * a) + over_255(dag * i)),
            };
            let new = full(nrb) | full(nag) << 8;
            *d = if self.keeps { new & 0x00ff_ffff | *d & 0xff00_0000 } else { new };
        }
    }
    fn rich(&self, m: &More, dst: &mut [u32], (mut u, mut v): (i32, i32), (du, dv): (i32, i32)) {
        let x = m.extra;
        let pic = self.tex.picture(self.level);
        let smooth = self.tex.smooth();
        let noise = m.noise.map(|n| (n.tex.picture(n.level), n.tex.smooth(), n));
        let mask = m.mask.map(|n| (n.tex.picture(n.level), n.tex.smooth(), n));
        let mut by = self.by.map(|v| (v << 12) as i32);
        let mut k = self.by;
        // Coarse squares: which one the dot is in, and the one before it.
        let coarse = x.pixel > 0.0;
        let mut last = (i32::MIN, i32::MIN);
        let (mut s, mut veil, mut hidden) = (0, 255, false);
        for (n, d) in dst.iter_mut().enumerate() {
            let n = n as i32;
            if !m.same {
                k = std::array::from_fn(|i| (by[i].max(0) >> 12) as u32);
                by = std::array::from_fn(|i| by[i].wrapping_add(m.by_step[i]));
            }
            let mut fresh = true;
            let (mut u1, mut v1) = (u, v);
            // How many dots of the row away a place counts as.
            let mut away = (0.0, 0.0);
            if coarse {
                let at = (m.plain[0].0 + m.plain[1].0 * n as f32, m.plain[0].1 + m.plain[1].1 * n as f32);
                let cell = (floor(at.0 * x.pixel), floor(at.1 * x.pixel));
                fresh = cell != last || !m.same && x.by_alpha;
                last = cell;
                if fresh {
                    away = (cell.0 as f32 / x.pixel - at.0, cell.1 as f32 / x.pixel - at.1);
                    u1 = u1.wrapping_add((away.0 * m.to_dots[0].0) as i32);
                    v1 = v1.wrapping_add((away.1 * m.to_dots[0].1) as i32);
                }
            }
            u = u.wrapping_add(du);
            v = v.wrapping_add(dv);
            if fresh {
                let mut push = (0, 0);
                if let Some((p, smooth, s)) = &noise {
                    let at = s.place(n, away);
                    let t = read(p, *smooth, at.0, at.1);
                    push = ((t >> 16 & 255) as i32 * 2 - 255, (t >> 8 & 255) as i32 * 2 - 255);
                    if x.by_alpha {
                        let left = 256 - (k[3] as i32).min(256);
                        push = (push.0 * left >> 8, push.1 * left >> 8);
                    }
                    (u1, v1) = (u1.wrapping_add(push.0 * m.push[0].0), v1.wrapping_add(push.1 * m.push[0].1));
                }
                if let Some((p, smooth, s)) = &mask {
                    let at = s.place(n, away);
                    veil = read(p, *smooth, at.0.wrapping_add(push.0 * m.push[1].0), at.1.wrapping_add(push.1 * m.push[1].1)) >> 16 & 255;
                }
                hidden = veil == 0 && self.needs_cover;
                if !hidden {
                    if x.polar {
                        // round and outward instead of across and up
                        let at = (m.plain[0].0 + m.plain[1].0 * n as f32 + away.0, m.plain[0].1 + m.plain[1].1 * n as f32 + away.1);
                        let pushed = (push.0 as f32 * m.push[0].0 as f32 / m.to_dots[0].0, push.1 as f32 * m.push[0].1 as f32 / m.to_dots[0].1);
                        let (a, b) = ((at.0 + pushed.0) * 2.0 - 1.0, (at.1 + pushed.1) * 2.0 - 1.0);
                        let (a, b) = (turn(b, a), (a * a + b * b).sqrt());
                        (u1, v1) = ((a * m.to_dots[0].0 + m.to_dots[1].0) as i32, (b * m.to_dots[0].1 + m.to_dots[1].1) as i32);
                    }
                    s = read(&pic, smooth, u1, v1);
                }
            }
            if hidden {
                continue;
            }
            // The cover in 256ths of 255ths, so that thin veils keep theirs.
            let raw = ((s >> 24) * veil * x.cover + 127) / 255;
            let a = match x.wane {
                Wane::Times => ((raw >> 4) * k[3] + 2048) >> 12,
                Wane::Subtract => (raw + (k[3] * 255)).saturating_sub(256 * 255 - 128) >> 8,
                Wane::Dissolve(edge, keep) => {
                    let over = (raw + (k[3] * 255)).saturating_sub(256 * 255).min(256 * 255 * 8);
                    // (of 1024, over an edge that is itself a share of the cover)
                    let t = ((over << 10) / ((k[3] * edge * 255) >> 8).max(1)).min(1024);
                    let soft = (t * t >> 10) * (3072 - 2 * t) >> 10;
                    (soft * keep * 255 + (1 << 17)) >> 18
                }
            };
            // (a colour is made as clear as this, even beyond full)
            let whole = a.min(if x.wane == Wane::Times && !x.held { 2040 } else { 255 });
            let mut a = a.min(255);
            if a < x.cut || a == 0 && self.needs_cover {
                continue;
            }
            let (mut r, mut g, mut b) = (s >> 16 & 255, s >> 8 & 255, s & 255);
            if let Some((left, e)) = &x.rim {
                let t = left[(raw >> 8).min(255) as usize] as u32;
                let mix = |v: u32, e: u32| (v * t + e * (256 - t) + 128) >> 8;
                (r, g, b) = (mix(r, e[0]), mix(g, e[1]), mix(b, e[2]));
            }
            if x.steps.is_some() || x.alpha_steps.is_some() {
                let far = |v: u32, k: u32| (v * k + 128) >> 8;
                (r, g, b) = (far(r, k[0]), far(g, k[1]), far(b, k[2]));
                (r, g, b) = match &x.steps {
                    Some(t) => (t[r.min(511) as usize] as u32, t[g.min(511) as usize] as u32, t[b.min(511) as usize] as u32),
                    None => (r.min(255), g.min(255), b.min(255)),
                };
                if let Some(t) = &x.alpha_steps {
                    a = t[whole.min(511) as usize] as u32;
                }
                if x.own {
                    (r, g, b) = (clear(r, 256, a), clear(g, 256, a), clear(b, 256, a));
                }
            } else {
                (r, g, b) = if x.own && !x.held {
                    (clear(r, k[0], whole), clear(g, k[1], whole), clear(b, k[2], whole))
                } else {
                    (one(r, k[0]), one(g, k[1]), one(b, k[2]))
                };
            }
            if x.held && x.steps.is_none() && x.alpha_steps.is_none() {
                (r, g, b) = (clear(r, 256, a), clear(g, 256, a), clear(b, 256, a));
            }
            let old = *d;
            let i = 255 - a;
            let (rb, ag) = (r << 16 | b, a << 16 | g);
            let (drb, dag) = (old & 0x00ff_00ff, old >> 8 & 0x00ff_00ff);
            let new = match (x.any, self.lay) {
                (Some(by), _) => crate::fx_paint::lay_any([r, g, b, a], old, by),
                (_, Lay::Glow) => full(drb + over_255(rb * a)) | full(dag + over_255(ag * a)) << 8,
                (_, Lay::Mix) => full(over_255(rb * a) + over_255(drb * i)) | full(over_255(ag * a) + over_255(dag * i)) << 8,
                _ => full(rb + over_255(drb * i)) | full(ag + over_255(dag * i)) << 8,
            };
            *d = if self.keeps {
                new & 0x00ff_ffff | old & 0xff00_0000
            } else if x.covers {
                new & 0x00ff_ffff | cover(a, old >> 24) << 24
            } else {
                new
            };
        }
    }
}
/// How much two covers hide together.
#[inline(always)]
pub fn cover(a: u32, was: u32) -> u32 {
    a + (was * (255 - a) + 127) / 255
}
#[inline(always)]
fn read(p: &crate::fx_paint::Picture, smooth: bool, u: i32, v: i32) -> u32 {
    if smooth {
        p.between(u, v)
    } else {
        p.dot(u >> 16, v >> 16)
    }
}
#[inline(always)]
fn one(v: u32, k: u32) -> u32 {
    ((v * k + 128) >> 8).min(255)
}
#[inline(always)]
pub fn floor(v: f32) -> i32 {
    // (the system's own is a slow call on some machines)
    let i = v as i32;
    i.saturating_sub((i as f32 > v) as i32)
}
/// How far round a place lies, 0 to 1, half being to the right (`atan2`, to a
/// thousandth).
#[inline(always)]
fn turn(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    let t = ax.min(ay) / ax.max(ay).max(1e-9);
    let q = t * t;
    let mut r = t * (0.159_155 + q * (-0.052_1 + q * (0.026_3 - q * 0.008_4)));
    if ay > ax {
        r = 0.25 - r;
    }
    if x < 0.0 {
        r = 0.5 - r;
    }
    0.5 + if y < 0.0 { -r } else { r }
}
