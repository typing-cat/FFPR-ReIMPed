//! Puppets: people who walk, turn, pose and glide by a script's lines, or by
//! a map's set routes, while the script waits or goes on.
use super::*;
use crate::base::switches;

/// One puppet working through its own lines.
pub(super) struct Pup {
    pub(super) who: i32,
    pub(super) pc: usize,
    pub(super) wait: f32,
    pub(super) moving: bool,
    pub(super) sound: Option<i32>,
    pub(super) done: bool,
    /// Tiles farther back they begin, to come into view from outside.
    pub(super) run_up: i32,
}
impl Pup {
    pub(super) fn new(who: i32, pc: usize) -> Pup {
        Pup { who, pc, wait: 0.0, moving: false, sound: None, done: false, run_up: 0 }
    }
}

/// Puppets that carry on while the script goes ahead.
pub struct Job {
    pub(super) code: Rc<Code>,
    pub(super) pups: Vec<Pup>,
    /// A route of the map's, not a scene's lines.
    pub(super) route: bool,
}

impl Job {
    /// Who walks this route, and the tiles it leads over.
    pub fn stops(&self) -> impl Iterator<Item = (i32, i32, i32)> + '_ {
        let who = self.pups.first().map_or(-1, |p| p.who);
        self.code.ops.iter().filter(|o| o.name == "Route").map(move |o| (who, o.i[0], o.i[1]))
    }
}

pub(super) fn rgba(i: &[i32; 8]) -> (u32, f32) {
    (0xff000000 | (i[0] as u32 & 255) << 16 | (i[1] as u32 & 255) << 8 | (i[2] as u32 & 255), i[3].clamp(0, 255) as f32 / 255.0)
}

/// Seen from the air everyone moves this much slower: in the original's
/// opening the Red Wings (speed 4) cross 5.3 tiles a second and are still
/// flying north, near tile row 150, when the picture fades to white
/// (anim log 20261222-175641: the camera rises 120 dots every 22.5 frames
/// at 0.062 s a frame).
const BIRD_PACE: f32 = 0.187 / 0.06;

/// Seconds per tile for a script's speed number.
pub fn speed(n: i32) -> f32 {
    [0.24, 0.48, 0.12, 0.96, 0.06, 1.92, 0.16, 0.096, 0.08].get(n as usize).copied().unwrap_or(0.24)
}

impl Job {
    /// Whether it leads this person.
    pub fn moves(&self, who: i32) -> bool {
        self.pups.iter().any(|p| p.who == who)
    }
    /// One frame; true while any puppet is still busy.
    pub(super) fn step(&mut self, g: &mut Game) -> bool {
        let code = self.code.clone();
        let mut busy = false;
        for p in self.pups.iter_mut().filter(|p| !p.done) {
            p.wait -= g.dt;
            if p.moving {
                let still = if p.who == 0 { g.f.jobs_cam_moving } else { g.f.ent(p.who).is_some_and(|e| e.mv.is_some() || !e.way.is_empty()) };
                if still {
                    busy = true;
                    continue;
                }
                p.moving = false;
                if self.route {
                    p.wait = 0.9 / 60.0;
                }
            }
            // Who makes way for the hero, or goes back after it, goes on later.
            if self.route && g.f.ent(p.who).is_some_and(|e| e.push > 0.0 || e.home.is_some()) {
                busy = true;
                continue;
            }
            if let Some(tag) = p.sound {
                if g.mixer().lock().unwrap().se_busy(tag) && p.wait > -6.0 {
                    busy = true;
                    continue;
                }
                p.sound = None;
            }
            if p.wait > 0.0 {
                busy = true;
                continue;
            }
            let mut guard = 0;
            // (one line of a route at a time)
            let most = if self.route { 1 } else { 500 };
            while !p.done && p.wait <= 0.0 && !p.moving && p.sound.is_none() && guard < most {
                guard += 1;
                let Some(op) = code.ops.get(p.pc) else {
                    p.done = true;
                    break;
                };
                p.pc += 1;
                puppet_op(g, p, op, &code, self.route);
            }
            if self.route && !p.done {
                // One picture to do it, one to see that it is done (`FieldNonPlayerRouteMoveInstructionController.
                // UpdateController`; case `map-routes`).
                p.wait = p.wait.max(0.0) + 1.9 / 60.0;
            }
            busy |= !p.done;
        }
        busy
    }
}

