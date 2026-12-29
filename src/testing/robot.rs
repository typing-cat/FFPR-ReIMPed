//! Plays the story by itself: `FFPR_STORY=<frames>` starts a new game and walks
//! about by the game's own rules, preferring what it hasn't tried since the
//! story last moved on. It says each flag, map and scene as it comes, so a
//! place where the story can't go on shows as one where nothing new happens.
use crate::base::switches;
use crate::device::platform as pad;
use crate::game::{Driver, Game};
use crate::testing::selftest::Test;
use crate::world::map::{DX, DY};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

pub(super) type Spot = (i32, i32, u8);
/// What there is to do: step on an event, go through an exit, act on someone.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Aim {
    Event(i32),
    Exit(i32, i32),
    Act(i32),
    /// Into the airship standing there; the next party's turn (FFVI).
    Board,
    Swap,
    /// Out on the Veldt, for Gau (FFVI).
    Veldt,
    /// In the air: go inside the ship (FFVI), fly to an entrance or event.
    Inside,
    Fly(i32, i32),
}
pub(super) const MEAT: i32 = 24;
/// The airship's deck and rooms.
const ABOARD: std::ops::RangeInclusive<i32> = 119..=124;
/// By script: moves the story on, leads away, forms the party. By map: how much nearer.
type Promises = (HashMap<Aim, (bool, bool, bool)>, HashMap<i32, i32>);
/// What it could go for: how far, the steps there, and which way to look then.
pub(super) type Way = (Aim, i32, VecDeque<usize>, Option<usize>);
pub(super) struct Goal {
    map: i32,
    aim: Aim,
    path: VecDeque<usize>,
    /// Which way to look, for someone to act on.
    look: Option<usize>,
}
pub struct Robot {
    pub(super) left: u64,
    pub(super) rng: crate::base::rng::Rng,
    pub(super) flags: BTreeSet<(u8, i32)>,
    /// The states of the story's flags so far.
    pub(super) states: HashSet<u64>,
    /// How often each thing was tried: ever, and since the story moved on.
    pub(super) ever: HashMap<(i32, Aim), i32>,
    pub(super) lately: HashMap<(i32, Aim), i32>,
    pub(super) seen: HashMap<i32, i32>,
    /// The entrances used since the story moved on, and the map before this.
    pub(super) taken: HashMap<(i32, i32), i32>,
    /// Where it stood on coming in.
    pub(super) came: (i32, i32),
    /// Frames spent waiting for a door to come free.
    pub(super) queued: i32,
    pub(super) from: i32,
    /// How often it acted on each thing looking each way.
    pub(super) sides: HashMap<(i32, Aim, usize), i32>,
    pub(super) goal: Option<Goal>,
    /// Frames without a finished step, and on the same order of a scene.
    pub(super) still: u32,
    pub(super) at: (i32, i32, i32),
    pub(super) waiting: (u64, String),
    /// How often each question was answered, and the answer in mind.
    pub(super) asked: HashMap<String, usize>,
    pub(super) reply: Option<(String, usize)>,
    /// What it did last: whoever asks is asked again until every answer is given.
    pub(super) last: Option<(i32, Aim)>,
    pub(super) dull: u32,
    pub(super) patience: u32,
    pub(super) map: i32,
    pub(super) script: String,
    pub(super) acted: u32,
    /// How many goals this party has had since it took over.
    pub(super) turn: u32,
    /// A tour's `via`: the goals to take, in order, and nothing else.
    pub via: Option<VecDeque<String>>,
    pub(super) stuck: u32,
    /// When it last asked for the next party: that takes a moment.
    pub(super) swapped: u64,
    /// How often someone had walked on before they were spoken to.
    pub(super) missed: HashMap<(i32, Aim), u32>,
    /// The doors it has seen on each map.
    pub(super) doors: HashMap<i32, HashSet<(i32, i32)>>,
    pub(super) first: bool,
    pub(super) caught: bool,
    /// Frames to let a landing or take-off finish.
    pub(super) rest: u32,
    /// How often it stood on a piece of firm ground among moving floors.
    pub(super) stood: HashMap<(i32, (i32, i32)), i32>,
    pub(super) compass: Option<crate::testing::compass::Compass>,
}
/// A thing's id; many of a map's ladders and signs share the id 0, so those
/// go by where the map has them.
pub(super) fn tag(e: &crate::field::Ent) -> i32 {
    if e.id != 0 {
        return e.id;
    }
    -(1_000_000 + e.y.round() as i32 * 1000 + e.x.round() as i32)
}

