//! What is to be painted: corners and triangles of everything that shows now.
use super::*;

/// A run of triangles that share one look.
#[derive(Clone)]
pub struct Batch {
    pub look: Look,
    pub tris: std::ops::Range<usize>,
    pub key: (i32, i32, f32, usize),
}
/// Everything of one layer, back to front.
#[derive(Default)]
pub struct Scene {
    /// It is filmed on a sheet of its own, 512 dots each way, not the screen.
    pub sheet: bool,
    pub v: Vec<V>,
    pub tris: Vec<[u32; 3]>,
    pub batches: Vec<Batch>,
}

/// The middle of the original's battle picture on ours.
pub const MIDDLE: (f32, f32) = (160.0, 116.0);

impl Show {
    pub fn has(&self, layer: usize) -> bool {
        self.casts.iter().any(|c| c.on_layer(layer) && c.started)
    }
    pub fn scene(&self, layer: usize, out: &mut Scene) {
        out.v.clear();
        out.tris.clear();
        out.batches.clear();
        // How wide the cameras see: a dot's largest size is a share of that
        // (FFVI's Flash, 1, covers the whole 16:9 screen).
        let broad = if layer < 4 { 512.0 } else { 384.0 };
        for c in self.casts.iter().filter(|c| c.on_layer(layer) && c.started) {
            let (first_v, first_b) = (out.v.len(), out.batches.len());
            for (i, s) in c.nodes.iter().enumerate() {
                let x = &self.fx.nodes[c.root + i];
                if let (Some(d), Some(p)) = (&x.draw, &x.ps) {
                    // turned over against the effect as a whole
                    let turned = (s.ws[0] < 0.0) != (c.nodes[0].ws[0] < 0.0);
                    self.lay_dots(out, s, d, p, turned, broad);
                }
                if !s.seen {
                    continue;
                }
                if let Some((m, mat, order)) = &x.solid {
                    let from = out.tris.len();
                    let b = out.v.len() as u32;
                    for (k, (p, uv)) in m.v.iter().zip(&m.uv).enumerate() {
                        // (a point hangs on its bone, if the shape has bones)
                        let hung = m.bone.get(k).and_then(|b| x.bones.get(*b)).and_then(|b| c.nodes.get(b.checked_sub(c.root)?));
                        let (s, a) = hung.map_or((s, 1.0), |b| (b, m.a[k]));
                        let w = add(s.wp, through(&s.wm, *p));
                        out.v.push(V { x: MIDDLE.0 + w[0], y: MIDDLE.1 - w[1], u: uv[0], v: uv[1], c: [1.0, 1.0, 1.0, a] });
                    }
                    out.tris.extend(m.i.iter().map(|t| t.map(|k| k + b)));
                    self.batch(out, s, Some(*mat), *order, s.wp[2], from, false);
                }
                if let Some(q) = &x.flat {
                    if !self.lay_flat(out, s, q) {
                        continue;
                    }
                }
                if let Some(r) = &x.ribbon {
                    let from = out.tris.len();
                    let mut line: Vec<V3> = s.tail.iter().map(|q| q.0).collect();
                    line.push(s.wp);
                    tape(out, &line, |v| v, 1.0, [1.0; 4], &r.width, &r.cols, 0.5);
                    self.batch(out, s, r.mat, r.order, s.wp[2], from, true);
                }
            }
            if out.v.len() > first_v && crate::base::trace::on() {
                let p = c.nodes[0].wp;
                crate::base::trace::part(&self.fx.nodes[c.root].name, (if c.reverse { -p[0] } else { p[0] }, p[1]), layer);
            }
            if c.reverse {
                for v in &mut out.v[first_v..] {
                    v.x = 2.0 * MIDDLE.0 - v.x;
                }
                for b in &mut out.batches[first_b..] {
                    b.look.other_side();
                }
            }
        }
        // An opening is measured from the middle of the whole screen.
        if self.seen.is_some() {
            for v in &mut out.v {
                v.y += 120.0 - MIDDLE.1;
            }
        }
        out.batches.sort_by(|a, b| (a.key.0, a.key.1).cmp(&(b.key.0, b.key.1)).then(a.key.2.total_cmp(&b.key.2)).then(a.key.3.cmp(&b.key.3)));
    }
    /// The triangles since `from` become one batch, drawn with their material.
    pub(super) fn batch(&self, out: &mut Scene, s: &State, mat: Option<usize>, order: i32, z: f32, from: usize, thin: bool) {
        if let Some(l) = mat.and_then(|m| self.fx.looks.get(m)).filter(|_| out.tris.len() > from) {
            let mut look = l.clone();
            look.set(&s.over, self.t);
            if thin {
                look.both_sides();
            }
            let key = (order, l.queue, -z, out.batches.len());
            out.batches.push(Batch { look, tris: from..out.tris.len(), key });
        } else {
            out.tris.truncate(from);
        }
    }
    /// The dots of one system, and the trails behind them.
    pub(super) fn lay_dots(&self, out: &mut Scene, s: &State, d: &Draw, p: &System, turned: bool, broad: f32) {
        let (from, first) = (out.tris.len(), out.v.len());
        let mat = d.mats.first().copied().flatten();
        let sheet = p.tiles.as_ref();
        let mut dots: Vec<&Dot> = s.sys.dots.iter().collect();
        match d.sort {
            2 => dots.sort_by(|a, b| b.age.total_cmp(&a.age)),
            3 => dots.sort_by(|a, b| a.age.total_cmp(&b.age)),
            1 => dots.sort_by(|a, b| b.pos[2].total_cmp(&a.pos[2])),
            _ => dots.sort_by_key(|a| a.id),
        }
        if mat.is_some() && d.mode != 5 {
            for o in &dots {
                draw_dot(out, s, d, p, (sheet, &self.fx.cells), o, turned, broad);
            }
        }
        // (single pictures bring their own sheet along)
        let own = s.skin.clone().or_else(|| s.side.or(sheet.and_then(|k| k.cells.first().copied())).and_then(|c| self.fx.cells.get(c)).map(|c| c.tex.clone()));
        // This screen is taller than the original's: what fills
        // the picture there has to fill it here too.
        if d.mode == 4 && mat.and_then(|m| self.fx.looks.get(m)).is_some_and(|l| l.solid()) && wide(&out.v[first..]) {
            for v in &mut out.v[first..] {
                v.y = MIDDLE.1 + (v.y - MIDDLE.1) * 1.2;
            }
        }
        // The second material is the trails'; every one after it draws the same
        // dots once more (the bright middle of tests/cases/ff6/strikes-6's bursts).
        let end = out.tris.len();
        for m in d.mats.iter().enumerate().filter(|m| m.0 != 1).map(|m| *m.1) {
            if m.is_none() || out.tris.len() < end {
                break;
            }
            self.batch(out, s, m, d.order, s.wp[2] + d.fudge, from, false);
            if let (Some(t), Some(l)) = (&own, out.batches.last_mut().filter(|l| l.tris.start == from)) {
                l.look.shows(t.clone());
            }
        }
        if let Some(m) = p.trail.as_ref().filter(|m| m.joined && !dots.is_empty()) {
            let from = out.tris.len();
            dots.sort_by_key(|a| a.id);
            let line: Vec<V3> = dots.iter().map(|o| o.pos).collect();
            let o = dots[0];
            let mut col = m.cols.at((o.age / o.life).min(1.0), of(o.seed, 28));
            if m.tint {
                col = times4(col, tone(p, o));
            }
            // As wide as the fountains in the original's pictures.
            let w = if m.by_size { grown(p, o)[0] * s.scale_for(p)[1].abs() } else { 1.0 };
            tape(out, &line, |v| if p.world { v } else { s.out(p, v) }, w, col, &m.width, &m.along, of(o.seed, 27));
            self.batch(out, s, d.mats.get(1).copied().flatten().or(mat), d.order, s.wp[2] + d.fudge, from, true);
        } else if let Some(m) = &p.trail {
            let from = out.tris.len();
            let there = p.world || m.world;
            for o in &dots {
                let t = (o.age / o.life).min(1.0);
                let mut col = m.cols.at(t, of(o.seed, 28));
                if m.tint {
                    col = times4(col, tone(p, o));
                }
                let sc = s.scale_for(p);
                let w = if m.by_size { grown(p, o)[0] * sc[0].abs() } else { 1.0 };
                let mut line: Vec<V3> = o.trail.iter().map(|q| q.0).collect();
                line.push(if m.world && !p.world { s.out(p, o.pos) } else { o.pos });
                tape(out, &line, |v| if there { v } else { s.out(p, v) }, w, col, &m.width, &m.along, of(o.seed, 27));
            }
            for (l, col, w, _) in &s.sys.left {
                let line: Vec<V3> = l.iter().map(|q| q.0).collect();
                let w = if m.by_size { w * s.scale_for(p)[0].abs() } else { 1.0 };
                tape(out, &line, |v| if there { v } else { s.out(p, v) }, w, *col, &m.width, &m.along, 0.5);
            }
            self.batch(out, s, d.mats.get(1).copied().flatten().or(mat), d.order, s.wp[2] + d.fudge, from, true);
        }
    }
    /// A flat picture, or the field itself. False for a picture of its own.
    pub(super) fn lay_flat(&self, out: &mut Scene, s: &State, q: &Flat) -> bool {
        let from = out.tris.len();
        let b = out.v.len() as u32;
        let told = |k: &str| s.over.iter().find(|o| o.0 == k).map(|o| o.1);
        let c = ["col.r", "col.g", "col.b", "col.a"];
        let c: [f32; 4] = std::array::from_fn(|i| told(c[i]).unwrap_or(q.col[i]).max(0.0));
        if q.size.is_none() && self.seen.is_none() {
            let n = told("sprite").map_or(s.side.or(q.cell), |n| (n >= 0.0).then_some(n.round() as usize));
            let Some(e) = n.and_then(|n| self.fx.cells.get(n)) else { return false };
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let side = |k: usize, i: i32| if q.flip[k] { e.pivot[k] - i as f32 } else { i as f32 - e.pivot[k] };
                let w = add(s.wp, through(&s.wm, [e.size[0] * side(0, i), e.size[1] * side(1, j), 0.0]));
                out.v.push(V { x: MIDDLE.0 + w[0], y: MIDDLE.1 - w[1], u: e.at[i as usize * 2], v: e.at[j as usize * 2 + 1], c });
            }
            if c[3] > 0.0 {
                out.tris.extend([[b, b + 2, b + 1], [b + 1, b + 2, b + 3]]);
            }
            self.batch(out, s, Some(q.mat), q.order, s.wp[2], from, true);
            // (its material's own picture is coloured already)
            if let Some(l) = out.batches.last_mut().filter(|l| l.tris.start == from && !l.look.has(&e.name)) {
                l.look.shows(e.tex.clone());
            }
            return false;
        }
        // The field fills the screen; how near it is seen is said
        // by the share of it that shows.
        let size = q.size.unwrap_or([self.wide, 240.0]);
        let part = match (&self.seen, q.size) {
            (Some((_, all)), None) => [self.wide / all[0], 240.0 / all[1]].map(|k| k * told("_UVScale").unwrap_or(1.0) * 0.5),
            _ => [0.5; 2],
        };
        for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let w = add(s.wp, through(&s.wm, [size[0] * 0.5 * i, size[1] * 0.5 * j, 0.0]));
            out.v.push(V { x: MIDDLE.0 + w[0], y: MIDDLE.1 - w[1], u: 0.5 + part[0] * i, v: 0.5 + part[1] * j, c });
        }
        if c[3] > 0.0 {
            out.tris.extend([[b, b + 2, b + 1], [b + 1, b + 2, b + 3]]);
        }
        self.batch(out, s, Some(q.mat), q.order, s.wp[2], from, true);
        if let (None, Some((t, _)), Some(l)) = (q.size, &self.seen, out.batches.last_mut().filter(|l| l.tris.start == from)) {
            l.look.shows(t.clone());
        }
        true
    }
}

