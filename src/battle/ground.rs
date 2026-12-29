//! Battlefields that move: water that waves (`RasterAnimation`), a picture
//! that runs past (`IS_UVSCROLL`), further pictures, splashes and falls in
//! front of it. All of it is in the field's own prefab (`BackgroundAnimController`).
use crate::base::games::resolve;
use crate::draw::gfx::{Img, O};
use crate::fx::bend::{Bend, Wave};
use crate::fx::paint;
use crate::fx::{self, Scene, Show};
use serde_json::Value;
use std::sync::Arc;

pub(super) struct Ground {
    wave: Option<Wave>,
    /// Pictures a second, to the left and down.
    run: [f32; 2],
    /// How far the picture lies above the middle.
    up: i32,
    more: Option<Show>,
    t: f32,
}

impl Ground {
    /// What field `name` has beyond its one picture, if anything.
    pub fn of(store: &mut fx::Store, name: &str) -> Option<Ground> {
        let v: Value = serde_json::from_slice(&std::fs::read(resolve(&store.path(name))).ok()?).ok()?;
        let g = v.get("ground")?;
        let f = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let more = store.get(name).filter(|_| g["more"] == true).map(|e: Arc<fx::Effect>| Show::staged(e, 7));
        Some(Ground { wave: g.get("wave").map(fx::wave), run: [f(&g["scroll"][0]), f(&g["scroll"][1])], up: f(&g["up"]) as i32, more, t: 0.0 })
    }
    pub fn runs(&self) -> bool {
        self.run != [0.0; 2]
    }
    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        if let Some(s) = &mut self.more {
            s.step(dt);
        }
    }
    /// A picture that runs, wrapped round, its middle where the others have theirs.
    pub fn paint(&self, lo: &mut Img, b: &Img) {
        let off = |k: usize, n: i32| ((self.t * self.run[k]).rem_euclid(1.0) * n as f32) as i32;
        let (dx, dy) = ((b.w - lo.w) / 2 + off(0, b.w), b.h / 2 - fx::MIDDLE.1 as i32 + self.up - off(1, b.h));
        for y in 0..lo.h {
            let from = ((y + dy).rem_euclid(b.h) * b.w) as usize;
            for x in 0..lo.w {
                lo.px[(y * lo.w + x) as usize] = b.px[from + (x + dx).rem_euclid(b.w) as usize];
            }
        }
    }
    /// Whatever lies over the picture, and the wave through it all.
    pub fn finish(&self, lo: &mut Img, scene: &mut Scene) {
        if let Some(s) = &self.more {
            let ox = std::mem::replace(&mut lo.ox, (lo.w - 320).max(0) / 2);
            s.scene(0, scene);
            paint::paint(scene, lo, None);
            lo.ox = ox;
        }
        if let Some(w) = self.wave {
            // (the field is 232 rows high; the wave counts from its foot)
            let h = lo.h.min(232);
            let mut field = Img::new(lo.w, h);
            field.part(lo, (0, 0, lo.w, h), 0, 0, O);
            let done = Bend { wave: Some((w, self.t * w.speed)), ..Bend::default() }.of(&field, true).0;
            lo.px[..done.px.len()].copy_from_slice(&done.px);
        }
    }
}