/// How a tile was reached: from where, which way, how many steps.
type From = ((i32, i32), usize, i32);

impl Robot {
    pub fn new(frames: u64) -> Robot {
        let patience = switches::get().patience.unwrap_or(400);
        let seed = switches::get().seed.unwrap_or(1);
        Robot {
            left: frames,
            rng: crate::base::rng::Rng::new(seed * 2),
            flags: BTreeSet::new(),
            states: HashSet::new(),
            ever: HashMap::new(),
            lately: HashMap::new(),
            seen: HashMap::new(),
            taken: HashMap::new(),
            came: (-1, -1),
            queued: 0,
            from: -1,
            sides: HashMap::new(),
            goal: None,
            still: 0,
            at: (0, 0, 0),
            waiting: (0, String::new()),
            asked: HashMap::new(),
            reply: None,
            last: None,
            dull: 0,
            patience,
            map: -1,
            script: String::new(),
            acted: 0,
            turn: 0,
            via: None,
            stuck: 0,
            swapped: 0,
            missed: HashMap::new(),
            doors: HashMap::new(),
            first: true,
            caught: true,
            rest: 0,
            stood: HashMap::new(),
            compass: None,
        }
    }
    /// A floor that comes and goes (the Cave to the Sealed Gate): each time it
    /// has changed, on to the firm ground nearest the way out that can be
    /// reached before it changes again.
    fn hop(&mut self, g: &mut Game) {
        let left = g.f.gimmicks.iter().map(|k| k.1).fold(9.0, f32::min);
        if !(2.6..=2.95).contains(&left) {
            return;
        }
        let home = (g.s.at.x, g.s.at.y);
        let map = g.s.at.map;
        // Where the floor may go: every tile one falls from.
        let falls: HashSet<(i32, i32)> =
            g.f.ents
                .iter()
                .filter(|e| e.obj.kind() == 2 && g.d.s("script", e.obj.i("script_id"), "script_name") == "sc_e_0445")
                .map(|e| (e.x.round() as i32, e.y.round() as i32))
                .collect();
        let outs: Vec<(i32, i32, i32)> =
            g.f.ents.iter().filter(|e| e.obj.kind() == 3).map(|e| (e.obj.i("map_id"), e.x.round() as i32, e.y.round() as i32)).collect();
        let Some(out) = outs.iter().copied().max_by_key(|o| (self.closer(g, o.0), -self.seen.get(&o.0).copied().unwrap_or(0))) else { return };
        let spread = |g: &mut Game, start: (i32, i32)| {
            let mut from: HashMap<(i32, i32), From> = HashMap::from([(start, (start, 0, 0))]);
            let mut line = VecDeque::from([start]);
            while let Some(s) = line.pop_front() {
                (g.s.at.x, g.s.at.y) = s;
                for dir in 0..4 {
                    let to = match g.up_stairs(dir) {
                        Some((a, b)) => (s.0 + DX[a], s.1 + DY[b]),
                        None if matches!(g.can_step(dir), crate::field::Step::Go) => (s.0 + DX[dir], s.1 + DY[dir]),
                        None => continue,
                    };
                    let n = from[&s].2 + 1;
                    if let std::collections::hash_map::Entry::Vacant(e) = from.entry(to) {
                        e.insert((s, dir, n));
                        line.push_back(to);
                    }
                }
            }
            (g.s.at.x, g.s.at.y) = home;
            from
        };
        let now = spread(g, home);
        // The way out over the whole floor, as if none of it were missing
        // (but 18 and 19 are two neighbours that never lie there together).
        let gaps: Vec<usize> = (0..g.f.ents.len())
            .filter(|&i| g.f.ents[i].obj.kind() == 5 && g.f.ents[i].solid && g.f.ents[i].sheet.is_none() && !matches!(tag(&g.f.ents[i]), 18 | 19))
            .collect();
        gaps.iter().for_each(|&i| g.f.ents[i].solid = false);
        let far = spread(g, (out.1, out.2));
        gaps.iter().for_each(|&i| g.f.ents[i].solid = true);
        self.dull += 20;
        *self.stood.entry((map, home)).or_insert(0) += 1;
        let cost = |p: &(i32, i32)| far.get(p).map_or(999, |w| w.2) + 3 * self.stood.get(&(map, *p)).copied().unwrap_or(0);
        let Some(to) = now.iter().filter(|(p, w)| !falls.contains(p) && (w.2 as f32) * 0.28 < left - 0.2).map(|(p, w)| (cost(p), w.2, *p)).min().map(|b| b.2)
        else {
            return;
        };
        let mut path = VecDeque::new();
        let mut p = to;
        while p != home {
            path.push_front(now[&p].1);
            p = now[&p].0;
        }
        println!("[{}]     over the floor from {home:?} to {to:?}, {} steps", g.frame, path.len());
        (self.at, self.still) = ((map, home.0, home.1), 0);
        self.goal = (!path.is_empty()).then_some(Goal { map, aim: Aim::Event(-1), path, look: None });
    }
    fn news(&mut self, g: &Game) {
        if g.s.at.map != self.map {
            // (a door counts once it has been gone through, not when a fight
            // on the way to it turned the robot elsewhere)
            if let Some((_, Aim::Exit(m, p))) = self.last.filter(|l| l.0 == self.map) {
                *self.taken.entry((m, p)).or_insert(0) += 1;
            }
            self.from = self.map;
            self.came = (g.s.at.x, g.s.at.y);
            self.map = g.s.at.map;
            *self.seen.entry(self.map).or_insert(0) += 1;
            println!("[{}] map {} ({}) at {},{}", g.frame, self.map, g.d.s("map", self.map, "map_name"), g.s.at.x, g.s.at.y);
        }
        if g.trace_script != self.script {
            self.script = g.trace_script.clone();
            println!("[{}]   scene {}", g.frame, self.script);
        }
        if g.s.flags != self.flags {
            let new: Vec<String> =
                g.s.flags
                    .difference(&self.flags)
                    .map(|f| format!("+{}:{}", f.0, f.1))
                    .chain(self.flags.difference(&g.s.flags).map(|f| format!("-{}:{}", f.0, f.1)))
                    .collect();
            // Chests (5 and up) don't move the story on, nor does a flag that
            // goes on and off: only a state never seen before.
            let state = g.s.flags.iter().filter(|f| f.0 < 5).fold(0u64, |a, f| {
                a ^ (((f.0 as u64) << 32) | (f.1 as u64 + 1)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29).wrapping_mul(0xbf58_476d_1ce4_e5b9)
            });
            let story = self.states.insert(state);
            println!("[{}]   flags {}", g.frame, new.join(" "));
            self.flags = g.s.flags.clone();
            if story {
                self.lately.clear();
                self.seen.clear();
                self.taken.clear();
                self.dull = 0;
            }
        }
    }
    /// What a scene leads to: (the story goes on, another map, a new party).
    fn promise(&mut self, g: &Game, script: i32) -> (bool, bool, bool) {
        let name = g.d.s("script", script, "script_name").to_string();
        let c = self.compass.get_or_insert_with(|| crate::testing::compass::Compass::new(&g.d));
        let story = c.sets(g.s.at.map, &name).any(|n| !g.s.flag(1 + (n / 256) as u8, n % 256));
        let (mut away, mut forms) = (false, false);
        let mut names = vec![name];
        let mut k = 0;
        while k < names.len().min(6) {
            if let Some(c) = crate::script::Code::load(g, &names[k], g.s.at.map) {
                for o in &c.ops {
                    away |= o.name == "ChangeMap";
                    forms |= o.s.iter().any(|s| s.starts_with("パーティ編成"));
                    for s in o.s.iter().filter(|s| s.starts_with("sc_e_")) {
                        if !names.contains(s) {
                            names.push(s.clone());
                        }
                    }
                }
            }
            k += 1;
        }
        (story, away, forms)
    }
    /// What each script promises, and how much nearer each door leads.
    fn promises(&mut self, g: &Game, aims: &[Way]) -> Promises {
        let leads: HashMap<Aim, (bool, bool, bool)> = aims
            .iter()
            .filter_map(|(aim, ..)| {
                let script = match *aim {
                    Aim::Event(s) => s,
                    Aim::Act(n) => g.f.ents.iter().find(|e| tag(e) == n)?.obj.i("script_id"),
                    _ => return None,
                };
                Some((*aim, self.promise(g, script)))
            })
            .collect();
        let ways: HashMap<i32, i32> = aims
            .iter()
            .filter_map(|a| if let Aim::Exit(m, _) = a.0 { Some(m) } else { None })
            .collect::<HashSet<_>>()
            .into_iter()
            .map(|m| (m, self.closer(g, m)))
            .collect();
        (leads, ways)
    }
    fn choose(&mut self, g: &mut Game) -> bool {
        if self.swapped > 0 && g.frame < self.swapped + 40 {
            return true;
        }
        let map = g.s.at.map;
        let mut aims = Self::look_round(g, &self.lately);
        if self.via.is_some() {
            return self.next_of_list(g, aims);
        }
        // (not out of the Phoenix Cave or Kefka's Tower, back to the airship)
        let out = |n: i32| {
            g.f.ents
                .iter()
                .find(|e| tag(e) == n)
                .is_some_and(|e| matches!(g.d.s("script", e.obj.i("script_id"), "script_name"), "sc_e_0793" | "sc_e_1098" | "sc_e_1099" | "sc_e_1100"))
        };
        let asks = |n: i32| g.d.game == 6 && g.d.s("script", n, "script_name") == "sc_e_0831";
        aims.retain(|a| !matches!(a.0, Aim::Act(n) if out(n)) && !matches!(a.0, Aim::Event(n) if asks(n)));
        self.doors.entry(map).or_default().extend(aims.iter().filter_map(|a| if let Aim::Exit(m, p) = a.0 { Some((m, p)) } else { None }));
        let (leads, ways) = self.promises(g, &aims);
        let count = aims.len();
        let here: Vec<i32> = g.f.ents.iter().filter(|e| e.obj.kind() == 2 && e.covers(g.s.at.x, g.s.at.y)).map(|e| e.obj.i("script_id")).collect();
        // (now and then it gives a switch up, should the way on need all)
        // (Kefka's Tower: the weights go onto the first two before the next three)
        self.turn += 1;
        let served = g.d.game == 6 && (map == 549 && g.s.flag(2, 227) || map == 565 && (g.s.flag(2, 235) || !g.s.flag(2, 230) || !g.s.flag(2, 231)));
        let long = if self.dull > 1500 { 12 } else { 80 };
        let hold = g.switch_here().is_some() && !served && self.rng.range(0, long) != 0;
        if !hold && self.turn < 30 && aims.len() > 1 {
            aims.retain(|a| a.0 != Aim::Swap);
        }
        // The door it was making for is shut off, by people passing (the
        // thieves on Zozo's stairs): it gives them a while.
        if let Some((_, door @ Aim::Exit(m, p))) = self.last.filter(|l| l.0 == map) {
            if self.queued < 400 && !self.taken.contains_key(&(m, p)) && !aims.iter().any(|a| a.0 == door) {
                self.queued += 1;
                return true;
            }
        }
        self.queued = 0;
        let lacks = Self::lacks_someone(g);
        let best = aims.into_iter().min_by_key(|(aim, d, _, look)| {
            let mut late = self.lately.get(&(map, *aim)).copied().unwrap_or(0);
            if matches!(aim, Aim::Exit(m, p) if !self.taken.contains_key(&(*m, *p))) {
                late = (late - 3).max(0);
            }
            let ever = self.ever.get(&(map, *aim)).copied().unwrap_or(0);
            let base = match *aim {
                // One it stands on mostly leads back where it came from; one
                // that played before may only lead out of town again.
                // (one that sets a floor moving is stepped on every time)
                Aim::Event(e) if matches!(g.d.s("script", e, "script_name"), "sc_e_0443" | "sc_e_0444") => return d - 200,
                Aim::Event(e) => 60 * ever.min(4) + if here.contains(&e) { 300 } else { 0 },
                // The ghost train stops with its first and third lever down
                // and the second up (`sc_e_0214`): right ones stay as they are.
                Aim::Act(n @ (14 | 10 | 6))
                    if g.d.game == 6
                        && map == 371
                        && match n {
                            14 => g.s.flag(1, 120),
                            10 => !g.s.flag(1, 121),
                            _ => g.s.flag(1, 122),
                        } =>
                {
                    5000
                }
                // (Vector's soldiers send one back: better not meet them)
                Aim::Act(n) if ever > 0 && g.f.ents.iter().any(|e| tag(e) == n && e.obj.i("action_id") == 9) => 1500,
                Aim::Act(_) => 40 + 30 * ever.min(4),
                // Where it hasn't come in yet first; back where it just came
                // from last.
                Aim::Exit(m, p) if !self.taken.contains_key(&(m, p)) => {
                    60 + if m != self.from {
                        0
                    } else if *d <= 4 && (g.s.at.x - self.came.0).abs() + (g.s.at.y - self.came.1).abs() <= 3 {
                        240
                    } else {
                        40
                    }
                }
                Aim::Exit(m, p) => {
                    80 + 40 * self.taken.get(&(m, p)).copied().unwrap_or(0)
                        + 10 * self.seen.get(&m).copied().unwrap_or(0).min(6)
                        + if m == self.from { 150 } else { 0 }
                        + if *d <= 2 { 60 } else { 0 }
                }
                Aim::Board => 60,
                // Off a floor switch only as another party: this one holds it.
                Aim::Swap if hold => return -2000,
                Aim::Swap => return 100,
                // There until he is with us.
                Aim::Veldt => return *d,
                _ => 160,
            };
            // To the one who forms the party, through the ship's rooms.
            let fetch = match *aim {
                _ if !lacks || !ABOARD.contains(&map) => 0,
                Aim::Act(_) if leads.get(aim).is_some_and(|l| l.2) => -900,
                Aim::Exit(m, _) if !ABOARD.contains(&m) => 900,
                Aim::Exit(..) => -300,
                _ => 0,
            };
            // From another side than the last times.
            let side = look.map_or(0, |l| self.sides.get(&(map, *aim, l)).copied().unwrap_or(0));
            // What moves the story on first; what leads away like an exit.
            let pull = match leads.get(aim) {
                Some((true, ..)) if late == 0 && ever < 6 => -400,
                Some((false, true, _)) if matches!(aim, Aim::Act(_)) => 60,
                _ => 0,
            } - if let Aim::Exit(m, _) = aim { 100 * ways[m] } else { 0 };
            base + fetch + pull + late * 400 + side * 60 + d
        });
        let Some((aim, d, path, look)) = best else {
            // (a timer brings what comes next, as the air force's attacks)
            if g.s.timer.as_ref().is_some_and(|t| !t.1.is_empty()) {
                return true;
            }
            tell_stuck(g);
            return false;
        };
        if aim == Aim::Swap {
            self.turn = 0;
        }
        self.last = Some((map, aim));
        *self.lately.entry((map, aim)).or_insert(0) += 1;
        *self.ever.entry((map, aim)).or_insert(0) += 1;
        if let Some(l) = look {
            *self.sides.entry((map, aim, l)).or_insert(0) += 1;
        }
        self.dull += 1;
        if switches::get().trace {
            println!("[{}]     {aim:?} of {count}, {d} steps from {},{},{}", g.frame, g.s.at.x, g.s.at.y, g.f.men[0].layer);
        }
        (self.still, self.acted) = (0, 0);
        if aim == Aim::Swap {
            Test::press(g, pad::PGUP);
            self.swapped = g.frame;
            return true;
        }
        self.goal = Some(Goal { map, aim, path, look });
        true
    }
    /// A scene, a menu or a fight has the screen: reads on, answers, goes back.
    fn through_scene(&mut self, g: &mut Game) -> bool {
        // (an exit it was on its way to isn't tried yet)
        if let Some(goal) = self.goal.take().filter(|w| matches!(w.aim, Aim::Exit(..)) && g.d.game == 6 && g.s.flag(3, 47)) {
            self.lately.remove(&(goal.map, goal.aim));
        }
        // One place in a scene for three minutes of its time: it hangs.
        let now = format!("{} {} {}", g.screen, g.trace_script, g.at_op);
        if now == self.waiting.1 {
            self.waiting.0 += 1;
            // (a fight with talk in it may take longer)
            if self.waiting.0
                > if g.at_op.contains("Encount") || g.at_op.contains("コロシアム") || g.at_op.contains("スタッフロール") || g.screen == "opera" {
                    60_000
                } else {
                    10_800
                }
            {
                self.stand(g, "this scene doesn't go on");
                return false;
            }
        } else {
            self.waiting = (0, now);
        }
        if g.screen == "title" && self.left.is_multiple_of(600) {
            self.stand(g, "back at the title");
            return false;
        }
        // (while the mine's lights come up, OK would count as a try)
        let lights = g.d.game == 6 && g.s.flag(3, 47);
        if lights || Test::naming(g, g.frame) || !g.frame.is_multiple_of(6) {
            return true;
        }
        // Asked again, it gives the next answer, later on any.
        if let Some((q, n, at)) = g.question.clone() {
            let mind = match &self.reply {
                Some((k, a)) if *k == q => *a,
                _ => {
                    let times = *self.asked.entry(q.clone()).and_modify(|c| *c += 1).or_insert(0);
                    // (off the Floating Continent, back aboard: no)
                    let a = if g.d.game == 6 && q.starts_with("sc_e_0567 ") {
                        1
                    } else if g.d.game == 6 && q.starts_with("sc_e_0674 ") && !g.s.flag(2, 83) {
                        // (Figaro Castle: over to Kohlingen, and stay
                        // there until Setzer is found)
                        usize::from(q.ends_with(" 3"))
                    } else if times < n {
                        times
                    } else {
                        self.rng.range(0, n as i32 - 1) as usize
                    };
                    println!("[{}]     answers {} of {n} at {q}", g.frame, a + 1);
                    self.reply = Some((q, a));
                    if let Some(k) = self.last.filter(|_| times + 1 < n) {
                        self.lately.remove(&k);
                        self.ever.remove(&k);
                        self.sides.retain(|s, _| (s.0, s.1) != k);
                    }
                    a
                }
            };
            Test::press(g, if at == mind { pad::OK } else { pad::DOWN });
            return true;
        }
        self.reply = None;
        // A fight goes by itself; a nudge only if it seems to wait.
        if matches!(g.screen, "command" | "target" | "spells" | "items") && g.probe.contains_key("foe_hp") && !g.frame.is_multiple_of(900) {
            return true;
        }
        let k = match g.screen {
            "shop" | "menu" | "items" | "equip" | "status" | "config" | "worldmap" | "pause" | "help" | "abilities" | "spells" | "magicite" => pad::BACK,
            // Takes four, or three where the scene asks for that, then goes.
            "formation" => {
                let most = if crate::testing::compass::wants_three(&g.d, g.s.at.map, &g.trace_script) { 3 } else { 4 };
                g.probe.insert("form_most", most);
                g.probe.get("form_key").map_or(0, |&k| k as u32)
            }
            _ if self.rng.range(0, 9) == 0 => pad::DOWN,
            _ => pad::OK,
        };
        Test::press(g, k);
        true
    }
    /// The next step towards the goal, if there is one still to take.
    fn on_its_way(&mut self, g: &mut Game, at: (i32, i32, i32)) -> bool {
        if let Some(goal) = self.goal.as_mut().filter(|w| w.map == at.0) {
            if at != self.at {
                // A scene or a push moved the party: the way there is void.
                if (at.1 - self.at.1).abs() > 1 || (at.2 - self.at.2).abs() > 1 {
                    goal.path.clear();
                    goal.look = None;
                } else if self.still > 0 {
                    goal.path.pop_front();
                }
                (self.at, self.still) = (at, 0);
            }
            self.still += 1;
            match (goal.path.front(), goal.look) {
                (Some(&dir), _) if self.still < 90 => {
                    g.p.held |= [pad::UP, pad::RIGHT, pad::DOWN, pad::LEFT][dir];
                    return true;
                }
                (None, Some(dir)) if self.acted < 14 => {
                    self.acted += 1;
                    if g.f.men[0].dir as usize != dir {
                        (g.f.men[0].dir, g.s.at.dir) = (dir as u8, dir as u8);
                    } else if self.acted > 3
                        && self.still < 1200
                        && matches!(goal.aim, Aim::Act(n) if g.f.routes.iter().any(|r| r.0.stops().any(|s| s.0 == n)) && g.ahead().is_none_or(|i| tag(&g.f.ents[i]) != n))
                    {
                        self.acted = 4;
                    } else if self.acted > 3 {
                        // Someone who walks about has gone on: after them, a few
                        // times, without counting it as tried (Jidoor's Impresario).
                        if let Aim::Act(n) = goal.aim {
                            let key = (goal.map, goal.aim);
                            let missed = self.missed.entry(key).or_insert(0);
                            if *missed < 8 && g.ahead().is_none_or(|i| tag(&g.f.ents[i]) != n) {
                                *missed += 1;
                                if let Some(k) = self.lately.get_mut(&key) {
                                    *k -= 1;
                                }
                                self.goal = None;
                                return false;
                            }
                            *missed = 0;
                        }
                        self.acted = 14;
                        Test::press(g, pad::OK);
                    }
                    return true;
                }
                // There: the exit or event takes a moment to act.
                (None, None) if self.still < 60 => return true,
                _ => {}
            }
        }
        false
    }
    /// The next of the goals it was given (`via`).
    fn next_of_list(&mut self, g: &mut Game, aims: Vec<Way>) -> bool {
        let map = g.s.at.map;
        let Some(list) = &mut self.via else { return false };
        let Some(want) = list.pop_front() else {
            let near = Self::reach(g);
            println!("[{}] all done on map {map} at {},{}; in reach:{near}", g.frame, g.s.at.x, g.s.at.y);
            self.left = 1;
            return true;
        };
        let found = aims.into_iter().filter(|a| format!("{:?}", a.0) == want).min_by_key(|a| a.1);
        let Some((aim, _, path, look)) = found else {
            // (a scene may be about to open the way, or to form the parties)
            self.stuck += 1;
            if self.stuck < 900 {
                list.push_front(want);
                return true;
            }
            let near = Self::reach(g);
            println!("[{}] no way to {want}; in reach:{near}", g.frame);
            self.left = 1;
            return true;
        };
        self.stuck = 0;
        println!("[{}]     via {want} from {},{} on map {map}", g.frame, g.s.at.x, g.s.at.y);
        if aim == Aim::Swap {
            self.swapped = g.frame;
            Test::press(g, pad::PGUP);
        } else {
            (self.acted, self.still) = (0, 0);
            self.goal = Some(Goal { map, aim, path, look });
        }
        true
    }
    fn stand(&self, g: &Game, why: &str) {
        println!(
            "[{}] STOPPED: {why}; map {} at {},{} layer {}, screen {}, scene {} {}; party {:?}; {} flags",
            g.frame,
            g.s.at.map,
            g.s.at.x,
            g.s.at.y,
            g.f.men.first().map_or(0, |m| m.layer),
            g.screen,
            g.trace_script,
            g.at_op,
            g.s.party.iter().map(|c| c.cid).collect::<Vec<_>>(),
            self.flags.len()
        );
    }
}
impl Driver for Robot {
    fn no_saves(&self) -> bool {
        true
    }
    fn frame(&mut self, g: &mut Game) -> bool {
        (g.p.hit, g.p.held) = (0, 0);
        if self.first {
            self.first = false;
            for (k, v) in [("undying", 1), ("frail", 1), ("tunes", 0), ("feed", 1)] {
                g.probe.insert(k, v);
            }
        }
        // A picture of every STOP helps; the frames before it aren't needed.
        g.blind = self.left > 2 && !(crate::base::watch::on() && g.frame.is_multiple_of(4));
        g.settings.encounters = Self::wants_gau(g) && g.screen == "walk" && g.on_veldt();
        // Dried meat, as if bought where it is sold (Mobliz).
        if Self::wants_gau(g) && g.s.flag(4, 141) && !g.s.items.iter().any(|i| i.0 == MEAT) {
            println!("[{}]     buys dried meat", g.frame);
            g.s.give(&g.d, MEAT, 1);
        }
        g.auto_battle = true; // each fight's end turns it off
        let had = self.flags.len();
        self.news(g);
        self.left -= 1;
        if had > 200 && self.flags.is_empty() {
            self.stand(g, "THE END, and a new game begins");
            return false;
        }
        if g.frame.is_multiple_of(3000) && switches::get().trace {
            println!(
                "[{}]     . {} event {} at {},{} still {} {} {} foes {:?}",
                g.frame,
                g.screen,
                g.f.event,
                g.s.at.x,
                g.s.at.y,
                self.still,
                g.trace_script,
                g.at_op,
                g.probe.get("foe_hp")
            );
        }
        if self.left == 0 {
            self.stand(g, "out of time");
            return false;
        }
        // A chest's message opens on the walking screen itself.
        // (but one can lose in the Coliseum: some there can't be hit)
        if g.at_op.contains("コロシアム") {
            g.probe.remove("undying");
        } else {
            g.probe.insert("undying", 1);
        }
        if g.screen != "walk" || g.f.event {
            return self.through_scene(g);
        }
        self.waiting = (0, String::new());
        if !g.s.flag(3, 47) {
            self.caught = true;
        }
        // The lights of Narshe's mine: OK as the red one comes to the front.
        if g.d.game == 6 && g.s.flag(3, 47) {
            self.goal = None;
            // As it arrives, not as it leaves.
            let caught = g.light_caught();
            if caught && !self.caught {
                Test::press(g, pad::OK);
            }
            self.caught = caught;
            return true;
        }
        if g.f.men[0].mv.is_some() || g.jump.is_some() {
            return true;
        }
        let at = (g.s.at.map, g.s.at.x, g.s.at.y);
        if self.on_its_way(g, at) {
            return true;
        }
        // Someone stood in the way (the thieves on Zozo's stairs): it hasn't
        // been tried yet, and while they stand there another way is chosen.
        if let Some(goal) = self.goal.take().filter(|w| w.map == at.0 && !w.path.is_empty()) {
            if let Some(n) = self.lately.get_mut(&(goal.map, goal.aim)) {
                *n -= 1;
            }
        }
        self.at = at;
        if self.dull > self.patience {
            self.stand(g, "nothing new happens");
            return false;
        }
        if g.s.ride == 3 && g.d.is_world(at.0) {
            if self.rest > 0 {
                self.rest -= 1;
            } else {
                self.rest = 400;
                self.fly(g);
            }
            return true;
        }
        // A chocobo leads nowhere the feet don't.
        if g.s.ride == 5 && g.d.is_world(at.0) {
            self.dull += 1;
            if !g.d.ways.birds_seat {
                Test::press(g, pad::OK);
            } else if g.can_dismount() {
                Test::press(g, pad::BACK);
            } else {
                g.p.held |= if self.dull % 60 < 15 { pad::OK | pad::LEFT } else { pad::OK };
            }
            return true;
        }
        if g.f.gimmicks.iter().any(|k| k.2 >= 3.0) {
            self.hop(g);
            return true;
        }
        // Something will happen if one only stays (the esper on Narshe's cliff).
        if g.s.timer.as_ref().is_some_and(|t| t.0 <= 6.0) {
            return true;
        }
        if !self.choose(g) {
            self.dull += 20;
            if self.dull > self.patience {
                self.stand(g, "no way on");
                return false;
            }
        }
        true
    }
}
/// Nowhere to go: what is around.
fn tell_stuck(g: &Game) {
    let map = g.s.at.map;
    let near: Vec<String> =
        g.f.ents
            .iter()
            .filter(|e| e.id > -1000 && e.alpha_to > 0.0 && (e.x - g.s.at.x as f32).abs() + (e.y - g.s.at.y as f32).abs() <= 1.5)
            .map(|e| format!("{} kind {} layer {} solid {}", e.id, e.obj.kind(), e.layer, e.solid))
            .collect();
    println!(
        "[{}] nowhere to go on map {map} from {},{} layer {} ride {}; near: {near:?}; ways {:?}; {} things",
        g.frame,
        g.s.at.x,
        g.s.at.y,
        g.f.men[0].layer,
        g.s.ride,
        (0..4).map(|d| (matches!(g.can_step(d), crate::field::Step::Go), g.up_stairs(d))).collect::<Vec<_>>(),
        g.f.ents.iter().filter(|e| e.id > -1000).count()
    );
}
