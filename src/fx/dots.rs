//! The particles: how they are born, fly, change and end.
use super::*;

impl Source {
    pub(super) fn new(wait: f32) -> Source {
        Source { t: -1e-4, wait, acc: 0.0, of: None, at: [0.0; 3], vel: [0.0; 3], col: [1.0; 4], size: 1.0, done: false }
    }
}

impl State {
    pub(super) fn play(&mut self, k: &Track, t: f32) {
        let v: Vec<f32> = k.c.iter().map(|c| on_steps(c, t)).collect();
        match (k.what.as_str(), v.len()) {
            ("pos", 3) => self.pos = [v[0], v[1], v[2]],
            ("scale", 3) => self.scale = [v[0], v[1], v[2]],
            ("rot", 4) => {
                let l = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                self.rot = [v[0] / l, v[1] / l, v[2] / l, v[3] / l];
            }
            ("euler", 3) => self.rot = euler(mul([v[0], v[1], v[2]], std::f32::consts::PI / 180.0)),
            ("on", 1) => self.on = v[0] > 0.5,
            ("speed", 1) => self.speed = v[0].max(0.0),
            (w, 1) => match self.over.iter_mut().find(|o| o.0 == w) {
                Some(o) => o.1 = v[0],
                None => self.over.push((w.to_string(), v[0])),
            },
            _ => {}
        }
    }
    pub(super) fn scale_for(&self, p: &System) -> V3 {
        if p.own_scale {
            self.scale
        } else {
            self.ws
        }
    }
    pub(super) fn out(&self, p: &System, v: V3) -> V3 {
        add(self.wp, turn(self.wq, each(self.scale_for(p), v)))
    }
    pub(super) fn inside(&self, p: &System, v: V3) -> V3 {
        let s = self.scale_for(p);
        let d = turn(back(self.wq), sub(v, self.wp));
        let safe = |a: f32, b: f32| if b.abs() > 1e-6 { a / b } else { 0.0 };
        [safe(d[0], s[0]), safe(d[1], s[1]), safe(d[2], s[2])]
    }
}