/// Whether a part among the fighters (layer 4) hides them: one laid on a
/// figure unless it lies deeper (as deep: Ymir's Slime, measured), one for the
/// whole screen only when it is well before them.
pub(super) fn covers(part: &[Node], all: bool) -> bool {
    let near = part[0].pos[2] + nearest(part);
    if all {
        near < -5.0
    } else {
        near < 5.0
    }
}
/// How near the nearest thing drawn in a part lies, from the part's own place.
pub(super) fn nearest(part: &[Node]) -> f32 {
    let up = part[0].up;
    let base = part.iter().map(|x| x.up).filter(|&u| u != up).min().unwrap_or(0);
    let mut z = vec![0.0f32; part.len()];
    let mut near = f32::MAX;
    for i in 0..part.len() {
        if i > 0 {
            z[i] = z[(part[i].up - base).clamp(0, i as i32 - 1) as usize] + part[i].pos[2];
        }
        if part[i].flat.is_some() || part[i].draw.is_some() || part[i].solid.is_some() {
            near = near.min(z[i]);
        }
    }
    if near == f32::MAX {
        0.0
    } else {
        near
    }
}

/// Whether these reach from side to side of the screen.
pub(super) fn wide(v: &[V]) -> bool {
    let (a, b) = v.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.x), r.1.max(p.x)));
    b - a > 320.0
}