pub fn run_jobs(g: &mut Game) {
    camera_step(g);
    if !g.f.routes.is_empty() {
        let mut routes = std::mem::take(&mut g.f.routes);
        routes.retain_mut(|(j, again)| {
            if j.step(g) {
                return true;
            }
            // Round again from the start.
            for p in &mut j.pups {
                (p.pc, p.done, p.wait) = (0, false, 0.0);
            }
            if *again {
                j.step(g);
            }
            *again
        });
        routes.append(&mut g.f.routes);
        g.f.routes = routes;
    }
    if g.f.jobs.is_empty() {
        return;
    }
    let mut jobs = std::mem::take(&mut g.f.jobs);
    jobs.retain_mut(|j| j.step(g));
    jobs.append(&mut g.f.jobs);
    g.f.jobs = jobs;
}

/// The flag set a route's instruction names, counted from 0 as the original's
/// `DataStorage` does (2 is ScenarioFlag3).
fn route_flag(set: i32, n: i32) -> (u8, i32) {
    match set {
        0..=3 => (set as u8 + 1, n),
        4 => flag_key("TreasureFlag1", n),
        5 => flag_key("TreasureFlag2", n),
        _ => flag_key("TreasureFlag3", n),
    }
}

/// A map's set route (`route_instruction_N.json` in the map's folder) as
/// puppet lines: 1 walk to a tile, 2 wait, 3 play a picture so many times,
/// 4 show a picture (the walking ones turn the person), 5 appear, 6 vanish,
/// 7 glide to a tile (in a hop, if it has a height) on a layer, 8 a sound,
/// 9 set a flag, 10 wait for one.
pub(super) fn route_code(g: &Game, id: i32) -> Option<Code> {
    let p = Map::folder(&g.d, g.s.at.map).join(format!("route_instruction_{id}.json"));
    let v: Value = serde_json::from_slice(&std::fs::read(crate::base::games::resolve(&p)).ok()?).ok()?;
    let mut ops = Vec::new();
    for ins in v["instruction_list"].as_array()? {
        let n = |k: &str| ins[k].as_f64().unwrap_or(0.0);
        let key = ins["animation_key"].as_str().unwrap_or("").to_string();
        let mut op = Op { name: String::new(), i: [0; 8], r: [0.0; 8], s: vec![String::new(); 4] };
        match n("instruction_type") as i32 {
            1 => {
                op.name = "Route".into();
                (op.i[0], op.i[1], op.i[2], op.i[3]) = (n("cellx") as i32, n("celly") as i32, n("layer") as i32, n("speed_id") as i32);
            }
            7 => {
                op.name = "Lerp".into();
                (op.i[0], op.i[1], op.i[2]) = (n("cellx") as i32, n("celly") as i32, n("layer") as i32 + 1);
                (op.r[0], op.r[1]) = (n("duration") as f32, n("jump_height") as f32);
                op.s[0] = key;
            }
            5 | 6 => {
                op.name = if n("instruction_type") == 5.0 { "Show" } else { "Hide" }.into();
                op.r[0] = n("duration") as f32;
            }
            9 | 10 => {
                op.name = if n("instruction_type") == 9.0 { "PutFlag" } else { "AwaitFlag" }.into();
                (op.i[0], op.i[1], op.i[2]) = (n("category") as i32, n("index") as i32, n("value") as i32);
            }
            2 => {
                op.name = "Wait".into();
                op.r[0] = n("delay_sec") as f32;
            }
            3 => {
                op.name = "PlayAnim".into();
                op.s[0] = key;
                op.i[1] = n("loop_cnt") as i32;
            }
            4 => {
                op.name = "CueAnim".into();
                op.s[0] = key;
                op.r[0] = n("frame") as f32;
            }
            8 => {
                op.name = "PlaySE".into();
                op.i[0] = n("se_id") as i32;
            }
            _ => op.name = "Nop".into(),
        }
        ops.push(op);
    }
    Some(Code { ops, anims: Vec::new(), keeps: false })
}

/// The camera is puppet 0: it glides like a person with nothing to draw.
fn camera_step(g: &mut Game) {
    let Some(mut m) = g.f.cam_mv else {
        g.f.jobs_cam_moving = false;
        return;
    };
    let (mut x, mut y) = g.f.cam.unwrap_or_else(|| (g.man().x, g.man().y));
    let d = (g.dt / m.secs).min(m.left);
    x += m.dx * d;
    y += m.dy * d;
    m.left -= d;
    g.f.cam = Some((x, y));
    g.f.cam_mv = (m.left > 0.0001).then_some(m);
    g.f.jobs_cam_moving = g.f.cam_mv.is_some();
}

