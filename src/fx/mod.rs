//! The battle effects: moving dots, ribbons and shapes, driven by the numbers
//! the extractor took from the original.  Lengths are the original's own
//! units, one per dot of the 320x240 picture, with y pointing up.
pub mod bend;
mod curve;
mod dots;
pub mod lean;
mod look;
pub mod paint;
mod parts;
pub mod quick;
mod read;
mod scene;
mod sums;
pub mod tex;

use crate::draw::dye::{Dye, PLAIN};
use crate::fx::bend::{Bend, Film, Wave};
use crate::fx::paint::{Look, Tex, V};
use curve::*;
use dots::*;
pub use parts::*;
pub use read::*;
pub use scene::*;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sums::*;

// ---- playing -----------------------------------------------------------------
struct Dot {
    id: u32,
    seed: u32,
    age: f32,
    life: f32,
    pos: V3,
    vel: V3,
    /// All motion of the last step, for stretching along the way.
    went: V3,
    size: V3,
    rot: V3,
    way: f32,
    col: [f32; 4],
    base: Option<Q>,
    /// What a solid shape with a single turn turns about.
    spin: V3,
    trail: Vec<(V3, f32)>,
    trail_life: f32,
}
/// A place where a system puts out dots.
struct Source {
    t: f32,
    wait: f32,
    acc: f32,
    /// The dot of another system it follows.
    of: Option<(usize, u32)>,
    at: V3,
    vel: V3,
    /// Colour and size taken over from the dot it follows.
    col: [f32; 4],
    size: f32,
    done: bool,
}
/// A trail left by a dot that is gone: its points with their widths, colour, age and length of life.
type Wake = (Vec<(V3, f32)>, [f32; 4], f32, f32);
/// A dot's child in another system: `follows` its parent, or is left where that one ended.
struct Born {
    node: usize,
    pos: V3,
    vel: V3,
    col: [f32; 4],
    size: f32,
    id: u32,
    follows: bool,
}
#[derive(Default)]
struct Sys {
    dots: Vec<Dot>,
    src: Vec<Source>,
    left: Vec<Wake>,
    last_at: Option<V3>,
    scroll: f32,
    clock: f32,
}
struct State {
    pos: V3,
    rot: Q,
    scale: V3,
    on: bool,
    seen: bool,
    speed: f32,
    // in the world
    wp: V3,
    wq: Q,
    ws: V3,
    /// Its axes in the picture, from which places are reckoned.
    wm: M3,
    over: Vec<(String, f32)>,
    sys: Sys,
    tail: Vec<(V3, f32)>,
    /// The picture told for it: a die's side, or somebody's own.
    side: Option<usize>,
    skin: Option<Arc<Tex>>,
}
struct Cast {
    root: usize,
    layer: usize,
    /// A part of layer 4 (among the fighters) that covers them (`covers`).
    /// Asked for as layer 5.
    front: bool,
    wait: f32,
    t: f32,
    reverse: bool,
    /// Held to a figure: by which reactions, and to whom of the targets
    /// (none: who acts).
    held: Vec<(usize, Option<usize>)>,
    /// Moving from one place to another: which reaction, from, to.
    fly: Option<(usize, V3, V3)>,
    nodes: Vec<State>,
    started: bool,
}
/// An effect being played.
pub struct Show {
    fx: Arc<Effect>,
    casts: Vec<Cast>,
    /// Whether the next part placed is one of `Cast::front`.
    front_next: bool,
    pub t: f32,
    dice: Dice,
    next: u32,
    pub targets: Vec<usize>,
    pub from: usize,
    /// Where they stand now, and who the one acting is (character number).
    spots: (Spot, Vec<Spot>, i32),
    length: f32,
    /// The field that gives way when a fight begins, larger than the screen
    /// where the picture first draws back.
    seen: Option<(Arc<Tex>, [f32; 2])>,
    /// How wide the screen is in field dots (320 on a 4:3 screen), so the
    /// field of an opening covers all of a wider one.
    wide: f32,
}

/// Where someone stands: middle of the feet, size, and where its face and mouth are.
#[derive(Clone, Copy, Default)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub face: [f32; 2],
    pub mouth: [f32; 2],
}
impl Cast {
    /// Layer 5 is layer 4's parts that go in front (`front`).
    fn on_layer(&self, layer: usize) -> bool {
        match layer {
            5 => self.layer == 4 && self.front,
            4 => self.layer == 4 && !self.front,
            l => self.layer == l,
        }
    }
}
impl Spot {
    fn at(&self, k: i32, reverse: bool) -> V3 {
        let side = if reverse { -1.0 } else { 1.0 };
        let (x, y) = match k {
            1 => (0.5, 1.0),
            2 => (0.5, 0.5),
            3 => (0.5, 0.0),
            4 => (0.0, 1.0),
            6 => (0.0, 0.0),
            7 => (-0.5, 1.0),
            8 => (-0.5, 0.5),
            9 => (-0.5, 0.0),
            _ => (0.0, 0.5),
        };
        let extra = match k {
            10 => self.face,
            11 => self.mouth,
            _ => [0.0; 2],
        };
        [self.x + (x * self.w + extra[0]) * side, self.y + y * self.h + extra[1], 0.0]
    }
}