/// How far past the 4:3 middle a wider screen reaches on each side (854×480).
pub(super) const SIDE: f32 = 54.0;
pub(super) fn quad(out: &mut Scene, p: [[f32; 2]; 4], uv: [f32; 4], c: [f32; 4]) {
    // off the picture altogether, even a 16:9 one (54 dots more each side)
    let (x0, x1) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q[0]), a.1.max(q[0])));
    let (y0, y1) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q[1]), a.1.max(q[1])));
    let at = |x: f32, y: f32| (MIDDLE.0 + x, MIDDLE.1 - y);
    let gone = if out.sheet {
        x1 < -256.0 || x0 > 256.0 || y1 < -256.0 || y0 > 256.0
    } else {
        MIDDLE.0 + x1 < -SIDE || MIDDLE.0 + x0 > 320.0 + SIDE || MIDDLE.1 - y1 > 240.0 || MIDDLE.1 - y0 < 0.0
    };
    if !(x1 - x0).is_finite() || gone {
        return;
    }
    let b = out.v.len() as u32;
    for (q, (u, v)) in p.iter().zip([(uv[0], uv[1]), (uv[2], uv[1]), (uv[0], uv[3]), (uv[2], uv[3])]) {
        let (x, y) = at(q[0], q[1]);
        out.v.push(V { x, y, u, v, c });
    }
    out.tris.push([b, b + 2, b + 1]);
    out.tris.push([b + 1, b + 2, b + 3]);
}