fn pos_of(g: &mut Game, who: i32) -> (f32, f32) {
    if who == 0 {
        return g.f.cam.unwrap_or_else(|| (g.man().x, g.man().y));
    }
    g.f.ent(who).map_or((0.0, 0.0), |e| (e.x, e.y))
}

/// A `Move` ends its picture's walk on arrival (`then_stands`); one that slides
/// (`Lerp`) steps on till the next order (case `scene-cave`).
fn start_move(g: &mut Game, who: i32, dx: f32, dy: f32, secs: f32, anim: &str, then_stands: bool) -> bool {
    let left = dx.abs().max(dy.abs());
    if left < 0.01 {
        // Already there: the camera still lets go of the leader.
        if who == 0 {
            g.f.cam = Some(pos_of(g, 0));
        }
        return false;
    }
    let mv = Mv { dx: dx / left, dy: dy / left, left, secs, keyed: false };
    if who == 0 {
        g.f.cam_mv = Some(mv);
        g.f.jobs_cam_moving = true;
        return true;
    }
    let event = g.f.event;
    let Some(e) = g.f.ent(who) else { return false };
    e.led |= event;
    e.mv = Some(mv);
    if let (Some(d), true) = (way_of(anim), then_stands) {
        // (steps as he goes and stands on arrival, whichever way he looks)
        (e.dir, e.forced) = (d, false);
    } else if !anim.is_empty() {
        if !(then_stands && e.forced && e.anim == anim && e.repeat < 0 && e.arrives) {
            e.set_anim(anim, -1, 0.0);
        }
        e.arrives = then_stands;
    } else if !e.forced || e.anim.starts_with("Walk") || e.anim == "Default" || e.repeat >= 0 && !e.arrives || e.cue.is_some() {
        // A pose that has played out (FFV's king nodding) gives way to
        // walking the way he goes; only looping ones carry on.
        e.forced = false;
        e.dir = if dx.abs() > dy.abs() {
            if dx > 0.0 {
                1
            } else {
                3
            }
        } else if dy > 0.0 {
            2
        } else {
            0
        };
    } else if e.arrives {
        // (the pose of the walk before goes on with this one)
        e.repeat = -1;
    }
    true
}

/// Scripts may bring their own animations along.
fn own_anim(g: &mut Game, who: i32, name: &str, code: &Code) {
    let Some(e) = g.f.ent(who) else { return };
    let Some(s) = &e.sheet else { return };
    if s.anims.contains_key(name) {
        return;
    }
    for a in &code.anims {
        if a["name"].as_str().map(|s| s.trim()) == Some(name) {
            if let Some((n, a)) = s.parse_anim(a) {
                let mut c = crate::world::map::Sheet { img: s.img.clone(), rects: s.rects.clone(), anims: Default::default(), lights: s.lights };
                c.anims.insert(n, a);
                for (k, v) in &s.anims {
                    c.anims.insert(k.clone(), v.copy());
                }
                e.sheet = Some(Rc::new(c));
                return;
            }
        }
    }
}

