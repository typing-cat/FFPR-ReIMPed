//! The equipment page of FFI to FFV.
use super::menu::{percent, EQUIP};
use crate::data::ways::Screens;
use crate::device::platform as pad;
use crate::draw::gfx::{CYAN, GREEN, GREY, RED, WHITE, YELLOW};
use crate::game::ui::{Key, RW, RX};
use crate::game::Game;
use crate::rules::*;

/// A word's colour: grey if it can't be chosen, else yellow under the hand.
fn ink(on: bool, open: bool) -> u32 {
    match (on, open) {
        (_, false) => GREY,
        (true, _) => YELLOW,
        _ => WHITE,
    }
}

impl Game {
    /// Attack, accuracy, defence and evasion; with `new`, how each would change.
    pub(super) fn stat_box(&mut self, now: &Stats, new: Option<&Stats>) {
        self.hi.window(RX, 268, RW, 88);
        let n = new.unwrap_or(now);
        let v =
            [(84, now.atk, n.atk, ""), (85, percent(now.acc), percent(n.acc), " %"), (86, now.def, n.def, ""), (87, percent(now.eva), percent(n.eva), " %")];
        self.hi.fill(RX + RW / 2, 280, 1, 64, 0xffd8dcf0);
        for (k, (t, a, b, unit)) in v.into_iter().enumerate() {
            let (x, y) = (RX + 16 + (k as i32 / 2) * (RW / 2), 284 + (k as i32 % 2) * 32);
            let t = self.t(t);
            self.hi.text(x, y, &t, CYAN);
            if new.is_none() {
                self.hi.text_r(x + 196, y, &format!("{a}{unit}"), WHITE);
                continue;
            }
            self.was_and_is((x, y), (a, b), unit);
        }
    }
    /// A value as it is and as it would be: green and up, or red and down.
    pub(super) fn was_and_is(&mut self, (x, y): (i32, i32), (a, b): (i32, i32), unit: &str) {
        self.hi.text_r(x + 132, y, &a.to_string(), WHITE);
        let c = match b.cmp(&a) {
            std::cmp::Ordering::Greater => GREEN,
            std::cmp::Ordering::Less => RED,
            std::cmp::Ordering::Equal => WHITE,
        };
        if b != a {
            self.hi.slant(x + 136, y - 1, b > a, c);
        }
        self.hi.text_r(x + 196, y, &format!("{b}{unit}"), c);
    }
    pub fn equip_menu(&mut self, start: usize) {
        let mut w = start;
        let mut mode = 0usize;
        // `None` while choosing between Equip, Optimal and Remove All.
        let mut slot: Option<usize> = None;
        loop {
            self.screen = "equip";
            let c = self.s.party[w].clone();
            self.backdrop();
            self.left_column(EQUIP, true);
            self.hi.window(RX, 8, RW, 36);
            for (k, n) in [44, 66, 68].into_iter().enumerate() {
                let x = RX + 48 + k as i32 * 140;
                let t = self.t(n);
                self.hi.text(x, 19, &t, ink(k == mode, self.gear_word_open(&c, k)));
                if k == mode {
                    self.hand(x - 4, 19, slot.is_some());
                }
            }
            self.hi.window(RX, 48, RW, 216);
            self.member_line(w, 60);
            self.hi.rule(RX + 14, 82, RW - 28);
            for s in 0..crate::rules::gear_slots(&self.d) {
                let (x, y) = self.slot_place(s);
                let t = self.slot_word(w, s);
                self.label_word(x, y, &t);
                self.hi.fill(x, y + 40, 172, 1, 0xff7888d8);
                let on = slot == Some(s);
                self.gear_name(x + 8, y + 22, s, c.gear[s], ink(on, c.may_change(&self.d, s)));
                if on {
                    self.hand(x + 4, y + 22, false);
                }
            }
            self.member(&c, "Default_00", RX + RW / 2 - 32, 136);
            if self.d.ways.screens == Screens::Four {
                let st = c.stats4(&self.d);
                self.stat_box4(&st, None);
            } else if self.d.ways.screens == Screens::Six {
                let f = c.six_figures(&self.d);
                self.stat_box6(f, None);
            } else {
                let st = c.stats(&self.d);
                self.stat_box(&st, None);
            }
            let on = slot.map_or(0, |s| c.gear[s]);
            let t = if on == 0 { String::new() } else { self.gear_about(on) };
            self.info_box(&t);
            // (no word for Back then, as in the original)
            let worn = self.d.ways.screens == Screens::Six && on != 0;
            if worn {
                let b = [(Key::X, self.own(226)), (Key::Menu, self.t(105)), (Key::Pause, self.own(185)), (Key::Ok, self.t(184))];
                self.bar(&b);
            } else {
                self.bar_ok(&[]);
            }
            self.end_frame();
            if worn {
                if self.hit(pad::AUTO) {
                    self.move_sound();
                    self.show_words = !self.show_words;
                }
                if self.hit(pad::PAUSE) && slot.is_some_and(|s| c.may_change(&self.d, s)) {
                    self.se(903);
                    self.put_on(w, slot.unwrap_or(0), 0);
                    continue;
                }
            }
            if let Some(n) = self.turn_member(w) {
                w = n;
                continue;
            }
            let nav = self.nav();
            if nav & pad::DIRS != 0 {
                self.move_sound();
            }
            match slot {
                None => {
                    if nav & pad::LEFT != 0 {
                        mode = (mode + 2) % 3;
                    }
                    if nav & pad::RIGHT != 0 {
                        mode = (mode + 1) % 3;
                    }
                    if self.hit(pad::BACK) {
                        self.back_sound();
                        return;
                    }
                    if self.hit(pad::OK) || mode == 0 && nav & pad::DOWN != 0 {
                        match mode {
                            m if !self.gear_word_open(&c, m) => {
                                self.no_sound();
                                continue;
                            }
                            0 => {
                                self.ok_sound();
                                slot = (0..crate::rules::gear_slots(&self.d)).find(|&s| c.may_change(&self.d, s));
                            }
                            1 => {
                                self.se(903);
                                self.s.equip_best(&self.d, w);
                            }
                            _ => {
                                self.se(903);
                                for s in 0..crate::rules::gear_slots(&self.d) {
                                    self.s.equip(&self.d, w, s, 0);
                                }
                            }
                        }
                        // (FFVI's hand goes back to Equip: case `gear-words`)
                        if self.d.ways.screens == Screens::Six {
                            mode = 0;
                        }
                    }
                }
                Some(s) => {
                    // Weapon, shield and arms on the left; head and body on the right.
                    // FFVI's second relic sits under the body, on the right.
                    let six = self.d.ways.relics;
                    let mut to = s;
                    if nav & pad::DOWN != 0 {
                        to = if six { [1, 4, 5, 2, 0, 3][s] } else { [1, 4, 3, 2, 0][s] };
                    }
                    if nav & pad::UP != 0 {
                        to = if six { [4, 0, 3, 5, 1, 2][s] } else { [4, 0, 3, 2, 1][s] };
                    }
                    if nav & (pad::LEFT | pad::RIGHT) != 0 {
                        to = if six { [3, 2, 1, 0, 5, 4][s] } else { [3, 2, 1, 0, 2][s] };
                    }
                    slot = Some(to);
                    if self.hit(pad::BACK) {
                        self.back_sound();
                        slot = None;
                    } else if self.hit(pad::OK) && !c.may_change(&self.d, to) {
                        self.no_sound();
                    } else if self.hit(pad::OK) {
                        self.ok_sound();
                        self.pick_gear(w, to);
                    }
                }
            }
        }
    }
    /// Whether Equip (0), Optimal (1) or Remove All (2) can be chosen: the
    /// last two only if everything may change (`CommandInit`).
    fn gear_word_open(&self, c: &Char, word: usize) -> bool {
        let mut places = 0..crate::rules::gear_slots(&self.d);
        let open = |s| c.may_change(&self.d, s);
        if word == 0 {
            places.any(open)
        } else {
            places.all(open)
        }
    }
    /// The word for an empty place (FFVI: "Empty" for a hand).
    pub(super) fn nothing_in(&self, slot: usize) -> String {
        if self.d.ways.screens == Screens::Six && slot < 2 {
            self.own(187)
        } else {
            self.t(70)
        }
    }
    pub(super) fn gear_name(&mut self, x: i32, y: i32, slot: usize, content: i32, c: u32) {
        if content == 0 {
            let t = self.nothing_in(slot);
            self.hi.text(x, y, &t, c);
        } else {
            self.row_name(x, y, content, c);
        }
    }
    pub(super) fn put_on(&mut self, w: usize, slot: usize, content: i32) {
        if self.d.ways.screens == Screens::Six {
            self.six_put_on(w, slot, content);
        } else {
            self.s.equip(&self.d, w, slot, content);
        }
    }
    pub(super) fn pick_gear(&mut self, w: usize, slot: usize) {
        const PER: usize = 7;
        let c = self.s.party[w].clone();
        let now = c.stats(&self.d);
        let mut opts: Vec<(i32, i32)> = vec![(0, 0)];
        opts.extend(self.s.items.iter().copied().filter(|&(x, _)| fits(&self.d, slot, x) && c.can_equip(&self.d, x)));
        if self.d.ways.screens == Screens::Six {
            opts[1..].sort_by_key(|&(x, _)| crate::rules::gear_order(&self.d, x));
        }
        let n = opts.len();
        let mut sel = usize::from(n > 1);
        let mut top = 0usize;
        loop {
            top = top.min(sel).max((sel + 1).saturating_sub(PER));
            self.backdrop();
            self.left_column(EQUIP, true);
            self.hi.window(RX, 8, RW, 36);
            if matches!(self.d.ways.screens, Screens::Four | Screens::Six) {
                for (k, n) in [44, 66, 68].into_iter().enumerate() {
                    let x = RX + 48 + k as i32 * 140;
                    let t = self.t(n);
                    self.hi.text(x, 19, &t, if k == 0 { YELLOW } else { WHITE });
                }
                self.hand(RX + 44, 19, true);
            } else {
                let t = self.t(101);
                self.hi.text(RX + 16, 19, &t, WHITE);
            }
            self.hi.window(RX, 48, 244, 216);
            for (k, &(x, m)) in opts.iter().enumerate().skip(top).take(PER) {
                let y = 64 + (k - top) as i32 * 27;
                let col = if k == sel { YELLOW } else { WHITE };
                if x == 0 {
                    let t = self.t(67);
                    self.hi.text(RX + 40, y, &t, col);
                } else {
                    self.row_name(RX + 40, y, x, col);
                    self.hi.text_r(RX + 228, y, &m.to_string(), col);
                }
            }
            self.scroll_marks(RX, 48, 244, 216, top, PER, n);
            self.hand(RX + 36, 64 + (sel - top) as i32 * 27, false);
            // The member, the place being changed in full, the rest small.
            let bx = RX + 248;
            self.hi.window(bx, 48, RW - 248, 216);
            self.hi.text_c(bx + (RW - 248) / 2, 60, &c.name, WHITE);
            self.hi.rule(bx + 12, 80, RW - 272);
            let t = self.slot_word(w, slot);
            self.label_word(bx + 14, 90, &t);
            self.gear_name(bx + 18, 112, slot, c.gear[slot], WHITE);
            self.member(&c, "Default_00", bx + 10, 160);
            for (k, s) in (0..crate::rules::gear_slots(&self.d)).filter(|&s| s != slot).enumerate() {
                let t = if c.gear[s] == 0 { self.nothing_in(s) } else { crate::data::icon_of(self.d.name(c.gear[s])).1.to_string() };
                self.hi.text_s(bx + 84, 150 + k as i32 * 24, &t, 0xffc8ccf0, 1);
            }
            let mut t = c.clone();
            t.hold(&self.d, slot, opts[sel].0);
            if self.d.ways.screens == Screens::Four {
                let (a, b) = (c.stats4(&self.d), t.stats4(&self.d));
                self.stat_box4(&a, Some(&b));
            } else if self.d.ways.screens == Screens::Six {
                let (a, b) = (c.six_figures(&self.d), t.six_figures(&self.d));
                self.stat_box6(a, Some(b));
            } else {
                let after = t.stats(&self.d);
                self.stat_box(&now, Some(&after));
            }
            let on = opts[sel].0;
            let t = if on == 0 { String::new() } else { self.gear_about(on) };
            self.info_box(&t);
            let mut more = Vec::new();
            if self.d.ways.screens == Screens::Six && on != 0 {
                more.push((Key::X, self.own(226)));
            }
            self.bar_ok(&more);
            self.end_frame();
            if !more.is_empty() && self.hit(pad::AUTO) {
                self.move_sound();
                self.show_words = !self.show_words;
            }
            let nav = self.nav();
            self.roll(nav, &mut sel, n);
            if self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
            if self.hit(pad::OK) {
                self.se(903);
                self.put_on(w, slot, opts[sel].0);
                return;
            }
        }
    }
}