/// Where a new dot appears and which way it heads.
/// Where a dot is born, which way it goes, and the place in the shape's picture.
pub(super) fn birth(s: &Shape, d: &mut Dice, part: f32, spread: f32) -> (V3, V3, [f32; 2]) {
    use std::f32::consts::TAU;
    let hole = 1.0 - s.thick;
    let ang = match s.arc_mode {
        // (backwards it runs from the arc's end: the sparks of `ef_ff6_hitkatanawhite`)
        1 => (part * s.arc_speed.at(part, 0.5)).rem_euclid(1.0) * s.arc,
        2 => {
            let p = (part * s.arc_speed.at(part, 0.5)).rem_euclid(2.0);
            (if p > 1.0 { 2.0 - p } else { p }) * s.arc
        }
        3 => spread * s.arc,
        _ => d.f() * s.arc,
    };
    let ball = |d: &mut Dice| {
        let z = d.f() * 2.0 - 1.0;
        let (sn, cs) = (d.f() * TAU).sin_cos();
        let r = (1.0 - z * z).max(0.0).sqrt();
        [r * cs, r * sn, z]
    };
    let disc = |d: &mut Dice| (hole * hole + (1.0 - hole * hole) * d.f()).sqrt();
    let mut uv = [0.0; 2];
    let (mut p, mut w): (V3, V3) = match s.kind {
        0..=3 => {
            let mut v = ball(d);
            if s.arc < TAU - 0.01 {
                let r = (v[0] * v[0] + v[1] * v[1]).sqrt();
                v = [r * ang.cos(), r * ang.sin(), v[2]];
            }
            if s.kind >= 2 {
                v[2] = v[2].abs();
            }
            let h3 = hole * hole * hole;
            let r = (h3 + (1.0 - h3) * d.f()).cbrt();
            (mul(v, r * s.radius), v)
        }
        4 | 7 | 8 | 9 => {
            let r = disc(d);
            let (sn, cs) = ang.sin_cos();
            let k = s.angle.tan() * r;
            let w = unit([cs * k, sn * k, 1.0]);
            let mut p = [cs * r * s.radius, sn * r * s.radius, 0.0];
            if s.kind >= 8 {
                p = add(p, mul(w, d.f() * s.length));
            }
            (p, w)
        }
        5 | 15 | 16 => ([d.f() - 0.5, d.f() - 0.5, d.f() - 0.5], [0.0, 0.0, 1.0]),
        6 => match &s.mesh {
            Some(m) if !m.v.is_empty() => {
                if s.on == 2 && !m.i.is_empty() {
                    let t = m.i[d.next() as usize % m.i.len()];
                    let (mut a, mut b) = (d.f(), d.f());
                    if a + b > 1.0 {
                        (a, b) = (1.0 - a, 1.0 - b);
                    }
                    let [p, q, r] = t.map(|i| m.v[i as usize]);
                    let c = t.map(|i| m.uv[i as usize]);
                    uv = std::array::from_fn(|k| c[0][k] + (c[1][k] - c[0][k]) * a + (c[2][k] - c[0][k]) * b);
                    (add(p, add(mul(sub(q, p), a), mul(sub(r, p), b))), m.n[t[0] as usize])
                } else {
                    let k = d.next() as usize % m.v.len();
                    uv = m.uv[k];
                    (m.v[k], m.n[k])
                }
            }
            _ => ([0.0; 3], [0.0, 0.0, 1.0]),
        },
        10 | 11 => {
            let r = disc(d) * s.radius;
            let (sn, cs) = ang.sin_cos();
            ([cs * r, sn * r, 0.0], [cs, sn, 0.0])
        }
        12 => ([(d.f() - 0.5) * 2.0 * s.radius, 0.0, 0.0], [0.0, 1.0, 0.0]),
        17 => {
            let (sn, cs) = ang.sin_cos();
            let (sb, cb) = (d.f() * TAU).sin_cos();
            let r = disc(d) * s.donut;
            let w = [cs * cb, sn * cb, sb];
            (add([cs * s.radius, sn * s.radius, 0.0], mul(w, r)), w)
        }
        18 => ([d.f() - 0.5, d.f() - 0.5, 0.0], [0.0, 0.0, 1.0]),
        _ => ([0.0; 3], [0.0, 0.0, 1.0]),
    };
    if s.jitter > 0.0 {
        p = add(p, mul(ball(d), s.jitter * d.f()));
    }
    if s.round > 0.0 {
        let c = unit(p);
        w = unit(add(mul(w, 1.0 - s.round), mul(c, s.round)));
    }
    if s.any > 0.0 {
        w = unit(add(mul(w, 1.0 - s.any), mul(ball(d), s.any)));
    }
    p = add(turn(s.rot, each(p, s.scale)), s.pos);
    let z = each(w, s.scale);
    if size_of(z) > 1e-6 {
        w = z;
    }
    (p, unit(turn(s.rot, w)), uv)
}

/// Smooth noise between -1 and 1.
pub(super) fn wobble(p: V3, salt: u32) -> f32 {
    let (i, u): ([i32; 3], V3) = (p.map(|v| v.floor() as i32), p.map(|v| v - v.floor()));
    let s = u.map(|t| t * t * (3.0 - 2.0 * t));
    let g = |x: i32, y: i32, z: i32| {
        of((i[0] + x) as u32 ^ ((i[1] + y) as u32).wrapping_mul(0x1f12_3bb5) ^ ((i[2] + z) as u32).wrapping_mul(0x5f35_6495), salt) * 2.0 - 1.0
    };
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |y: i32, z: i32| l(g(0, y, z), g(1, y, z), s[0]);
    l(l(row(0, 0), row(1, 0), s[1]), l(row(0, 1), row(1, 1), s[1]), s[2])
}

