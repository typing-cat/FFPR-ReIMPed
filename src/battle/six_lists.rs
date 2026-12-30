//! FFVI's lists in a fight (cases `fight-lists`, `long-lists`, `summon-list`,
//! `change-gear`): a strip along the bottom in the menus' small letters, what
//! the entry does above it, the hero and the command at the right.
use super::orders::{usable, ORDER, THING};
use super::*;
use crate::draw::gfx::{small, text_w, CYAN};

/// What the row of windows along the bottom shows.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Low {
    /// Commands, foes and party.
    #[default]
    Row,
    /// A list covers them.
    List,
    /// Pointing, after a list: foes and party moved up to the left, the
    /// hero and the command at the right.
    Aim,
}

/// One entry of a list.
pub(super) struct Entry {
    pub name: String,
    pub side: Side,
    pub ok: bool,
    pub about: String,
}
pub(super) enum Side {
    Nothing,
    Cost(i32),
    Count(i32),
}

/// A list as it is shown: its columns, whether there is a page above or
/// below it, the words over its columns, and the key named over it.
pub(super) struct Page<'a> {
    pub list: &'a [Entry],
    pub cols: usize,
    pub above: bool,
    pub below: bool,
    pub heads: &'a [String],
    pub key: Option<i32>,
    /// The hands above the bag: white even if they can't be used.
    pub above_bag: bool,
}

/// How a list was left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Left {
    Back,
    With(usize),
    Up,
    Down,
    Key,
    /// Not left at all: it makes room for a moment (`steps_aside`).
    Aside,
}

/// Rows in sight.
const ROWS: usize = 4;
const LIST_W: i32 = 510;
pub(super) const SIDE_X: i32 = 516;
const WORDS_H: i32 = 60;

/// An entry's place together with the thing on it, since the bag may have
/// changed when a list opens again: `found` gives the place it has now, and
/// whether it is still there.
fn marked(bag: &[(i32, i32)], n: usize) -> usize {
    bag.get(n).map_or(0, |b| b.0 as usize) << 12 | n
}
fn found(bag: &[(i32, i32)], mark: usize) -> (usize, bool) {
    match bag.iter().position(|b| b.0 as usize == mark >> 12) {
        Some(n) => (n, true),
        None => ((mark & 0xfff).min(bag.len().saturating_sub(1)), false),
    }
}

