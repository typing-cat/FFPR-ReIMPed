//! The paper map of towns and caves: the place itself, shrunk and tinted like
//! an old drawing, on the game's own sheet of paper with its own signs.
use crate::data::ways::Ways;
use crate::draw::gfx::{Img, O};
use crate::world::map::Map;
use std::collections::HashMap;
use std::path::Path;

/// The most dots of a place the small map shows across (MECHANICS.md, "Screen").
const REACH: i32 = 544;
/// Its size on the screen, half of the original's 272.
const SIDE: i32 = 136;
/// The large view's sheet.
const SHEET: (i32, i32) = (600, 400);
/// How many rows `grow` draws at once.
const STRIP: i32 = 8;
/// How many dots a small place takes to fade out at its edges.
const SOFT: i32 = 10;
/// Ink and paper; paper is brighter than white can show.
const DARK: [f32; 3] = [0.235_294, 0.141_176, 0.098_039];
const PALE: [f32; 3] = [1.311_606, 1.119_329, 0.817_179];

/// The sheet of paper with its frame, and the signs that go on it.
pub struct Paper {
    edge: Img,
    sheet: Img,
    /// Where the map may show (0-255); the paper covers the rest.
    mask: Vec<u8>,
    w: i32,
    h: i32,
    /// The paper once more, only where the map ends; and from where to where
    /// in each row nothing of it is left.
    veil: Img,
    bare: Vec<(i32, i32)>,
}
pub struct Signs(HashMap<i32, Img>);

/// A place drawn on paper, `scale` dots for each of its own.
pub struct Chart {
    /// (see-through where it isn't drawn yet)
    img: Img,
    /// The strips of `STRIP` rows still to be drawn (`grow`).
    todo: Vec<i32>,
    scale: f32,
    wrap: bool,
    /// How many times as large it shows.
    pub zoom: i32,
    /// The corner's square as last drawn, and what it was drawn for.
    kept: Option<(Drawn, Img)>,
}
/// All that changes on the small map: which part of the chart it shows, where
/// the party's arrow is and where that points.
type Drawn = ((i32, i32), (i32, i32), u8);

/// The marks all games share: their number on a map (`minimap_icon_type`)
/// and their picture. From 6 on a number is a shop's.
const SIGNS: [(i32, &str); 4] =
    [(3, "ui_common_minimapicon02"), (2, "ui_common_minimapicon03"), (4, "ui_common_minimapicon01"), (PARTY, "ui_common_worldmapicon01")];
const PARTY: i32 = 0;
/// The shops' numbers on a map, and their kinds (`shop_sign.csv`,
/// `sign_type`): 1 weapons, 2 armour, 3 things, 4 and 5 magic, 6 an inn,
/// 7 relics, 8 a pub, 9 chocobos.
const SHOPS: [(i32, usize); 10] = [(6, 3), (7, 1), (8, 2), (9, 4), (10, 5), (11, 6), (12, 8), (13, 8), (14, 7), (15, 9)];

/// The file of a game's own shop sign.
pub fn shop_file(ways: &Ways, n: i32) -> String {
    format!("{}{n:02}.png", ways.sign_file)
}

impl Signs {
    pub fn load(dir: &Path, ways: &Ways) -> Signs {
        let all = SIGNS.iter().map(|s| (s.0, format!("{}.png", s.1)));
        let shops = SHOPS.iter().filter_map(|s| Some((s.0, ways.signs[s.1])).filter(|s| s.1 > 0)).map(|s| (s.0, shop_file(ways, s.1)));
        Signs(all.chain(shops).filter_map(|(n, f)| Some((n, Img::load(&dir.join(f))?))).collect())
    }
}