/// The corners of a particle stretched along its flight: its height lies
/// along the way it goes, its width across (tests/cases/ff6/guard-slash). So
/// its pivot's second number shifts it forwards, by twice its height each
/// (the sparks of `strikes-3`, `strikes-4`; the length scale doesn't count),
/// the first to its right (estimated).
pub(super) fn stretched(at: (f32, f32), (wide, high): (f32, f32), (ux, uy): (f32, f32), speed: f32, d: &Draw) -> [[f32; 2]; 4] {
    let long = high * d.lscale + speed * d.vscale;
    let half = wide * 0.5;
    let (on, right) = (d.pivot[1] * high * 2.0, d.pivot[0] * wide);
    let (hx, hy) = (at.0 + ux * on + uy * right, at.1 + uy * on - ux * right);
    let (tx, ty) = (hx - ux * long, hy - uy * long);
    let (nx, ny) = (-uy * half, ux * half);
    [[hx - nx, hy - ny], [tx - nx, ty - ny], [hx + nx, hy + ny], [tx + nx, ty + ny]]
}

pub(super) fn draw_dot(out: &mut Scene, s: &State, d: &Draw, p: &System, (sheet, cells): (Option<&Tiles>, &[Cell]), o: &Dot, flip: bool, broad: f32) {
    let t = (o.age / o.life).min(1.0);
    let col = tone(p, o);
    if col[3] <= 0.002 {
        return;
    }
    let sc = s.scale_for(p);
    let mut z = grown(p, o);
    z = [z[0] * sc[0].abs(), z[1] * sc[1].abs(), z[2] * sc[2].abs()];
    if z[0] == 0.0 && z[1] == 0.0 {
        return;
    }
    let at = if p.world { o.pos } else { s.out(p, o.pos) };
    let mut uv = [0.0, 0.0, 1.0, 1.0];
    if let Some(k) = sheet.filter(|k| !k.cells.is_empty()) {
        let n = k.cells.len() as f32;
        let run = match k.fps {
            Some(f) => o.age * f / n,
            None => k.frame.at((t * k.cycles.max(0.001)).fract().max(if t >= 1.0 { 0.999 } else { 0.0 }), of(o.seed, 25)),
        };
        // (where it starts is a picture's number)
        let c = ((k.start.at(0.0, of(o.seed, 26)) + run) * n + 1e-3).floor() as usize % k.cells.len();
        if let Some(e) = s.side.or(Some(k.cells[c])).and_then(|c| cells.get(c)) {
            uv = e.at;
        }
    } else if let Some(k) = sheet {
        let cells = if k.row { k.x } else { k.x * k.y };
        let run = match k.fps {
            Some(f) => o.age * f / cells as f32,
            None => k.frame.at((t * k.cycles.max(0.001)).fract().max(if t >= 1.0 { 0.999 } else { 0.0 }), of(o.seed, 25)),
        };
        let c = ((k.start.at(0.0, of(o.seed, 26)) + run) * cells as f32 + 1e-3).floor() as i32;
        let c = c.rem_euclid(cells);
        let row = if !k.row {
            c / k.x
        } else if k.any {
            (of(o.seed, 24) * k.y as f32) as i32
        } else {
            k.index
        };
        let (x, y) = ((c % k.x) as f32, (k.y - 1 - row.clamp(0, k.y - 1)) as f32);
        let (w, h) = (1.0 / k.x as f32, 1.0 / k.y as f32);
        uv = [x * w, y * h, (x + 1.0) * w, (y + 1.0) * h];
    }
    if flip != d.flip[0] && d.mode != 4 {
        uv.swap(0, 2);
    }
    if d.flip[1] && d.mode != 4 {
        uv.swap(1, 3);
    }
    match d.mode {
        4 => {
            let Some(m) = d.meshes.get(((of(o.seed, 23) * d.meshes.len() as f32) as usize).min(d.meshes.len().max(1) - 1)) else { return };
            let mut q = if p.rots.len() == 3 || p.rot3.len() == 2 { euler(o.rot) } else { axis(o.spin, o.rot[2]) };
            if let Some(b) = o.base {
                q = qmul(b, q);
            }
            q = match d.align {
                2 => qmul(s.wq, q),
                4 => {
                    let w = if p.world { o.went } else { turn(s.wq, each(sc, o.went)) };
                    qmul(facing(w), q)
                }
                _ => q,
            };
            let b = out.v.len() as u32;
            let mirror = if flip != d.flip[0] { -1.0 } else { 1.0 };
            for ((v, w), &a) in m.v.iter().zip(&m.uv).zip(&m.a) {
                // (its depth counts towards the viewer: the flail's arc in `weapons-moogles`)
                let v = [v[0] * mirror + d.pivot[0], v[1] + d.pivot[1], v[2] - d.pivot[2]];
                let r = add(at, turn(q, each(v, z)));
                out.v.push(V {
                    x: MIDDLE.0 + r[0],
                    y: MIDDLE.1 - r[1],
                    u: uv[0] + w[0] * (uv[2] - uv[0]),
                    v: uv[1] + w[1] * (uv[3] - uv[1]),
                    c: [col[0], col[1], col[2], col[3] * a],
                });
            }
            // a mirrored shape still shows the same side
            out.tris.extend(m.i.iter().map(|t| if mirror < 0.0 { [t[0] + b, t[2] + b, t[1] + b] } else { t.map(|k| k + b) }));
        }
        1 => {
            let w = if p.world { o.went } else { turn(s.wq, each(sc, o.went)) };
            let l = (w[0] * w[0] + w[1] * w[1]).sqrt();
            if l < 1e-4 {
                return;
            }
            quad(out, stretched((at[0], at[1]), (z[0], z[1]), (w[0] / l, w[1] / l), l, d), uv, col);
        }
        _ => {
            // no larger than a share of the picture's width
            let top = d.max * broad;
            let big = z[0].max(z[1]);
            if big > top && big > 0.0 {
                let k = top / big;
                z = mul(z, k);
            }
            let (px, py) = (d.pivot[0], d.pivot[1]);
            let c = [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]].map(|k: [f32; 2]| [(k[0] + px) * z[0], (k[1] + py) * z[1], 0.0]);
            let flat = d.align == 0 && o.base.is_none() && o.rot[0] == 0.0 && o.rot[1] == 0.0;
            let r = [o.rot[0], o.rot[1], -o.rot[2]];
            let mut q = if flat { axis([0.0, 0.0, 1.0], r[2]) } else { euler(r) };
            if let Some(b) = o.base {
                q = qmul(b, q);
            }
            // Dots laid along their way also turn with the part they belong to.
            if d.align == 2 || (o.base.is_some() && d.align == 0) {
                q = qmul(s.wq, q);
            }
            let c = c.map(|v| {
                let v = add(at, turn(q, v));
                [v[0], v[1]]
            });
            quad(out, c, uv, col);
        }
    }
}

