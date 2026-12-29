//! Paints a map's layers: ground, far and near pictures, passages, water, sea.
use super::*;
use crate::draw::gfx::O;
use crate::draw::water::Wet;

impl Map {
    /// `shift` is how far a scene has slid the pictures (FFVI's layer
    /// scrolls).
    pub fn draw_far(&self, dst: &mut Img, camx: i32, camy: i32, time: f32, rough: bool, shift: (f32, f32), show: &dyn Fn(&Pane) -> bool) {
        dst.clear(self.backdrop.load(std::sync::atomic::Ordering::Relaxed));
        for p in self.far.iter().filter(|p| show(p)) {
            self.draw_pane(dst, p, (camx, camy), time, shift, None, None);
        }
        if let Some(sea) = &self.sea {
            let covered = |x: i32, y: i32| {
                let Some(i) = self.idx(x, y) else { return false };
                // Changing tiles may leave gaps later, so they don't count.
                self.layers[..2]
                    .iter()
                    .any(|l| l[i].checked_sub(1).is_some_and(|t| self.cover.get(t as usize) == Some(&Cover::Solid) && !self.anims.contains_key(&t)))
            };
            sea.draw(dst, camx, camy, time, rough, &covered);
        }
    }
    /// Whether a picture lies over the map, and which of its dots is at the
    /// view's upper left corner.
    pub(super) fn pane_at(&self, (w, h): (i32, i32), p: &Pane, cam: (i32, i32), time: f32, shift: (f32, f32)) -> (bool, i32, i32) {
        let (sx, sy) = ((w - 320) as f32 / 2.0, (h - 180) as f32 / 2.0);
        let (x0, y0) = ((cam.0 - self.range.0 * 16) as f32 + sx, (cam.1 - self.range.1 * 16) as f32 + sy);
        // Filmed mist doesn't slide in a room smaller than the view.
        let (x0, y0) = if p.film > 0 { (x0.max(0.0), y0.max(0.0)) } else { (x0, y0) };
        let hang = |k: i32, view: i32, size: i32| k as f32 / 2.0 * (view - size) as f32;
        let own = |follow: f32, at: f32| if follow == 0.0 { at } else { follow * at };
        let ox = p.follow.0 * x0
            - own(p.follow.0, p.at.0)
            - if p.follow.0 == 0.0 { hang(p.pivot % 3, 320, p.size.0) } else { 0.0 }
            - sx
            - time * p.speed.0
            - shift.0;
        let oy = p.follow.1 * y0 - p.at.1 - if p.follow.1 == 0.0 { hang(p.pivot / 3, 180, p.size.1) } else { 0.0 } - sy + time * p.speed.1 - shift.1;
        let (ox, mut oy) = (ox.floor() as i32, oy.floor() as i32);
        let near = self.near.iter().any(|n| std::ptr::eq(n, p));
        // A picture behind the map that is tall enough covers our taller view.
        if !near && !p.round() && p.size.1 >= h {
            oy = oy.clamp(0, p.size.1 - h);
        }
        (near, ox, oy)
    }
    /// Which columns and rows of a filmed picture the view shows.
    pub fn pane_seen(&self, view: (i32, i32), p: &Pane, cam: (i32, i32), time: f32) -> [Vec<std::ops::Range<i32>>; 2] {
        let (near, ox, oy) = self.pane_at(view, p, cam, time, (0.0, 0.0));
        let spans = |mut all: Vec<i32>| {
            all.sort_unstable();
            let mut out: Vec<std::ops::Range<i32>> = vec![];
            for k in all.into_iter().filter(|k| *k >= 0) {
                match out.last_mut() {
                    Some(r) if k <= r.end => r.end = r.end.max(k + 1),
                    _ => out.push(k..k + 1),
                }
            }
            out
        };
        [spans((0..view.0).map(|x| p.column(x + ox)).collect()), spans((0..view.1).map(|y| p.row(y + oy, near)).collect())]
    }
    /// Lays a picture under or over the map. The original's view is 320 by
    /// 180; its corner on the map's own part times `follow` is the picture's
    /// place there, and the picture moves right and up by its speeds in dots a
    /// second (measured in FFVI, maps 609, 178, 66 and 334). Our view is
    /// taller: the same picture shows in its middle. `hole` is where the
    /// party stands on the screen and how wide its mask is opened.
    pub fn draw_pane(
        &self,
        dst: &mut Img,
        p: &Pane,
        (camx, camy): (i32, i32),
        time: f32,
        shift: (f32, f32),
        hole: Option<((f32, f32), f32)>,
        film: Option<&Img>,
    ) {
        if p.film > 0 && film.is_none() {
            return;
        }
        let (near, ox, oy) = self.pane_at((dst.w, dst.h), p, (camx, camy), time, shift);
        let cols: Vec<i32> = (0..dst.w).map(|x| p.column(x + ox)).collect();
        for y in 0..dst.h {
            let r = p.row(y + oy, near);
            if r < 0 {
                continue;
            }
            let row = &film.unwrap_or(&p.img).px[(r * p.img.w) as usize..((r + 1) * p.img.w) as usize];
            let line = &mut dst.px[(y * dst.w) as usize..((y + 1) * dst.w) as usize];
            for (x, (d, &u)) in line.iter_mut().zip(&cols).enumerate() {
                if u < 0 {
                    continue;
                }
                let c = row[u as usize];
                if p.film > 0 {
                    crate::draw::gfx::put_sheet(d, c);
                    continue;
                }
                let mut a = c >> 24;
                if a == 0 {
                    continue;
                }
                let k = match (&p.mask, hole) {
                    (Some(m), Some((at, wide))) if wide > 0.0 => {
                        let f = |v: f32, at: f32, n: i32| (((v + 0.5 - at) / wide + n as f32 / 2.0) as i32).clamp(0, n - 1);
                        m.px[(f(y as f32, at.1, m.h) * m.w + f(x as f32, at.0, m.w)) as usize] >> 24
                    }
                    _ => 255,
                };
                *d = if p.dark {
                    let f = |s: u32| ((*d >> s & 255) * (255 * 255 - k * (255 - (c >> s & 255))) / (255 * 255)) << s;
                    0xff000000 | f(16) | f(8) | f(0)
                } else {
                    a = a * k / 255;
                    if a == 255 {
                        c
                    } else {
                        crate::draw::gfx::mix(*d, c, a + (a >> 7)) | 0xff000000
                    }
                };
            }
        }
    }
    /// Draws one tile layer.  `open` tells which doors, chests and changing
    /// grounds are open and for how long (ms); 0 is closed, -1 not such a place.
    pub fn draw_layer(&self, dst: &mut Img, n: usize, camx: i32, camy: i32, ms: u32, open: &dyn Fn(i32, i32) -> i32) {
        let l = &self.layers[n];
        if !l.is_empty() {
            self.draw_tiles(dst, l, n, (camx, camy), ms, open, if n >= 2 { Pick::Shut } else { Pick::All });
        }
        if n < 3 && !self.water[n].is_empty() {
            self.draw_water(dst, n, camx, camy, ms, open);
        }
    }
    /// A layer that a scene slides: off its place, and round and round while
    /// it moves by itself.
    pub fn draw_slid(&self, dst: &mut Img, n: usize, camx: i32, camy: i32, ms: u32, open: &dyn Fn(i32, i32) -> i32, by: &Slide) {
        let (x, y) = (camx + by.at.0.floor() as i32, camy - by.at.1.floor() as i32);
        if by.v == (0.0, 0.0) || self.wrap {
            return self.draw_layer(dst, n, x, y, ms, open);
        }
        let (w, h) = (self.w * 16, self.h * 16);
        let (x, y) = (if by.v.0 != 0.0 { x.rem_euclid(w) } else { x }, if by.v.1 != 0.0 { y.rem_euclid(h) } else { y });
        for ky in 0..=if by.v.1 != 0.0 { (dst.h - 1) / h + 1 } else { 0 } {
            for kx in 0..=if by.v.0 != 0.0 { (dst.w - 1) / w + 1 } else { 0 } {
                self.draw_layer(dst, n, x - kx * w, y - ky * h, ms, open);
            }
        }
    }
    /// Just the tiles of a layer that cover hidden passages: shut ones stay
    /// even where the roofs are lifted; the one the party walks in lies
    /// under them, so they are seen going through.
    pub fn draw_passages(&self, dst: &mut Img, n: usize, camx: i32, camy: i32, ms: u32, open: bool) {
        if !self.passage_tiles.is_empty() && !self.layers[n].is_empty() {
            self.draw_tiles(dst, &self.layers[n], n, (camx, camy), ms, &|_, _| -1, if open { Pick::Open } else { Pick::Cover });
        }
    }
    /// Whether a place's tile covers the hidden passage the party is in.
    pub(super) fn opened(&self, t: u16, i: usize) -> bool {
        let r = self.reveal.load(std::sync::atomic::Ordering::Relaxed);
        r != 0 && self.passage.get(i) == Some(&r) && t.checked_sub(1).is_some_and(|t| self.passage_tiles.contains(&t))
    }
    /// The tile a place shows right now, as some take turns.
    pub(super) fn shown(&self, t: u16, ms: u32, tx: i32, ty: i32, open: &dyn Fn(i32, i32) -> i32) -> Option<u16> {
        let t = t.checked_sub(1)?;
        let Some(a) = self.anims.get(&t) else { return Some(t) };
        // A hidden passage stays hidden, and shows through only while the
        // party walks in it.
        if self.passage_tiles.contains(&t) {
            let p = self.passage_at(tx, ty);
            return Some(a.frames[usize::from(p != 0 && p == self.reveal.load(std::sync::atomic::Ordering::Relaxed))].0);
        }
        let since = open(tx, ty);
        if a.frames[0].1 <= 1 && since > HELD {
            return Some(a.frames[usize::from(since > 0)].0);
        }
        if since <= HELD {
            // On the border of two pictures the earlier one shows
            // (`MapTileUVData.GetCurrentTileId`).
            let at = (HELD - since) as u64 * a.total as u64;
            let mut end = 0;
            let f = a.frames.iter().find(|f| {
                end += f.1 as u64 * 1_000_000;
                at <= end
            });
            return f.or(a.frames.last()).map(|f| f.0);
        }
        // Ground tied to an event changes once and stays; the rest loops.
        let mut k = match since {
            0.. => (since as u32).min(a.total - 1),
            _ => ms % a.total,
        };
        for f in &a.frames {
            if k < f.1 {
                return Some(f.0);
            }
            k -= f.1;
        }
        Some(t)
    }
    pub(super) fn draw_tiles(&self, dst: &mut Img, l: &[u16], n: usize, (camx, camy): (i32, i32), ms: u32, open: &dyn Fn(i32, i32) -> i32, pick: Pick) {
        for ty in camy.div_euclid(16)..=(camy + dst.h - 1).div_euclid(16) {
            for tx in camx.div_euclid(16)..=(camx + dst.w - 1).div_euclid(16) {
                let Some(i) = self.idx(tx, ty) else { continue };
                let go = match pick {
                    Pick::All => true,
                    Pick::Shut => !self.opened(l[i], i),
                    Pick::Open => self.opened(l[i], i),
                    Pick::Cover => !self.opened(l[i], i) && l[i].checked_sub(1).is_some_and(|t| self.passage_tiles.contains(&t)),
                };
                if !go {
                    continue;
                }
                let Some(t) = self.shown(l[i], ms, tx, ty, open) else { continue };
                let c = self.cover.get(t as usize).copied().unwrap_or(Cover::Clear);
                let (dx, dy) = (tx * 16 - camx, ty * 16 - camy);
                if let Some(g) = &self.glow {
                    g.draw(dst, t, dx, dy, n, ms);
                }
                if c == Cover::Clear {
                    continue;
                }
                let (sx, sy) = self.tile_at(t);
                if c == Cover::Solid {
                    let (x0, x1) = (dx.max(0), (dx + 16).min(dst.w));
                    for y in dy.max(0)..(dy + 16).min(dst.h) {
                        let s = ((sy + y - dy) * self.sheet.w + sx + x0 - dx) as usize;
                        let n = (x1 - x0) as usize;
                        let o = (y * dst.w + x0) as usize;
                        dst.px[o..o + n].copy_from_slice(&self.sheet.px[s..s + n]);
                    }
                } else {
                    dst.part(&self.sheet, (sx, sy, 16, 16), dx, dy, O);
                }
            }
        }
    }
    /// Towns and caves mark their water with tiles of their own, which lie over
    /// the ground of the same layer.
    /// The water settings as the map has them, for layer `n`.
    pub fn look(&self, n: usize) -> Option<Look> {
        self.looks.as_ref().map(|l| l[usize::from(n > 0)].clone())
    }
    /// Sets the water of a layer; none puts the map's own back.
    pub fn tune_water(&self, n: usize, look: Option<Look>, up: i32) {
        self.tuned.write().unwrap()[n] = (look, up);
    }
    pub(super) fn draw_water(&self, dst: &mut Img, n: usize, camx: i32, camy: i32, ms: u32, open: &dyn Fn(i32, i32) -> i32) {
        let (Some(pool), Some(looks)) = (&self.pool, &self.looks) else { return };
        let (own, up) = self.tuned.read().unwrap()[n].clone();
        let look = own.unwrap_or_else(|| looks[usize::from(n > 0)].clone());
        let turns = self.glow.as_ref().map(|g| g.now(n, ms));
        let now = |p: u32| turns.as_ref().map_or(p, |t| t(p));
        let mut wet = Vec::new();
        // Water moved up or down lies over other ground than its own.
        if up != 0 {
            let mut masks = Vec::new();
            for ty in (camy + up).div_euclid(16)..=(camy + up + dst.h - 1).div_euclid(16) {
                for tx in camx.div_euclid(16)..=(camx + dst.w - 1).div_euclid(16) {
                    let Some(m) = self.idx(tx, ty).and_then(|i| self.water[n][i].checked_sub(1)) else { continue };
                    masks.push((tx * 16 - camx, ty * 16 - camy - up, self.tile_at(m)));
                }
            }
            for ty in camy.div_euclid(16)..=(camy + dst.h - 1).div_euclid(16) {
                for tx in camx.div_euclid(16)..=(camx + dst.w - 1).div_euclid(16) {
                    let Some(g) = self.idx(tx, ty).and_then(|i| self.shown(self.layers[n][i], ms, tx, ty, open)) else { continue };
                    wet.push(Wet { x: tx * 16 - camx, y: ty * 16 - camy, mask: (0, 0), ground: self.tile_at(g) });
                }
            }
            pool.draw(dst, &self.sheet, &now, &look, (&wet, Some(&masks)), (camx, camy), ms as f32 / 1000.0);
            return;
        }
        for ty in camy.div_euclid(16)..=(camy + dst.h - 1).div_euclid(16) {
            for tx in camx.div_euclid(16)..=(camx + dst.w - 1).div_euclid(16) {
                let Some(i) = self.idx(tx, ty) else { continue };
                let Some(m) = self.water[n][i].checked_sub(1) else { continue };
                let Some(g) = self.layers[n].get(i).and_then(|&t| self.shown(t, ms, tx, ty, open)) else { continue };
                wet.push(Wet { x: tx * 16 - camx, y: ty * 16 - camy, mask: self.tile_at(m), ground: self.tile_at(g) });
            }
        }
        if !wet.is_empty() {
            pool.draw(dst, &self.sheet, &now, &look, (&wet, None), (camx, camy), ms as f32 / 1000.0);
        }
    }
    /// The tiles one place of the map shows, top layer first (the view from
    /// the air), leaving out clear ones.
    pub fn stack(&self, tx: i32, ty: i32, ms: u32, open: &dyn Fn(i32, i32) -> i32) -> [u16; 3] {
        let mut o = [u16::MAX; 3];
        let Some(i) = self.idx(tx, ty) else { return o };
        let mut n = 0;
        for l in self.layers[..3].iter().rev() {
            let Some(t) = l.get(i).and_then(|&t| self.shown(t, ms, tx, ty, open)) else { continue };
            if self.cover.get(t as usize).is_some_and(|c| *c != Cover::Clear) || self.glow.as_ref().is_some_and(|g| g.has(t)) {
                o[n] = t;
                n += 1;
            }
        }
        o
    }
    /// The colour a place's tiles show at a dot, over the colour `under` them.
    /// `coarse` takes each tile's average colour, for ground far off.
    pub fn dot(&self, stack: &[u16; 3], wx: i32, wy: i32, coarse: bool, ms: u32, under: impl Fn() -> u32) -> u32 {
        // Half clear dots found on the way down, the topmost first.
        let mut thin = [0; 3];
        let mut n = 0;
        let mut ground = None;
        for &t in stack.iter().take_while(|&&t| t != u16::MAX) {
            let p = if coarse {
                self.means[t as usize]
            } else {
                let (sx, sy) = self.tile_at(t);
                self.sheet.px[((sy + (wy & 15)) * self.sheet.w + sx + (wx & 15)) as usize]
            };
            let p = match (&self.glow, p >> 24) {
                // On the worlds only the lowest layer has such dots.
                (Some(g), 0) if !coarse => g.dot(p, 0, ms),
                _ => p,
            };
            // (252 and the like only tell heads to show over a tile)
            if p >> 24 >= if coarse { 128 } else { 240 } {
                ground = Some(p | 0xff000000);
                break;
            }
            if p >> 24 > 0 && !coarse {
                thin[n] = p;
                n += 1;
            }
        }
        thin[..n].iter().rev().fold(ground.unwrap_or_else(under), |d, &p| crate::draw::glow::lay(p, d))
    }
    /// The sea round a place, for FFVI's tilted worlds.
    pub fn sea_round(&self, at: (f32, f32), r: f32, time: f32, rough: bool) -> Option<crate::draw::water::Round<'_>> {
        Some(self.sea.as_ref()?.round(at, r, time, rough))
    }
    /// A square of sea that can be laid again and again, for the view from the
    /// air; only the world map has one.
    pub fn sea_patch(&self, side: i32, time: f32, rough: bool) -> Option<Img> {
        let sea = self.sea.as_ref()?;
        let mut o = Img::new(side, side);
        sea.draw_even(&mut o, 0, 0, time, rough);
        Some(o)
    }
}