/// A part that places someone (at once, or after a pause) and has them walk
/// on: where, and which way.
fn walks_on(code: &Code, from: usize) -> Option<(i32, i32, usize)> {
    let mut ops = code.ops.get(from..)?.iter().filter(|o| !matches!(o.name.as_str(), "Nop" | "Blank" | "Wait"));
    let (at, go) = (ops.next()?, ops.next()?);
    (at.name == "SetPos" && at.i[3] == 0 && go.name == "Move" && go.i[1] > 0).then(|| (at.i[0], at.i[1], (go.i[0] & 3) as usize))
}
/// Whoever a scene places at the edge of the display and has walk in begins
/// outside it. Ours, not the original's: its scripts put Narshe's guards up
/// to two tiles inside the picture, where they appear from nothing. All who
/// come from one side begin as much farther back, so they keep their order;
/// if one would begin beyond the map (they come out of a door at its rim),
/// all stay. Walls don't count: Narshe's guards come over the cliff.
/// `were`: where each was seen before the scene gave them their part.
pub(super) fn from_outside(g: &Game, code: &Code, pups: &mut [Pup], were: &[Option<(f32, f32)>]) {
    const MOST: i32 = 2;
    let Some(m) = g.f.map.as_ref().filter(|m| !m.wrap && g.f.fade.1 <= 0.99 && !g.f.bird) else { return };
    // (the view is about to be put somewhere else)
    if pups.iter().any(|p| p.who == 0) {
        return;
    }
    let (cx, cy) = g.camera();
    // How far into the view each edge of the figure is: 16 dots wide, its feet 8
    // below the tile's top, the head up to 24 above it.
    let inside = |x: f32, y: f32| {
        let (x, y) = (x * 16.0 - cx as f32, y * 16.0 - cy as f32);
        // (from below, the left, above, the right, by the way they walk)
        [g.lo.h as f32 - (y - 24.0), x + 16.0, y + 8.0, g.lo.w as f32 - x]
    };
    let seen = |x: f32, y: f32| inside(x, y).iter().all(|&k| k > 0.0);
    // Who comes from that edge, and how many tiles inside it they are put.
    let comes: Vec<_> = pups
        .iter()
        .zip(were)
        .map(|(p, was)| {
            let (x, y, d) = walks_on(code, p.pc)?;
            let far = (inside(x as f32, y as f32)[d] / 16.0).ceil() as i32;
            (far <= MOST && !was.is_some_and(|w| seen(w.0, w.1))).then_some((x, y, d, far))
        })
        .collect();
    for d in 0..4 {
        let from_there = || comes.iter().flatten().filter(|c| c.2 == d);
        let back = from_there().filter(|c| seen(c.0 as f32, c.1 as f32)).map(|c| c.3).max().unwrap_or(0);
        let free = |c: &(i32, i32, usize, i32)| (1..=back).all(|k| m.idx(c.0 - DX[d] * k, c.1 - DY[d] * k).is_some());
        if back > 0 && from_there().all(free) {
            pups.iter_mut().zip(&comes).filter(|(_, c)| c.is_some_and(|c| c.2 == d)).for_each(|(p, _)| p.run_up = back);
        }
    }
}