impl Battle {
    /// The hero, the command and, for magic, the MP left, at the right.
    pub(super) fn six_side(&self, g: &mut Game) {
        let Some(k) = self.active.and_then(|i| self.units[i].hero) else { return };
        small(|| {
            g.hi.window(SIDE_X, WIN_Y, 122, 108);
            let mid = SIDE_X + 61;
            g.hi.text_c(mid, WIN_Y + 13, &g.s.party[k].name.clone(), WHITE);
            let word = if self.asked == 0 { g.own(135) } else { crate::data::strip(g.d.msg(g.d.s("command", self.asked, "mes_id_name"))) };
            g.hi.text_c(mid, WIN_Y + 35, &word, WHITE);
            if self.asked > 0 && g.d.i("command", self.asked, "consume_type") == 1 {
                let t = g.d.sys(283).to_string();
                g.hi.text_s(SIDE_X + 12, WIN_Y + 60, &t, CYAN, 1);
                let c = &g.s.party[k];
                g.hi.text_r(SIDE_X + 110, WIN_Y + 76, &format!("{}/{}", c.mp, c.mmp), WHITE);
            }
        });
    }
    /// A key and what it does, over the windows at the left.
    pub(super) fn six_key(&self, g: &mut Game, key: Key, words: i32, y: i32) {
        let w = g.key_cap(key, 12, y);
        let t = g.own(words);
        small(|| {
            g.hi.text(16 + w, y + 3, &t, WHITE);
        });
    }
    fn draw_page(&self, g: &mut Game, p: &Page, sel: usize, top: usize) {
        small(|| {
            // (dark while there is nothing to say)
            let words = p.list.get(sel).is_some_and(|e| !e.about.is_empty());
            g.hi.window_a(4, WIN_Y - WORDS_H - 2, 634, WORDS_H, if words { 255 } else { 110 });
            if let Some(e) = p.list.get(sel) {
                for (n, l) in crate::draw::gfx::wrap(&e.about, 606).iter().take(2).enumerate() {
                    g.hi.text(18, WIN_Y - WORDS_H + 10 + n as i32 * 20, l, WHITE);
                }
            }
            g.hi.window(4, WIN_Y, LIST_W, 108);
            let wide = (LIST_W - 24) / p.cols as i32;
            let place = |n: usize| (36 + (n % p.cols) as i32 * wide, WIN_Y + 13 + (n / p.cols - top + usize::from(!p.heads.is_empty())) as i32 * 22);
            for (n, h) in p.heads.iter().enumerate() {
                g.hi.text(36 + n as i32 * wide, WIN_Y + 13, h, CYAN);
            }
            for (n, e) in p.list.iter().enumerate().skip(top * p.cols).take(ROWS * p.cols) {
                let (x, y) = place(n);
                let c = if n == sel {
                    YELLOW
                } else if !e.ok && !p.above_bag {
                    GREY
                } else {
                    WHITE
                };
                let right = x + wide - 34;
                let room = match e.side {
                    Side::Nothing => wide - 30,
                    Side::Cost(v) => {
                        g.hi.text_r(right, y, &v.to_string(), c);
                        let t = g.d.sys(283).to_string();
                        let x = right - text_w("99") - 18;
                        g.hi.text_s(x, y + 5, &t, CYAN, 1);
                        x - 3 - place(n).0
                    }
                    Side::Count(v) => {
                        g.hi.text(right - 34, y, ":", c);
                        g.hi.text_r(right, y, &v.to_string(), c);
                        wide - 74
                    }
                };
                let (tag, bare) = crate::data::icon_of(&e.name);
                let short = g.fit(bare, room - if tag.is_some() { 15 } else { 0 });
                let name = if short == bare { e.name.clone() } else { e.name.replace(bare, &short) };
                g.label(x, y, &name, c);
            }
            let mid = 4 + LIST_W / 2;
            if p.above || top > 0 {
                g.hi.tri(mid, WIN_Y - 3, 7, 0, WHITE);
            }
            if p.below || p.list.len().div_ceil(p.cols) > top + ROWS {
                g.hi.tri(mid, WIN_Y + 105, 7, 2, WHITE);
            }
            let rows = p.list.len().div_ceil(p.cols);
            if rows > ROWS {
                let (x, h) = (4 + LIST_W - 14, 88);
                g.hi.fill(x, WIN_Y + 10, 5, h, 0xff101848);
                g.hi.fill(x, WIN_Y + 10 + h * top as i32 / rows as i32, 5, h * ROWS as i32 / rows as i32, WHITE);
            }
            if p.list.is_empty() {
                let t = g.own(157);
                g.hi.text_c(mid, WIN_Y + 46, &t, WHITE);
            } else {
                let (x, y) = place(sel);
                g.finger(x - 3, y);
            }
        });
        if let Some(t) = p.key {
            self.six_key(g, Key::Menu, t, WIN_Y - WORDS_H - 26);
        }
        self.six_side(g);
    }
    /// Lets the player go about a list until it is left.
    pub(super) fn six_page(&mut self, g: &mut Game, p: &Page, sel: &mut usize) -> Left {
        let keep = self.low;
        let mut top = self.trail.pop().map_or(0, |w| w[0]);
        let r = loop {
            if self.steps_aside(g) {
                self.trail.push([top, 0, 0, 0]);
                break Left::Aside;
            }
            let row = *sel / p.cols;
            top = top.min(row).max((row + 1).saturating_sub(ROWS));
            self.low = Low::List;
            self.draw(g);
            self.draw_page(g, p, *sel, top);
            g.end_frame();
            let (nav, n, was) = (g.nav(), p.list.len(), *sel);
            if nav & pad::UP != 0 {
                if *sel >= p.cols {
                    *sel -= p.cols;
                } else if p.above {
                    g.move_sound();
                    break Left::Up;
                }
            }
            if nav & pad::DOWN != 0 {
                if *sel + p.cols < n {
                    *sel += p.cols;
                } else if p.below {
                    g.move_sound();
                    break Left::Down;
                }
            }
            if nav & pad::LEFT != 0 && *sel > 0 {
                *sel -= 1;
            }
            if nav & pad::RIGHT != 0 && *sel + 1 < n {
                *sel += 1;
            }
            // The page keys go as many entries on or back as are in sight.
            if g.hit(pad::PGDN) && n > 0 {
                *sel = (*sel + ROWS * p.cols).min(n - 1);
            } else if g.hit(pad::PGUP) {
                *sel = sel.saturating_sub(ROWS * p.cols);
            }
            if was != *sel {
                g.move_sound();
            }
            if p.key.is_some() && g.hit(pad::MENU) && !g.hit(pad::HALT) {
                g.ok_sound();
                break Left::Key;
            }
            if g.hit(pad::BACK) {
                g.back_sound();
                break Left::Back;
            }
            if g.hit(pad::OK) {
                if p.list.get(*sel).is_some_and(|e| e.ok) {
                    g.ok_sound();
                    break Left::With(*sel);
                }
                g.no_sound();
            }
        };
        self.low = keep;
        r
    }
    /// Pointing at someone for what a list gave.
    pub(super) fn aim<T>(&mut self, g: &mut Game, f: impl FnOnce(&mut Self, &mut Game) -> T) -> T {
        let keep = std::mem::replace(&mut self.low, Low::Aim);
        let r = f(self, g);
        self.low = keep;
        r
    }
    /// Moves (Magic, Bushido, Blitz, Lore, Magitek), paid with MP or free.
    /// Magic has the held magicite's summon on a page above.
    pub(super) fn six_pick_move(&mut self, g: &mut Game, k: usize, moves: &[i32], costs: bool) -> Option<Act> {
        let me = self.hero_at(k);
        let magic = matches!(self.asked, 7 | 31);
        let summon = if magic { self.summon_of(g, k) } else { 0 };
        let tek = !moves.is_empty() && moves.iter().all(|a| TEK_ALL.contains(a));
        let entry = |b: &Battle, g: &Game, a: i32| {
            let c = &g.s.party[k];
            let cost = if costs { c.mp_cost(&g.d, g.d.i("ability", a, "use_value")) } else { 0 };
            let content = g.d.content_of_ability(a);
            let ok = c.mp >= cost
                && g.d.i("ability", a, "battle_function_group_id") > 0
                && !(costs && b.units[me].has(SILENCE()))
                && (!magic || a == 75 || !b.units[me].has(IMP));
            Entry { name: g.d.name(content).to_string(), side: if costs { Side::Cost(cost) } else { Side::Nothing }, ok, about: g.d.info(content).to_string() }
        };
        let kind = ORDER - self.asked;
        let mut sel = Self::recalled(g, k, kind).and_then(|a| moves.iter().position(|&m| m as usize == a)).unwrap_or(0);
        // (nothing but the stone: its page comes first, estimated)
        let mut up = moves.is_empty() && magic;
        // Beyond the list: the move that is being aimed.
        let mut then = 0;
        if let Some(w) = self.trail.pop() {
            (sel, up, then) = (w[0].min(moves.len().saturating_sub(1)), w[1] == 1, w[2] as i32);
        }
        loop {
            let (ab, left) = if then > 0 {
                (then, Left::With(sel))
            } else if up {
                let list = [if summon > 0 { entry(self, g, summon) } else { Entry { name: g.own(188), side: Side::Nothing, ok: false, about: String::new() } }];
                let p = Page { list: &list, cols: 1, above: false, below: true, heads: &[], key: None, above_bag: false };
                (summon, self.six_page(g, &p, &mut 0))
            } else {
                let mut list: Vec<Entry> = moves.iter().map(|&a| entry(self, g, a)).collect();
                if list.is_empty() {
                    list.push(Entry { name: g.own(178), side: Side::Nothing, ok: false, about: String::new() });
                }
                let p = Page { list: &list, cols: 3, above: magic, below: false, heads: &[], key: None, above_bag: false };
                let left = self.six_page(g, &p, &mut sel);
                (moves.get(sel).copied().unwrap_or(0), left)
            };
            then = 0;
            let place = move |then: i32| [sel, usize::from(up), then as usize, 0];
            match left {
                Left::Aside => {
                    self.trail.push(place(0));
                    return None;
                }
                Left::Back => return None,
                Left::Up => up = true,
                Left::Down => up = false,
                Left::Key => {}
                Left::With(_) => {
                    Self::recall_at(g, k, kind, ab as usize);
                    // Blitz asks for its buttons, and for no target.
                    if g.d.i("ability", ab, "ability_group_id") == 4 {
                        if let Some(ab) = self.blitz_buttons(g, ab) {
                            return Some(self.at_whom(g, me, ab));
                        }
                    } else if let Some(t) = self.aim(g, |b, g| b.pick_ability(g, ab, me)) {
                        return Some(Act::Cast {
                            ab,
                            target: t,
                            level: if tek {
                                TEK_CAST
                            } else if costs {
                                MP_CAST
                            } else {
                                CMD_CAST
                            },
                        });
                    }
                    if self.paused {
                        self.trail.push(place(ab));
                        return None;
                    }
                }
            }
        }
    }
    /// Names alone (Rage, Dance): which one.
    pub(super) fn six_pick_name(&mut self, g: &mut Game, k: usize, ids: &[i32], names: &[String]) -> Option<usize> {
        let kind = ORDER - self.asked;
        let mut sel = Self::recalled(g, k, kind).and_then(|c| ids.iter().position(|&i| i as usize == c)).unwrap_or(0);
        let list: Vec<Entry> = names.iter().map(|n| Entry { name: n.clone(), side: Side::Nothing, ok: true, about: String::new() }).collect();
        let p = Page { list: &list, cols: 3, above: false, below: false, heads: &[], key: None, above_bag: false };
        if let Some(w) = self.trail.pop() {
            sel = w[0].min(ids.len().saturating_sub(1));
        }
        match self.six_page(g, &p, &mut sel) {
            Left::Aside => {
                self.trail.push([sel, 0, 0, 0]);
                None
            }
            Left::With(n) => {
                Self::recall_at(g, k, kind, ids[n] as usize);
                Some(n)
            }
            _ => None,
        }
    }
    fn thing(g: &Game, c: i32, n: i32) -> Entry {
        Entry { name: g.d.name(c).to_string(), side: Side::Count(n), ok: true, about: g.d.info(c).to_string() }
    }
    /// Things from the bag for Throw and Tools, and whom they are for.
    pub(super) fn six_pick_thing(&mut self, g: &mut Game, k: usize, bag: &[(i32, i32)], act: impl Fn(i32, usize) -> Act) -> Option<Act> {
        let me = self.hero_at(k);
        let kind = ORDER - self.asked;
        let mut sel = Self::recalled(g, k, kind).and_then(|c| bag.iter().position(|i| i.0 as usize == c)).unwrap_or(0);
        let list: Vec<Entry> = bag.iter().map(|&(c, n)| Self::thing(g, c, n)).collect();
        let p = Page { list: &list, cols: 2, above: false, below: false, heads: &[], key: None, above_bag: false };
        // Beyond the list: the thing that is being aimed.
        let mut then = false;
        if let Some(w) = self.trail.pop() {
            let (n, there) = found(bag, w[0]);
            (sel, then) = (n, w[1] == 1 && there);
        }
        loop {
            let n = match if std::mem::take(&mut then) { Left::With(sel) } else { self.six_page(g, &p, &mut sel) } {
                Left::With(n) => n,
                Left::Aside => {
                    self.trail.push([marked(bag, sel), 0, 0, 0]);
                    return None;
                }
                _ => return None,
            };
            let c = bag[n].0;
            Self::recall_at(g, k, kind, c as usize);
            let tool = matches!(act(c, 0), Act::Tool { .. });
            let t = self.aim(g, |b, g| match g.d.kind(c) {
                Kind::Item(v) if tool => b.pick_for_item(g, v, me),
                _ => b.pick_target(g, 3, None),
            });
            if let Some(t) = t {
                return Some(act(c, t));
            }
            if self.paused {
                self.trail.push([marked(bag, n), 1, 0, 0]);
                return None;
            }
        }
    }
    /// The bag, what the hands hold on a page above it, and a key to change that.
    pub(super) fn six_pick_item(&mut self, g: &mut Game, k: usize) -> Option<Act> {
        const CHANGE: i32 = 220;
        let me = self.hero_at(k);
        let spell = |g: &Game, c: i32| match g.d.kind(c) {
            Kind::Weapon(w) => g.d.i("weapon", w, "trigger_ability_id"),
            Kind::Armor(a) => g.d.i("armor", a, "trigger_ability_id"),
            _ => 0,
        };
        let mut sel = None;
        let mut hand = 0;
        let mut up = false;
        // Beyond the list: 1 what is being aimed, 2 the change of gear.
        let mut then = 0;
        if let Some(w) = self.trail.pop() {
            let (n, there) = found(&Self::in_bag(g), w[0]);
            (sel, hand, up, then) = (Some(n), w[1], w[2] == 1, w[3]);
            if then == 1 && !up && !there {
                then = 0;
            }
        }
        loop {
            let bag = Self::in_bag(g);
            let at = sel.get_or_insert_with(|| Self::recalled(g, k, THING).and_then(|c| bag.iter().position(|i| i.0 as usize == c)).unwrap_or(0));
            *at = (*at).min(bag.len().saturating_sub(1));
            let hands: Vec<i32> = g.s.party[k].gear[..2].to_vec();
            // (a guest keeps what they came with: no key for it then)
            let key = g.s.party[k].may_change(&g.d, 0).then_some(CHANGE);
            let left = if then == 1 && (up || *at < bag.len()) {
                Left::With(if up { hand } else { *at })
            } else if then == 2 {
                Left::Key
            } else if up {
                let list = self.in_hands(g, k, |c| spell(g, c) > 0);
                self.six_page(g, &Page { list: &list, cols: 2, above: false, below: true, heads: &[], key, above_bag: true }, &mut hand)
            } else {
                let list: Vec<Entry> = bag.iter().map(|&(c, n)| Self::thing(g, c, n)).collect();
                self.six_page(g, &Page { list: &list, cols: 2, above: true, below: false, heads: &[], key, above_bag: false }, at)
            };
            then = 0;
            let place = [marked(&bag, *at), hand, usize::from(up), 0];
            match left {
                Left::Aside => {
                    self.trail.push(place);
                    return None;
                }
                Left::Back => return None,
                Left::Up => up = true,
                Left::Down => up = false,
                Left::Key => {
                    let on = self.six_change(g, k);
                    if self.paused {
                        self.trail.push([place[0], place[1], place[2], 2]);
                    }
                    if self.paused || !on {
                        return None;
                    }
                }
                Left::With(n) => {
                    let c = if up { hands[n] } else { bag[n].0 };
                    if !up {
                        Self::recall_at(g, k, THING, c as usize);
                    }
                    let t = self.aim(g, |b, g| match g.d.kind(c) {
                        Kind::Item(it) => b.pick_for_item(g, it, me),
                        _ => b.pick_ability(g, spell(g, c), me),
                    });
                    if let Some(t) = t {
                        return Some(Act::Item { content: c, target: t });
                    }
                    if self.paused {
                        self.trail.push([place[0], place[1], place[2], 1]);
                        return None;
                    }
                }
            }
        }
    }
    /// What there is to use in the bag: things, then gear that holds a spell.
    fn in_bag(g: &Game) -> Vec<(i32, i32)> {
        let d = &g.d;
        let holds = |c: i32| match d.kind(c) {
            Kind::Item(v) => usable(d, v),
            Kind::Weapon(w) => d.i("weapon", w, "trigger_ability_id") > 0,
            Kind::Armor(a) => d.i("armor", a, "trigger_ability_id") > 0,
            _ => false,
        };
        g.s.items.iter().copied().filter(|i| holds(i.0)).collect()
    }
    /// The two hands as entries; `ok` says which can be chosen.
    fn in_hands(&self, g: &Game, k: usize, ok: impl Fn(i32) -> bool) -> Vec<Entry> {
        let word = |c: i32| if c == 0 { (g.own(187), String::new()) } else { (g.d.name(c).to_string(), g.d.info(c).to_string()) };
        g.s.party[k].gear[..2].iter().map(|&c| (c, word(c))).map(|(c, (name, about))| Entry { name, side: Side::Nothing, ok: ok(c), about }).collect()
    }
    /// "Change Equipment": what is in the hands, changed at no cost of a
    /// turn. False when the player left the lists altogether.
    fn six_change(&mut self, g: &mut Game, k: usize) -> bool {
        let keep = std::mem::replace(&mut self.asked, 0);
        let r = self.six_change_in(g, k);
        self.asked = keep;
        r
    }
    fn six_change_in(&mut self, g: &mut Game, k: usize) -> bool {
        const ITEMS: i32 = 221;
        let mut hand = 0;
        // What was marked in the list of gear, if that was open.
        let mut then = None;
        if let Some(w) = self.trail.pop() {
            (hand, then) = (w[0], (w[1] == 1).then_some(w[2]));
        }
        loop {
            let list = self.in_hands(g, k, |_| true);
            let heads = [g.own(189), g.own(190)];
            let left = if then.is_some() {
                Left::With(hand)
            } else {
                self.six_page(g, &Page { list: &list, cols: 2, above: false, below: false, heads: &heads, key: Some(ITEMS), above_bag: false }, &mut hand)
            };
            match left {
                Left::Aside => {
                    self.trail.push([hand, 0, 0, 0]);
                    return false;
                }
                Left::Key => return true,
                Left::With(slot) => {
                    let c = &g.s.party[k];
                    let mut bag: Vec<(i32, i32)> = g.s.items.iter().copied().filter(|&(x, _)| fits(&g.d, slot, x) && c.can_equip(&g.d, x)).collect();
                    bag.sort_by_key(|b| gear_order(&g.d, b.0));
                    bag.insert(0, (0, 0));
                    let list: Vec<Entry> = bag
                        .iter()
                        .map(
                            |&(c, n)| {
                                if c == 0 {
                                    Entry { name: g.own(185), side: Side::Nothing, ok: true, about: String::new() }
                                } else {
                                    Self::thing(g, c, n)
                                }
                            },
                        )
                        .collect();
                    let mut sel = then.take().map_or(usize::from(bag.len() > 1), |s| found(&bag, s).0);
                    match self.six_page(g, &Page { list: &list, cols: 2, above: false, below: false, heads: &[], key: None, above_bag: false }, &mut sel) {
                        Left::Aside => {
                            self.trail.push([slot, 1, marked(&bag, sel), 0]);
                            return false;
                        }
                        Left::With(n) => {
                            let old = g.s.party[k].clone();
                            g.s.equip(&g.d, k, slot, bag[n].0);
                            self.regear(g, k, &old);
                        }
                        _ => {}
                    }
                }
                _ => return false,
            }
        }
    }
    /// A hero's figures anew, after other gear was put on. States the old
    /// gear gave go and the new gear's come, Doom too (estimated).
    fn regear(&mut self, g: &Game, k: usize, old: &crate::rules::Char) {
        let i = self.hero_at(k);
        let (was, new) = (setup::hero_unit(&g.d, old, k), setup::hero_unit(&g.d, &g.s.party[k], k));
        let u = &mut self.units[i];
        let back = u.six.back;
        u.six = new.six;
        u.six.back = back;
        (u.st, u.agi, u.armed) = (new.st, new.agi, new.armed);
        (u.resist, u.weak, u.null, u.absorb, u.safe) = (new.resist.clone(), new.weak.clone(), new.null.clone(), new.absorb.clone(), new.safe.clone());
        (u.hit_weak, u.hit_species, u.adds, u.adds_el) = (new.hit_weak.clone(), new.hit_species.clone(), new.adds, new.adds_el);
        u.cond.retain(|c| !was.has(c.0) || new.has(c.0));
        for &(c, _) in new.cond.iter().filter(|c| !was.has(c.0)) {
            if !u.has(c) {
                u.cond.push((c, 0));
            }
        }
        u.worn = new.worn;
    }
    /// Where the pointer goes next on one side (`BattleTargetSelectController`):
    /// up and down through the list and round; away from the party to the foe
    /// three or six places of the formation further on, or else all of them
    /// or the next there is; towards the party the same way back, then over
    /// to the party if it may be aimed at.
    pub(super) fn six_next(&self, list: &[usize], sel: usize, nav: u32, heroes: bool, out: bool, to_all: bool, over: bool) -> Option<usize> {
        let n = list.len();
        let to = if nav & pad::UP != 0 {
            Some((sel + n - 1) % n)
        } else if nav & pad::DOWN != 0 {
            Some((sel + 1) % n)
        } else if heroes {
            None
        } else {
            let at = |k: usize| self.units[list[k]].place;
            let here = at(sel);
            let exact = |d: i32| (0..n).find(|&k| at(k) == here + d);
            if out {
                exact(3).or_else(|| exact(6)).or_else(|| if to_all { None } else { (0..n).find(|&k| at(k) > here).or(Some(0)) })
            } else {
                exact(-3).or_else(|| exact(-6)).or_else(|| if over { None } else { (0..n).rev().find(|&k| at(k) < here) })
            }
        };
        to.filter(|&k| k != sel)
    }
}
