//! The status pages of FFI to FFV.
use super::menu::{percent, STATUS};
use crate::data::ways::Screens;
use crate::device::platform as pad;
use crate::draw::gfx::{CYAN, WHITE};
use crate::game::ui::{Key, RW, RX};
use crate::game::Game;
use crate::rules::*;

impl Game {
    pub(super) fn status(&mut self, start: usize) {
        if self.d.ways.screens == Screens::Six {
            return self.six_status(start);
        }
        if self.d.ways.screens == Screens::Four {
            return self.status4(start);
        }
        let mut w = start;
        self.screen = "status";
        loop {
            self.backdrop();
            self.left_column(STATUS, true);
            let c = self.s.party[w].clone();
            let st = c.stats(&self.d);
            self.member_head(w);
            self.hi.window(RX, 48, RW, 388);
            self.member(&c, if c.hp == 0 { "Down_00" } else { "Default_00" }, RX + 24, 62);
            self.signs(&c, RX + 24, 134);
            let (l, h, m) = (self.t(52), self.t(53), self.t(283));
            self.pair(RX + 120, 64, 110, &l, &c.lv.to_string());
            self.pair(RX + 246, 64, 180, &h, &format!("{} / {}", c.hp, c.mhp));
            self.hi.text(RX + 120, 90, &m, CYAN);
            for l in 0..8 {
                self.hi.text_r(RX + 208 + (l % 4) * 73, 90 + l / 4 * 24, &format!("{}/{}", c.charges[l as usize], c.max_charges[l as usize]), WHITE);
            }
            let rows = [(77, c.exp), (78, c.next_exp(&self.d))];
            for (k, (t, n)) in rows.into_iter().enumerate() {
                let t = self.t(t);
                self.pair(RX + 120, 144 + k as i32 * 24, 306, &t, &n.to_string());
            }
            self.hi.rule(RX + 14, 194, RW - 28);
            let left = [(79, c.str_), (80, c.agi), (81, c.int), (82, c.vit), (83, c.luck)];
            let right = [(84, st.atk, ""), (85, percent(st.acc), " %"), (86, st.def, ""), (87, percent(st.eva), " %"), (235, st.meva, "")];
            self.hi.fill(RX + RW / 2, 204, 1, 118, 0xffd8dcf0);
            for k in 0..5usize {
                let y = 206 + k as i32 * 24;
                let (a, b) = (self.t(left[k].0), self.t(right[k].0));
                self.pair(RX + 20, y, RW / 2 - 36, &a, &left[k].1.to_string());
                self.pair(RX + RW / 2 + 16, y, RW / 2 - 32, &b, &format!("{}{}", right[k].1, right[k].2));
            }
            self.hi.rule(RX + 14, 328, RW - 28);
            for s in 0..crate::rules::gear_slots(&self.d) {
                let (x, y) = (RX + 20 + (s as i32 % 2) * (RW / 2), 340 + (s as i32 / 2) * 30);
                self.gear_name(x, y, s, c.gear[s], WHITE);
            }
            self.bar_ok(&[]);
            self.end_frame();
            if let Some(n) = self.turn_member(w) {
                w = n;
                continue;
            }
            if self.hit(pad::OK) || self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
        }
    }
    /// FFIV's numbers under the equipment: attack, defence and magic
    /// defence, then accuracy, evasion and magic evasion.
    pub(super) fn stat_box4(&mut self, now: &Stats4, new: Option<&Stats4>) {
        self.hi.window(RX, 266, RW, 92);
        let n = new.unwrap_or(now);
        let v = [
            (180, now.atk, n.atk, ""),
            (182, now.def, n.def, ""),
            (184, now.mdef, n.mdef, ""),
            (181, now.acc, n.acc, " %"),
            (183, now.eva, n.eva, " %"),
            (185, now.meva, n.meva, " %"),
        ];
        self.hi.fill(RX + RW / 2, 278, 1, 68, 0xffd8dcf0);
        for (k, (t, a, b, unit)) in v.into_iter().enumerate() {
            let (x, y) = (RX + 16 + (k as i32 / 3) * (RW / 2), 276 + (k as i32 % 3) * 26);
            let t = self.own(t);
            if new.is_none() {
                self.hi.text(x, y, &t, CYAN);
                self.hi.text_r(x + 196, y, &format!("{a}{unit}"), WHITE);
                continue;
            }
            self.hi.text(x, y, &t, CYAN);
            self.was_and_is((x, y), (a, b), unit);
        }
    }
    /// FFIV's status page: the face, level and points, the five numbers and
    /// what they make, the commands, and the experience.
    pub(super) fn status4(&mut self, start: usize) {
        let mut w = start;
        self.screen = "status";
        loop {
            self.backdrop();
            self.left_column(STATUS, true);
            let c = self.s.party[w].clone();
            let st = c.stats4(&self.d);
            self.member_head(w);
            self.hi.window(RX, 48, RW, 388);
            if !self.face(c.cid, RX + 120, 56, 64) {
                self.member(&c, "Default_00", RX + 136, 56);
            }
            self.signs(&c, RX + 20, 64);
            let lv = self.own(145);
            self.hi.text(RX + 98, 124, &lv, CYAN);
            self.hi.text_r(RX + 206, 124, &c.lv.to_string(), WHITE);
            let x = RX + 230;
            for (k, (t, a, b)) in [(146, c.hp, c.mhp), (147, c.mp, c.mmp)].into_iter().enumerate() {
                let (y, t) = (64 + k as i32 * 26, self.own(t));
                self.hi.text(x, y, &t, CYAN);
                self.hi.text_r(x + 120, y, &a.to_string(), WHITE);
                self.hi.text(x + 124, y, "/", WHITE);
                self.hi.text_r(x + 190, y, &b.to_string(), WHITE);
            }
            let hand = self.own(185 + c.hand(&self.d).clamp(1, 3));
            self.hi.text(x, 124, &hand, CYAN);
            self.hi.rule(RX + 14, 150, RW - 28);
            // The five numbers and what they make.
            let rows: [(i32, Option<i32>, i32, bool); 11] = [
                (175, None, st.str_, false),
                (176, None, st.agi, false),
                (177, None, st.vit, false),
                (178, None, st.int, false),
                (179, None, st.spi, false),
                (180, Some(st.atk_x), st.atk, false),
                (181, None, st.acc, true),
                (182, Some(st.def_x), st.def, false),
                (183, None, st.eva, true),
                (184, Some(st.mdef_x), st.mdef, false),
                (185, None, st.meva, true),
            ];
            for (k, (t, times, v, pc)) in rows.into_iter().enumerate() {
                let y = 158 + k as i32 * 24;
                let t = self.own(t);
                self.hi.text(RX + 16, y, &t, CYAN);
                if let Some(n) = times {
                    self.hi.text_r(RX + 186, y, &n.to_string(), WHITE);
                    self.hi.text_s(RX + 190, y + 5, "x", WHITE, 1);
                }
                self.hi.text_r(RX + 232, y, &v.to_string(), WHITE);
                if pc {
                    self.hi.text_s(RX + 236, y + 5, "%", WHITE, 1);
                }
            }
            self.hi.fill(RX + 250, 158, 1, 266, 0xffd8dcf0);
            // The commands this member has in battle.
            let t = self.own(190);
            self.hi.text(RX + 260, 158, &t, CYAN);
            let mut y = 182;
            for k in 1..=6 {
                let cmd = self.d.i("character_status", c.cid, &format!("command_id{k}"));
                if cmd <= 0 {
                    continue;
                }
                let t = crate::data::strip(self.d.msg(self.d.s("command", cmd, "mes_id_name")));
                self.hi.text(RX + 276, y, &t, WHITE);
                y += 24;
            }
            self.hi.rule(RX + 260, 318, RW - 274);
            let (e, n) = (self.own(173), self.own(174));
            self.pair(RX + 260, 328, RW - 274, &e, &c.exp.to_string());
            self.pair(RX + 260, 352, RW - 274, &n, &c.next_exp(&self.d).to_string());
            self.bar(&[(Key::Menu, self.t(105)), (Key::Back, self.t(2))]);
            self.end_frame();
            if let Some(n) = self.turn_member(w) {
                w = n;
                continue;
            }
            if self.hit(pad::OK) || self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
        }
    }
}
