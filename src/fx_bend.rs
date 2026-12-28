//! What a battle effect does to the picture of a figure or of the field itself:
//! rows that swing (`EffectReactionRasterBackGround`), a cut that slides the
//! halves apart (`EffectReactionCutting`), and a second picture that runs over
//! it (`EffectReactionMultiSprite`).
use crate::fx_paint::Tex;
use crate::gfx::Img;
use std::f32::consts::TAU;
use std::sync::Arc;

/// `RasterStatus`: dots to the right and up, how much further the swing is from
/// one row to the next, and how fast it runs.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Wave {
    pub far: [f32; 2],
    pub often: f32,
    pub speed: f32,
}
/// A second picture over the first, one dot of it to one of the figure.
#[derive(Clone)]
pub struct Film {
    pub pic: Arc<Tex>,
    /// How strongly it is laid on (`_Overlapped`).
    pub by: f32,
    pub scroll: [f32; 2],
    pub wave: Wave,
    pub col: [f32; 4],
}
/// All of it for one figure at one moment.
#[derive(Default)]
pub struct Bend {
    /// The swing, and how far along it is.
    pub wave: Option<(Wave, f32)>,
    /// How far the halves slide, and at which part of the height it is cut.
    pub cut: Option<(f32, f32)>,
    /// Pictures over it, with their time.
    pub films: Vec<(Film, f32)>,
}

impl Bend {
    pub fn still(&self) -> bool {
        self.wave.is_none() && self.cut.is_none() && self.films.is_empty()
    }
    /// The picture so changed, and how much wider and higher it has become on
    /// every side. `field`: it keeps its size and has no gaps.
    pub fn of(&self, im: &Img, field: bool) -> (Img, i32, i32) {
        let mut src = im.clone();
        for (f, t) in &self.films {
            film(&mut src, f, *t);
        }
        if self.wave.is_none() && self.cut.is_none() {
            return (src, 0, 0);
        }
        let (wave, phase) = self.wave.unwrap_or_default();
        let (far, high) = self.cut.unwrap_or_default();
        let (px, py) = if field { (0, 0) } else { ((wave.far[0].abs() + far.abs()).ceil() as i32, wave.far[1].abs().ceil() as i32) };
        let mut out = Img::new(im.w + 2 * px, im.h + 2 * py);
        // Row by row from the foot up (`MeshRendererLogic.UpdateVertices`, `Cutting`).
        let mut last: Option<i32> = None;
        for i in 0..im.h {
            let s = (phase + i as f32 * wave.often).sin();
            let x = s * wave.far[0] + if i as f32 > im.h as f32 * high { -far } else { far };
            let to = (i as f32 + s * wave.far[1]).round() as i32;
            // Rows pulled apart leave no gap: the lower one fills it.
            let from = last.map_or(to, |l| if to > l { l + 1 } else { to });
            last = Some(to);
            for r in from..=to {
                row(&src, im.h - 1 - i, &mut out, im.h + py - 1 - r, px + x.round() as i32, field);
            }
        }
        if field {
            // (above and below the picture there is more of the same)
            let done = |r: i32| ((0..im.h).find(|&i| (i as f32 + (phase + i as f32 * wave.often).sin() * wave.far[1]).round() as i32 == r)).is_some();
            for r in (0..im.h).filter(|&r| r < wave.far[1].abs().ceil() as i32 || r >= im.h - wave.far[1].abs().ceil() as i32) {
                if !done(r) {
                    let i = if r < im.h / 2 { 0 } else { im.h - 1 };
                    row(&src, im.h - 1 - i, &mut out, im.h - 1 - r, 0, true);
                }
            }
        }
        (out, px, py)
    }
}

/// One row, moved aside; the field's edges go on with their last dot.
fn row(src: &Img, y: i32, out: &mut Img, to: i32, x: i32, fill: bool) {
    if to < 0 || to >= out.h {
        return;
    }
    for k in 0..out.w {
        let mut from = k - x;
        if fill {
            from = from.clamp(0, src.w - 1);
        }
        let c = if (0..src.w).contains(&from) { src.px[(y * src.w + from) as usize] } else { 0 };
        out.px[(to * out.w + k) as usize] = c;
    }
}

/// `LastSpriteMaster` with IS_MULTI_TEXTURE: the second picture is added,
/// coloured and as strong as its own alpha says.
fn film(im: &mut Img, f: &Film, t: f32) {
    let (tw, th) = f.pic.size();
    let (tw, th) = (tw as f32, th as f32);
    let (w, h) = (im.w, im.h);
    let turns = f.wave.often.floor();
    let run = (t * f.wave.speed).rem_euclid(1.0);
    for y in 0..h {
        let v = (h - 1 - y) as f32 + 0.5;
        let v = v / th + f.scroll[1] * t;
        let s = (TAU * turns * (v - run)).sin();
        for x in 0..w {
            let p = &mut im.px[(y * w + x) as usize];
            if *p >> 24 == 0 {
                continue;
            }
            let u = (x as f32 + 0.5) / tw + f.scroll[0] * t + s * f.wave.far[0];
            let c = f.pic.dot(u, v + s * f.wave.far[1]);
            let a = c[3] * f.by * f.col[3];
            if a <= 0.0 {
                continue;
            }
            let add = |sh: u32, k: usize| ((*p >> sh & 255) as f32 + c[k] * f.col[k] * a * 255.0).min(255.0) as u32;
            *p = *p & 0xff000000 | add(16, 0) << 16 | add(8, 1) << 8 | add(0, 2);
        }
    }
}