fn puppet_op(g: &mut Game, p: &mut Pup, op: &Op, code: &Code, route: bool) {
    let who = p.who;
    let (i, r) = (&op.i, &op.r);
    match op.name.as_str() {
        "Exit" => p.done = true,
        "Nop" | "Blank" => {}
        "Jump" => p.pc = i[0] as usize,
        "Wait" => p.wait = r[0],
        "Hide" | "Show" => fade(g, p, op),
        "SetPos" => {
            place(g, p, op, code);
            if let (Some((_, _, d)), Some(e)) = (walks_on(code, p.pc - 1).filter(|_| p.run_up > 0), g.f.ent(who)) {
                e.x -= (DX[d] * p.run_up) as f32;
                e.y -= (DY[d] * p.run_up) as f32;
            }
        }
        // Flying puppets of the view from the air move the same way.
        "Move" | "MoveBirdView" => {
            let d = (i[0] & 3) as usize;
            if !op.s[0].is_empty() {
                own_anim(g, who, &op.s[0], code);
            }
            let pace = if g.f.bird { BIRD_PACE } else { 1.0 };
            let far = i[1] + std::mem::take(&mut p.run_up);
            p.moving = start_move(g, who, (DX[d] * far) as f32, (DY[d] * far) as f32, speed(i[2]) * pace, &op.s[0], true);
        }
        "MoveTo" => move_to(g, p, op),
        "Route" => {
            let way = g.f.ent(who).filter(|_| who != 0).map(|e| {
                // (from the end of a step they are still on)
                let on = e.mv.map_or((0.0, 0.0), |m| (m.dx * m.left, m.dy * m.left));
                ((e.x + on.0).round() as i32, (e.y + on.1).round() as i32, e.layer)
            });
            let way = way.map_or_else(Default::default, |from| {
                // The level to end on: a route's own, a scene's counted from 1.
                let end = u8::try_from(if route { i[2] } else { i[2] - 1 }).ok().filter(|&l| l < 3);
                let way = g.find_way(who, from, (i[0], i[1], end));
                if way.is_empty() {
                    g.find_way(who, from, (i[0], i[1], None))
                } else {
                    way
                }
            });
            if way.is_empty() && who != 0 && switches::get().trace && g.f.ent(who).is_some_and(|e| (e.tx(), e.ty()) != (i[0], i[1])) {
                let from = pos_of(g, who);
                eprintln!("no way on map {}: {who} from {},{} to {},{}", g.s.at.map, from.0, from.1, i[0], i[1]);
            }
            if way.is_empty() && !route {
                // The view, or no way (the original's scene stops there with an
                // error): straight on, in the order of the search where nothing
                // stands in the way: up, right, down, left.
                let (x, y) = pos_of(g, who);
                let (dx, dy) = (i[0] as f32 - x, i[1] as f32 - y);
                let (across, along) = (dx.abs() > 0.01, dy.abs() > 0.01);
                let first = if across && (!along || dy > 0.0 && dx > 0.0) {
                    (dx, 0.0)
                } else if along {
                    (0.0, dy)
                } else {
                    (dx, 0.0)
                };
                p.moving = start_move(g, who, first.0, first.1, speed(i[3]), "", true);
                if across && along {
                    p.pc -= 1;
                }
            } else {
                let event = g.f.event;
                if let Some(e) = g.f.ent(who) {
                    p.moving = !way.is_empty();
                    e.led |= event;
                    (e.way, e.way_secs) = (way, speed(i[3]));
                }
            }
        }
        "Lerp" => glide(g, p, op, code),
        // Flags in the map's set routes.
        "PutFlag" => {
            let f = route_flag(i[0], i[1]);
            if i[2] != 0 {
                g.s.flags.insert(f);
            } else {
                g.s.flags.remove(&f);
            }
        }
        "AwaitFlag" if g.s.flags.contains(&route_flag(i[0], i[1])) != (i[2] != 0) => {
            p.pc -= 1;
            p.wait = 0.001;
        }
        "AwaitFlag" => {}
        "LookAt" => {
            if let Some(e) = g.f.ent(who) {
                e.dir = (i[0] & 3) as u8;
                e.forced = false;
            }
        }
        "Orient" => {
            let (x, y) = pos_of(g, who);
            let o = pos_of(g, if i[0] == 0 { LEADER } else { i[0] });
            let (dx, dy) = (o.0 - x, o.1 - y);
            if let Some(e) = g.f.ent(who) {
                e.dir = if dx.abs() > dy.abs() {
                    if dx > 0.0 {
                        1
                    } else {
                        3
                    }
                } else if dy < 0.0 {
                    0
                } else {
                    2
                };
                e.forced = false;
            }
        }
        "PlayAnim" | "CueAnim" => play_anim(g, p, op, code),
        _ => g_common(g, p, op),
    }
}

/// Seconds to fade, and before it begins.
fn fade(g: &mut Game, p: &mut Pup, op: &Op) {
    let who = p.who;
    let r = &op.r;
    let to = if op.name == "Show" { 1.0 } else { 0.0 };
    spend(g, who, to == 0.0);
    if let Some(e) = g.f.ent(who) {
        // Seconds to fade, seconds before it begins; the steps that
        // follow don't wait for either.
        e.alpha_to = to;
        e.alpha_step = if r[0] > 0.0 { 1.0 / r[0] } else { 1000.0 };
        e.alpha_wait = r[1].max(0.0);
        if r[1] <= 0.0 {
            if r[0] <= 0.0 {
                e.alpha = to;
            } else {
                e.start_fade();
            }
        }
    }
}

/// A trigger tile hidden by its own scene is spent (one-time), until shown again.
fn spend(g: &mut Game, who: i32, gone: bool) {
    if who > 0 && g.f.ents.iter().any(|e| e.id == who && e.obj.kind() == 2) {
        let k = (g.s.at.map, who);
        g.s.spent.retain(|s| *s != k);
        if gone {
            g.s.spent.push(k);
        }
    }
}

/// Fully there, at once.
pub(super) fn appear(g: &mut Game, who: i32) {
    spend(g, who, false);
    if let Some(e) = g.f.ent(who) {
        (e.alpha, e.alpha_to, e.alpha_wait) = (1.0, 1.0, 0.0);
    }
}