impl Paper {
    /// The small sheet in the corner.
    pub fn small(dir: &Path) -> Option<Paper> {
        let get = |n: &str, s: i32| Some(Img::load(&dir.join(format!("ui_common_minimap{n}.png")))?.scaled(s, s));
        let mask = get("mask01", SIDE)?;
        let (mut edge, sheet) = (get("frame02", SIDE + 5)?, get("frame01", SIDE)?);
        // (the solid sheet hides all of the frame but its rim)
        let rim = (edge.w - SIDE) / 2;
        for y in 0..SIDE {
            for x in (0..SIDE).filter(|x| sheet.px[(y * SIDE + x) as usize] >> 24 == 255) {
                edge.px[((y + rim) * edge.w + x + rim) as usize] = 0;
            }
        }
        Some(Paper::new(edge, sheet, light(&mask), (SIDE, SIDE)))
    }
    /// The large one, made narrower by taking out its middle.
    pub fn large(dir: &Path) -> Option<Paper> {
        let get = |n: &str| {
            let p = Img::load(&dir.join(format!("ui_common_minimap{n}.png")))?;
            let p = p.scaled(p.w / 2, p.h / 2);
            let (w, h) = SHEET;
            let (hw, hh) = (w / 2, h / 2);
            let mut o = Img::new(w, h);
            for (sx, dx) in [(0, 0), (p.w - hw, hw)] {
                for (sy, dy) in [(0, 0), (p.h - hh, hh)] {
                    for y in 0..hh {
                        let (a, b) = (((sy + y) * p.w + sx) as usize, ((dy + y) * w + dx) as usize);
                        o.px[b..b + hw as usize].copy_from_slice(&p.px[a..a + hw as usize]);
                    }
                }
            }
            Some(o)
        };
        Some(Paper::new(Img::new(0, 0), get("frame03")?, light(&get("mask02")?), SHEET))
    }
}
impl Paper {
    fn new(edge: Img, sheet: Img, mask: Vec<u8>, (w, h): (i32, i32)) -> Paper {
        let mut veil = sheet.clone();
        for (q, a) in veil.px.iter_mut().zip(&mask) {
            *q = *q & 0xffffff | ((*q >> 24) * (255 - *a as u32) / 255) << 24;
        }
        let bare = mask
            .chunks(w as usize)
            .map(|r| {
                let Some(from) = r.iter().position(|a| *a == 255) else { return (0, 0) };
                (from as i32, (from + r[from..].iter().take_while(|a| **a == 255).count()) as i32)
            })
            .collect();
        Paper { edge, sheet, mask, w, h, veil, bare }
    }
    /// For a sheet that is drawn in every step: its middle is a hundredth
    /// short of clear here and there, which nobody sees but takes long.
    pub fn quick(self) -> Paper {
        let mask = self.mask.into_iter().map(|a| if a >= 250 { 255 } else { a }).collect();
        Paper::new(self.edge, self.sheet, mask, (self.w, self.h))
    }
    /// The height; the corner's is as wide.
    pub fn side(&self) -> i32 {
        self.h
    }
    pub fn w(&self) -> i32 {
        self.w
    }
}
fn light(m: &Img) -> Vec<u8> {
    m.px.iter().map(|c| (c >> 16) as u8).collect()
}

