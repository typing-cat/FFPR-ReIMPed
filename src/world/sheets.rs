//! Sheets of pictures and their movements (`.json` beside each `.png`).
use crate::draw::gfx::{Img, Opt};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Frame {
    pub rect: (i32, i32, i32, i32),
    pub ox: f32,
    pub oy: f32,
    pub flip: bool,
    pub alpha: f32,
    /// The picture's name in the sheet (for the frame log).
    pub name: String,
}
pub struct Anim {
    pub frames: Vec<Frame>,
    /// Seconds for one full run through the frames.
    pub cycle: f32,
    /// 0 once, 1 loop, 3 there and back.
    pub mode: i32,
    pub next: String,
}
impl Anim {
    pub fn copy(&self) -> Anim {
        let frames = self.frames.iter().map(|f| Frame { rect: f.rect, ox: f.ox, oy: f.oy, flip: f.flip, alpha: f.alpha, name: f.name.clone() }).collect();
        Anim { frames, cycle: self.cycle, mode: self.mode, next: self.next.clone() }
    }
    /// More than two different pictures: not a step and a rest.
    pub fn many(&self) -> bool {
        let f = &self.frames;
        (0..f.len()).filter(|&k| !f[..k].iter().any(|b| b.rect == f[k].rect && b.flip == f[k].flip)).count() > 2
    }
    pub fn frame(&self, t: f32, repeat: i32) -> &Frame {
        let n = self.frames.len();
        let per = (self.cycle / n as f32).max(0.001);
        let k = (t / per) as usize;
        let looped = repeat < 0 || (repeat == 0 && self.mode != 0) || (k / n) < repeat.max(1) as usize;
        &self.frames[if looped { k % n } else { n - 1 }]
    }
}
pub struct Sheet {
    pub img: Img,
    pub rects: HashMap<String, (i32, i32, i32, i32)>,
    pub anims: HashMap<String, Anim>,
    /// It only adds its light (shader_type 1): shafts of light, glints.
    pub lights: bool,
}

pub(super) fn js(v: &Value, k: &str) -> f32 {
    v[k].as_f64().unwrap_or(0.0) as f32
}

impl Sheet {
    /// What a figure shows whose sheet has neither the animation asked for nor
    /// a "Default": always the same one (which one is estimated).
    pub fn any(&self) -> Option<&Anim> {
        self.anims.iter().min_by(|a, b| a.0.cmp(b.0)).map(|a| a.1)
    }
    pub fn load(dir: &Path, name: &str) -> Option<Sheet> {
        let img = Img::load(&dir.join(format!("{name}.png")))?;
        let mut rects = HashMap::new();
        for l in std::fs::read_to_string(crate::base::games::resolve(&dir.join(format!("{name}.txt")))).ok()?.lines() {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() >= 4 {
                let n = |i: usize| c[i].parse().unwrap_or(0);
                rects.insert(c[0].to_string(), (n(1), 0, n(2), n(3)));
            }
        }
        let mut s = Sheet { img, rects, anims: HashMap::new(), lights: false };
        if let Ok(t) = std::fs::read_to_string(crate::base::games::resolve(&dir.join(format!("{name}.json")))) {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                s.lights = v["shader_type"] == 1;
                for a in v["animation"].as_array().into_iter().flatten() {
                    if let Some((n, a)) = s.parse_anim(a) {
                        s.anims.entry(n).or_insert(a);
                    }
                }
            }
        }
        Some(s)
    }
    pub fn parse_anim(&self, a: &Value) -> Option<(String, Anim)> {
        let mirrored = a["is_reverse"].as_bool().unwrap_or(false);
        let frames: Vec<Frame> = a["frames"]
            .as_array()?
            .iter()
            .filter_map(|f| {
                let name = f["sprite_name"].as_str()?;
                let rect = *self.rects.get(name)?;
                Some(Frame {
                    rect,
                    ox: js(f, "offsetx"),
                    oy: js(f, "offsety"),
                    flip: f["flip"].as_bool().unwrap_or(false) != mirrored,
                    alpha: f["alpha"].as_f64().unwrap_or(1.0) as f32,
                    name: name.to_string(),
                })
            })
            .collect();
        if frames.is_empty() {
            return None;
        }
        Some((
            a["name"].as_str()?.trim().to_string(),
            Anim {
                frames,
                cycle: js(a, "play_speed").max(0.01),
                mode: a["play_mode"].as_i64().unwrap_or(0) as i32,
                next: a["next_anim_name"].as_str().unwrap_or("").to_string(),
            },
        ))
    }
}

/// Keeps sprite sheets in memory once loaded.
#[derive(Default)]
pub struct Sheets {
    pub dir: PathBuf,
    pub all: HashMap<String, Option<Rc<Sheet>>>,
    /// Sand blowing over the picture, loaded when the opening needs it.
    pub sand: Option<Img>,
}
impl Sheets {
    /// A sheet that was loaded before.
    pub fn peek(&self, name: &str) -> Option<&Sheet> {
        self.all.get(&name.to_lowercase())?.as_deref()
    }
    pub fn get(&mut self, name: &str) -> Option<Rc<Sheet>> {
        if name.is_empty() || name == "None" {
            return None;
        }
        let name = name.to_lowercase();
        if let Some(s) = self.all.get(&name) {
            return s.clone();
        }
        let s = Sheet::load(&self.dir, &name).map(Rc::new);
        self.all.insert(name, s.clone());
        s
    }
}
/// Draws an animation frame with its feet on a tile.
pub fn draw_frame(dst: &mut Img, s: &Sheet, f: &Frame, x: f32, y: f32, o: Opt) {
    let (rx, ry, w, h) = f.rect;
    let px = (x + f.ox).round() as i32 + (16 - w) / 2;
    let py = (y - f.oy).round() as i32 + 16 - h;
    let alpha = (o.alpha as f32 * f.alpha) as u32;
    dst.part(&s.img, (rx, ry, w, h), px, py, Opt { flip: f.flip != o.flip, alpha, ..o });
}

/// Share of a walker's picture, from the feet up, that is see-through in a forest.
pub const FOREST_BODY: f32 = 0.375;
/// How solid that lower part stays there.
pub const FOREST_ALPHA: f32 = 0.5625;

/// Rows of a picture that high whose middle lies within its lower share: the
/// original draws them apart from the rest ("body" and "head").
pub fn body_rows(h: i32) -> i32 {
    ((FOREST_BODY * h as f32 - 0.5).ceil().max(0.0) as i32).min(h)
}

/// A figure standing in the trees: its feet and legs show faintly through them.
pub fn draw_frame_in_trees(dst: &mut Img, s: &Sheet, f: &Frame, x: f32, y: f32, o: Opt) {
    let (rx, ry, w, h) = f.rect;
    let low = body_rows(h);
    let px = (x + f.ox).round() as i32 + (16 - w) / 2;
    let py = (y - f.oy).round() as i32 + 16 - h;
    let alpha = (o.alpha as f32 * f.alpha) as u32;
    let flip = f.flip != o.flip;
    dst.part(&s.img, (rx, ry, w, h - low), px, py, Opt { flip, alpha, ..o });
    let faint = (alpha as f32 * FOREST_ALPHA) as u32;
    dst.part(&s.img, (rx, ry + h - low, w, low), px, py + h - low, Opt { flip, alpha: faint, ..o });
}
