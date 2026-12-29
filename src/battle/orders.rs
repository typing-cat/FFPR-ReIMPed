//! The player's orders: commands, spells, things and targets.
use super::*;

/// The lists "Cursor Memory" keeps a place in, besides the ability groups.
const COMMAND: i32 = -1;
pub(super) const THING: i32 = -2;
const SPELL: i32 = -3;
/// (less the command's number: Throw, Tools, Rage, Dance)
pub(super) const ORDER: i32 = -100;

/// The window of commands, `dx` dots from its place; a parked hand while
/// something else is being chosen.
pub(super) fn commands_window(g: &mut Game, names: &[(String, bool)], sel: usize, dx: i32, parked: bool) {
    g.hi.window(4 + dx, WIN_Y, 120, 108);
    small(|| {
        for (n, (t, ok)) in names.iter().enumerate() {
            let t = g.fit(t, 86);
            g.hi.text(
                34 + dx,
                WIN_Y + 13 + n as i32 * 22,
                &t,
                if n == sel {
                    YELLOW
                } else if *ok {
                    WHITE
                } else {
                    GREY
                },
            );
        }
        g.hand(31 + dx, WIN_Y + 13 + sel as i32 * 22, parked);
    });
}

/// What a fight's Items list offers: not what Throw and Tools are for in
/// FFVI (case `long-lists`: no scrolls).
pub(super) fn usable(d: &Data, item: i32) -> bool {
    let is = |k: &str| d.i("item", item, k);
    is("battle_function_group_id") > 0 && !(d.ways.battle == Rules::Six && (is("throw_flag") == 1 || is("machine_flag") == 1))
}