impl Chart {
    /// For the corner: at most `REACH` dots across, less in small places.
    pub fn small(m: &Map) -> Chart {
        let side = (m.range.2.max(m.range.3) * 16).clamp(SIDE * 2, REACH);
        Chart::new(m, SIDE as f32 / side as f32)
    }
    /// For the large view: dot for dot.
    pub fn whole(m: &Map) -> Chart {
        Chart::new(m, 1.0)
    }
    fn new(m: &Map, scale: f32) -> Chart {
        let mut c = Chart::empty(m, scale);
        // A few rows at a time, so that no picture of the whole place is needed.
        const ROWS: i32 = 16;
        for top in (0..c.img.h).step_by(ROWS as usize) {
            c.rows(m, top, (top + ROWS).min(c.img.h));
        }
        c.todo.clear();
        c
    }
    /// The large one, to be drawn little by little: a large town takes longer
    /// than a picture has.
    pub fn begun(m: &Map) -> Chart {
        Chart::empty(m, 1.0)
    }
    fn empty(m: &Map, scale: f32) -> Chart {
        let (w, h) = (((m.range.2 as f32 * 16.0 * scale) as i32).max(1), ((m.range.3 as f32 * 16.0 * scale) as i32).max(1));
        Chart { img: Img::new(w, h), todo: (0..h).step_by(STRIP as usize).collect(), scale, wrap: m.wrap, zoom: 1, kept: None }
    }
    /// Draws the strip nearest to `look` that is missing; true if it can be
    /// seen on the paper.
    pub fn grow(&mut self, p: &Paper, m: &Map, look: (f32, f32)) -> bool {
        let at = ((look.1 - (m.range.1 * 16) as f32) * self.scale) as i32;
        let far = |top: i32| {
            let d = (top + STRIP / 2 - at).abs();
            if self.wrap {
                d.min(self.img.h - d)
            } else {
                d
            }
        };
        let Some(k) = (0..self.todo.len()).min_by_key(|&k| far(self.todo[k])) else { return false };
        let seen = far(self.todo[k]) <= p.h / 2 + STRIP || self.img.h <= p.h;
        let top = self.todo.swap_remove(k);
        self.rows(m, top, (top + STRIP).min(self.img.h));
        seen
    }
    fn rows(&mut self, m: &Map, top: i32, end: i32) {
        let (left, up, mw, mh) = (m.range.0 * 16, m.range.1 * 16, m.range.2 * 16, m.range.3 * 16);
        let (w, h) = (self.img.w, self.img.h);
        let o = &mut self.img;
        let cut = |k: i32, all: i32, n: i32| (k as i64 * all as i64 / n as i64) as i32;
        {
            let y0 = cut(top, mh, h);
            let mut band = Img::new(mw, cut(end, mh, h) - y0);
            band.clear(0xff000000);
            for l in 0..4 {
                m.draw_layer(&mut band, l, left, up + y0, 0, &|_, _| -1);
            }
            for y in top..end {
                let (a, b) = (cut(y, mh, h) - y0, cut(y + 1, mh, h) - y0);
                for x in 0..w {
                    let (l, r) = (cut(x, mw, w), cut(x + 1, mw, w));
                    let mut sum = 0u32;
                    for yy in a..b {
                        let row = (yy * mw) as usize;
                        for c in &band.px[row + l as usize..row + r as usize] {
                            sum += (c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114;
                        }
                    }
                    let k = sum as f32 / (((b - a) * (r - l)).max(1) as f32 * 255_000.0);
                    o.px[(y * w + x) as usize] = ink(k);
                }
            }
        }
    }
    /// The part of the chart left and above of the sheet's corner when `at`
    /// (in dots of the place) is in the middle; it stops at the edges.
    fn corner(&self, p: &Paper, at: (f32, f32)) -> (i32, i32) {
        let f = |at: f32, len: i32, view: i32| {
            let c = self.dots(at) - view / 2;
            if self.wrap {
                c
            } else if len <= view {
                (len - view) / 2
            } else {
                c.clamp(0, len - view)
            }
        };
        (f(at.0, self.size().0, p.w), f(at.1, self.size().1, p.h))
    }
    fn size(&self) -> (i32, i32) {
        (self.img.w * self.zoom, self.img.h * self.zoom)
    }
    /// The nearest place to look at that keeps the sheet full (in dots of the
    /// place); a chart smaller than the sheet lies in the middle.
    pub fn held(&self, p: &Paper, m: &Map, at: (f32, f32)) -> (f32, f32) {
        let k = self.scale * self.zoom as f32;
        let f = |at: f32, from: i32, len: i32, view: i32| {
            let (from, len, half) = ((from * 16) as f32, len as f32 / k, view as f32 / k / 2.0);
            if self.wrap {
                at
            } else if len <= half * 2.0 {
                from + len / 2.0
            } else {
                at.clamp(from + half, from + len - half)
            }
        };
        (f(at.0, m.range.0, self.size().0, p.w), f(at.1, m.range.1, self.size().1, p.h))
    }
    /// The corner's small map with the party, looking `dir`, in its middle; drawn
    /// anew only when a dot of it changes.
    pub fn show_small(&mut self, d: &mut Img, (p, signs): (&Paper, &Signs), m: &Map, (x, y): (i32, i32), at: (f32, f32), dir: u8) {
        let on = (at.0 - (m.range.0 * 16) as f32, at.1 - (m.range.1 * 16) as f32);
        let now = (self.corner(p, on), (self.dots(on.0), self.dots(on.1)), dir);
        if self.kept.as_ref().is_none_or(|k| k.0 != now) {
            let mut o = Img::new(p.w, p.h);
            self.show(&mut o, p, signs, m, (0, 0), at, (at, Some(dir)));
            self.kept = Some((now, o));
        }
        d.blit(&p.edge, x - (p.edge.w - p.w) / 2, y - (p.edge.h - p.h) / 2);
        if let Some((_, o)) = &self.kept {
            d.blit(o, x, y);
        }
    }
    /// Dots of the place as dots of the chart.
    fn dots(&self, w: f32) -> i32 {
        (w * self.scale * self.zoom as f32).round() as i32
    }
    /// Puts paper, chart, signs and the party (`at`) on the screen at `x`, `y`,
    /// with `look` in the middle.
    pub fn show(&self, d: &mut Img, p: &Paper, signs: &Signs, m: &Map, (x, y): (i32, i32), look: (f32, f32), (at, dir): ((f32, f32), Option<u8>)) {
        // Places on the chart count from the corner of the map's own part.
        let (left, up) = ((m.range.0 * 16) as f32, (m.range.1 * 16) as f32);
        let (at, look) = ((at.0 - left, at.1 - up), (look.0 - left, look.1 - up));
        let (cx, cy) = self.corner(p, look);
        let (cw, ch) = self.size();
        d.blit(&p.edge, x - (p.edge.w - p.w) / 2, y - (p.edge.h - p.h) / 2);
        for sy in 0..p.h {
            // Where nothing is mixed the whole row goes over at once.
            let (v, py) = (cy + sy, y + sy);
            let (mut from, mut to) = p.bare[sy as usize];
            if self.zoom == 1 && !self.wrap && py >= 0 && py < d.h {
                let clear = |len: i32, view: i32| if len < view { (SOFT - 1, len - SOFT + 1) } else { (0, len) };
                let ((l, r), (t, b)) = (clear(cw, p.w), clear(ch, p.h));
                (from, to) = (from.max(l - cx).max(-x - d.ox), to.min(r - cx).min(d.w - x - d.ox));
                if v < t || v >= b || from >= to || self.img.px[(v * cw) as usize] >> 24 == 0 {
                    (from, to) = (0, 0);
                }
            } else {
                (from, to) = (0, 0);
            }
            if from < to {
                let (s, t) = ((v * cw + cx + from) as usize, (py * d.w + x + d.ox + from) as usize);
                let n = (to - from) as usize;
                d.px[t..t + n].copy_from_slice(&self.img.px[s..s + n]);
            }
            for (l, r) in [(0, from), (to, p.w)] {
                d.part(&p.sheet, (l, sy, r - l, 1), x + l, py, O);
            }
            for sx in (0..from).chain(to..p.w) {
                let mut a = p.mask[(sy * p.w + sx) as usize] as u32;
                let (mut u, mut v) = (cx + sx, cy + sy);
                if self.wrap {
                    (u, v) = (u.rem_euclid(cw), v.rem_euclid(ch));
                } else {
                    // A place smaller than the sheet fades into the paper.
                    let f = |u: i32, len: i32, view: i32| if len < view { (u + 1).min(len - u).clamp(0, SOFT) as u32 } else { SOFT as u32 };
                    a = a * f(u, cw, p.w) * f(v, ch, p.h) / (SOFT * SOFT) as u32;
                }
                let (px, py) = (x + sx + d.ox, y + sy);
                if a == 0 || px < 0 || py < 0 || px >= d.w || py >= d.h {
                    continue;
                }
                let c = self.img.px[(v / self.zoom * self.img.w + u / self.zoom) as usize];
                if c >> 24 == 0 {
                    continue;
                }
                let t = &mut d.px[(py * d.w + px) as usize];
                let f = |s: u32| (((*t >> s & 255) * (255 - a) + (c >> s & 255) * a) / 255) << s;
                *t = 0xff000000 | f(16) | f(8) | f(0);
            }
        }
        let place = |wx: f32, wy: f32| {
            let f = |w: f32, c: i32, len: i32, view: i32| {
                let k = self.dots(w) - c;
                if self.wrap {
                    (k + (len - view) / 2).rem_euclid(len) - (len - view) / 2
                } else {
                    k
                }
            };
            (f(wx, cx, cw, p.w), f(wy, cy, ch, p.h))
        };
        let mut put = |i: &Img, (kx, ky): (i32, i32)| {
            if (0..p.w).contains(&kx) && (0..p.h).contains(&ky) {
                // Signs near the rim are cut off with the map.
                let (l, t) = ((kx - i.w / 2).max(0), (ky - i.h / 2).max(0));
                let (r, b) = ((kx - i.w / 2 + i.w).min(p.w), (ky - i.h / 2 + i.h).min(p.h));
                d.part(i, (l - (kx - i.w / 2), t - (ky - i.h / 2), r - l, b - t), x + l, y + t, O);
            }
        };
        for o in m.objs.iter().filter(|o| o.kind() == 18) {
            let kind = o.i("minimap_icon_type");
            if let Some(i) = signs.0.get(&kind).filter(|_| kind != PARTY) {
                put(i, place((o.x * 16 + 8) as f32 - left, (o.y * 16 + 8) as f32 - up));
            }
        }
        if let (Some(i), Some(dir)) = (signs.0.get(&PARTY), dir) {
            put(&turned(i, dir), place(at.0, at.1));
        }
        for (sy, &(from, to)) in p.bare.iter().enumerate() {
            for (l, r) in [(0, from), (to, p.w)] {
                d.part(&p.veil, (l, sy as i32, r - l, 1), x + l, y + sy as i32, O);
            }
        }
    }
}
fn ink(k: f32) -> u32 {
    let f = |i: usize| ((DARK[i] + (PALE[i] - DARK[i]) * k).min(1.0) * 255.0 + 0.5) as u32;
    0xff000000 | f(0) << 16 | f(1) << 8 | f(2)
}
/// The arrow points down in its picture; 0 up, 1 right, 2 down, 3 left.
pub fn turned(s: &Img, dir: u8) -> Img {
    let mut o = s.clone();
    let n = s.w;
    for y in 0..n {
        for x in 0..n {
            let (u, v) = match dir {
                0 => (n - 1 - x, n - 1 - y),
                1 => (n - 1 - y, x),
                3 => (y, n - 1 - x),
                _ => (x, y),
            };
            o.px[(y * n + x) as usize] = s.px[(v * n + u) as usize];
        }
    }
    o
}