impl Show {
    pub fn plays(&self, fx: &Arc<Effect>) -> bool {
        Arc::ptr_eq(&self.fx, fx)
    }
    /// `reverse`: the foes' side is the one acting.
    pub fn new(fx: Arc<Effect>, from: (usize, Spot), targets: &[(usize, Spot)], reverse: bool, seed: u32) -> Show {
        let mut s = Show {
            fx: fx.clone(),
            casts: vec![],
            front_next: false,
            t: 0.0,
            dice: Dice(seed | 1),
            next: 1,
            targets: targets.iter().map(|t| t.0).collect(),
            from: from.0,
            spots: (from.1, targets.iter().map(|t| t.1).collect(), 0),
            length: 0.0,
            seen: None,
            wide: 320.0,
        };
        let mut roots: Vec<usize> = (0..fx.nodes.len()).filter(|&i| fx.nodes[i].up == 0).collect();
        if roots.is_empty() {
            roots.push(0);
        }
        // (what a reaction throws starts with it)
        roots.retain(|&r| !fx.reacts.iter().any(|x| x.fly.as_ref().is_some_and(|w| w.node == r)));
        for r in roots {
            let x = &fx.nodes[r];
            let (kind, layer, at, delay, big) = x.place.as_ref().map_or((4, 0, 5, 0.0, false), |p| (p.kind, p.layer, p.at, p.delay, p.big));
            let once = kind != 4 || x.place.as_ref().is_some_and(|p| p.once);
            let spots: Vec<Spot> = match kind {
                2 | 3 => vec![from.1],
                _ => targets.iter().take(if once { 1 } else { 9 }).map(|t| t.1).collect(),
            };
            for q in spots {
                let mut pos = if kind == 1 { [0.0, 0.0, x.pos[2]] } else { q.at(at, reverse) };
                pos[2] = x.pos[2];
                // The frame log: where each part starts, in screen dots.
                let caster = [from.1.x, from.1.y];
                crate::base::trace::fx(
                    if matches!(kind, 2 | 3) { "from" } else { "at" },
                    (MIDDLE.0 + pos[0], MIDDLE.1 - pos[1]),
                    (MIDDLE.0 + caster[0], MIDDLE.1 - caster[1]),
                    layer,
                );
                let mut scale = x.scale;
                if big && q.w * q.h >= 4096.0 {
                    scale = mul(scale, 1.5);
                }
                s.front_next = covers(&fx.nodes[r..x.end], kind == 1);
                s.place(r, layer, delay, reverse, pos, scale, None);
                s.front_next = false;
            }
        }
        for (i, r) in fx.reacts.iter().enumerate() {
            if let Some(m) = &r.make {
                // Parts of the world stand at the middle, once, whoever is meant
                // (Dive Bomb's airship: tests/cases/ff6/fx-6).
                let world = m.hold.is_none() && fx.nodes[m.node].place.as_ref().is_some_and(|p| p.kind == 1);
                // (a part of the user's stays with them: the swish of FFVI's thrown stars)
                let users = fx.nodes[m.node].place.as_ref().is_some_and(|p| matches!(p.kind, 2 | 3));
                let whom: Vec<Option<usize>> =
                    if r.who == 3 || world || users && m.hold.is_some() { vec![None] } else { (0..targets.len().min(9)).map(Some).collect() };
                if m.hold == Some(false) {
                    // one of the effect's own parts (for no time at all: it
                    // stays where it is, `ef_ff6_bushimoon` in case `fx-3`)
                    if r.time <= 0.0 && !r.keep {
                        continue;
                    }
                    if let Some(c) = s.casts.iter_mut().find(|c| c.root == m.node) {
                        c.held.push((i, whom[0]));
                    }
                    continue;
                }
                let x = &fx.nodes[m.node];
                for w in whom {
                    let q = w.map_or(from.1, |k| targets[k].1);
                    let at = if m.hold.is_some() { m.seat.at } else { x.place.as_ref().map_or(5, |p| p.at) };
                    let mut pos = if world { [0.0; 3] } else { q.at(at, reverse) };
                    pos = add(pos, [if reverse { -m.seat.pos[0] } else { m.seat.pos[0] }, m.seat.pos[1], 0.0]);
                    pos[2] = x.pos[2] + m.seat.pos[2];
                    // Parts nearer than the figure they are on cover it.
                    s.front_next = covers(&fx.nodes[m.node..x.end], false);
                    s.place(m.node, x.place.as_ref().map_or(0, |p| p.layer), r.delay, reverse, pos, each(x.scale, m.seat.scale), None);
                    s.front_next = false;
                    let c = s.casts.last_mut().unwrap();
                    c.nodes[0].rot = euler(mul(m.seat.rot, std::f32::consts::PI / 180.0));
                    if m.hold.is_some() {
                        c.held.push((i, w));
                    }
                }
            }
            if let Some(w) = &r.fly {
                for t in targets {
                    let off = |o: V3| if reverse { [-o[0], o[1], 0.0] } else { o };
                    let (a, b) = (add(from.1.at(w.from, reverse), off(w.off[0])), add(t.1.at(w.to, reverse), off(w.off[1])));
                    crate::base::trace::fx("fly", (MIDDLE.0 + a[0], MIDDLE.1 - a[1]), (MIDDLE.0 + b[0], MIDDLE.1 - b[1]), 0);
                    // It shows after its own time, on its own layer.
                    let x = &fx.nodes[w.node];
                    let (layer, wait) = x.place.as_ref().map_or((0, r.delay), |p| (p.layer, p.delay));
                    s.front_next = covers(&fx.nodes[w.node..x.end], false);
                    s.place(w.node, layer, wait, reverse, add(a, [0.0, 0.0, x.pos[2]]), x.scale, Some((i, a, b)));
                    s.front_next = false;
                }
            }
        }
        s
    }
    /// Nothing placed yet.
    fn bare(fx: Arc<Effect>, seed: u32) -> Show {
        Show {
            fx,
            casts: vec![],
            front_next: false,
            t: 0.0,
            dice: Dice(seed | 1),
            next: 1,
            targets: vec![],
            from: 0,
            spots: (Spot::default(), vec![], 0),
            length: 0.0,
            seen: None,
            wide: 320.0,
        }
    }
    /// The way a fight begins, played over `field`; for the whole screen.
    pub fn opening(fx: Arc<Effect>, field: &crate::draw::gfx::Img, seed: u32) -> Show {
        let seen = Some((Arc::new(Tex::of(field)), [field.w as f32, field.h as f32]));
        // The picture keeps the screen's shape: 240 rows to a screen's height.
        let wide = (240.0 * field.w as f32 / field.h.max(1) as f32).max(320.0);
        let mut s = Show { seen, wide, ..Show::bare(fx, seed) };
        s.place(0, 0, 0.0, false, [0.0; 3], [1.0; 3], None);
        s
    }
    /// A part of a larger scene that moves and switches it (FFVI's opera).
    pub fn staged(fx: Arc<Effect>, seed: u32) -> Show {
        let mut s = Show::bare(fx, seed);
        s.place(0, 0, 0.0, false, [0.0; 3], [1.0; 3], None);
        s
    }
    /// Puts one of its nodes where that scene has it; `glow` is what its
    /// material adds to how solid it is.
    pub fn put(&mut self, node: usize, on: bool, (pos, rot, scale): (V3, Q, V3), glow: Option<f32>) {
        let Some(s) = self.casts[0].nodes.get_mut(node) else { return };
        (s.on, s.pos, s.rot, s.scale) = (on, pos, rot, scale);
        if let Some(g) = glow {
            s.over = vec![("_AEmission".to_string(), g)];
        }
    }
    pub fn nodes(&self) -> usize {
        self.fx.nodes.len()
    }
    /// How long a map effect plays once before it is over (played out
    /// unseen at 60 steps a second, at most five seconds).
    pub fn running_secs(fx: Arc<Effect>) -> f32 {
        let here = Spot::default();
        let mut s = Show::new(fx, (0, here), &[(0, here)], false, 1);
        let mut t = 0.0;
        while t < 5.0 && s.step(1.0 / 60.0) {
            t += 1.0 / 60.0;
        }
        t
    }
    /// How long the moving parts of an opening take.
    pub fn secs(&self) -> f32 {
        self.fx.nodes[0].clip.as_ref().map_or(0.0, |c| c.end)
    }
    /// A number the opening sets for the battle behind it.
    pub fn told(&self, what: &str) -> Option<f32> {
        self.casts[0].nodes[0].over.iter().find(|o| o.0 == what).map(|o| o.1)
    }
    /// Whether the last part, which carries the party's figure, still shows.
    pub fn figure(&self) -> bool {
        self.casts[0].nodes.last().is_some_and(|s| s.on)
    }
    /// How much of the field still covers the battle.
    pub fn cover(&self) -> f32 {
        let c = &self.casts[0];
        let shot = c.nodes.iter().zip(&self.fx.nodes).find(|(_, x)| x.flat.as_ref().is_some_and(|f| f.size.is_none()));
        shot.and_then(|(s, _)| s.over.iter().find(|o| o.0 == "col.a" || o.0 == "_Transparency")).map_or(1.0, |o| o.1)
    }
    fn place(&mut self, root: usize, layer: usize, wait: f32, reverse: bool, pos: V3, scale: V3, fly: Option<(usize, V3, V3)>) {
        let e = &self.fx.nodes[root..self.fx.nodes[root].end];
        let mut nodes: Vec<State> = e
            .iter()
            .map(|x| State {
                pos: x.pos,
                rot: x.rot,
                scale: x.scale,
                on: x.on,
                seen: false,
                speed: x.ps.as_ref().map_or(1.0, |p| p.speed),
                wp: [0.0; 3],
                wq: [0.0, 0.0, 0.0, 1.0],
                ws: [1.0; 3],
                wm: STILL,
                over: vec![],
                sys: Sys::default(),
                tail: vec![],
                side: None,
                skin: None,
            })
            .collect();
        // The foes' side plays everything as in a mirror: it runs the usual way
        // round and only the finished picture is turned over.
        let side = |p: V3| if reverse { [-p[0], p[1], p[2]] } else { p };
        nodes[0].pos = side(pos);
        nodes[0].scale = scale;
        let fly = fly.map(|(i, a, b)| (i, side(a), side(b)));
        let front = layer == 4 && self.front_next;
        self.casts.push(Cast { root, layer, front, wait, t: 0.0, reverse, held: vec![], fly, nodes, started: false });
    }
    /// Where everyone in it stands now, for what stays with them.
    pub fn stand(&mut self, cid: i32, from: Spot, targets: Vec<Spot>) {
        self.spots = (from, targets, cid);
    }

