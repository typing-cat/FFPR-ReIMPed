//! Paints the triangles of the battle effects, each dot shaded the way the
//! original's one effect material does it.
pub use super::look::*;
pub use super::tex::*;
use crate::base::crew::STRIP;
use crate::draw::gfx::{put_sheet, Img};
use crate::fx::lean::{self, How};
use crate::fx::quick::Extra;
use crate::fx::Scene;

#[derive(Clone, Copy)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    pub c: [f32; 4],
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
                    *d = *d & 0x00ff_ffff | crate::fx::quick::cover((s[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u32, was) << 24;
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
pub(super) fn load(s: &Scene) -> f32 {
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
    let size = if rush { 1 } else { lean::size(dots) };
    let t0 = std::time::Instant::now();
    if size == 1 {
        paint_full(scene, dst, apart, dots);
    } else {
        paint_lean(scene, dst, apart.is_some(), size);
    }
    lean::took(size, dots, t0.elapsed().as_secs_f32() * 1000.0);
}
/// The same with what has the most dots painted `n` times smaller.
fn paint_lean(scene: &Scene, dst: &mut Img, apart: bool, n: usize) {
    let (w, h, ox) = (dst.w as usize, dst.h as usize, dst.ox as f32);
    // (a sheet of its own is small as a whole)
    for (run, how) in lean::runs(scene, apart) {
        if how == How::Sharp {
            let part = Scene { v: scene.v.clone(), tris: scene.tris.clone(), batches: scene.batches[run].to_vec(), ..Default::default() };
            paint_full(&part, dst, None, load(&part));
            continue;
        }
        let part = lean::shrunk(scene, run, n, ox, if apart { None } else { Some(how) });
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
            enlarge(&sheet.px, n, &mut dst.px, w, |d, s| crate::fx::quick::lay_ready(d, s, false));
            continue;
        }
        let less = |a: u32, b: u32| (0..3).map(|i| (a >> (8 * i) & 255).saturating_sub(b >> (8 * i) & 255) << (8 * i)).sum::<u32>();
        // What is still seen of the picture, and what came to it or went.
        let left = |s: u32, w: u32| (0..3).map(|i| (((w >> (8 * i) & 255) * (255 - (s >> 24)) + 127) / 255) << (8 * i)).sum::<u32>();
        let more: Vec<u32> = sheet.px.iter().zip(&was).map(|(s, w)| s & 0xff00_0000 | less(*s, left(*s, *w))).collect();
        let gone: Vec<u32> = sheet.px.iter().zip(&was).map(|(s, w)| less(left(*s, *w), *s)).collect();
        if more.iter().any(|p| *p != 0) {
            enlarge(&more, n, &mut dst.px, w, |d, s| crate::fx::quick::lay_ready(d, s, false));
        }
        if gone.iter().any(|p| *p != 0) {
            enlarge(&gone, n, &mut dst.px, w, |d, s| *d = *d & 0xff00_0000 | less(*d, s));
        }
    }
}
/// The columns and rows a scene can touch.
fn reach(scene: &Scene, ox: f32, size: (usize, usize)) -> [std::ops::Range<usize>; 2] {
    if scene.batches.iter().any(|b| b.look.is_rush()) {
        return [0..size.0, 0..size.1];
    }
    let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
    for v in scene.batches.iter().flat_map(|b| &scene.tris[b.tris.clone()]).flatten().map(|&i| &scene.v[i as usize]) {
        for (k, at) in [v.x + ox, v.y].into_iter().enumerate() {
            (a[k], b[k]) = (a[k].min(at), b[k].max(at));
        }
    }
    let span = |k: usize, most: usize| {
        let end = (b[k] + 2.0).clamp(0.0, most as f32) as usize;
        ((a[k] - 2.0).max(0.0) as usize).min(end)..end
    };
    [span(0, size.0), span(1, size.1)]
}
fn paint_full(scene: &Scene, dst: &mut Img, apart: Option<&mut Vec<u32>>, dots: f32) {
    let (w, h) = (dst.w as usize, dst.h as usize);
    // Effects are placed in the middle zone of a wider picture.
    let ox = dst.ox as f32;
    let hands = if dots > 6000.0 { crate::base::crew::hands() } else { 1 };
    // Low strips, handed out in turn, keep all helpers busy.
    let tall = if hands == 1 { h } else { (h / 15).clamp(3, STRIP) };
    let [cols, lines] = reach(scene, ox, (w, h));
    let done = |d: &mut [u32], sheet: Option<&mut [u32]>, y: usize| match sheet {
        None => rows(scene, d, w, y as i32, ox),
        Some(s) => {
            // (only where the scene reaches: most are a spark on a clear sheet)
            let lines = lines.start.max(y)..lines.end.min(y + d.len() / w);
            let of = |l: usize| (l - y) * w + cols.start..(l - y) * w + cols.end;
            lines.clone().for_each(|l| s[of(l)].fill(0));
            rows(scene, s, w, y as i32, ox);
            for l in lines {
                for (d, s) in d[of(l)].iter_mut().zip(&s[of(l)]) {
                    if *s != 0 {
                        put_sheet(d, *s);
                    }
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
    crate::base::crew::all(&run);
}
/// Films a scene anew on a sheet, but only these columns and rows of it.
pub fn paint_only(scene: &Scene, dst: &mut Img, [cols, lines]: &[Vec<std::ops::Range<i32>>; 2]) {
    let w = dst.w as usize;
    let line = |y: i32| lines.iter().any(|r| r.contains(&y));
    crate::draw::water::strips(&mut dst.px, w, |y0, part| {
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
/// Adds a scene to a square sheet `size` dots wide, whose middle is
/// the scene's and which shows `half` units each way.
pub fn film(scene: &mut Scene, px: &mut [u32], size: usize, half: f32) {
    let (k, mid) = (size as f32 / 2.0 / half, size as f32 / 2.0);
    for v in &mut scene.v {
        (v.x, v.y) = ((v.x - crate::fx::MIDDLE.0) * k + mid, (v.y - crate::fx::MIDDLE.1) * k + mid);
    }
    if !scene.batches.is_empty() {
        crate::draw::water::strips(px, size, |y0, part| rows(scene, part, size, y0, 0.0));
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
        enlarge(&small, 4, &mut dst.px, w, |d, s| crate::fx::quick::lay_ready(d, s, false));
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
    crate::draw::water::strips(dst, w, |y0, part| {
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
    let size = lean::size(all);
    let t0 = std::time::Instant::now();
    if size > 1 {
        paint_lean(scene, dst, true, size);
        return lean::took(size, all, t0.elapsed().as_secs_f32() * 1000.0);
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
            enlarge(&small.px, 4, &mut dst.px, w, |d, s| crate::fx::quick::lay_ready(d, s, adds));
        } else {
            paint_full(&part, dst, None, load(&part));
        }
        from = to;
    }
    lean::took(1, all, t0.elapsed().as_secs_f32() * 1000.0);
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
    use std::sync::Arc;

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
                    to.iter_mut().zip(sheet).for_each(|(d, s)| crate::fx::quick::lay_ready(d, s, false));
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