impl Battle {
    /// FFVI: what Shadow can throw (weapons and scrolls marked throwable).
    pub(super) fn throwables(&self, g: &Game) -> Vec<(i32, i32)> {
        let d = &g.d;
        g.s.items
            .iter()
            .filter(|i| match d.kind(i.0) {
                Kind::Weapon(w) => d.i("weapon", w, "throw_flag") == 1,
                Kind::Item(v) => d.i("item", v, "throw_flag") == 1,
                _ => false,
            })
            .copied()
            .collect()
    }
    /// FFVI: Edgar's machines in the bag (`item.machine_flag`).
    pub(super) fn tools(&self, g: &Game) -> Vec<(i32, i32)> {
        let d = &g.d;
        g.s.items.iter().filter(|i| matches!(d.kind(i.0), Kind::Item(v) if d.i("item", v, "machine_flag") == 1)).copied().collect()
    }
    /// A list of things from the bag (Throw, Tools); the one chosen.
    /// `who`: the hero and the command, for "Cursor Memory".
    pub(super) fn pick_from_bag(&mut self, g: &mut Game, who: (usize, i32), list: &[(i32, i32)]) -> Option<i32> {
        if list.is_empty() {
            g.no_sound();
            return None;
        }
        let kept = ORDER - who.1;
        let mut sel = Self::recalled(g, who.0, kept).and_then(|c| list.iter().position(|i| i.0 as usize == c)).unwrap_or(0);
        loop {
            self.draw(g);
            g.hi.window(20, 60, 600, 272);
            gfx::set_scale(gfx::MEDIUM);
            let top = (sel / 2).saturating_sub(7);
            for (n, it) in list.iter().enumerate().skip(top * 2).take(16) {
                let (x, y) = (70 + (n % 2) as i32 * 285, 78 + ((n / 2) - top) as i32 * 27);
                let name = g.d.name(it.0).to_string();
                g.label(x, y, &name, WHITE);
                g.hi.text_r(x + 236, y, &it.1.to_string(), WHITE);
            }
            g.finger(66 + (sel % 2) as i32 * 285, 78 + ((sel / 2) - top) as i32 * 27);
            let t = g.d.info(list[sel].0).to_string();
            about(&mut g.hi, &t);
            gfx::set_scale(2);
            g.end_frame();
            let nav = g.nav();
            let was = sel;
            if nav & pad::UP != 0 && sel >= 2 {
                sel -= 2;
            }
            if nav & pad::DOWN != 0 && sel + 2 < list.len() {
                sel += 2;
            }
            if nav & (pad::LEFT | pad::RIGHT) != 0 && (sel ^ 1) < list.len() {
                sel ^= 1;
            }
            if was != sel {
                g.move_sound();
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                return None;
            }
            if g.hit(pad::OK) {
                g.ok_sound();
                Self::recall_at(g, who.0, kept, list[sel].0 as usize);
                return Some(list[sel].0);
            }
        }
    }
    /// FFVI: the summon of the esper member `k` holds, if not yet called
    /// this fight.
    pub(super) fn summon_of(&self, g: &Game, k: usize) -> i32 {
        let c = &g.s.party[k];
        if c.esper == 0 || self.summoned.contains(&k) {
            return 0;
        }
        crate::rules::esper_summon(&g.d, c.esper)
    }
    // ---- commands -------------------------------------------------------
    pub(super) fn commands(&mut self, g: &mut Game, _no_escape: bool) -> Option<Vec<(usize, Act)>> {
        let n = g.s.party.len();
        let mut acts: Vec<Option<Act>> = vec![None; n];
        let mut k = 0usize;
        let mut back = false;
        while k < n {
            let i = self.hero_at(k);
            if !self.units[i].can_act() || self.units[i].has(CONFUSE()) {
                acts[k] = Some(if self.units[i].has(CONFUSE()) { Act::Attack(i) } else { Act::Nothing });
                if back {
                    if k == 0 {
                        back = false;
                        k += 1;
                    } else {
                        k -= 1;
                    }
                } else {
                    k += 1;
                }
                continue;
            }
            back = false;
            if g.auto_battle {
                acts[k] = Some(self.repeat(g, k));
                self.said[k] = self.word(g, acts[k].unwrap());
                k += 1;
                // A frame lets the player stop it.
                self.pause(g, 0.02);
                continue;
            }
            match self.ask(g, k, k > 0) {
                Some(a) => {
                    acts[k] = Some(a);
                    self.last[k] = a;
                    self.said[k] = self.word(g, a);
                    if a == Act::Flee {
                        // One decides for all.
                        for (j, act) in acts.iter_mut().enumerate() {
                            if j != k {
                                *act = Some(Act::Nothing);
                            }
                        }
                        break;
                    }
                    k += 1;
                }
                None if g.auto_battle => {}
                None => {
                    if k > 0 {
                        k -= 1;
                        self.said[k].clear();
                        back = true;
                    }
                }
            }
        }
        self.active = None;
        Some((0..n).map(|k| (self.hero_at(k), acts[k].unwrap_or(Act::Nothing))).collect())
    }
    /// How the party window names an order.
    pub(super) fn word(&self, g: &Game, a: Act) -> String {
        match a {
            Act::Attack(_) => g.d.sys(29).to_string(),
            Act::Defend => g.d.sys(30).to_string(),
            Act::Flee => g.d.sys(32).to_string(),
            Act::Cast { ab, .. } => g.d.plain_name(g.d.content_of_ability(ab)),
            Act::Item { content, .. } => g.d.plain_name(content),
            Act::Steal { mug, .. } => g.d.msg(if mug { "MSG_CMD_NAME_07" } else { "MSG_CMD_NAME_06" }).to_string(),
            Act::Tool { content, .. } | Act::Throw { content, .. } => g.d.plain_name(content),
            Act::Jump(_) => g.d.msg("MSG_CMD_NAME_23").to_string(),
            Act::Fall { .. } => String::new(),
            Act::Sketch(_) => g.d.msg("MSG_CMD_NAME_14").to_string(),
            Act::Catch(_) => crate::data::strip(g.d.msg(g.d.s("command", 30, "mes_id_name"))),
            Act::Release(_) => crate::data::strip(g.d.msg(g.d.s("command", 31, "mes_id_name"))),
            Act::Nothing => String::new(),
        }
    }
    /// The same order as last time, or a plain attack.
    pub(super) fn repeat(&self, g: &Game, k: usize) -> Act {
        let foes = self.foes_up();
        let first = foes.first().copied().unwrap_or(0);
        let again = |target: usize| {
            let u = &self.units[target & !ALL];
            // (all of one side: whichever of them stands, `one_side`)
            if u.hero.is_none() && !u.up() && (target & ALL == 0 || !self.parted(false)) {
                first | target & ALL
            } else {
                target
            }
        };
        match self.last[k] {
            Act::Cast { ab: six_control::CONTROL, .. } if self.six_game && self.units.iter().any(|u| u.holds.is_some()) => Act::Attack(first),
            Act::Cast { ab, target, level } if level == MP_CAST && g.s.party[k].mp >= g.s.party[k].mp_cost(&g.d, g.d.i("ability", ab, "use_value")) => {
                let target = again(target);
                Act::Cast { ab, target, level }
            }
            Act::Cast { ab, target, level } if level >= 0 && g.s.party[k].charges[level as usize] > 0 => {
                let target = again(target);
                Act::Cast { ab, target, level }
            }
            Act::Defend => Act::Defend,
            Act::Item { content, target } if g.s.count(content) > 0 => Act::Item { content, target },
            Act::Steal { target, mug } if self.units[target].up() => Act::Steal { target, mug },
            Act::Tool { content, target } if g.s.count(content) > 0 => Act::Tool { content, target: again(target) },
            Act::Throw { content, target } if g.s.count(content) > 0 => Act::Throw { content, target: again(target) },
            Act::Jump(t) | Act::Sketch(t) if !self.units[t].up() => Act::Attack(first),
            a @ (Act::Jump(_) | Act::Fall { .. } | Act::Sketch(_)) => a,
            // Trance isn't for the next turn too, nor for Gogo (estimated).
            Act::Cast { ab: 6 | 7, level: CMD_CAST, .. } if g.d.ways.battle == Rules::Six => Act::Attack(first),
            Act::Cast { ab, target, level: CMD_CAST } => {
                let target = again(target);
                Act::Cast { ab, target, level: CMD_CAST }
            }
            Act::Cast { ab, target, level: TEK_CAST } => {
                let target = again(target);
                Act::Cast { ab, target, level: TEK_CAST }
            }
            _ if self.mech.is_some() => Act::Cast { ab: TEK_ALL[0], target: first, level: TEK_CAST },
            Act::Attack(t) if self.units[t].up() && self.units[t].hero.is_none() => Act::Attack(t),
            _ => Act::Attack(first),
        }
    }
    /// A hero's orders; the screen is named "command" meanwhile (for tours).
    pub(super) fn ask(&mut self, g: &mut Game, k: usize, can_back: bool) -> Option<Act> {
        let keep = self.screen;
        self.screen = "command";
        let a = self.ask_orders(g, k, can_back);
        self.screen = keep;
        a
    }
    fn ask_orders(&mut self, g: &mut Game, k: usize, _can_back: bool) -> Option<Act> {
        let i = self.hero_at(k);
        self.active = Some(i);
        // (what was to follow an order that never came about)
        self.twin.retain(|t| t.0 != i);
        // The hero steps forward to take orders and back once given them
        // (owner, 2026-12-23), at the pace of the step before a swing.
        let resumed = self.resume.take().filter(|r| r.0 == i);
        // The command whose list was open.
        let mut deep = resumed.map_or(0, |r| r.6);
        if deep == 0 {
            self.closed();
        }
        // (FFVI's stands still: logs of tests/cases/ff6/open-side)
        if !self.six_game {
            self.slide_to(g, i, -10.0);
        }
        // The first page holds the usual orders, the second defending and flight.
        let atb = g.d.ways.gauges;
        let most = if atb { self.six_commands(g, k).len().saturating_sub(1) } else { 2 };
        let mut sel = Self::recalled(g, k, COMMAND).unwrap_or(0).min(most);
        let mut page = 0usize;
        let can_cast = g.s.party[k].spells.iter().flatten().any(|&s| s != 0);
        // The window slides in from the left, easing in and out (anim logs:
        // 53 dots of this screen in 0.26 s at every hero's turn).
        let mut slid = 0.0f32;
        let mut run_held = 0.0f32;
        // One shoulder button was pressed here (1); both, or one that was
        // down already (2: letting go does nothing).
        let mut turn = 2u8;
        if let Some(was) = resumed {
            (sel, page, run_held, slid, turn) = (was.1, was.2, was.3, was.4, was.5);
        }
        let r = loop {
            // (Control may have ended, or an imp's spells gone, meanwhile)
            if deep != 0 && self.six_game && !self.six_commands(g, k).iter().any(|c| c.0 == deep && c.2) {
                deep = 0;
                self.closed();
            }
            if deep != 0 {
                if self.six_game {
                    let names = self.six_commands(g, k).into_iter().map(|c| (c.1, c.2)).collect();
                    self.offered = (names, sel);
                }
                let a = self.under(g, k, deep);
                if self.paused {
                    self.resume = Some((i, sel, page, run_held, slid, turn, deep));
                    return None;
                }
                (deep, turn) = (0, 2);
                self.closed();
                if a.is_some() {
                    break a;
                }
            }
            self.flowing = self.six_game && self.owed <= 0.0;
            self.owed = (self.owed - g.dt).max(0.0);
            if self.flowing {
                self.listed += g.dt * six_time::gauge_pace(g);
            }
            let leaves = match self.until {
                Some(t) => self.lived >= t,
                None => self.flowing && self.six_breaks_in(&g.d),
            };
            if leaves || self.six_game && ["end_fight", "do_act"].iter().any(|k| g.probe.contains_key(k)) {
                (self.paused, self.flowing) = (true, false);
                self.resume = Some((i, sel, page, run_held, slid, turn, 0));
                return None;
            }
            self.draw(g);
            let u = (slid / SLIDE_SECS).min(1.0);
            let dx = -(SLIDE_DOTS * (1.0 - u * u * (3.0 - 2.0 * u))).round() as i32;
            slid += g.dt * self.speed / 1.5;
            let six = if atb && page == 0 { self.six_commands(g, k) } else { Vec::new() };
            if !six.is_empty() && std::env::var_os("FFPR_TRACE").is_some() {
                eprintln!("  offers {} {:?}", g.s.party[k].cid, six.iter().map(|c| c.0).collect::<Vec<_>>());
            }
            let names: Vec<(String, bool)> = if page == 1 && atb {
                // The original's second page holds Defend alone; running
                // away is holding both shoulder buttons.
                vec![(g.t(30), true)]
            } else if page == 1 {
                vec![(g.t(30), true), (g.t(32), true)]
            } else if atb {
                six.iter().map(|c| (c.1.clone(), c.2)).collect()
            } else if self.mech.is_some() {
                // In the armour: Magitek and items only (the original's
                // menu; Attack gives way while it is ridden).
                vec![(g.d.msg("MSG_CMD_NAME_30").to_string(), true), (g.t(42), true)]
            } else {
                vec![(g.t(29), true), (g.t(43), can_cast), (g.t(42), true)]
            };
            // (a menu taken up again may have become a shorter one: Control)
            sel = sel.min(names.len().saturating_sub(1));
            commands_window(g, &names, sel, dx, false);
            // FFVI names no pages, only "More Commands" by the arrows' key.
            if g.d.ways.battle != Rules::Six {
                g.hi.tri(12 + dx, WIN_Y - 14, 8, 3, WHITE);
                small(|| _ = g.hi.text(20 + dx, WIN_Y - 21, &format!("{}/2", page + 1), WHITE));
                g.hi.tri(64 + dx, WIN_Y - 14, 8, 1, WHITE);
            }
            let more = g.t(100);
            small(|| _ = g.hi.text(100 + dx, WIN_Y - 21, &more, WHITE));
            g.key_cap(Key::Sides, 76 + dx, WIN_Y - 25);
            g.end_frame();
            let nav = g.nav();
            let n = names.len();
            if nav & pad::UP != 0 {
                sel = (sel + n - 1) % n;
                g.move_sound();
            }
            if nav & pad::DOWN != 0 {
                sel = (sel + 1) % n;
                g.move_sound();
            }
            if nav & (pad::LEFT | pad::RIGHT) != 0 {
                (page, sel) = (1 - page, 0);
                g.move_sound();
                continue;
            }
            if g.hit(pad::AUTO) {
                g.auto_battle = true;
                break None;
            }
            if atb && g.held(pad::PGUP) && g.held(pad::PGDN) {
                run_held += g.dt;
                if run_held > 1.0 {
                    break Some(Act::Flee);
                }
            } else {
                run_held = 0.0;
            }
            // Another hero's turn first ("Skip Turn"): Menu, or one of the
            // two shoulder buttons let go.
            if atb {
                let held = [pad::PGUP, pad::PGDN].map(|b| g.held(b));
                let past = turn == 1 && held == [false; 2];
                turn = if held == [true; 2] || turn == 2 && held != [false; 2] { 2 } else { u8::from(held != [false; 2]) };
                if past || g.hit(pad::MENU) && !g.hit(pad::HALT) {
                    g.back_sound();
                    break None;
                }
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                break None;
            }
            if g.hit(pad::OK) {
                if !names[sel].1 {
                    g.no_sound();
                    continue;
                }
                g.ok_sound();
                if page == 1 {
                    break Some(if sel == 0 { Act::Defend } else { Act::Flee });
                }
                Self::recall_at(g, k, COMMAND, sel);
                if atb {
                    deep = six[sel].0;
                    continue;
                }
                let a = match sel {
                    0 if self.mech.is_some() => self.pick_tek(g, k),
                    0 => self.pick_blow(g).map(Act::Attack),
                    1 if self.mech.is_some() => self.pick_item(g, k),
                    1 => self.pick_spell(g, k),
                    _ => self.pick_item(g, k),
                };
                if a.is_some() {
                    break a;
                }
            }
        };
        self.flowing = false;
        // (FFVI's never stepped forward, and may be in the middle of a blow)
        if !self.six_game {
            self.slide_to(g, i, 0.0);
        }
        r
    }
    /// What a command asks besides: its lists and the pointer.
    /// Nothing is left open over the commands.
    fn closed(&mut self) {
        self.trail.clear();
        (self.reels, self.first_of_two) = (None, None);
    }
    fn under(&mut self, g: &mut Game, k: usize, command: i32) -> Option<Act> {
        self.flowing = self.six_game && g.settings.atb_active;
        self.asked = command;
        let a = self.six_order(g, k, command);
        self.aimed.clear();
        self.offered.0.clear();
        self.flowing &= !self.paused;
        a
    }
    /// Pointing at whoever a spell or a move may reach (MECHANICS,
    /// "Aiming"): the pointer starts on the side its `system_id` names.
    pub(super) fn pick_ability(&mut self, g: &mut Game, ab: i32, me: usize) -> Option<usize> {
        let (r, sys) = (g.d.i("ability", ab, "battle_renge_id"), g.d.i("ability", ab, "system_id"));
        self.pick_from(g, r, sys, Some(me))
    }
    /// The same for an item.
    pub(super) fn pick_for_item(&mut self, g: &mut Game, it: i32, me: usize) -> Option<usize> {
        let (r, sys) = (g.d.i("item", it, "battle_renge_id"), g.d.i("item", it, "system_id"));
        self.pick_from(g, r, sys, Some(me))
    }
    /// A plain blow, and what counts as one: a friend can be struck too
    /// from FFII on (the blow's own range).
    pub(super) fn pick_blow(&mut self, g: &mut Game) -> Option<usize> {
        self.pick_from(g, g.d.i("ability", 1, "battle_renge_id"), 3, None)
    }
    pub(super) fn pick_target(&mut self, g: &mut Game, range: i32, me: Option<usize>) -> Option<usize> {
        self.pick_from(g, range, 3, me)
    }
    fn pick_from(&mut self, g: &mut Game, range: i32, sys: i32, me: Option<usize>) -> Option<usize> {
        let heroes: Vec<usize> = self.heroes().filter(|&k| !self.units[k].gone).collect();
        let foes = self.foes_open();
        let mine = me.and_then(|m| heroes.iter().position(|&l| l == m)).unwrap_or(0);
        if range == 5 {
            return self.point(g, vec![me.unwrap_or(0)]).map(|_| me.unwrap_or(0));
        }
        if range == 9 {
            let all: Vec<usize> = foes.iter().chain(&heroes).copied().collect();
            return self.point(g, all).map(|_| foes.first().copied().unwrap_or(0) | ALL);
        }
        // What may be pointed at: [one, all] of the foes, of the heroes.
        let may = [
            [matches!(range, 3 | 6 | 7 | 14 | 20 | 21), matches!(range, 4 | 6 | 8 | 13 | 14 | 16 | 20 | 21)],
            [matches!(range, 1 | 6 | 7 | 12 | 20), matches!(range, 2 | 6 | 8 | 20)],
        ];
        let may = [may[0].map(|b| b && !foes.is_empty()), may[1].map(|b| b && !heroes.is_empty())];
        let some = |s: usize| may[s][0] || may[s][1];
        let mut side = usize::from(matches!(sys, 1 | 2 | 4));
        if !some(side) {
            side = 1 - side;
        }
        if !some(side) {
            return None;
        }
        let whole = |s: usize| may[s][1] && (!may[s][0] || matches!(range, 20 | 21));
        let mut all = whole(side);
        // The pointer starts on the first of them (cases first-battle of I and
        // V, open-* and do-steal of VI).
        let mut sel = [0, mine];
        if let Some(w) = self.trail.pop() {
            // (whoever was pointed at may have fallen since)
            let s = w[0].min(1);
            if some(s) {
                (side, all) = (s, w[1] == 1 && may[s][1] || !may[s][0]);
            }
            sel = [foes.iter().position(|&f| f == w[2]).unwrap_or(0), heroes.iter().position(|&h| h == w[3]).unwrap_or(mine)];
        }
        loop {
            if self.steps_aside(g) {
                let at = |l: &[usize], n: usize| l.get(n).copied().unwrap_or(usize::MAX);
                self.trail.push([side, usize::from(all), at(&foes, sel[0]), at(&heroes, sel[1])]);
                return None;
            }
            let list = if side == 0 { &foes } else { &heroes };
            let t: Vec<usize> = if all { self.one_side(range, list[sel[side]], list.clone()) } else { vec![list[sel[side]]] };
            self.aimed.clone_from(&t);
            self.draw(g);
            self.pointers(g, &t);
            let both = may[side][0] && may[side][1];
            if self.six_game && both {
                self.six_key(g, Key::Prev, if all { [216, 214] } else { [215, 213] }[side], WIN_Y - 26);
            }
            g.end_frame();
            let nav = g.nav();
            let was = (side, all, sel);
            // The foes stand to the left, or to the right in an ambush.
            let mid = |l: &[usize]| l.iter().map(|&k| self.units[k].x).sum::<i32>() / l.len().max(1) as i32;
            let foes_left = foes.is_empty() || heroes.is_empty() || mid(&foes) <= mid(&heroes);
            let (left, right) = (nav & pad::LEFT != 0, nav & pad::RIGHT != 0);
            // Out: away from the other side.
            let out = if (side == 0) == foes_left { left } else { right };
            let across = (left || right) && !out;
            // On both sides of the others: left and right go by where they stand.
            if (left || right) && (self.parted(false) || self.parted(true)) {
                (side, all, sel) = self.across_parted(range, [&foes, &heroes], may, (side, all, sel), right);
                if was != (side, all, sel) {
                    g.move_sound();
                }
                continue;
            }
            let near = if all || nav & pad::DIRS == 0 {
                None
            } else if self.six_game {
                self.six_next(list, sel[side], nav, side == 1, out, may[side][1], some(1 - side))
            } else {
                self.nearest(list, sel[side], nav, side == 1)
            };
            if self.six_game && both && g.hit(pad::PGUP) {
                all = !all;
            } else if let Some(k) = near {
                sel[side] = k;
            } else if out && !all && may[side][1] {
                all = true;
            } else if across && all && may[side][0] {
                all = false;
            } else if across && some(1 - side) {
                side = 1 - side;
                all = !may[side][0];
            }
            if was != (side, all, sel) {
                g.move_sound();
            }
            if g.hit(pad::OK) {
                g.ok_sound();
                let list = if side == 0 { &foes } else { &heroes };
                return Some(if all { t[0] | ALL } else { list[sel[side]] });
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                return None;
            }
        }
    }
    /// Left or right with someone on both sides of the others (a pincer, a side
    /// attack): on to the next column of that side, from there to all of the
    /// side; the other way to the ones in the middle, or past them to the
    /// other side (`BattleTargetSelectController`'s SideAttack states; the
    /// order of the steps is `estimated`).
    #[allow(clippy::type_complexity)]
    fn across_parted(&self, range: i32, lists: [&Vec<usize>; 2], may: [[bool; 2]; 2], at: (usize, bool, [usize; 2]), right: bool) -> (usize, bool, [usize; 2]) {
        let (mut side, mut all, mut sel) = at;
        let some = |s: usize| may[s][0] || may[s][1];
        let list = lists[side];
        let here = self.units[list[sel[side]]].x;
        if self.parted(side == 1) {
            let half = self.on_right(list[sel[side]]);
            // The nearest further on, on this side of the middle.
            let next = (0..list.len())
                .filter(|&k| self.on_right(list[k]) == half && if right { self.units[list[k]].x > here + 3 } else { self.units[list[k]].x < here - 3 });
            let next = next.min_by_key(|&k| ((self.units[list[k]].x - here).abs(), (self.units[list[k]].y - self.units[list[sel[side]]].y).abs()));
            let split = self.one_side(range, list[sel[side]], list.clone()).len() < list.len();
            let other = (0..list.len()).find(|&k| self.on_right(list[k]) != half);
            if right == half {
                // Away from the middle.
                match next.filter(|_| !all) {
                    Some(k) => sel[side] = k,
                    None => all |= may[side][1],
                }
            } else if let Some(k) = next.filter(|_| !all) {
                sel[side] = k;
            } else if some(1 - side) {
                side = 1 - side;
                all = !may[side][0];
            } else if let Some(k) = other.filter(|_| !all || split) {
                sel[side] = k;
            } else if all && may[side][0] {
                all = false;
            }
        } else if let Some(k) = (0..lists[1 - side].len()).find(|&k| self.on_right(lists[1 - side][k]) == right).filter(|_| some(1 - side)) {
            // From the middle to those on that side.
            side = 1 - side;
            sel[side] = k;
            all = !may[side][0];
        }
        (side, all, sel)
    }
    /// The nearest one of `list` in the pressed direction.  Heroes stand
    /// one below the other: only up and down step among them.
    fn nearest(&self, list: &[usize], sel: usize, nav: u32, heroes: bool) -> Option<usize> {
        if heroes && nav & (pad::LEFT | pad::RIGHT) != 0 {
            return None;
        }
        let a = (self.units[list[sel]].x, self.units[list[sel]].y);
        let near = |(k, &i): (usize, &usize)| {
            let (dx, dy) = (self.units[i].x - a.0, self.units[i].y - a.1);
            let (along, across) = if nav & pad::UP != 0 {
                (-dy, dx)
            } else if nav & pad::DOWN != 0 {
                (dy, dx)
            } else if nav & pad::LEFT != 0 {
                (-dx, dy)
            } else {
                (dx, dy)
            };
            (along > 3).then_some((along + across.abs() * 2, k))
        };
        list.iter().enumerate().filter(|(k, _)| *k != sel).filter_map(near).min().map(|b| b.1)
    }
    /// A pointer at each of these, and whom they point at by name.
    fn pointers(&self, g: &mut Game, t: &[usize]) {
        for &i in t {
            let u = &self.units[i];
            if t.len() == 1 || (g.time * 10.0) as i32 % 2 == 0 {
                g.finger((u.x - u.w / 2) * 2 + 4, (u.y - u.h / 2) * 2 - 8);
            }
        }
        if self.six_game {
            // (its names are marked in the windows below)
            return;
        }
        let name = match t {
            [i] => self.units[*i].name.clone(),
            _ => g.d.sys(if t.iter().all(|&i| self.units[i].hero.is_some()) { 94 } else { 96 }).to_string(),
        };
        small(|| {
            let w = gfx::text_w(&name) + 50;
            g.hi.window((W - w) / 2, 8, w, 40);
            g.hi.text_c(W / 2, 21, &name, WHITE);
        });
    }
    /// Pointing where there is nothing to choose: OK or back.
    fn point(&mut self, g: &mut Game, t: Vec<usize>) -> Option<()> {
        loop {
            if self.steps_aside(g) {
                return None;
            }
            self.aimed.clone_from(&t);
            self.draw(g);
            self.pointers(g, &t);
            g.end_frame();
            if g.hit(pad::OK) {
                g.ok_sound();
                return Some(());
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                return None;
            }
        }
    }
    /// Whom a move of this range reaches, when aimed at `target`.
    pub(super) fn reach(&self, rng: &mut crate::rng::Rng, i: usize, range: i32, target: usize) -> Vec<usize> {
        let (all, t) = (target & ALL != 0, target & !ALL);
        // (a foe under Control aims as the party does, and FFVI's confused)
        let muddled = self.units[i].muddled;
        let mine = self.units[i].hero.is_some() || self.is_held(i) || muddled;
        let heroes = || if mine { self.heroes().filter(|&k| !self.units[k].gone && !self.aloft(k)).collect() } else { self.heroes_open() };
        let foes = || if mine { self.foes_open() } else { self.foes_up() };
        let side = |h: bool| -> Vec<usize> {
            if h {
                heroes()
            } else {
                foes()
            }
        };
        // One of them; if that one is down by now, the first foe or any hero
        // takes the place.
        let one = |t: usize, rng: &mut crate::rng::Rng| {
            let u = &self.units[t];
            if (u.up() && !u.hidden || u.hero.is_some() == mine) && !self.aloft(t) {
                vec![t]
            } else {
                let of = side(u.hero.is_some());
                let k = if u.hero.is_some() && of.len() > 1 { rng.range(0, of.len() as i32 - 1) as usize } else { 0 };
                of.get(k).copied().into_iter().collect()
            }
        };
        match range {
            5 if muddled => vec![t],
            5 => vec![i],
            2 => side(mine),
            4 => side(!mine),
            16 => self.one_side(range, t, side(!mine)),
            8 => side(self.units[t].hero.is_some()),
            9 => {
                let mut v = side(!mine);
                v.extend(if mine { self.heroes_open() } else { self.foes_up() });
                v
            }
            13 => {
                let v = side(!mine);
                if v.is_empty() {
                    v
                } else {
                    vec![v[rng.range(0, v.len() as i32 - 1) as usize]]
                }
            }
            _ if all => self.one_side(range, t, side(self.units[t].hero.is_some())),
            3 | 6 | 7 | 14 | 20 | 21 => one(t, rng),
            _ => vec![t],
        }
    }
    /// FFII to FFVI: the spells a member knows, two to a row, with their MP cost.
    pub(super) fn pick_mp_spell(&mut self, g: &mut Game, k: usize) -> Option<Act> {
        if g.d.ways.battle == Rules::Six {
            // FFVI's Magic lists only magic, not Bushido, Blitz and the rest;
            // the held esper's summon is on a page above, once a fight.
            let list: Vec<i32> = g.s.party[k].six_known(&g.d, 1);
            return self.pick_list(g, k, Some((list, true)));
        }
        self.pick_list(g, k, None)
    }
    /// FFVI's Magitek from the armour: free, its own list.
    pub(super) fn pick_tek(&mut self, g: &mut Game, k: usize) -> Option<Act> {
        let c = &g.s.party[k];
        let all = matches!(c.job, 1 | 19);
        let list: Vec<i32> = if all { TEK_ALL.to_vec() } else { TEK_SOME.to_vec() };
        self.pick_list(g, k, Some((list, false)))
    }
    /// Spells known, paid for with MP; or a list of its own, paid for with
    /// MP or free (`(list, costs)`: Magitek, Bushido, Blitz, Dance, Rage
    /// are free, Lore costs MP).
    pub(super) fn pick_list(&mut self, g: &mut Game, k: usize, own: Option<(Vec<i32>, bool)>) -> Option<Act> {
        let keep = self.screen;
        self.screen = "spells";
        let a = match own {
            Some((list, costs)) if g.d.ways.battle == Rules::Six => self.six_pick_move(g, k, &list, costs),
            own => self.pick_list_in(g, k, own),
        };
        self.screen = keep;
        a
    }
    /// Where the hand was in one of a hero's lists, if the player wants it
    /// kept ("Cursor Memory", off at first). Kept from fight to fight
    /// (estimated).
    pub(super) fn recalled(g: &Game, k: usize, list: i32) -> Option<usize> {
        g.settings.cursor_memory.then(|| g.fight_mem.get(&(g.s.party[k].cid, list)).copied()).flatten()
    }
    pub(super) fn recall_at(g: &mut Game, k: usize, list: i32, at: usize) {
        g.fight_mem.insert((g.s.party[k].cid, list), at);
    }
    fn pick_list_in(&mut self, g: &mut Game, k: usize, own: Option<(Vec<i32>, bool)>) -> Option<Act> {
        // (by the move, not the place: lists grow)
        let moves = own.as_ref().map_or(g.s.party[k].known.clone(), |o| o.0.clone());
        let kind = moves.last().map_or(0, |&a| g.d.i("ability", a, "ability_group_id"));
        let mut sel = Self::recalled(g, k, kind).and_then(|a| moves.iter().position(|&m| m as usize == a)).unwrap_or(0);
        let mut top = 0usize;
        const ROWS: usize = 8;
        let tek = own.as_ref().is_some_and(|o| !o.1);
        let magitek = own.as_ref().is_some_and(|o| o.0.iter().all(|a| TEK_ALL.contains(a)) && !o.0.is_empty());
        loop {
            self.draw(g);
            let ch = g.s.party[k].clone();
            let list = own.as_ref().map_or(&ch.known, |o| &o.0);
            g.hi.window(20, 60, 600, 272);
            gfx::set_scale(gfx::MEDIUM);
            if !tek {
                g.hi.text(40, 70, &format!("{} {}/{}", g.d.sys(283), ch.mp, ch.mmp), CYAN);
            }
            if list.is_empty() {
                g.hi.text(40, 104, g.d.sys(60), GREY);
            }
            if sel / 2 < top {
                top = sel / 2;
            }
            if sel / 2 >= top + ROWS - 1 {
                top = sel / 2 + 2 - ROWS;
            }
            for (n, &s) in list.iter().enumerate().skip(top * 2).take((ROWS - 1) * 2) {
                let (x, y) = (60 + (n % 2) as i32 * 290, 100 + (n / 2 - top) as i32 * 27);
                let cost = if tek { 0 } else { ch.mp_cost(&g.d, g.d.i("ability", s, "use_value")) };
                let usable = ch.mp >= cost && g.d.i("ability", s, "battle_function_group_id") > 0;
                let name = g.d.name(g.d.content_of_ability(s)).to_string();
                g.label(x, y, &name, if usable { WHITE } else { GREY });
                if !tek {
                    g.hi.text_r(x + 250, y, &cost.to_string(), if usable { WHITE } else { GREY });
                }
            }
            if !list.is_empty() {
                g.finger(56 + (sel % 2) as i32 * 290, 100 + (sel / 2 - top) as i32 * 27);
                let t = g.d.info(g.d.content_of_ability(list[sel])).to_string();
                // (a long one takes two lines)
                about(&mut g.hi, &t);
            }
            gfx::set_scale(2);
            g.end_frame();
            let nav = g.nav();
            let n = list.len().max(1);
            if nav & pad::DIRS != 0 {
                g.move_sound();
            }
            if nav & pad::UP != 0 {
                sel = (sel + n - 2.min(n)) % n;
            }
            if nav & pad::DOWN != 0 {
                sel = (sel + 2) % n;
            }
            if nav & (pad::LEFT | pad::RIGHT) != 0 {
                sel = (sel ^ 1).min(n - 1);
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                return None;
            }
            if g.hit(pad::OK) {
                let Some(&s) = list.get(sel) else {
                    g.no_sound();
                    continue;
                };
                if !tek && (ch.mp < ch.mp_cost(&g.d, g.d.i("ability", s, "use_value")) || self.units[self.hero_at(k)].has(SILENCE()))
                    || g.d.i("ability", s, "battle_function_group_id") == 0
                {
                    g.no_sound();
                    continue;
                }
                g.ok_sound();
                Self::recall_at(g, k, kind, s as usize);
                if let Some(t) = self.pick_ability(g, s, self.hero_at(k)) {
                    return Some(Act::Cast {
                        ab: s,
                        target: t,
                        level: if magitek {
                            TEK_CAST
                        } else if tek {
                            CMD_CAST
                        } else {
                            MP_CAST
                        },
                    });
                }
            }
        }
    }
    fn pick_spell(&mut self, g: &mut Game, k: usize) -> Option<Act> {
        if g.d.ways.battle != Rules::One {
            return self.pick_mp_spell(g, k);
        }
        let (mut l, mut c) = (0usize, 0usize);
        // Start on the first spell known, or the one kept.
        let kept = Self::recalled(g, k, SPELL);
        'find: for a in 0..8 {
            for b in 0..3 {
                let s = g.s.party[k].spells[a][b];
                if s != 0 && kept.is_none_or(|n| n == s as usize || !g.s.party[k].spells.iter().flatten().any(|&s| s as usize == n)) {
                    (l, c) = (a, b);
                    break 'find;
                }
            }
        }
        loop {
            self.draw(g);
            let ch = g.s.party[k].clone();
            g.hi.window(20, 60, 600, 272);
            gfx::set_scale(gfx::MEDIUM);
            for a in 0..8 {
                let y = 78 + a as i32 * 27;
                g.hi.text(40, y, &format!("{}{}", g.d.sys(52), a + 1), CYAN);
                g.hi.text(100, y, &format!("{}/{}", ch.charges[a], ch.max_charges[a]), if ch.charges[a] > 0 { WHITE } else { GREY });
                for b in 0..3 {
                    let s = ch.spells[a][b];
                    if s != 0 {
                        let n = g.d.name(g.d.content_of_ability(s)).to_string();
                        let usable = ch.charges[a] > 0 && g.d.i("ability", s, "battle_function_group_id") > 0;
                        g.label(176 + b as i32 * 148, y, &n, if usable { WHITE } else { GREY });
                    }
                }
            }
            g.finger(172 + c as i32 * 148, 78 + l as i32 * 27);
            let s = ch.spells[l][c];
            if s != 0 {
                let t = g.d.info(g.d.content_of_ability(s)).to_string();
                about(&mut g.hi, &t);
            }
            gfx::set_scale(2);
            g.end_frame();
            let nav = g.nav();
            if nav & pad::DIRS != 0 {
                g.move_sound();
            }
            if nav & pad::UP != 0 {
                l = (l + 7) % 8;
            }
            if nav & pad::DOWN != 0 {
                l = (l + 1) % 8;
            }
            if nav & pad::LEFT != 0 {
                c = (c + 2) % 3;
            }
            if nav & pad::RIGHT != 0 {
                c = (c + 1) % 3;
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                return None;
            }
            if g.hit(pad::OK) {
                if s == 0 || ch.charges[l] == 0 || g.d.i("ability", s, "battle_function_group_id") == 0 || self.units[self.hero_at(k)].has(SILENCE()) {
                    g.no_sound();
                    continue;
                }
                g.ok_sound();
                Self::recall_at(g, k, SPELL, s as usize);
                if let Some(t) = self.pick_ability(g, s, self.hero_at(k)) {
                    return Some(Act::Cast { ab: s, target: t, level: l as i32 });
                }
            }
        }
    }
    /// Things from the bag, then worn or carried gear that holds a spell:
    /// what, how many, the spell.
    pub(super) fn things(g: &Game, k: usize) -> Vec<(i32, i32, i32)> {
        let d = &g.d;
        let mut list: Vec<(i32, i32, i32)> = g.s.items.iter().filter(|i| matches!(d.kind(i.0), Kind::Item(v) if usable(d, v))).map(|i| (i.0, i.1, 0)).collect();
        let spell = |c: i32| match d.kind(c) {
            Kind::Weapon(w) => d.i("weapon", w, "trigger_ability_id"),
            Kind::Armor(a) => d.i("armor", a, "trigger_ability_id"),
            _ => 0,
        };
        list.extend(g.s.items.iter().filter(|i| spell(i.0) > 0).map(|i| (i.0, i.1, spell(i.0))));
        list.extend(g.s.party[k].gear.iter().filter(|&&c| spell(c) > 0).map(|&c| (c, 1, spell(c))));
        list
    }
    pub(super) fn pick_item(&mut self, g: &mut Game, k: usize) -> Option<Act> {
        if g.d.ways.battle == Rules::Six {
            return self.six_pick_item(g, k);
        }
        let me = self.hero_at(k);
        let list = Self::things(g, k);
        if list.is_empty() {
            g.no_sound();
            self.banner = g.d.sys(293).to_string();
            self.pause(g, 0.9);
            self.banner.clear();
            return None;
        }
        let mut sel = Self::recalled(g, k, THING).and_then(|c| list.iter().position(|i| i.0 as usize == c)).unwrap_or(0);
        loop {
            self.draw(g);
            g.hi.window(20, 60, 600, 272);
            gfx::set_scale(gfx::MEDIUM);
            let top = (sel / 2).saturating_sub(7);
            for (n, it) in list.iter().enumerate().skip(top * 2).take(16) {
                let (x, y) = (70 + (n % 2) as i32 * 285, 78 + ((n / 2) - top) as i32 * 27);
                let name = g.d.name(it.0).to_string();
                g.label(x, y, &name, WHITE);
                g.hi.text_r(x + 236, y, &it.1.to_string(), WHITE);
            }
            g.finger(66 + (sel % 2) as i32 * 285, 78 + ((sel / 2) - top) as i32 * 27);
            let t = g.d.info(list[sel].0).to_string();
            about(&mut g.hi, &t);
            gfx::set_scale(2);
            g.end_frame();
            let nav = g.nav();
            let was = sel;
            if nav & pad::UP != 0 && sel >= 2 {
                sel -= 2;
            }
            if nav & pad::DOWN != 0 && sel + 2 < list.len() {
                sel += 2;
            }
            if nav & (pad::LEFT | pad::RIGHT) != 0 && (sel ^ 1) < list.len() {
                sel ^= 1;
            }
            if was != sel {
                g.move_sound();
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                return None;
            }
            if g.hit(pad::OK) {
                g.ok_sound();
                let (c, _, ab) = list[sel];
                Self::recall_at(g, k, THING, c as usize);
                let t = match g.d.kind(c) {
                    Kind::Item(it) => self.pick_for_item(g, it, me),
                    _ if ab > 0 => self.pick_ability(g, ab, me),
                    _ => None,
                };
                if let Some(t) = t {
                    return Some(Act::Item { content: c, target: t });
                }
            }
        }
    }
}