    /// Moves everything on; `false` once nothing is left to see.
    pub fn step(&mut self, dt: f32) -> bool {
        // Long frames are taken in pieces, so fast dots don't jump.
        let pieces = (dt / 0.034).ceil().clamp(1.0, 4.0);
        let mut busy = false;
        for _ in 0..pieces as i32 {
            busy = self.advance(dt / pieces);
        }
        // Kefka's end takes 28 s; endless ones are cut.
        let longest = self.fx.reacts.iter().filter(|r| r.melt.is_some() || r.sway.is_some()).map(|r| r.delay + r.time).fold(12.0, f32::max);
        busy && self.t < longest
    }
    fn advance(&mut self, dt: f32) -> bool {
        self.t += dt;
        let fx = self.fx.clone();
        let mut busy =
            fx.reacts.iter().any(|r| r.kind != 11 && !r.again && (r.time < 15.0 || r.melt.is_some() || r.sway.is_some()) && self.t < r.delay + r.time);
        let mut endless = false;
        for c in &mut self.casts {
            let mut step = dt;
            if c.wait > 0.0 {
                c.wait -= dt;
                if c.wait > 0.0 {
                    busy = true;
                    continue;
                }
                step = -c.wait;
                c.wait = 0.0;
            }
            let first = !c.started;
            c.started = true;
            c.t += step;
            if let Some((r, a, b)) = c.fly {
                let r = &fx.reacts[r];
                let w = r.fly.as_ref().unwrap();
                let k = ((self.t - r.delay) / r.time.max(0.01)).clamp(0.0, 1.0);
                let deep = c.nodes[0].pos[2];
                c.nodes[0].pos = [a[0] + (b[0] - a[0]) * on_keys(&w.x, k), a[1] + (b[1] - a[1]) * on_keys(&w.y, k), deep];
                if w.turns && k < 1.0 {
                    let at = c.nodes[0].pos;
                    c.nodes[0].rot = euler([0.0, 0.0, (at[1] - b[1]).atan2(at[0] - b[0])]);
                }
                if k >= 1.0 {
                    c.nodes[0].on = false;
                }
            }
            // clips first: they set what the rest of this step uses
            for i in 0..c.nodes.len() {
                if let Some(clip) = &fx.nodes[c.root + i].clip {
                    if c.t < clip.end {
                        busy = true;
                    }
                    let t = if clip.again { c.t % clip.end.max(0.01) } else { c.t.min(clip.end) };
                    for k in &clip.tracks {
                        let Some(s) = k.node.checked_sub(c.root).and_then(|n| c.nodes.get_mut(n)) else { continue };
                        s.play(k, t);
                    }
                }
            }
            // (to the effect's end, past the reaction's own: do-flash, do-chainsaw)
            for &(k, whom) in &c.held {
                let r = &fx.reacts[k];
                let Some(m) = &r.make else { continue };
                if self.t < r.delay {
                    continue;
                }
                let e = m.seat(self.spots.2);
                let Some(q) = whom.map_or(Some(&self.spots.0), |k| self.spots.1.get(k)) else { continue };
                let p = q.at(e.at, c.reverse);
                // (the finished picture is turned over for the foes' side)
                c.nodes[0].pos = [if c.reverse { -p[0] } else { p[0] } + e.pos[0], p[1] + e.pos[1], fx.nodes[c.root].pos[2] + e.pos[2]];
                c.nodes[0].rot = euler(mul(e.rot, std::f32::consts::PI / 180.0));
                c.nodes[0].scale = each(fx.nodes[c.root].scale, e.scale);
            }
            for i in 0..c.nodes.len() {
                let up = fx.nodes[c.root + i].up;
                let (pp, pq, ps, pm, pseen) = if i == 0 {
                    ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3], STILL, true)
                } else {
                    let p = &c.nodes[up as usize - c.root];
                    (p.wp, p.wq, p.ws, p.wm, p.seen)
                };
                let s = &mut c.nodes[i];
                s.wp = add(pp, through(&pm, s.pos));
                s.wm = within(&pm, s.rot, s.scale);
                s.wq = qmul(pq, s.rot);
                s.ws = each(ps, s.scale);
                // Well behind the camera: out of the picture.
                let behind = fx.cam_z.is_some_and(|z| s.wp[2] < z - 50.0);
                let seen = pseen && s.on && !behind;
                let x = &fx.nodes[c.root + i];
                if seen && !s.seen {
                    // switched on: starts over
                    s.sys = Sys::default();
                    s.tail.clear();
                    if let Some(p) = &x.ps {
                        if !x.is_sub && p.emits {
                            let wait = p.delay.at(0.0, self.dice.f());
                            s.sys.src.push(Source::new(wait));
                        }
                    }
                }
                s.seen = seen;
                if !seen && c.fly.is_none() {
                    s.sys.dots.clear();
                    s.sys.src.clear();
                }
                if !seen {
                    // whatever a thrown thing leaves behind still fades out
                    s.sys.src.clear();
                }
            }
            for i in 0..c.nodes.len() {
                let x = &fx.nodes[c.root + i];
                if let Some(p) = &x.ps {
                    let sp = c.nodes[i].speed;
                    let mut st = step * sp;
                    if first && p.prewarm {
                        st += p.len;
                    }
                    let runs = (st / 0.05).ceil().max(1.0);
                    for _ in 0..runs as i32 {
                        run_system(&fx, c.root, &mut c.nodes, i, st / runs, &mut self.dice, &mut self.next, self.seen.as_ref().map(|s| &*s.0));
                    }
                    let s = &c.nodes[i].sys;
                    let live = s.src.iter().any(|q| !q.done) || !s.dots.is_empty() || !s.left.is_empty();
                    // Endless ones don't hold the fight up.
                    if live && p.again {
                        endless = true;
                    } else if live && (x.draw.is_some() || !p.subs.is_empty()) {
                        busy = true;
                    }
                }
                if let Some(r) = &x.ribbon {
                    let s = &mut c.nodes[i];
                    for q in &mut s.tail {
                        q.1 += step;
                    }
                    s.tail.retain(|q| q.1 < r.life);
                    if s.seen && s.tail.last().is_none_or(|q| size_of(sub(q.0, s.wp)) > r.gap) {
                        let p = s.wp;
                        s.tail.push((p, 0.0));
                    }
                }
            }
        }
        if busy {
            self.length = self.t;
        }
        busy || (endless && self.t < (self.length + 0.1).max(1.5))
    }

    /// Colours for someone in the fight; `who` 0 the struck, 3 the one acting.
    pub fn dye(&self, unit: usize) -> Dye {
        self.dyes(|r| self.means(r, unit))
    }
    /// The colour a tint that isn't taken back leaves on someone, once it has begun.
    pub fn leaves(&self, unit: usize) -> Option<[f32; 4]> {
        let r = self
            .fx
            .reacts
            .iter()
            .filter(|r| r.kind == 3 && r.keep && self.means(r, unit) && self.t >= r.delay && !self.passed(r))
            .max_by(|a, b| a.delay.total_cmp(&b.delay))?;
        let k = ((self.t - r.delay) / r.time.max(1e-3)).min(1.0);
        let (c, fade) = (r.tint.at(k), on_keys(&r.fade, k).clamp(0.0, 1.0));
        Some(c.map(|c| 1.0 + (c - 1.0) * fade))
    }
    /// A tint that stayed on them has given way.
    pub fn frees(&self, unit: usize) -> bool {
        self.fx.reacts.iter().any(|r| self.means(r, unit) && self.passed(r))
    }
    /// A tint that stays gives way to the next one for the same (a foe hidden
    /// for a moment, then coming into view).
    fn passed(&self, r: &React) -> bool {
        r.kind == 3
            && r.keep
            && self.fx.reacts.iter().any(|n| n.kind == 3 && n.who == r.who && !std::ptr::eq(n, r) && n.delay >= r.delay + r.time - 0.001 && self.t >= n.delay)
    }
    fn means(&self, r: &React, unit: usize) -> bool {
        (r.who == 0 && self.targets.contains(&unit)) || (r.who == 3 && unit == self.from)
    }
    /// It has made this one disappear.
    pub fn vanished(&self, unit: usize) -> bool {
        self.leaves(unit).is_some_and(|c| c[3] <= 0.02) || self.melt(unit).is_some_and(|m| m.1 <= 0.0)
    }
    /// How much of someone is left, and the picture of what goes first.
    pub fn melt(&self, unit: usize) -> Option<(Arc<Tex>, f32)> {
        let r = self.fx.reacts.iter().find(|r| r.melt.is_some() && self.means(r, unit) && self.t >= r.delay && (r.keep || self.t < r.delay + r.time))?;
        let (t, k) = r.melt.as_ref()?;
        Some((t.clone(), on_keys(k, ((self.t - r.delay) / r.time.max(0.01)).min(1.0))))
    }
    /// A picture the effect paints (Sketch): what shows it bit by bit, how
    /// much of it is there, and how clear it is.
    pub fn paints(&self) -> Option<(Arc<Tex>, f32, f32)> {
        let r = self.fx.reacts.iter().find(|r| r.melt.is_some() && r.who == 2)?;
        let (t, k) = r.melt.as_ref()?;
        let clear = self.casts.iter().flat_map(|c| &c.nodes).find_map(|s| s.over.iter().find(|o| o.0 == "col.a"))?.1;
        Some((t.clone(), on_keys(k, ((self.t - r.delay) / r.time.max(0.01)).clamp(0.0, 1.0)), clear))
    }
    /// How far someone is moved from their place, right and up.
    pub fn sway(&self, unit: usize) -> (f32, f32) {
        let Some(r) = self.fx.reacts.iter().find(|r| r.sway.is_some() && self.means(r, unit) && self.t >= r.delay && (r.keep || self.t < r.delay + r.time))
        else {
            return (0.0, 0.0);
        };
        let (x, y, far) = r.sway.as_ref().unwrap();
        let k = ((self.t - r.delay) / r.time.max(0.01)).min(1.0);
        // Curves shorter than the whole time go round and round.
        let at = |c: &Keys| {
            let end = c.last().map_or(1.0, |e| e[0]);
            on_keys(c, if end > 0.0 && k > end { k % end } else { k })
        };
        (at(x) * far[0], at(y) * far[1])
    }
    /// How far the hero in this place of the line has been taken: each leaps to
    /// a part of the effect on a way of its own and goes along with it from
    /// then on (`EffectReactionMoveCharaMulti`). `foot` is where it stands.
    pub fn rides(&self, n: usize, foot: (f32, f32)) -> (f32, f32) {
        let ride = self.fx.reacts.iter().find_map(|r| Some((r, r.dives.get(n)?, r.part?)));
        let Some((r, (wait, time, go), part)) = ride else { return (0.0, 0.0) };
        let t = self.t - r.delay - wait;
        if t <= 0.0 {
            return (0.0, 0.0);
        }
        let end = go.b2;
        let k = (t / time.max(0.1)).min(1.0);
        // Down goes by the same curve turned over, but for its end.
        let y = if foot.1 > end[1] {
            let mut c = go.y.clone();
            if let Some(l) = c.last_mut() {
                l[1] = -1.0;
            }
            -on_keys(&c, k)
        } else {
            on_keys(&go.y, k)
        };
        let mut off = ((end[0] - foot.0) * on_keys(&go.x, k), (end[1] - foot.1) * y);
        if t > *time {
            let (now, then) = (self.fx.moved(part, self.t), self.fx.moved(part, r.delay + wait + time));
            // (the part flies in a mirror)
            off = (off.0 - (now[0] - then[0]), off.1 + now[1] - then[1]);
        }
        off
    }
    /// What it does to someone's picture right now (`who` 1: the field's).
    pub fn bend(&self, unit: Option<usize>) -> Bend {
        let mut b = Bend::default();
        for r in &self.fx.reacts {
            let t = self.t - r.delay;
            if t < 0.0 || t >= r.time && !r.keep || !unit.map_or(r.who == 1, |u| self.means(r, u)) {
                continue;
            }
            let fade = on_keys(&r.fade, (t / r.time.max(1e-3)).min(1.0));
            if let Some(w) = r.wave.filter(|_| t < r.time) {
                b.wave = Some((Wave { far: w.far.map(|f| f * fade), ..w }, w.speed * t));
            }
            if let Some((far, high)) = r.cut {
                b.cut = Some((far * fade, high));
            }
            if let Some(m) = &r.film {
                b.films.push((Film { col: m.col.map(|c| c * fade), ..m.clone() }, t));
            }
        }
        b
    }
    /// The copies it leaves behind someone right now (see `React::trail`).
    pub fn trail(&self, unit: usize) -> Option<[f32; 6]> {
        self.fx.reacts.iter().filter(|r| self.means(r, unit) && self.t >= r.delay && self.t < r.delay + r.time).find_map(|r| {
            let mut t = r.trail?;
            // (none any more once this time is over)
            if self.t - r.delay >= t[2] {
                t[0] = 0.0;
            }
            Some(t)
        })
    }
    /// Whether someone stands before everyone else (-1) or behind them (1)
    /// right now, whatever their row says.
    pub fn deep(&self, unit: usize) -> i32 {
        let on = |r: &&React| self.t >= r.delay && (r.keep || self.t < r.delay + r.time) && self.means(r, unit);
        let d = self.fx.reacts.iter().filter(|r| r.deep.is_some()).filter(on).max_by(|a, b| a.delay.total_cmp(&b.delay)).and_then(|r| r.deep).unwrap_or(0.0);
        if d == 0.0 {
            0
        } else {
            d.signum() as i32
        }
    }
    /// The tint an effect leaves on the field when it is over (`isNotReset`).
    pub fn leaves_field(&self) -> Option<Dye> {
        self.fx.reacts.iter().any(|r| r.kind == 3 && r.keep && r.who == 1 && self.t >= r.delay).then(|| self.backdrop())
    }
    pub fn backdrop(&self) -> Dye {
        self.dyes(|r| r.who == 1)
    }
    fn dyes(&self, hit: impl Fn(&React) -> bool) -> Dye {
        let mut d = PLAIN;
        for r in &self.fx.reacts {
            let mut t = self.t - r.delay;
            if r.again {
                t = t.rem_euclid(r.time.max(0.01));
            }
            if t < 0.0 || t >= r.time && !r.keep || !hit(r) || self.passed(r) {
                continue;
            }
            let k = (t / r.time.max(1e-3)).min(1.0);
            let fade = on_keys(&r.fade, k).clamp(0.0, 1.0);
            let c = r.tint.at(k);
            let w = fade * r.weight;
            match r.kind {
                2 => d.run = ([r.c1[0], r.c1[1], r.c1[2]], [r.c2[0], r.c2[1], r.c2[2]], t * r.cspeed, fade * r.cweight),
                // (the original leaves `weight` out for this kind: it is 0 in many of FFVI's)
                3 => (0..4).for_each(|i| d.mul[i] *= 1.0 + (c[i] - 1.0) * fade),
                4 => (0..3).for_each(|i| d.add[i] += c[i] * w),
                5 => {
                    d.invert = fade;
                    (0..3).for_each(|i| d.mul[i] *= 1.0 + (c[i] - 1.0) * w);
                }
                13 | 25 => {
                    d.rim = [c[0], c[1], c[2], w * c[3]];
                    d.hollow = r.kind == 25;
                }
                _ => {}
            }
        }
        d
    }
    /// When the conditions it brings are to be seen (`EffectReactionPreset`).
    pub fn brings_at(&self) -> Option<f32> {
        self.fx.reacts.iter().filter(|r| r.kind == 12 && r.who == 0).map(|r| r.delay).min_by(f32::total_cmp)
    }
    /// Which picture of the field it has put up last (`EffectReactionSwitchBgSprite`).
    pub fn ground(&self) -> Option<i32> {
        self.fx.reacts.iter().filter(|r| r.ground.is_some() && self.t >= r.delay).max_by(|a, b| a.delay.total_cmp(&b.delay))?.ground
    }
    /// Dice show what was rolled, or anything (`EffectReactionDice`).
    pub fn rolled(&mut self, pips: &[i32]) {
        let fx = self.fx.clone();
        for r in &fx.reacts {
            let (Some((k, sides)), Some(part)) = (&r.dice, r.part) else { continue };
            let n = pips.get(*k).copied().unwrap_or_else(|| 1 + (self.dice.f() * 5.0) as i32);
            let side = sides.get((n - 1).max(0) as usize).copied().flatten();
            self.each_state(part, |s| s.side = side);
        }
    }
    /// Which blade falls ahead of a leap.
    pub fn falls(&mut self, blade: usize) {
        let fx = self.fx.clone();
        for r in &fx.reacts {
            if let (Some(side), Some(part)) = (r.blades.get(blade).copied().flatten(), r.part) {
                self.each_state(part, |s| s.side = Some(side));
            }
        }
    }
    /// Whether it shows its fighter's own picture somewhere.
    pub fn wears(&self) -> bool {
        self.fx.reacts.iter().any(|r| r.kind == 43)
    }
    pub fn wear(&mut self, pic: &crate::draw::gfx::Img) {
        let t = Arc::new(Tex::of(pic));
        let parts: Vec<usize> = self.fx.reacts.iter().filter(|r| r.kind == 43).filter_map(|r| r.part).collect();
        for part in parts {
            self.each_state(part, |s| s.skin = Some(t.clone()));
        }
    }
    fn each_state(&mut self, part: usize, mut f: impl FnMut(&mut State)) {
        for c in &mut self.casts {
            if let Some(s) = part.checked_sub(c.root).and_then(|n| c.nodes.get_mut(n)) {
                f(s);
            }
        }
    }
    /// When its numbers are to show, if that is before its end.
    pub fn calc_at(&self) -> Option<f32> {
        self.fx.reacts.iter().filter(|r| r.name == "DAMAGE_CALC").map(|r| r.delay).min_by(f32::total_cmp)
    }
    /// When whatever is thrown gets there.
    pub fn arrives(&self) -> f32 {
        self.fx.reacts.iter().filter(|r| r.fly.is_some()).map(|r| r.delay + r.time).fold(0.4, f32::max)
    }
    /// Follows someone who moved.
    pub fn move_to(&mut self, s: Spot) {
        let fx = self.fx.clone();
        for c in self.casts.iter_mut().filter(|c| c.held.is_empty()) {
            let x = &fx.nodes[c.root];
            let at = x.place.as_ref().map_or(5, |p| p.at);
            let z = c.nodes[0].pos[2];
            c.nodes[0].pos = s.at(at, c.reverse);
            if c.reverse {
                c.nodes[0].pos[0] = -c.nodes[0].pos[0];
            }
            c.nodes[0].pos[2] = z;
        }
    }
    /// Takes a thrown blade along with its trail and what bursts from it; what is held by someone stays
    /// with them (`throw-stars`). The trail doesn't make the flight of its own that the effect has for it.
    pub fn carry(&mut self, s: Spot) {
        let fx = self.fx.clone();
        for c in &mut self.casts {
            c.fly = None;
            // (as near as the figure it is thrown at, which it covers)
            c.front = c.layer == 4 && covers(&fx.nodes[c.root..fx.nodes[c.root].end], false);
        }
        self.move_to(s);
    }
    /// How far one of those it plays on is moved from their place right now
    /// (dots, right and up): Control's trembling, Flurry's blows.
    pub fn aside(&self, unit: usize) -> (f32, f32) {
        for r in self.fx.reacts.iter().filter(|r| r.kind == ASIDE && self.means(r, unit)) {
            let t = self.t - r.delay;
            if let Some(go) = r.go.as_ref().filter(|_| t >= 0.0 && (t < r.time || r.keep)) {
                return go.at((t / r.time.max(1e-3)).min(1.0), (go.a2[0], go.a2[1]), (go.b2[0], go.b2[1]));
            }
        }
        (0.0, 0.0)
    }
    /// How far the whole picture is knocked aside right now.
    pub fn shake(&self) -> (i32, i32) {
        for r in &self.fx.reacts {
            let t = self.t - r.delay;
            if r.kind == 0 && t >= 0.0 && t < r.time {
                let fade = on_keys(&r.fade, t / r.time).clamp(0.0, 1.0);
                let step = (t / r.each.max(0.03)) as u32;
                let far = if r.shake >= 5 { 4.0 } else { 2.0 } * fade;
                let (a, b) = (of(step, 7) * 2.0 - 1.0, if step.is_multiple_of(2) { 1.0 } else { -1.0 });
                return ((a * far * 0.5).round() as i32, (b * far).round() as i32);
            }
        }
        (0, 0)
    }
}

// ---- drawing -----------------------------------------------------------------
