//! The flames, beams of light and dust of FFVI's opera. The original films
//! each of them with a small camera of its own onto a square sheet, and hangs
//! that sheet among the pictures of the stage, sometimes several times.
use crate::draw::gfx::Img;
use crate::fx::paint;
use crate::fx::{Effect, Scene, Show, Store};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

/// Where a node of the stage is within the one above it.
pub struct Pose {
    pub on: bool,
    pub place: ([f32; 3], [f32; 4], [f32; 3]),
    /// What the animation adds to how solid its material is.
    pub glow: Option<f32>,
}
struct Film {
    /// The camera's node, how far it sees each way, the dots of the sheet.
    camera: usize,
    half: f32,
    size: usize,
    /// What stands before it: the first node of each, playing while it is on.
    parts: Vec<(usize, Arc<Effect>, Option<Show>)>,
    sheet: Vec<u32>,
}
/// The films of one part of the performance.
pub struct Films {
    list: Vec<Film>,
    at: f32,
    scene: Scene,
}
impl Films {
    pub fn load(dir: &Path, id: i32, v: &Value) -> Films {
        let mut store = Store::new(dir);
        let one = |f: &Value| {
            let n = |k: &str| f[k].as_f64().unwrap_or(0.0) as f32;
            let parts = f["of"].as_array().into_iter().flatten().filter_map(|k| {
                let k = k.as_u64()? as usize;
                Some((k, store.get(&format!("{id}_{k}"))?, None))
            });
            Film { camera: n("cam") as usize, half: n("half").max(1.0), size: n("size").max(1.0) as usize, parts: parts.collect(), sheet: vec![] }
        };
        Films { list: v.as_array().into_iter().flatten().map(one).collect(), at: 0.0, scene: Scene { sheet: true, ..Scene::default() } }
    }
    /// Films everything as it stands at second `t`; `shown`: the sheets that
    /// hang somewhere now.
    pub fn play(&mut self, t: f32, shown: &[usize], pose: impl Fn(usize) -> Pose) {
        let dt = (t - self.at).clamp(0.0, 0.2);
        self.at = t;
        for (_, f) in self.list.iter_mut().enumerate().filter(|(k, _)| shown.contains(k)) {
            f.sheet.clear();
            f.sheet.resize(f.size * f.size, 0);
            let eye = pose(f.camera).place.0;
            for (root, fx, show) in &mut f.parts {
                if !pose(*root).on {
                    *show = None;
                    continue;
                }
                let s = show.get_or_insert_with(|| Show::staged(fx.clone(), 1 + *root as u32));
                for k in 0..s.nodes() {
                    let mut p = pose(*root + k);
                    if k == 0 {
                        (0..3).for_each(|i| p.place.0[i] -= eye[i]);
                    }
                    s.put(k, p.on, p.place, p.glow);
                }
                s.step(dt);
                s.scene(0, &mut self.scene);
                paint::film(&mut self.scene, &mut f.sheet, f.size, f.half);
            }
        }
    }
    /// Hangs a sheet into the picture: `corner` its first dot's corner on the
    /// screen, `across` and `down` its sides, `near` how far it is.
    pub fn hang(&self, film: usize, dst: &mut Img, depth: &[f32], near: f32, [corner, across, down]: [(f32, f32); 3]) {
        let Some(f) = self.list.get(film).filter(|f| !f.sheet.is_empty()) else { return };
        let det = across.0 * down.1 - across.1 * down.0;
        if det.abs() < 1e-3 {
            return;
        }
        let (w, size) = (dst.w as usize, f.size as f32);
        let ends = |a: f32, x: f32, y: f32, most: i32| {
            let l = [a, a + x, a + y, a + x + y];
            (l.into_iter().fold(f32::MAX, f32::min).floor().max(0.0) as i32, (l.into_iter().fold(f32::MIN, f32::max).ceil() as i32).min(most))
        };
        let (x0, x1) = ends(corner.0, across.0, down.0, dst.w);
        let (y0, y1) = ends(corner.1, across.1, down.1, dst.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - corner.0, y as f32 + 0.5 - corner.1);
                let (u, v) = ((px * down.1 - py * down.0) / det, (py * across.0 - px * across.1) / det);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let (c, k) = (f.sheet[(v * size) as usize * f.size + (u * size) as usize], y as usize * w + x as usize);
                if c != 0 && near <= depth[k] {
                    crate::draw::gfx::put_sheet(&mut dst.px[k], c);
                }
            }
        }
    }
}
