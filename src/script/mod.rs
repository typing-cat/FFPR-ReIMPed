//! Plays the original's event scripts (`sc_*.json`): the loop that reads their
//! lines. The rest by subject: `load` finds and reads the files, `puppets`
//! moves people, `calls` answers SysCalls (`five`: FFV's own), `layers` slides
//! the map's layers, `pages` shows captions and staff cards, `party` names
//! heroes and switches parties.
mod calls;
mod five;
mod layers;
mod load;
mod pages;
mod party;
mod puppets;

use crate::field::{dir_of_bits, Ent, Mv, DX, DY, LEADER};
use crate::game::Game;
use crate::map::Map;
use crate::rules::{KO, STONE};
pub use load::*;
pub use pages::*;
pub use puppets::*;
use serde_json::Value;
use std::rc::Rc;

/// What the caller has to do next.
pub enum Flow {
    Go,
    /// Back to the title screen.
    Title,
    /// A saved game was loaded: start over from its map.
    Reload,
}

/// How many times faster the darkening and flickers before each attack of the
/// sepia memory play (owner's request; the slash itself keeps its pace).
const BRISK: f32 = 3.0;

/// Tiles a second of the ship's speeds 0 to 4 (0 and 3 traced in the
/// original; 1, 2 and 4 estimated).
const SHIP_TILES: [f32; 5] = [26.67, 13.33, 13.33, 6.67, 6.67];

/// Tiles a second the mine cart and the Serpent Trench go by (estimated).
const FLIGHT_TILES: f32 = 6.0;

/// How long the capital rises ahead of the airship (at least; the log stops there).
const CAPITAL_SECS: f32 = 26.4;

/// The tag the place's own sound plays under.
pub const ENV_SE: i32 = -7000;

fn shake(g: &mut Game, op: &Op) {
    g.f.shake = if op.i[0] != 0 { (2.0 + op.i[2] as f32 * 1.5, op.i[1] as f32) } else { (0.0, 0.0) };
}