/// Puts someone, or the camera, on a spot.
fn place(g: &mut Game, p: &mut Pup, op: &Op, code: &Code) {
    let who = p.who;
    let i = &op.i;
    let (mut x, mut y) = (i[0] as f32, i[1] as f32);
    if i[3] == 1 {
        let o = pos_of(g, i[4]);
        x += o.0;
        y += o.1;
    }
    if who == 0 {
        g.f.cam = Some((x, y));
        g.f.cam_mv = None;
    } else {
        if let Some(e) = g.f.ent(who) {
            (e.x, e.y, e.mv, e.nudge, e.hop) = (x, y, None, (0.0, 0.0), None);
            e.way.clear();
            e.home = None;
            if (1..=3).contains(&i[2]) {
                e.layer = i[2] as u8 - 1;
            }
            (e.offstage, e.fresh) = (who < -1000, who < -1000);
        }
        if !op.s[0].is_empty() {
            own_anim(g, who, &op.s[0], code);
            if let Some(e) = g.f.ent(who) {
                face_or_play(e, &op.s[0], 0, 0.0);
                // (Hidden earlier in the same part, the leader and the story
                // actors come into view when placed in a pose: `estimated`.)
                if who < 0 && (who == LEADER || who > -100 || who < -1000 && g.s.armor > 0) {
                    (e.alpha, e.alpha_to) = (1.0, 1.0);
                }
            }
        }
    }
}

/// Moves along one axis to a spot, a puppet or the edge of the view.
fn move_to(g: &mut Game, p: &mut Pup, op: &Op) {
    let who = p.who;
    let i = &op.i;
    let (x, y) = pos_of(g, who);
    let target = match i[1] {
        1 => {
            let o = pos_of(g, i[2]);
            (if i[0] == 0 { o.0 } else { o.1 }) + i[3] as f32
        }
        2 => {
            let c = pos_of(g, 0);
            if i[0] == 0 {
                c.0 + (i[2] * 11) as f32
            } else {
                c.1 + (i[2] * 9) as f32
            }
        }
        _ => i[2] as f32,
    };
    let (dx, dy) = if i[0] == 0 { (target - x, 0.0) } else { (0.0, target - y) };
    p.moving = start_move(g, who, dx, dy, speed(i[4]), &op.s[0], true);
}

/// A smooth move straight to a spot in a set time, used by the later
/// games' scenes: x, y, then seconds; the name is the picture to show.
fn glide(g: &mut Game, p: &mut Pup, op: &Op, code: &Code) {
    let who = p.who;
    let i = &op.i;
    let r = &op.r;
    let (x, y) = pos_of(g, who);
    let (dx, dy) = (i[0] as f32 - x, i[1] as f32 - y);
    let left = dx.abs().max(dy.abs());
    // How high it hops half way, and the layer: going up at once,
    // going down on arrival.
    if let Some(e) = g.f.ent(who).filter(|_| who != 0) {
        let to = if (1..=3).contains(&i[2]) { i[2] as u8 - 1 } else { e.layer };
        if r[0] > 0.0 {
            e.layer = e.layer.max(to);
            e.hop = Some(crate::field::Hop { t: 0.0, secs: r[0].max(0.01), high: r[1], layer: to });
        } else {
            // (at once: the scene may end here, as after Zozo's jumps)
            (e.layer, e.hop) = (to, None);
        }
    }
    if !op.s[0].is_empty() {
        own_anim(g, who, &op.s[0], code);
    }
    if left > 0.01 {
        p.moving = start_move(g, who, dx, dy, r[0].max(0.01) / left, &op.s[0], false);
    } else {
        if let Some(e) = g.f.ent(who).filter(|_| !op.s[0].is_empty()) {
            e.set_anim(&op.s[0], -1, 0.0);
        }
        p.wait = r[0];
    }
}