pub(super) fn run_system(fx: &Effect, root: usize, nodes: &mut [State], me: usize, dt: f32, dice: &mut Dice, next: &mut u32, seen: Option<&Tex>) {
    let x = &fx.nodes[root + me];
    let Some(p) = &x.ps else { return };
    let mut sys = std::mem::take(&mut nodes[me].sys);
    sys.clock += dt;
    let mut born: Vec<Born> = vec![];
    // ---- those already there
    let q = nodes[me].wq;
    let scale = nodes[me].scale_for(p);
    let pull = pull_of(p, q, scale);
    if let Some(m) = &p.noise {
        sys.scroll += m.scroll.at(0.0, 0.5) * dt;
    }
    for o in &mut sys.dots {
        live_on(o, p, &nodes[me], scale, pull, sys.scroll, dt);
    }
    // ---- those whose time is up
    let mut i = 0;
    while i < sys.dots.len() {
        if sys.dots[i].age < sys.dots[i].life {
            i += 1;
            continue;
        }
        let o = sys.dots.swap_remove(i);
        for &(node, _, takes, chance) in p.subs.iter().filter(|s| s.1 == 2) {
            if dice.f() <= chance {
                born.push(Born { node, pos: o.pos, vel: o.went, col: tone(p, &o), size: takes_size(p, &o, takes), id: o.id, follows: false });
            }
        }
        if p.trail.as_ref().is_some_and(|m| !m.die && o.trail.len() > 1) {
            let (c, w) = (tone(p, &o), o.size[0]);
            sys.left.push((o.trail, c, w, o.trail_life));
        }
    }
    for l in &mut sys.left {
        let life = l.3;
        l.0.iter_mut().for_each(|q| q.1 += dt);
        l.0.retain(|q| q.1 < life);
    }
    sys.left.retain(|l| l.0.len() > 1);
    // ---- new ones
    let here = nodes[me].wp;
    let moved = sys.last_at.map_or(0.0, |l| size_of(sub(here, l)));
    sys.last_at = Some(here);
    let made = due(fx, root, nodes, p, &mut sys, moved, dt, dice);
    for (part, late, si, spread) in made {
        if sys.dots.len() >= p.max {
            break;
        }
        *next += 1;
        let o = new_dot(p, &nodes[me], &sys.src[si], scale, (part, late, spread), *next, dice, seen);
        for &(node, _, takes, chance) in p.subs.iter().filter(|s| s.1 == 0) {
            if dice.f() <= chance {
                born.push(Born {
                    node,
                    pos: o.pos,
                    vel: o.vel,
                    col: if takes & 1 != 0 { o.col } else { [1.0; 4] },
                    size: if takes & 2 != 0 { o.size[0] } else { 1.0 },
                    id: o.id,
                    follows: true,
                });
            }
        }
        sys.dots.push(o);
    }
    if sys.src.len() > 1 || x.is_sub {
        sys.src.retain(|s| !s.done);
    }
    // ---- hand over to the systems that follow these dots
    for Born { node, pos, vel, col, size, id, follows } in born {
        let Some(k) = node.checked_sub(root).filter(|k| *k < nodes.len() && *k != me) else { continue };
        let Some(child) = &fx.nodes[node].ps else { continue };
        if !child.emits {
            continue;
        }
        let (at, vel) = if p.world { (pos, vel) } else { (nodes[me].out(p, pos), turn(q, each(scale, vel))) };
        let mut s = Source::new(child.delay.at(0.0, dice.f()));
        s.of = follows.then_some((root + me, id));
        (s.at, s.vel, s.col, s.size) = (at, vel, col, size);
        nodes[k].sys.src.push(s);
    }
    nodes[me].sys = sys;
}
/// Gravity pulls in the world's own units: a system that moves its dots in
/// its own (scaled) space feels it divided by that scale, as Unity turns it
/// with the world-to-local matrix.  (FFIV's torch embers, scaled 7 times
/// upwards, so rise about 18 dots, as the original shows, not 120.)
pub(super) fn pull_of(p: &System, q: [f32; 4], scale: V3) -> Option<V3> {
    let g = p.grav.at(0.0, 0.5);
    if g != 0.0 || !matches!(p.grav, Curve::One(_)) {
        Some(if p.world {
            [0.0, -9.81, 0.0]
        } else {
            let v = turn(back(q), [0.0, -9.81, 0.0]);
            let safe = |a: f32, b: f32| if b.abs() > 1e-6 { a / b } else { 0.0 };
            [safe(v[0], scale[0]), safe(v[1], scale[1]), safe(v[2], scale[2])]
        })
    } else {
        None
    }
}
/// One dot gets older by `dt`: what pushes it, where it goes, how it turns.
pub(super) fn live_on(o: &mut Dot, p: &System, node: &State, scale: V3, pull: Option<V3>, scroll: f32, dt: f32) {
    let q = node.wq;
    o.age += dt;
    let t = (o.age / o.life).min(1.0);
    if let Some(g) = pull {
        o.vel = add(o.vel, mul(g, p.grav.at(t, of(o.seed, 30)) * dt));
    }
    if p.force.len() == 3 {
        let mut a: V3 = std::array::from_fn(|i| p.force[i].at(t, of(o.seed, 31 + i as u32)));
        if p.force_world && !p.world {
            a = turn(back(q), a);
        } else if !p.force_world && p.world {
            a = turn(q, a);
        }
        o.vel = add(o.vel, mul(a, dt));
    }
    let mut go = o.vel;
    let mut times = 1.0;
    if let Some(m) = &p.moves {
        let mut a: V3 = std::array::from_fn(|i| m.v[i].at(t, of(o.seed, 34 + i as u32)));
        if m.world && !p.world {
            a = turn(back(q), a);
        } else if !m.world && p.world {
            a = turn(q, each(a, scale));
        }
        go = add(go, a);
        times = m.times.at(t, of(o.seed, 37));
    }
    if let Some(m) = &p.limit {
        go = slowed(o, m, go, t, dt);
    }
    if let Some(m) = &p.noise {
        let mut a = [0.0; 3];
        let (mut f, mut w) = (m.freq, 1.0);
        for k in 0..m.octaves {
            for (i, a) in a.iter_mut().enumerate() {
                let at = [o.pos[0] * f + 13.7 * i as f32, o.pos[1] * f, o.pos[2] * f + scroll];
                *a += wobble(at, 50 + i as u32 + k as u32 * 3) * w;
            }
            f *= m.scale;
            w *= m.mul;
        }
        let amount = m.amount.at(t, of(o.seed, 40));
        for i in 0..3 {
            go[i] += a[i] * m.by[i.min(m.by.len() - 1)].at(t, of(o.seed, 41)) * amount;
        }
    }
    go = mul(go, times);
    let was = o.pos;
    o.pos = add(o.pos, mul(go, dt));
    if let Some(m) = p.moves.as_ref().filter(|m| m.spins) {
        // circling and drifting out from a middle point
        let mid: V3 = std::array::from_fn(|i| m.off[i].at(t, 0.5));
        let mid = if p.world { node.out(p, mid) } else { mid };
        let w: V3 = std::array::from_fn(|i| m.orbit[i].at(t, of(o.seed, 42 + i as u32)));
        let mut d = sub(o.pos, mid);
        let l = size_of(w);
        if l > 1e-5 {
            let mut a = mul(w, 1.0 / l);
            if p.world {
                a = turn(q, a);
            }
            d = turn(axis(a, l * dt * times), d);
        }
        let r = m.out.at(t, of(o.seed, 45));
        if r != 0.0 && size_of(d) > 1e-6 {
            d = add(d, mul(unit(d), r * dt * times));
        }
        o.pos = add(mid, d);
    }
    if dt > 1e-6 {
        o.went = mul(sub(o.pos, was), 1.0 / dt);
    }
    if !p.rots.is_empty() {
        let r = p.rots[0].at(t, of(o.seed, 46)) * o.way;
        o.rot[2] += r * dt;
        if p.rots.len() == 3 {
            o.rot[0] += p.rots[1].at(t, of(o.seed, 46)) * dt;
            o.rot[1] += p.rots[2].at(t, of(o.seed, 46)) * dt;
        }
    }
    if let Some(m) = &p.trail {
        for q in &mut o.trail {
            q.1 += dt;
        }
        let life = o.trail_life;
        o.trail.retain(|q| q.1 < life);
        let at = trail_point(p, m.world, node, o.pos);
        if o.trail_life > 0.0 && o.trail.last().is_none_or(|q| size_of(sub(q.0, at)) > m.gap) && o.trail.len() < 64 {
            o.trail.push((at, 0.0));
        }
    }
}
/// A dot's speed within the system's limit and after its drag.
pub(super) fn slowed(o: &mut Dot, m: &Limit, mut go: V3, t: f32, dt: f32) -> V3 {
    let to = m.to.at(t, of(o.seed, 38));
    let sp = size_of(go);
    if sp > to && sp > 0.0 {
        let k = 1.0 - (1.0 - m.dampen).powf(dt * 30.0);
        let f = (sp + (to - sp) * k) / sp;
        o.vel = mul(o.vel, f);
        go = mul(go, f);
    }
    let drag = m.drag.at(t, of(o.seed, 39));
    if drag > 0.0 {
        let sp = size_of(o.vel);
        let mut k = drag;
        if m.by_size {
            let r = o.size[0].max(o.size[1]) * 0.5;
            k *= std::f32::consts::PI * r * r;
        }
        if m.by_speed {
            k *= sp * sp;
        }
        if sp > 0.0 {
            let f = (sp - k * dt).max(0.0) / sp;
            o.vel = mul(o.vel, f);
            go = mul(go, f);
        }
    }
    go
}
/// The dots each source gives in this step: how far along it is, how long ago,
/// which source, and its share of the burst.
pub(super) fn due(fx: &Effect, root: usize, nodes: &[State], p: &System, sys: &mut Sys, moved: f32, dt: f32, dice: &mut Dice) -> Vec<(f32, f32, usize, f32)> {
    let mut made: Vec<(f32, f32, usize, f32)> = vec![];
    for (si, s) in sys.src.iter_mut().enumerate() {
        if s.done {
            continue;
        }
        let mut dt = dt;
        if s.wait > 0.0 {
            s.wait -= dt;
            if s.wait > 0.0 {
                continue;
            }
            dt = -s.wait;
            s.wait = 0.0;
        }
        if let Some((node, id)) = s.of {
            match nodes[node - root].sys.dots.iter().find(|o| o.id == id) {
                Some(o) => {
                    let from = fx.nodes[node].ps.as_ref().unwrap();
                    s.at = if from.world { o.pos } else { nodes[node - root].out(from, o.pos) };
                }
                None if s.t > 0.0 => {
                    s.done = true;
                    continue;
                }
                None => {}
            }
        }
        let was = s.t;
        s.t += dt;
        let end = s.t >= p.len && !p.again;
        let now = s.t.min(if p.again { f32::MAX } else { p.len });
        // (its last moment is the end and not the start again: the flail's arc)
        let part = if end { 1.0 } else { (now / p.len).fract() };
        let rate = p.rate.at(part, dice.f());
        s.acc += rate * (now - was).max(0.0) + p.dist.at(part, 0.5) * moved;
        let k = s.acc.floor().max(0.0);
        s.acc -= k;
        // Some ask for far more dots than there is room for.
        let k = k.min(p.max.saturating_sub(sys.dots.len()) as f32);
        for j in 0..k as i32 {
            made.push((part, (j as f32 + dice.f()) / k * dt, si, j as f32 / k));
        }
        for b in &p.bursts {
            // every turn of the loop that this step touches
            let turns = if p.again { (was.max(0.0) / p.len) as i32..=(now / p.len) as i32 } else { 0..=0 };
            for turn in turns {
                let many = if b.cycles <= 0 { ((p.len - b.time) / b.gap) as i32 + 1 } else { b.cycles };
                for c in 0..many {
                    let at = turn as f32 * p.len + b.time + c as f32 * b.gap;
                    if at > was && at <= now && dice.f() <= b.chance {
                        let n = b.count.at(part, dice.f()).round() as i32;
                        for j in 0..n {
                            made.push((part, (now - at).max(0.0), si, j as f32 / n.max(1) as f32));
                        }
                    }
                }
            }
        }
        if end {
            s.done = true;
        }
    }
    made
}
/// Where a trail keeps a dot's place: one that stays behind in the world has all its points there, the
/// first too, though the dots themselves move with their part.
fn trail_point(p: &System, world: bool, node: &State, pos: V3) -> V3 {
    if world && !p.world {
        node.out(p, pos)
    } else {
        pos
    }
}
/// A new dot of source `s`, as the system's shape and curves have it.
pub(super) fn new_dot(
    p: &System,
    node: &State,
    s: &Source,
    scale: V3,
    (part, late, spread): (f32, f32, f32),
    id: u32,
    dice: &mut Dice,
    seen: Option<&Tex>,
) -> Dot {
    let q = node.wq;
    let (mut pos, dir, uv) = match &p.shape {
        Some(k) => birth(k, dice, part, spread),
        None => ([0.0; 3], [0.0, 0.0, 1.0], [0.0; 2]),
    };
    let tint = seen.filter(|_| p.shape.as_ref().is_some_and(|k| k.tint)).map_or([1.0; 4], |t| t.dot(uv[0], uv[1]));
    let about = cross(dir, [0.0, 0.0, 1.0]);
    let about = if size_of(about) > 0.1 { unit(about) } else { [0.0, 1.0, 0.0] };
    let base = p.shape.as_ref().filter(|k| k.align).map(|_| facing(dir));
    let mut vel = mul(dir, p.vel.at(part, dice.f()));
    if s.of.is_some() || s.at != [0.0; 3] {
        // beside the dot it follows
        let mut l = node.inside(p, s.at);
        if let Some(i) = &p.inherit {
            let v = mul(s.vel, i.at(part, dice.f()));
            let sc = node.scale_for(p);
            let v = turn(back(q), v);
            vel = add(vel, std::array::from_fn(|i| if sc[i].abs() > 1e-6 { v[i] / sc[i] } else { 0.0 }));
        }
        l[2] = if l[2].is_finite() { l[2] } else { 0.0 };
        pos = add(pos, l);
    }
    if p.world {
        pos = node.out(p, pos);
        vel = turn(q, each(scale, vel));
    }
    let r = dice.f();
    let sx = p.size.at(part, r);
    let size = if p.size3.len() == 2 { [sx, p.size3[0].at(part, r), p.size3[1].at(part, r)] } else { [sx; 3] };
    let way = if dice.f() < p.turn { -1.0 } else { 1.0 };
    let r = dice.f();
    let rz = p.rot.at(part, r) * way;
    let rot = if p.rot3.len() == 2 { [p.rot3[0].at(part, dice.f()) * way, p.rot3[1].at(part, dice.f()) * way, rz] } else { [0.0, 0.0, rz] };
    let life = p.life.at(part, dice.f()).max(0.001);
    let seed = dice.next();
    let trail_life = p.trail.as_ref().filter(|m| of(seed, 47) <= m.ratio).map_or(0.0, |m| m.life.at(part, of(seed, 48)) * life);
    Dot {
        id,
        seed,
        age: late.min(life * 0.99),
        life,
        pos: add(pos, mul(vel, late)),
        vel,
        went: vel,
        size: mul(size, s.size),
        rot,
        way,
        col: times4(times4(p.col.at(part, dice.f()), s.col), tint),
        base,
        spin: about,
        trail: p.trail.as_ref().filter(|_| trail_life > 0.0).map_or(vec![], |m| vec![(trail_point(p, m.world, node, pos), late)]),
        trail_life,
    }
}
pub(super) fn takes_size(p: &System, o: &Dot, takes: i32) -> f32 {
    if takes & 2 != 0 {
        grown(p, o)[0]
    } else {
        1.0
    }
}
pub(super) fn tone(p: &System, o: &Dot) -> [f32; 4] {
    match &p.cols {
        Some(c) => times4(o.col, c.at((o.age / o.life).min(1.0), of(o.seed, 49))),
        None => o.col,
    }
}
pub(super) fn grown(p: &System, o: &Dot) -> V3 {
    let t = (o.age / o.life).min(1.0);
    match p.sizes.len() {
        0 => o.size,
        3 => std::array::from_fn(|i| o.size[i] * p.sizes[i].at(t, of(o.seed, 29))),
        _ => mul(o.size, p.sizes[0].at(t, of(o.seed, 29))),
    }
}