impl Game {
    /// Runs a script to its end, following it across maps.
    pub fn run_script(&mut self, name: &str, map: i32) -> Flow {
        self.trace_script = name.to_string();
        crate::trace::event("script", name);
        let mut next = Some((name.to_string(), map));
        // A scene asked for by a picture-taking run plays instead.
        if let Some((map, at, air, name)) = self.jump.take() {
            // Map 0: the scene plays on the map the party stands on.
            if map > 0 {
                self.enter_map(map, at);
                self.set_bird(air);
            }
            next = Some((name, self.s.at.map));
        }
        while let Some((n, m)) = next.take() {
            let Some(code) = Code::load(self, &n, m) else {
                if std::env::var_os("FF1_TRACE").is_some() {
                    eprintln!("script {n} is missing");
                }
                break;
            };
            if std::env::var_os("FF1_TRACE").is_some() {
                eprintln!("script {n}");
            }
            // FFV's opening (Tycoon, Galuf and Lenna, the meteor) has no skip
            // mark of its own; it may be skipped to Bartz on the world map
            // (sc_e_0001_9), as its scenes set nothing the story needs.
            if self.d.game == 5 {
                if n == "sc_e_0001" {
                    self.skip_to = Some((1, 1000, "sc_e_0001_9".to_string()));
                } else if n == "sc_e_0001_9" {
                    self.skip_to = None;
                }
            }
            self.f.event = true;
            self.screen = "event";
            match self.run_code(Rc::new(code)) {
                End::Done => {}
                End::Then(n) => next = Some((n, self.s.at.map)),
                End::Title => return Flow::Title,
                End::Reload => return Flow::Reload,
            }
        }
        self.after_script();
        Flow::Go
    }
    /// Puts camera and party back in order when a scene is over.
    fn after_script(&mut self) {
        self.f.event = false;
        self.clear_cast();
        self.msg_at = 0;
        self.f.bird = false;
        self.f.cam = None;
        self.f.cam_mv = None;
        self.f.shake = (0.0, 0.0);
        self.f.brisk = 1.0;
        if self.f.msg_left <= 0.0 {
            self.f.open_msg = None;
        }
        let map = self.s.at.map;
        if let Some(e) = self.f.men.first_mut() {
            let m = e.mv.take();
            if let Some(m) = m {
                e.x += m.dx * m.left;
                e.y += m.dy * m.left;
            }
            e.alpha = 1.0;
            e.alpha_to = 1.0;
            e.forced = false;
            let (x, y) = (e.x.round() as i32, e.y.round() as i32);
            if x >= 0 && y >= 0 {
                self.s.at = crate::rules::Place { map, x, y, layer: e.layer, dir: e.dir };
            } else {
                (e.x, e.y) = (self.s.at.x as f32, self.s.at.y as f32);
            }
        }
        for e in self.f.men.iter_mut().skip(1) {
            e.alpha = 0.0;
            e.alpha_to = 0.0;
            e.forced = false;
        }
        if self.f.fade.1 > 0.0 && self.f.fade_to.0 == 1.0 {
            self.fade_in(0.3);
        }
        self.f.wash_to = (0.0, 3.0);
        self.f.show_roof = None;
    }
    fn run_code(&mut self, code: Rc<Code>) -> End {
        let mut pc = 0usize;
        let mut stack: Vec<usize> = Vec::new();
        let mut queue: Vec<(i32, i32, usize)> = Vec::new();
        let mut answer = 0;
        let mut local = [0i32; 32];
        let mut guard = 0u32;
        let traced = std::env::var_os("FF1_TRACE").is_some() || self.probe.contains_key("undying");
        loop {
            let Some(op) = code.ops.get(pc) else { return End::Done };
            // The player chose to skip: on with the scene the script named.
            if self.skipping {
                return self.skip_scene();
            }
            if std::env::var_os("FF1_OPS").is_some() {
                eprintln!("op {pc} {} {:?} at frame {}", op.name, &op.i[..3], self.frame);
            }
            if traced {
                self.at_op = format!("op {pc} {} {:?} {}", op.name, &op.i[..3], op.s[0]);
            }
            pc += 1;
            guard += 1;
            if guard > 200_000 {
                return End::Done;
            }
            let (i, r) = (&op.i, &op.r);
            match op.name.as_str() {
                "Nop" | "Blank" => {}
                "Exit" => return End::Done,
                "Jump" => pc = i[0] as usize,
                "Call" => {
                    stack.push(pc);
                    pc = i[0] as usize;
                }
                "Return" => match stack.pop() {
                    Some(p) => pc = p,
                    None => return End::Done,
                },
                "Branch" => {
                    let v = match op.s[0].as_str() {
                        "MessageSelection" => answer,
                        "MapLocalVariable" => self.f.vars[(i[0] & 31) as usize],
                        "AreaLocalVariable" => self.f.area_vars[(i[0] & 31) as usize],
                        "ScriptLocalVariable" => local[(i[0] & 31) as usize],
                        "ScenarioVariable" => self.s.svars.get(i[0] as usize).copied().unwrap_or(0),
                        c => i32::from(self.s.flag(category(c), i[0])),
                    };
                    let w = match op.s[2].as_str() {
                        "imm" | "" => i[1],
                        "MapLocalVariable" => self.f.vars[(i[1] & 31) as usize],
                        "AreaLocalVariable" => self.f.area_vars[(i[1] & 31) as usize],
                        "ScriptLocalVariable" => local[(i[1] & 31) as usize],
                        "ScenarioVariable" => self.s.svars.get(i[1] as usize).copied().unwrap_or(0),
                        c => i32::from(self.s.flag(category(c), i[1])),
                    };
                    let yes = match op.s[1].as_str() {
                        "≠" | "!=" => v != w,
                        "＞" | ">" => v > w,
                        "＜" | "<" => v < w,
                        "≧" | ">=" => v >= w,
                        "≦" | "<=" => v <= w,
                        _ => v == w,
                    };
                    if yes {
                        pc = i[2] as usize;
                    }
                }
                // Sets a variable, adds to it or takes from it: a number or
                // what another variable holds.
                "Calc" => {
                    let w = match op.s[2].as_str() {
                        "MapLocalVariable" => self.f.vars[(i[1] & 31) as usize],
                        "AreaLocalVariable" => self.f.area_vars[(i[1] & 31) as usize],
                        "ScriptLocalVariable" => local[(i[1] & 31) as usize],
                        "ScenarioVariable" => self.s.svars.get(i[1] as usize).copied().unwrap_or(0),
                        _ => i[1],
                    };
                    let to = match op.s[0].as_str() {
                        "MapLocalVariable" => &mut self.f.vars[(i[0] & 31) as usize],
                        "AreaLocalVariable" => &mut self.f.area_vars[(i[0] & 31) as usize],
                        "ScenarioVariable" => {
                            let k = (i[0] & 255) as usize;
                            if self.s.svars.len() <= k {
                                self.s.svars.resize(k + 1, 0);
                            }
                            &mut self.s.svars[k]
                        }
                        _ => &mut local[(i[0] & 31) as usize],
                    };
                    match op.s[1].as_str() {
                        "＋" => *to += w,
                        "－" => *to -= w,
                        _ => *to = w,
                    }
                }
                "SetFlag" => {
                    self.s.flags.insert((category(&op.s[0]), i[0]));
                }
                "ResetFlag" => {
                    self.s.flags.remove(&(category(&op.s[0]), i[0]));
                }
                // A number from 0 up to (not including) the second value.
                "SetRandomValue" => {
                    let v = self.rng.range(0, (i[1] - 1).max(0));
                    match op.s[0].as_str() {
                        "MapLocalVariable" => self.f.vars[(i[0] & 31) as usize] = v,
                        "AreaLocalVariable" => self.f.area_vars[(i[0] & 31) as usize] = v,
                        _ => local[(i[0] & 31) as usize] = v,
                    }
                }
                // Jump by the way the leader faces: up, right, down, left.
                "BranchByPlayerDirection" => {
                    let d = self.f.men.first().map_or(2, |e| e.dir as usize & 3);
                    pc = i[d] as usize;
                }
                // Jump when a certain person leads the party.
                "BranchByLeader" => {
                    if self.s.party.first().is_some_and(|c| c.cid == i[0]) {
                        pc = i[1] as usize;
                    }
                }
                // Jump when a certain person is (1) or isn't (0) in the party.
                "BranchByCharacter" => {
                    // 1: jump if they are not there; the third number asks for
                    // anyone recruited, not just the party on the map
                    // (External.Branch.BranchByCharacter).
                    let here = self.s.party.iter().chain(self.s.reserve.iter().filter(|c| i[2] == 1 && !self.s.away.contains(&c.cid))).any(|c| c.cid == i[0]);
                    if here != (i[1] == 1) {
                        pc = i[3] as usize;
                    }
                }
                "BranchByNumOfMember" => {
                    let n = self.s.party.len() as i32;
                    let yes = match op.s[0].as_str() {
                        "≠" | "!=" => n != i[1],
                        "＞" | ">" => n > i[1],
                        "＜" | "<" => n < i[1],
                        "≧" | ">=" => n >= i[1],
                        "≦" | "<=" => n <= i[1],
                        _ => n == i[1],
                    };
                    if yes {
                        pc = i[2] as usize;
                    }
                }
                "BranchByEntityActive" => {
                    let on = self.f.ent(i[0]).is_some_and(|e| e.alpha_to > 0.0);
                    if on == (i[1] == 1) {
                        pc = i[2] as usize;
                    }
                }
                // The rebuild plays the remastered music, and in English.
                "BranchByOriginalAudioType" | "JumpIfSpecificLanguage" => {}
                "MsgFinishWait" | "MsgWaitInput" => {}
                "ShowPlayer" => {
                    if let Some(e) = self.f.ent(LEADER) {
                        (e.alpha, e.alpha_to) = (1.0, 1.0);
                    }
                }
                "Tag" => {
                    if op.s[0] == "ITEM_N" {
                        self.f.blanks.item = crate::data::strip(self.d.msg(&op.s[1]));
                    }
                }
                "RemoveItem" => {
                    self.s.take(i[0], i[1].max(1));
                }
                "AddCondition" => {
                    // A condition's type and who.
                    if let Some(k) = self.d.cond_of_type(i[0]) {
                        for c in self.s.meant(i[1]) {
                            c.cond.insert(k);
                            if k == KO() {
                                c.hp = 0;
                            }
                        }
                    }
                }
                "SubtractionHP" => {
                    for c in self.s.party.iter_mut().filter(|c| c.hp > 0) {
                        c.hp = (c.hp - r[0] as i32).max(1);
                    }
                }
                // FFVI: who is in party n (character numbers; -2 an empty seat).
                "OrganizePartySlot" if self.d.game == 6 => {
                    let n = i[0].max(1) as usize;
                    let cids: Vec<i32> = i[1..5].iter().copied().filter(|&c| c > 0).collect();
                    while self.s.slots.len() < n {
                        self.s.slots.push((vec![], None));
                    }
                    self.s.slots[n - 1] = (cids.clone(), None);
                    if self.s.slot == n || self.s.slot == 0 && n == 1 {
                        let (s, d) = (&mut self.s, &self.d);
                        s.take_party(d, &cids);
                        self.rebuild_men();
                    }
                }
                // FFVI: play party n; the second number 1 keeps the party
                // where it stands, 0 goes to where that party was left.
                "ChangePartySlot" if self.d.game == 6 => self.switch_slot(i[0].max(1) as usize, i[1] == 1),
                // FFVI stretches the map picture: to [w, h] in r2 seconds,
                // about the point (r3, r4) given as fractions of the screen
                // (our reading of the numbers; [1, 1, 0] puts it back).
                "ChangeMapRenderArea" => {
                    let now = self.f.zoom.map_or((1.0, 1.0), |z| z.0);
                    let to = (r[0].max(0.0), r[1].max(0.0));
                    let far = (to.0 - now.0).abs().max((to.1 - now.1).abs());
                    let rate = if r[2] > 0.0 { far / r[2] } else { f32::INFINITY };
                    let now = if r[2] > 0.0 { now } else { to };
                    self.f.zoom = Some((now, to, rate));
                    self.f.zoom_at = (r[3].clamp(0.0, 1.0), r[4].clamp(0.0, 1.0));
                }
                "SetTimer" => {
                    self.s.timer = Some((r[0], op.s[0].clone()));
                    (self.s.timer_hidden, self.s.timer_held) = (i[0] == 1, false);
                    // Stands still in fights; runs on in scenes.
                    self.s.timer_ways = (i[1] == 1, i[3] == 1);
                }
                "FinishTimer" | "ResetTimer" => self.s.timer = None,
                "InvalidateTelepo" => self.s.telepo.clear(),
                "Wait" => self.wait(r[0] / self.f.brisk.max(1.0)),
                // Someone set walking a route of the map's: who, which, and
                // 1 to go round it again and again.
                "AssignMoveRoute" => {
                    self.f.routes.retain(|r| r.0.pups.first().is_none_or(|p| p.who != i[0]));
                    if let Some(c) = route_code(self, i[1]) {
                        let pups = vec![Pup { who: i[0], pc: 0, wait: 0.0, moving: false, sound: false, done: false }];
                        self.f.routes.push((Job { code: Rc::new(c), pups }, i[2] == 1));
                    }
                }
                "SetPuppet" => {
                    queue.retain(|q| q.0 != i[0]);
                    queue.push((i[0], i[1], i[2] as usize));
                }
                "ExecPuppet" => {
                    let pups: Vec<Pup> = queue.drain(..).map(|(_, who, pc)| Pup { who, pc, wait: 0.0, moving: false, sound: false, done: false }).collect();
                    // Story actors (-N: character asset N) are made when first used.
                    for p in &pups {
                        if (-99..=-1).contains(&p.who) && self.f.ent(p.who).is_none() {
                            self.spawn_actor(p.who);
                        }
                    }
                    let mut job = Job { code: code.clone(), pups };
                    if i[0] != 0 {
                        self.f.jobs.push(job);
                    } else {
                        let mut first = true;
                        while job.step(self) {
                            first = false;
                            self.field_frame();
                            self.end_frame();
                        }
                        let _ = first;
                    }
                }
                "FinishPuppet" => {
                    while !self.f.jobs.is_empty() && !self.skipping {
                        self.field_frame();
                        self.end_frame();
                    }
                }
                "Msg" | "MsgFunfare" => {
                    self.trace_msg = op.s[0].clone();
                    crate::trace::event("msg", &op.s[0]);
                    if op.name == "MsgFunfare" {
                        let m = self.mixer();
                        m.lock().unwrap().push();
                        let tune = if i[2] > 0 { i[2] } else if self.d.game == 1 { 84 } else { 0 };
                        if tune > 0 {
                            self.music(tune);
                        }
                        self.say_key(&op.s[0]);
                        self.unpause_music();
                    } else {
                        let next = code.ops.get(pc).is_some_and(|o| o.name == "Select");
                        let t = self.d.msg(&op.s[0]).to_string();
                        let w = self.d.speaker(&op.s[0]).map(|s| s.to_string());
                        // First number 3: no window (FFVI's narration). The time:
                        // 0 waits for the button; below 0 the message stays up while
                        // the scene goes on, until MsgClose; above 0 it closes by
                        // itself after that many seconds.
                        let bare = i[0] == 3;
                        self.msg_at = i[1].clamp(0, 2);
                        self.f.msg_left = 0.0;
                        if r[0] < 0.0 {
                            let page = self.pages(&t).into_iter().next().unwrap_or_default();
                            self.f.open_msg = Some((w, page, bare, 0.0));
                        } else if r[0] > 0.0 {
                            // The words carry their own timing: each part up to
                            // <AUTO_P> is a page of its own, shown for its
                            // <WAITnn> (hex). Fitted to FFVI's opening in the
                            // original (driver, 2026-12-23): WAIT08 2.4 s,
                            // WAIT10 4.2 s, WAIT18 6.2 s. Parts without a wait
                            // stay as long as their words take to read.
                            let parts: Vec<&str> = t.split("<AUTO_P>").filter(|p| !p.replace("\\n", "").trim().is_empty()).collect();
                            let mut total = 0.0;
                            let n_parts = parts.len();
                            for (k, part) in parts.into_iter().enumerate() {
                                let wait = part.find("<WAIT").and_then(|a| u32::from_str_radix(part[a + 5..].split('>').next().unwrap_or(""), 16).ok()).unwrap_or(0);
                                let n = part.chars().filter(|c| *c != '\n').count() as f32;
                                let mut secs = if bare {
                                    0.0
                                } else if wait > 0 && wait < 0xff {
                                    0.45 + 0.24 * wait as f32
                                } else {
                                    (1.2 + 0.065 * n).clamp(2.4, 6.4)
                                };
                                // The last page holds until the script's own time.
                                if k + 1 == n_parts {
                                    secs = secs.max(r[0] - total);
                                }
                                total += secs;
                                let page = self.pages(part).into_iter().next().unwrap_or_default();
                                self.f.open_msg = Some((w.clone(), page, bare, 0.0));
                                self.wait(secs);
                            }
                            if n_parts == 0 {
                                self.wait(r[0]);
                            }
                            self.f.open_msg = None;
                        } else {
                            self.answers_next = next;
                            self.say_as(&t, w.as_deref(), bare);
                            self.answers_next = false;
                        }
                        if !next {
                            self.f.last_page = None;
                        }
                    }
                }
                "MsgClose" => self.f.open_msg = None,
                "Select" => {
                    // FFVI's questions bring their own answers, two to six.
                    let words: Vec<String> = op.s.iter().filter(|s| self.d.has_msg(s)).map(|s| self.fill_text(self.d.msg(s))).collect();
                    self.question = Some((format!("{} {pc}", self.trace_script), words.len().max(2), 0));
                    // (the third number: the answer first pointed at)
                    answer = self.pick_answer(&words, i[2].max(0) as usize) as i32;
                    self.question = None;
                }
                "FadeOut" => {
                    let (c, a) = rgba(i);
                    self.f.fade.0 = c;
                    let secs = r[0].abs().max(0.01);
                    self.f.fade_to = (if a > 0.0 { a } else { 1.0 }, 1.0 / secs);
                    if r[0] >= 0.0 {
                        self.wait(r[0]);
                        self.f.fade.1 = self.f.fade_to.0;
                    }
                }
                "FadeIn" => {
                    let secs = r[0].abs().max(0.01);
                    if i[..4].iter().any(|&v| v != 0) && self.f.fade.1 > 0.0 {
                        self.f.fade.0 = rgba(i).0;
                    }
                    self.f.fade_to = (0.0, 1.0 / secs);
                    if r[0] >= 0.0 {
                        self.wait(r[0]);
                        self.f.fade.1 = 0.0;
                    }
                }
                "ColorFade" => {
                    let (c, a) = rgba(i);
                    if a > 0.0 {
                        self.f.wash.0 = c;
                    }
                    // In the sepia memory (FFIV's raid on Mysidia) the darkening,
                    // flickers and light coming back around each attack play
                    // BRISK times faster than the script says (owner's request);
                    // the slashes and those who move keep their own pace.
                    if (self.f.sepia || self.f.looks[1].1 > 0.0) && a > 0.0 {
                        self.f.brisk = BRISK;
                    }
                    let secs = r[0] / self.f.brisk.max(1.0);
                    self.f.wash_to = (a, 1.0 / secs.abs().max(0.01));
                    if secs > 0.0 {
                        self.wait(secs);
                    }
                    self.f.wash.1 = a;
                    if a <= 0.0 {
                        self.f.brisk = 1.0;
                    }
                }
                "Flash" => {
                    self.f.flash = (rgba(i).0, 1.0);
                    self.wait(r[0].abs().max(0.05));
                }
                "Shake" => {
                    // The attack itself (it starts with the shaking) keeps its pace.
                    self.f.brisk = 1.0;
                    shake(self, op);
                }
                "SetEntities" => self.set_events(&op.s[0]),
                // The view from the air flies by itself (FFVI's scenes):
                // moves, turns and climbs are lined up, then begun together.
                // A first number 1 gives where the change starts from.
                "AddAirShipMoveTask" => {
                    let pace = SHIP_TILES[(i[0].max(0) as usize).min(4)];
                    self.f.flights.go = Some((r[0].max(0.0), r[1] * pace, r[2] * pace));
                }
                "AddAirShipRotateChangeTask" => {
                    let from = if i[0] == 1 { r[2] } else { self.f.fly.heading };
                    self.f.flights.turn = Some((0.0, r[0].max(0.0), from, from + r[1]));
                }
                "AddAirshipUpDownMoveTask" => {
                    let from = if i[0] == 1 { r[2] / 2.0 } else { self.f.fly.rise };
                    self.f.flights.lift = Some((0.0, r[0].max(0.0), from, r[1] / 2.0));
                }
                "AddAirShipFlightAltitudeChangeTask" => {
                    let from = if i[0] == 1 { r[2] } else { self.f.fly.alt };
                    self.f.flights.climb = Some((0.0, r[0].max(0.0), from, r[1]));
                }
                "StartAirShipAutoManipulate" => {
                    // Begun together; the scene goes on and waits by itself.
                    let new = std::mem::take(&mut self.f.flights);
                    let f = &mut self.f.fly;
                    f.turn = new.turn.or(f.turn);
                    f.climb = new.climb.or(f.climb);
                    f.lift = new.lift.or(f.lift);
                    f.go = new.go.or(f.go);
                }
                // The scene from here may be skipped, to that map, entrance
                // and script; 0 ends it.
                "SetEventSkipMode" => self.skip_to = (i[0] > 0 && !op.s[0].is_empty()).then(|| (i[0], i[1], op.s[0].clone())),
                "FreeRes" | "SetVolume" | "SyncAI" => {}
                "ShowHelpAndExit" => self.controls_help(),
                // The second number 1 tilts the camera there over a moment
                // (the landing at Baron); a time after it is waited for.
                "ChangeView" => {
                    let air = i[0] == 1;
                    if std::env::var_os("FF1_TRACE").is_some() {
                        eprintln!("change view {:?} at frame {}", &i[..2], self.frame);
                    }
                    if i[1] == 1 && air != (self.f.bird && self.f.tilt_to < 1.0) {
                        if air {
                            self.set_bird(true);
                            self.f.tilt = 1.0;
                        } else {
                            self.f.tilt_to = 1.0;
                        }
                    } else if i[1] != 1 {
                        self.set_bird(air);
                        self.f.fly.up = if air { 1.0 } else { 0.0 };
                    }
                    // FFVI's march on Narshe looks so from the first picture.
                    if air && code.ops.iter().any(|o| o.name == "SysCall" && o.s[0] == "スカイボックススクロール：OP") {
                        self.march();
                    }
                    if r[0] > 0.0 {
                        self.wait(r[0]);
                    }
                }
                // Which effect (see `Field::looks`); the second number is 0 to
                // begin and 1 to end it, in r0 seconds.  Sepia tones the map
                // and leaves the people in colour (FFIV's memory of the raid
                // on Mysidia, FFVI's Locke remembering Rachel).
                "ScreenEffect" => {
                    let l = &mut self.f.looks[(i[0] & 3) as usize];
                    l.1 = if i[1] == 0 { 1.0 } else { 0.0 };
                    if i[0] == 2 {
                        // The wave starts at its strongest and dies away.
                        *l = (1.0, 0.0, 1.0);
                    }
                    l.2 = if r[0] > 0.0 { 1.0 / r[0] } else if i[0] == 2 { 1.0 } else { f32::INFINITY };
                    if r[0] <= 0.0 && i[0] != 2 {
                        l.0 = l.1;
                    }
                }
                // A setting of the map's water, from r0 to r1 in r2 seconds.
                "Water" => {
                    let name = op.s[0].clone();
                    self.f.waters.retain(|w| w.0 != i[0] || w.1 != name);
                    self.f.waters.push((i[0], name, r[0], r[1], r[2], 0.0));
                }
                // The area, the place, or "area – place" (MSG_LOCATION_STICK).
                "ShowMapTitle" => {
                    let names: Vec<&str> = op.s[..2].iter().filter(|s| self.d.has_msg(s)).map(|s| self.d.msg(s)).filter(|s| !s.is_empty()).collect();
                    self.f.title = Some((names.join(" – "), 0.0)).filter(|t| !t.0.is_empty());
                }
                "HidePlayer" => {
                    if let Some(e) = self.f.ent(LEADER) {
                        (e.alpha, e.alpha_to) = (0.0, 0.0);
                    }
                }
                "HideMob" | "RestoreMob" => {
                    let to = if op.name == "HideMob" { 0.0 } else { 1.0 };
                    // (up to five who stay in sight)
                    for e in self.f.ents.iter_mut().filter(|e| matches!(e.obj.kind(), 6 | 17) && (e.id == 0 || !i[..5].contains(&e.id))) {
                        e.alpha_to = to;
                        e.alpha_step = 1.0 / r[0].max(0.05);
                    }
                }
                "ChangeMap" => {
                    if self.f.fade.1 < 1.0 {
                        self.fade_out(0xff000000, 0.3);
                    }
                    let forced = op.s[0].clone();
                    let title = std::mem::take(&mut self.f.title);
                    // The fifth number keeps the party on its chocobo (FFV:
                    // Bartz rides Boko into the meteor site).
                    let keep = i[4] == 1 && self.s.ride == 5;
                    self.s.ride = 1;
                    self.enter_map(i[0], i[1]);
                    if keep {
                        self.s.ride = 5;
                    }
                    if self.f.title.is_none() {
                        self.f.title = title;
                    }
                    // The third number brings the scene onto a world map seen
                    // from the air (FFIV's flight home to Baron); ChangeView 0
                    // ends it as usual.
                    if i[2] == 1 && self.f.map.as_ref().is_some_and(|m| m.wrap) {
                        self.set_bird(true);
                    }
                    if forced.is_empty() {
                        self.music(self.field_music());
                        return match self.map_script() {
                            Flow::Go => End::Done,
                            Flow::Title => End::Title,
                            Flow::Reload => End::Reload,
                        };
                    }
                    self.f.title = None;
                    return End::Then(forced);
                }
                "ChangeScript" => {
                    // Plays another script; 1: and comes back.
                    if let Some(c) = Code::load(self, &op.s[0], self.s.at.map) {
                        match self.run_code(Rc::new(c)) {
                            End::Done => {}
                            e => return e,
                        }
                    }
                    // 0: in place of this one.
                    if i[0] == 0 {
                        return End::Done;
                    }
                }
                "Encount" | "EncountBoss" => {
                    let bg = if self.d.is_world(self.s.at.map) { self.d.i("foot_information", self.terrain(), "battle_background_asset_id") } else { 0 };
                    // A lost fight ends the game, unless the script that
                    // follows asks how it went (FFVI: the story goes on).
                    let asks = !op.s[0].is_empty() && Code::load(self, &op.s[0], self.s.at.map).is_some_and(|c| c.ops.iter().any(|o| o.name == "SysCall" && o.s[0] == "戦闘結果取得"));
                    self.may_lose = asks;
                    // One of up to four line-ups.
                    let mut line = i[0];
                    if op.name == "Encount" {
                        let any: Vec<i32> = i[..4].iter().copied().filter(|&p| p > 0).collect();
                        if any.len() > 1 {
                            line = any[self.rng.range(0, any.len() as i32 - 1) as usize];
                        }
                    }
                    let out = self.fight(line, bg, true, op.name == "EncountBoss");
                    self.may_lose = false;
                    self.battle_result = match out {
                        crate::battle::Outcome::Won => 1,
                        crate::battle::Outcome::Lost => 2,
                        crate::battle::Outcome::Fled => 3,
                    };
                    if let (crate::battle::Outcome::Lost, false) = (out, asks) {
                        return End::Title;
                    }
                    self.f.fade = (0xff000000, 1.0);
                    self.f.fade_to = (1.0, 1.0);
                    if op.s[0].is_empty() {
                        self.fade_in(0.3);
                    } else {
                        // The following script shows the picture again when it wants to.
                        let has = Code::load(self, &op.s[0], self.s.at.map).is_some_and(|c| c.ops.iter().any(|o| o.name == "FadeIn"));
                        if !has {
                            self.f.fade_to = (0.0, 3.0);
                        }
                        return End::Then(op.s[0].clone());
                    }
                }
                "TreasureBox" => {
                    self.mark_box();
                    let n = i[1].max(1);
                    self.s.give(i[0], n);
                    self.f.blanks.item = self.d.plain_name(i[0]);
                    self.f.blanks.num = n;
                    if i[2] == 0 {
                        self.se(909);
                        let key = self.d.found_key(i[0] == 1).to_string();
                        self.say_key(&key);
                    }
                }
                "GetItem" => {
                    self.mark_box();
                    // FFVI's magicite goes with the espers, not the bag.
                    if let crate::data::Kind::Esper(n) = self.d.kind(i[0]) {
                        self.s.espers.insert(n);
                    } else {
                        self.s.give(i[0], i[1].max(1));
                    }
                    self.f.blanks.item = self.d.plain_name(i[0]);
                }
                "UseItem" => {
                    self.s.take(i[0], i[1].max(1));
                }
                "SetGilTag" => self.f.blanks.gil = self.d.gil_group(i[0]),
                "RemoveGil" => {
                    let cost = self.d.gil_group(i[0]);
                    let ok = self.s.gil >= cost;
                    if ok {
                        self.s.gil -= cost;
                        self.se(7);
                    }
                    self.f.vars[0] = i32::from(ok);
                }
                // Amount (0: all), with the fallen, with the petrified, (MP)
                // points instead of charges, who: `External.Misc`.
                "RecoveryHP" | "RecoveryMP" => {
                    let hp = op.name == "RecoveryHP";
                    let charges = matches!(self.d.game, 1 | 3);
                    for c in self.s.meant(i[4]) {
                        if c.cond.contains(&KO()) && i[1] == 0 || c.cond.contains(&STONE()) && i[2] == 0 {
                            continue;
                        }
                        let more = |now: i32, most: i32| if i[0] > 0 { (now + i[0]).min(most) } else { most };
                        if hp {
                            c.cond.remove(&KO());
                            c.hp = more(c.hp, c.mhp);
                        } else if charges {
                            for l in 0..8 {
                                c.charges[l] = more(c.charges[l], c.max_charges[l]);
                            }
                        } else {
                            c.mp = more(c.mp, c.mmp);
                        }
                    }
                }
                // A condition's type (0: all of them) and who.
                "RemoveCondition" => {
                    let types = self.d.t("condition");
                    for c in self.s.meant(i[1]) {
                        c.cond.retain(|&k| i[0] != 0 && types.i(k, "condition_type") != i[0]);
                        if c.hp == 0 && !c.cond.contains(&KO()) {
                            c.hp = 1;
                        }
                    }
                }
                "AddTelepoCache" => self.s.telepo.push([i[0], i[1], i[2], i[3]]),
                "RemoveTelepoCache" => self.s.telepo.clear(),
                "CastTelepo" => {
                    let t = if i[0] != 0 { self.s.telepo.pop() } else { self.s.telepo.first().copied() };
                    let Some([m, p, ..]) = t else {
                        self.fade_in(0.3);
                        return End::Done;
                    };
                    if i[0] == 0 || self.d.is_world(m) {
                        self.s.telepo.clear();
                    }
                    if self.f.fade.1 < 1.0 {
                        self.fade_out(0xff000000, 0.3);
                    }
                    return match self.arrive(m, p) {
                        Flow::Go => End::Done,
                        Flow::Title => End::Title,
                        Flow::Reload => End::Reload,
                    };
                }
                "PlayBGM" => {
                    // A place to start from: from the top again even if it
                    // is playing (the place itself isn't sought).
                    if r[1] > 0.0 {
                        self.mixer().lock().unwrap().music_id = 0;
                    }
                    self.music_with(i[0], r[0]);
                }
                "StopBGM" => self.mixer().lock().unwrap().stop_music(r[0]),
                "PauseBGM" => {
                    let m = self.mixer();
                    if i[1] != 0 {
                        m.lock().unwrap().push();
                    } else {
                        self.unpause_music();
                    }
                }
                "ReplayBgm" => self.unpause_music(),
                // Waits until the tune has played this many seconds (FFVI's
                // opera and ending are cut to the music).  Without sound the
                // same time passes on the scene's own clock.
                "WaitBgmTiming" => {
                    let mx = self.mixer();
                    let played = move || {
                        let m = mx.lock().unwrap();
                        m.played as f32 / m.rate.max(1) as f32
                    };
                    let p0 = played();
                    let mut t = 0.0;
                    loop {
                        // The sound card's count when it plays, else the
                        // time since the tune began.
                        let p = played();
                        let heard = if p > p0 || t < 0.25 && p > 0.0 { p } else { self.time - self.music_began };
                        if heard >= r[0] || t > r[0] || self.probe.contains_key("tunes") {
                            break;
                        }
                        self.field_frame();
                        self.end_frame();
                        t += self.dt;
                    }
                }
                // Music and sounds are read when played; nothing to make ready.
                "ReadyBGM" | "LoadSE" => {}
                // i1 1 holds the place's sound, 0 lets it go on.
                "PauseEnvSe" => self.mixer().lock().unwrap().hold = (i[1] == 1).then_some(ENV_SE),
                // The colour round the map, red, green, blue.
                "BackdropColor" => {
                    if let Some(m) = &self.f.map {
                        m.backdrop.store(0xff000000 | (i[0].clamp(0, 255) as u32) << 16 | (i[1].clamp(0, 255) as u32) << 8 | i[2].clamp(0, 255) as u32, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                "SyncBGM" => {
                    let mut t = 0.0;
                    while !self.mixer().lock().unwrap().music_done() && t < 9.0 {
                        self.field_frame();
                        self.end_frame();
                        t += self.dt;
                    }
                }
                // Scenes seen from the air start on their music alone: the
                // shared field set's engine drone (the propeller) is not heard
                // over the Red Wings in the original's opening.  Their own
                // sounds, like FFI's thunder, still play.
                "PlaySE" if self.f.bird && self.d.s("se_asset", i[0], "se_name") == "ff0_field" => {}
                "PlaySE" => self.se_tag(i[0], i[2], false),
                "StopSE" => self.mixer().lock().unwrap().stop_se(i[0], r[0]),
                // The place's own sound (FFVI's wind on the cliff), round and
                // round at the sound's own volume until StopEnvSe.
                "PlayEnvSe" => {
                    self.mixer().lock().unwrap().stop_se(ENV_SE, 0.02);
                    self.se_tag(i[0], ENV_SE, true);
                }
                "StopEnvSe" => self.mixer().lock().unwrap().stop_se(ENV_SE, r[0].max(0.3)),
                // FFV: the tune at a speed [speed, seconds] (1.4 as the
                // Ronka ruins fall; 1 again); the place's sound at a pitch
                // (0.5).
                "PitchBGM" => self.mixer().lock().unwrap().music_pitch = if r[0] > 0.0 { r[0] } else { 1.0 },
                "PitchEnvSe" => self.mixer().lock().unwrap().pitch_se(ENV_SE, if r[0] > 0.0 { r[0] } else { 1.0 }),
                // FFV: [kind, x, y]: the floor there hurts now; whoever
                // stands on it takes the damage floor's harm (`tile_damage`
                // row 1, 50 HP; estimated reading of the pyramid's traps).
                "ExecDamageFloor" => {
                    if (self.s.at.x, self.s.at.y) == (i[1], i[2]) {
                        let n = self.d.i("tile_damage", 1, "damage_value").max(1);
                        for c in self.s.party.iter_mut().filter(|c| c.alive()) {
                            c.hp = (c.hp - n).max(1);
                        }
                        self.f.flash = (0xffff0000, 0.3);
                    }
                }
                "SyncSE" => {
                    let mut t = 0.0;
                    while self.mixer().lock().unwrap().se_busy(0) && t < 5.0 {
                        self.field_frame();
                        self.end_frame();
                        t += self.dt;
                    }
                }
                "AutoSave" => {
                    self.sync_place();
                    self.autosave();
                }
                "OpenSaveWindow" => {
                    self.sync_place();
                    self.save_screen(false);
                }
                "GoToTitle" => {
                    if let Some(s) = self.loading.take() {
                        self.s = *s;
                        return End::Reload;
                    }
                    return End::Title;
                }
                // A vehicle put on the world map: transportation id, map,
                // x, y. Only FFV's chocobo is followed so far (type 11).
                // Type 11 is FFV's Boko, 9 the other games' chocobos (FFV's
                // black one, which flies, apart).
                "SetVehicle" if matches!((self.d.i("transportation", op.i[0], "type_id"), self.d.game), (11, _) | (9, 1..=4 | 6)) => {
                    self.s.mount = op.i[0];
                    self.s.chocobo = Some((op.i[2], op.i[3]));
                    self.s.chocobo_map = op.i[1];
                    self.load_vehicles();
                }
                // FFVI's airships (type 8): where one is parked on a world map.
                "SetVehicle" if self.d.game == 6 && matches!(op.i[0], 4 | 5) => {
                    self.s.set_vehicle = op.i[0];
                    self.s.airship_kind = op.i[0];
                    self.s.airship = Some((op.i[2], op.i[3]));
                    self.s.airship_map = op.i[1];
                    self.load_vehicles();
                }
                "SetVehicle" => self.s.set_vehicle = op.i[0],
                // FFVI: the airship the party is aboard (4 Blackjack, 5 Falcon).
                "OnTheVehicle" if self.d.game == 6 => {
                    self.s.airship_kind = op.i[0];
                    self.load_vehicles();
                }
                "SwitchVehicleActive" => self.s.airship_hidden = op.i[0] == 0,
                "ChangeGpsData" => self.s.gps = op.i[0],
                // Whether the leader's touch scripts run (0 off, 1 on) while
                // the airship scenes play; ours run the scenes' own scripts
                // regardless, so this changes nothing here.
                "ChangeScriptAtOnTrigger" => {}
                // The chocobo's rider-only poses (FFVI): ours draws the rider
                // and the bird as one.
                "SetAnimOnlyJockey" | "ResetAnimOnlyJockey" => {}
                // The chocobo is left behind for good ("Boko, wait here").
                "LoseVehicle" if op.i[0] == self.s.mount && self.s.mount > 0 => {
                    self.s.mount = 0;
                    self.s.chocobo = None;
                    if self.s.ride == 5 {
                        self.s.ride = 1;
                    }
                }
                // FFVI: the airship is gone until a scene sets it out again
                // (Gau's joining only borrows it for a look at the land).
                "LoseVehicle" if self.d.game == 6 && matches!(op.i[0], 4 | 5) => {
                    self.s.airship = None;
                    self.s.airship_hidden = false;
                }
                // The machine the party walks in is given up (FFVI's opening
                // gives it up and takes it again at Narshe's gate).
                "LoseVehicle" => {
                    if op.i[0] == self.s.armor {
                        self.s.armor = 0;
                    }
                }
                // Party members climb into the same machine (FFVI: Biggs
                // and Wedge in their Magitek armor beside Terra).
                "RideVehicleNPC" => {
                    let kind = self.d.i("transportation", op.i[0], "type_id");
                    // FFVI's chocobos seat people and the party on any map.
                    let bird = kind == 9 && self.d.game == 6;
                    let armor = kind == 12;
                    if bird {
                        self.load_ride(op.i[0]);
                    }
                    if op.i[1] < -1000 && bird {
                        (self.s.mount, self.s.ride) = (op.i[0], 5);
                    } else if op.i[1] < -1000 && armor {
                        self.s.armor = op.i[0];
                        // Seated only: Biggs and Wedge show once a SetPos
                        // places them (the original never shows them at
                        // their resting spot on the cliff).
                        self.load_vehicles();
                    } else if op.i[1] < -1000 && op.i[0] == 1 {
                        // Transportation 1 is on foot: out of the machine.
                        self.s.armor = 0;
                    } else if op.i[1] != 0 {
                        // People of the map climb in too: Biggs and Wedge
                        // beside Terra at Narshe's gate ("The esper's gotta be
                        // here"), drawn in their machines like the party.
                        if armor {
                            let asset = self.d.i("transportation", op.i[0], "asset_id");
                            let name = self.d.s("field_character_asset", asset, "asset_name").to_string();
                            self.sheets.get(&name);
                        }
                        let id = op.i[1];
                        // Story actors (-N: character asset N) are made here
                        // if no scene has used them yet; they stay unseen.
                        if (-99..=-1).contains(&id) && self.f.ent(id).is_none() {
                            self.spawn_actor(id);
                        }
                        if let Some(e) = self.f.ent(id) {
                            e.ride = if armor || bird { op.i[0] } else { 0 };
                        }
                    }
                }
                // The last fight's end, into the script's variable 0.
                // Who leads the party just spoken to, by character number.
                "SysCall" if op.s[0] == "RTS：他パーティと会話" => local[0] = self.party_ahead(),
                "SysCall" if op.s[0] == "獣ヶ原にいる" => local[0] = self.on_veldt() as i32,
                "SysCall" if op.s[0] == "戦闘結果取得" => local[0] = self.battle_result,
                "SysCall" if op.s[0] == "光の道判定" => {
                    local[0] = self.light_caught() as i32;
                    if std::env::var_os("FF1_TRACE").is_some() {
                        let m = &self.f.men[0];
                        println!("[{}]     light {:?}, party {},{} facing {}: {}", self.frame, self.f.ents.iter().find(|e| e.id == 16).map(|e| (e.x, e.y)), m.x, m.y, m.dir, local[0]);
                    }
                }
                "SysCall" if op.s[0].starts_with("光の道ポリライン") => self.f.lines_held = op.s[0].ends_with("停止"),
                "SysCall" => {
                    if let Some(e) = self.sys_call(&op.s[0]) {
                        return e;
                    }
                }
                other => {
                    if std::env::var_os("FF1_TRACE").is_some() {
                        eprintln!("not handled: {other}");
                    }
                }
            }
        }
    }
    fn unpause_music(&mut self) {
        let back = self.mixer().lock().unwrap().pop();
        if !back {
            self.mixer().lock().unwrap().stop_music(0.0);
            self.music(self.field_music());
        }
    }
    fn mark_box(&mut self) {
        if self.f.pending_box > 0 {
            self.s.flags.insert((5, self.f.pending_box - 1));
        }
    }
    /// Takes the leader's present spot as the party's place.
    fn sync_place(&mut self) {
        let e = self.man();
        let (x, y, layer, dir) = (e.tx(), e.ty(), e.layer, e.dir);
        if x >= 0 && y >= 0 {
            (self.s.at.x, self.s.at.y, self.s.at.layer, self.s.at.dir) = (x, y, layer, dir);
        }
    }
    /// Leaves a skipped scene: everything of it stops, and the scene its
    /// script named goes on from its map and entrance.
    fn skip_scene(&mut self) -> End {
        self.skipping = false;
        let Some((map, at, script)) = self.skip_to.take() else { return End::Done };
        self.f.jobs.clear();
        self.f.open_msg = None;
        self.f.staff = None;
        self.mixer().lock().unwrap().stop_se(ENV_SE, 0.3);
        if self.f.fade.1 < 1.0 {
            self.fade_out(0xff000000, 0.3);
        }
        self.s.ride = 1;
        self.enter_map(map, at);
        self.f.title = None;
        End::Then(script)
    }
}

enum End {
    Done,
    Then(String),
    Title,
    Reload,
}