/// Shows a picture, an effect, or a door in another state.
fn play_anim(g: &mut Game, p: &mut Pup, op: &Op, code: &Code) {
    let who = p.who;
    let i = &op.i;
    let r = &op.r;
    let play = op.name == "PlayAnim";
    let asked = op.s[0].trim();
    own_anim(g, who, asked, code);
    let Some(e) = g.f.ent(who) else { return };
    let kind = e.obj.kind();
    if kind == 1 || kind == 7 {
        // Doors, bridges and chests swing to their other picture.
        let id = if kind == 1 { e.obj.region() } else { e.obj.i("link_object_id") };
        g.f.cued.remove(&id);
        if kind == 1 && !play && r[0] > 0.0 && r[0] < 1.0 {
            let part = if g.f.backward.contains(&id) { 1.0 - r[0] } else { r[0] };
            g.f.cued.insert(id, part);
            return;
        }
        if !play && r[0] <= 0.0 {
            // Cued to its first picture: shut again (a reversed
            // region's first picture is its toggled one).
            if g.f.backward.contains(&id) {
                g.f.open.insert(id);
            } else {
                g.f.open.remove(&id);
            }
            g.f.opened_at.remove(&id);
            return;
        }
        if g.f.open.insert(id) && play {
            g.f.opened_at.insert(id, g.time);
        }
        p.wait = if play { 0.2 } else { 0.0 };
        return;
    }
    let name = if asked.is_empty() && !e.fx.is_empty() { "fx" } else { asked };
    let repeat = if play { i[1] } else { 0 };
    // Its number is a speed: a run lasts the animation's own time divided by
    // it, 0 and less being the usual pace (`Puppet.PlayAnim`, case `anim-speeds`).
    let own = e.sheet.as_ref().and_then(|s| s.anims.get(name)).map(|a| if r[0] > 0.0 { a.cycle / r[0] } else { a.cycle });
    face_or_play(e, name, if play { repeat.max(-1) } else { 0 }, if play { own.unwrap_or(r[0]) } else { 0.0 });
    if let Some(secs) = own.filter(|_| play && repeat >= 0) {
        // A walk too plays its runs, on the spot (`face_or_play` only turns).
        // A run is over on the picture after its time is up: 16 laughs took
        // 0.24 s longer than their own time.
        e.set_anim(name, repeat, secs + 1.0 / 60.0);
    }
    if !play && e.forced && e.anim == name {
        // Cued: held so far into it, 1 or below 0 being the last picture
        // (`FieldSpriteEntity.CueAnimation`, `SpriteAnimBase.GetSpriteIndex`).
        e.cue = Some(if r[0] < 0.0 { 1.0 } else { r[0] });
    }
    if e.film.is_some() {
        e.show = None;
        e.forced = true;
        e.alpha = 1.0;
        e.alpha_to = 1.0;
        e.repeat = repeat.max(1);
        // As long as the effect itself plays (FFIV's slashes in the
        // memory of Mysidia take 0.6 s in the original's logs).
        let secs = e.film.clone().map_or(1.2, crate::fx::Show::running_secs);
        // Looping ones (-1) don't hold the scene up (FFV's meteor).
        p.wait = if play && repeat >= 0 { secs * repeat.max(1) as f32 } else { 0.0 };
        return;
    }
    if play && repeat >= 0 {
        e.repeat = repeat.max(1);
        // (an animation the sheet doesn't have holds nothing up: estimated)
        p.wait = if own.is_some() || !e.fx.is_empty() { e.anim_secs() * repeat.max(1) as f32 } else { 0.0 };
    }
}

/// The way a walk's name looks.
fn way_of(name: &str) -> Option<u8> {
    ["WalkB", "WalkR", "Default", "WalkL"].iter().position(|w| *w == name.trim()).map(|d| d as u8)
}

/// Standing pictures turn the person; everything else is played.
fn face_or_play(e: &mut Ent, name: &str, repeat: i32, cycle: f32) {
    let known = e.sheet.as_ref().is_some_and(|s| s.anims.contains_key(name));
    if let Some(d) = way_of(name) {
        e.dir = d;
        if repeat >= 0 || name.is_empty() {
            e.forced = false;
            e.cycle = 0.0;
            return;
        }
    }
    if name.is_empty() {
        e.forced = false;
    } else if known || !e.fx.is_empty() {
        e.set_anim(name, repeat, cycle);
    }
}

/// Lines that mean the same for puppets and for the script itself.
fn g_common(g: &mut Game, p: &mut Pup, op: &Op) {
    match op.name.as_str() {
        "PlaySE" => g.play_sound(op),
        "StopSE" => g.mixer().lock().unwrap().stop_se(op.i[0], op.r[0]),
        "PlayEnvSe" => g.place_sound(channel(op.i[2]), op.i[0], op.r[0]),
        "StopEnvSe" => g.end_place_sound(channel(op.i[0]), op.r[0]),
        "SyncSE" => {
            p.sound = Some(op.i[0]);
            p.wait = 0.0;
        }
        "Flash" => g.f.flash = (rgba(&op.i).0, 0.9),
        "Shake" => shake(g, op),
        _ => {}
    }
}