/// A ribbon through the points, oldest first, always seen flat.
pub(super) fn tape(out: &mut Scene, line: &[V3], to: impl Fn(V3) -> V3, w: f32, col: [f32; 4], width: &Curve, along: &Colour, r: f32) {
    let p: Vec<V3> = line.iter().rev().map(|v| to(*v)).collect();
    let mut far = vec![0.0];
    for k in p.windows(2) {
        let d = [k[1][0] - k[0][0], k[1][1] - k[0][1], 0.0];
        far.push(far[far.len() - 1] + size_of(d));
    }
    let all = far[far.len() - 1];
    if p.len() < 2 || all < 0.05 {
        return;
    }
    let b = out.v.len() as u32;
    for i in 0..p.len() {
        let (a, c) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
        let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-5);
        let t = far[i] / all;
        let h = width.at(t, r) * w * 0.5;
        let (nx, ny) = (-dy / l * h, dx / l * h);
        let c = times4(col, along.at(t, r));
        out.v.push(V { x: MIDDLE.0 + p[i][0] - nx, y: MIDDLE.1 - (p[i][1] - ny), u: t, v: 0.0, c });
        out.v.push(V { x: MIDDLE.0 + p[i][0] + nx, y: MIDDLE.1 - (p[i][1] + ny), u: t, v: 1.0, c });
        if i > 0 {
            let k = b + i as u32 * 2;
            out.tris.push([k - 2, k - 1, k]);
            out.tris.push([k - 1, k + 1, k]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A flat cut that flies to the right stays flat: no upright lines.
    #[test]
    fn stretched_particles_lie_along_their_flight() {
        let d = Draw { mode: 1, lscale: 2.0, ..Draw::default() };
        let q = stretched((0.0, 0.0), (1.0, 20.0), (1.0, 0.0), 1.0, &d);
        let size = |k: usize| q.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - q.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
        assert_eq!((size(0), size(1)), (40.0, 1.0));
    }
}
