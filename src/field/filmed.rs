//! Effects that always play on a map are filmed once a kind, and every place
//! of that kind shows the same film (`FieldEffectInstanceManager.CreateEffect`
//! with `isShareInstance`, which is an object's `play_on_awake`).
use super::*;

pub struct Filmed {
    fx: Arc<Effect>,
    show: Show,
    /// As far as the camera sees it from its middle.
    reach: i32,
    /// The part of the film that is on the screen somewhere, and where that
    /// begins from the middle.
    sheet: gfx::Img,
    from: (i32, i32),
    /// From and to which dot each row of the sheet shows anything.
    rows: Vec<(u16, u16)>,
}

impl Ent {
    /// Whether it shows the film all of its kind share.
    pub fn shares(&self) -> bool {
        self.fx == "lasting" && !self.forced
    }
}
impl Filmed {
    fn begin(fx: Arc<Effect>, seed: u32) -> Filmed {
        let here = fx::Spot::default();
        let reach = if fx.reach > 0.0 { fx.reach } else { FX_REACH };
        Filmed {
            show: Show::new(fx.clone(), (0, here), &[(0, here)], false, seed),
            fx,
            reach: reach.ceil() as i32,
            sheet: gfx::Img::new(0, 0),
            from: (0, 0),
            rows: vec![],
        }
    }
    /// Films what `part` (left, top, right, bottom, from the middle) needs.
    fn film(&mut self, dt: f32, part: [i32; 4]) {
        self.show.step(dt);
        self.rows.clear();
        let r = self.reach;
        let [x0, y0, x1, y1] = [part[0].max(-r), part[1].max(-r), part[2].min(r), part[3].min(r)];
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        if (self.sheet.w, self.sheet.h) != (x1 - x0, y1 - y0) {
            self.sheet = gfx::Img::new(x1 - x0, y1 - y0);
        }
        self.from = (x0, y0);
        let mut scene = Scene::default();
        self.show.scene(0, &mut scene);
        let (dx, dy) = (x0 as f32 + fx::MIDDLE.0, y0 as f32 + fx::MIDDLE.1);
        for v in &mut scene.v {
            (v.x, v.y) = (v.x - dx, v.y - dy);
        }
        self.sheet.px.fill(0);
        crate::fx::paint::paint_film(&scene, &mut self.sheet);
        self.rows.extend(self.sheet.px.chunks(self.sheet.w as usize).map(|r| {
            let from = r.iter().position(|c| *c != 0).unwrap_or(r.len());
            (from as u16, r.iter().rposition(|c| *c != 0).map_or(from, |k| k + 1) as u16)
        }));
    }
    /// Lays the film over the picture, its middle at a place.
    fn lay(&self, lo: &mut gfx::Img, x: i32, y: i32, alpha: f32) {
        let w = self.sheet.w;
        let (x, y) = (x + self.from.0, y + self.from.1);
        let k = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        for j in (-y).max(0)..self.sheet.h.min(lo.h - y) {
            let (from, to) = self.rows[j as usize];
            let (from, to) = ((from as i32).max(-x), (to as i32).min(lo.w - x));
            if from >= to {
                continue;
            }
            let s = &self.sheet.px[(j * w + from) as usize..(j * w + to) as usize];
            let at = ((y + j) * lo.w + x + from) as usize;
            let d = &mut lo.px[at..at + s.len()];
            if k >= 256 {
                d.iter_mut().zip(s).for_each(|(d, s)| crate::draw::gfx::put_sheet(d, *s));
            } else {
                let less = |s: u32| (((s & 0xff00ff) * k) >> 8 & 0xff00ff) | (((s >> 8 & 0xff00ff) * k) & 0xff00ff00);
                d.iter_mut().zip(s).for_each(|(d, s)| crate::draw::gfx::put_sheet(d, less(*s)));
            }
        }
    }
}
impl Game {
    /// Films every kind the view shows, once a picture.
    pub(super) fn film_kinds(&mut self, dt: f32) {
        let mut all = std::mem::take(&mut self.f.filmed);
        let mut parts: Vec<(usize, [i32; 4])> = vec![];
        let (cx, cy) = self.camera();
        let (w, h) = (self.lo.w, self.lo.h);
        let round = self.f.map.as_ref().filter(|m| m.wrap).map(|m| ((m.w * 16) as f32, (m.h * 16) as f32));
        for (i, e) in self.f.ents.iter().enumerate().filter(|(_, e)| e.shares() && e.alpha > 0.0) {
            let Some(fx) = &e.film else { continue };
            let k = all.iter().position(|f| Arc::ptr_eq(&f.fx, fx)).unwrap_or_else(|| {
                all.push(Filmed::begin(fx.clone(), (self.frame as u32).wrapping_mul(31) + i as u32));
                all.len() - 1
            });
            let (mut x, mut y) = (e.x * 16.0 - cx as f32, e.y * 16.0 - cy as f32);
            if let Some((w, h)) = round {
                (x, y) = ((x + w / 2.0).rem_euclid(w) - w / 2.0, (y + h / 2.0).rem_euclid(h) - h / 2.0);
            }
            if e.on_screen() {
                (x, y) = ((w / 2 - 8) as f32, (h / 2 - 8) as f32);
            }
            let (x, y) = ((x + e.nudge.0 + e.obj.off.0 + 8.0) as i32, (y + e.nudge.1 + e.obj.off.1 + 8.0) as i32);
            // (two dots more each way: it may be placed and rounded otherwise)
            let r = all[k].reach;
            // (a tilted world shows its places elsewhere: all of the film)
            let near = |v: i32, size: i32| v > -3 * r && v < size + 3 * r;
            let p = if round.is_some() && near(x, w) && near(y, h) {
                [-r, -r, r, r]
            } else {
                [(-x - 2).max(-r), (-y - 2).max(-r), (w - x + 2).min(r), (h - y + 2).min(r)]
            };
            if p[0] >= p[2] || p[1] >= p[3] {
                continue;
            }
            match parts.iter_mut().find(|q| q.0 == k) {
                Some((_, q)) => *q = [q[0].min(p[0]), q[1].min(p[1]), q[2].max(p[2]), q[3].max(p[3])],
                None => parts.push((k, p)),
            }
        }
        for (k, p) in parts {
            all[k].film(dt, p);
        }
        self.f.filmed = all;
    }
    /// One place that shows its kind's film, middle at `x`, `y`.
    pub(super) fn draw_filmed(&self, lo: &mut gfx::Img, e: &Ent, x: f32, y: f32) {
        let Some(f) = e.film.as_ref().and_then(|fx| self.f.filmed.iter().find(|f| Arc::ptr_eq(&f.fx, fx))) else { return };
        if f.rows.is_empty() || e.alpha <= 0.0 {
            return;
        }
        let (x, y) = (x.round() as i32, y.round() as i32);
        // In brown memories flames burn brown too: what an effect changes is
        // toned. A wash leaves them as they are (FFII).
        let tone = gfx::Tone { wash: None, ..self.tone() };
        if tone.brown == 0 || !e.obj.affected() {
            return f.lay(lo, x, y, e.alpha * (1.0 - e.dark.0));
        }
        let bare = lo.px.clone();
        f.lay(lo, x, y, e.alpha * (1.0 - e.dark.0));
        lo.px.iter_mut().zip(bare).filter(|(p, b)| **p != *b).for_each(|(p, b)| *p = gfx::shift(b, tone.of(b), tone.of(*p)));
    }
}
