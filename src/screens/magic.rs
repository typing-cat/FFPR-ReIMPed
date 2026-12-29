//! The magic pages of FFI to FFV: by levels and charges, or by MP.
use super::menu::MAGIC;
use crate::data::ways::Screens;
use crate::device::platform as pad;
use crate::draw::gfx::{self, CYAN, GREY, WHITE, YELLOW};
use crate::game::ui::{RW, RX};
use crate::game::Game;
use crate::rules::*;
use crate::script::Flow;

impl Game {
    pub(super) fn magic_menu(&mut self) -> Flow {
        if self.d.ways.screens == Screens::Six {
            return self.six_abilities();
        }
        if self.mp_game() {
            return self.magic_mp();
        }
        let Some(mut w) = self.pick_member(MAGIC, None) else { return Flow::Go };
        let mut sel = 0;
        loop {
            self.screen = "magic";
            let c = self.s.party[w].clone();
            // Eight levels, each with its charges and three places.
            let mut top = 0usize;
            let pick = loop {
                let row = sel / 3;
                top = top.min(row).max((row + 1).saturating_sub(4));
                self.backdrop();
                self.left_column(MAGIC, true);
                self.member_head(w);
                self.hi.window(RX, 48, RW, 308);
                for l in top..(top + 4).min(8) {
                    let y = 58 + (l - top) as i32 * 73;
                    if l > top {
                        self.hi.rule(RX + 12, y - 4, RW - 34);
                    }
                    let t = format!("{}{}", self.t(52), l + 1);
                    self.hi.text(RX + 16, y + 6, &t, CYAN);
                    self.hi.text(RX + 80, y + 6, &format!("{}/{}", c.charges[l], c.max_charges[l]), WHITE);
                    for k in 0..3usize {
                        let (x, yy) = (RX + 44 + k as i32 * 136, y + 36);
                        let s = c.spells[l][k];
                        let on = sel == l * 3 + k;
                        if s == 0 {
                            self.hi.text(x, yy, "-", if on { YELLOW } else { GREY });
                        } else {
                            let ok = self.d.i("ability", s, "menu_function_group_id") > 0 && c.charges[l] > 0;
                            let content = self.d.content_of_ability(s);
                            self.row_name(
                                x,
                                yy,
                                content,
                                if on {
                                    YELLOW
                                } else if ok {
                                    WHITE
                                } else {
                                    GREY
                                },
                            );
                        }
                        if on {
                            self.hand(x - 4, yy, false);
                        }
                    }
                }
                self.scroll_marks(RX, 48, RW, 308, top, 4, 8);
                let s = c.spells[sel / 3][sel % 3];
                let t = if s == 0 { String::new() } else { self.d.info(self.d.content_of_ability(s)).to_string() };
                self.info_box(&t);
                self.bar_ok(&[]);
                self.end_frame();
                let nav = self.nav();
                if nav & pad::DIRS != 0 {
                    self.move_sound();
                }
                if nav & pad::UP != 0 {
                    sel = (sel + 21) % 24;
                }
                if nav & pad::DOWN != 0 {
                    sel = (sel + 3) % 24;
                }
                if nav & pad::LEFT != 0 {
                    sel = sel / 3 * 3 + (sel + 2) % 3;
                }
                if nav & pad::RIGHT != 0 {
                    sel = sel / 3 * 3 + (sel + 1) % 3;
                }
                if let Some(n) = self.turn_member(w) {
                    w = n;
                    break None;
                }
                if self.hit(pad::BACK) {
                    self.back_sound();
                    return Flow::Go;
                }
                if self.hit(pad::OK) {
                    if s == 0 {
                        self.no_sound();
                        continue;
                    }
                    self.ok_sound();
                    break Some((s, sel / 3));
                }
            };
            let Some((s, l)) = pick else { continue };
            let fg = self.d.i("ability", s, "menu_function_group_id");
            if fg == 0 || c.charges[l] == 0 || c.cond.contains(&SILENCE()) {
                // Unused spells can be forgotten to make room.
                let q = self.d.sys(64).to_string();
                if fg == 0 && self.ask_over(&q, false) {
                    for x in self.s.party[w].spells[l].iter_mut() {
                        if *x == s {
                            *x = 0;
                        }
                    }
                }
                continue;
            }
            let f = self.d.functions(fg);
            if let Some(f) = f.first().filter(|f| f[0] == 28) {
                // Teleport and Exit, inside dungeons only.
                let inside = !self.d.is_world(self.s.at.map) && !self.s.telepo.is_empty();
                if !inside {
                    self.no_sound();
                    continue;
                }
                self.s.party[w].charges[l] -= 1;
                let name = if f[1] == 850 { "sc_tp_42" } else { "sc_dtp_47" };
                self.screen = "field";
                let map = self.s.at.map;
                return self.run_script(name, map);
            }
            let range = self.d.i("ability", s, "menu_renge_id");
            let power = self.d.i("ability", s, "standard_value");
            let t = if range == 2 { Some(9) } else { self.pick_member(MAGIC, Some(w)) };
            if let Some(t) = t {
                if self.field_effect(fg, power, w, t) {
                    self.s.party[w].charges[l] -= 1;
                    self.se(self.d.i("ability", s, "menu_se_asset_id").max(932));
                } else {
                    self.no_sound();
                }
            }
        }
    }
    /// Magic paid for with MP (FFII to FFVI): the member's spells with what
    /// each costs, or "Cannot use magic." for those who have none.
    pub(super) fn magic_mp(&mut self) -> Flow {
        let Some(mut w) = self.pick_member(MAGIC, None) else { return Flow::Go };
        const COLS: usize = 2;
        const PER: usize = 9;
        let mut sel = 0usize;
        loop {
            self.screen = "magic";
            let c = self.s.party[w].clone();
            // FFV: the spells the member's job and set abilities let them
            // cast (White Magic Lv. 2 shows white spells to level 2 …).
            let spells: Vec<i32> =
                if self.d.ways.jobs { c.known.iter().copied().filter(|&a| crate::screens::jobs::can_cast(&self.d, &c, a)).collect() } else { c.known.clone() };
            let n = spells.len();
            sel = sel.min(n.saturating_sub(1));
            let row = sel / COLS;
            let top = row.saturating_sub(PER - 1);
            self.backdrop();
            self.left_column(MAGIC, true);
            // The kind of magic, and the member with their points.
            let words = self.d.ways.magic_words;
            self.hi.window(RX, 8, 150, 72);
            let t = self.own(words[0]);
            if words[3] > 0 {
                // FFII: Use and Forget, one under the other.
                self.hi.text(RX + 40, 20, &t, if n == 0 { GREY } else { WHITE });
                let f = self.own(words[3]);
                self.hi.text(RX + 40, 44, &f, if n == 0 { GREY } else { WHITE });
                self.hand(RX + 36, 20, n > 0);
            } else {
                self.hi.text(RX + 40, 34, &t, if n == 0 { GREY } else { WHITE });
                self.hand(RX + 36, 34, n > 0);
            }
            let bx = RX + 154;
            self.hi.window(bx, 8, RW - 154, 72);
            let (name, job) = (c.name.clone(), self.job_name(c.job));
            let mid = bx + (RW - 154) / 2;
            self.hi.text(mid - gfx::text_w(&name) / 2 - 30, 18, &name, WHITE);
            if !self.d.ways.no_levels {
                self.hi.text_s(mid - gfx::text_w(&name) / 2 - 22 + gfx::text_w(&name), 23, &job, 0xffc8ccf0, 1);
            }
            self.hi.tri(bx + 14, 25, 6, 3, WHITE);
            self.hi.tri(bx + RW - 154 - 14, 25, 6, 1, WHITE);
            let mp = self.own(words[1]);
            self.hi.text(bx + 60, 48, &mp, CYAN);
            self.hi.text_r(bx + 180, 48, &c.mp.to_string(), WHITE);
            self.hi.text(bx + 184, 48, "/", WHITE);
            self.hi.text_r(bx + 250, 48, &c.mmp.to_string(), WHITE);
            self.hi.window(RX, 84, RW, 272);
            if n == 0 {
                let t = self.own(words[2]);
                self.hi.text_c(RX + RW / 2, 210, &t, WHITE);
            }
            for (k, &a) in spells.iter().enumerate().skip(top * COLS).take(PER * COLS) {
                let (x, y) = (RX + 36 + (k % COLS) as i32 * 210, 98 + (k / COLS - top) as i32 * 28);
                let cost = c.mp_cost(&self.d, self.d.i("ability", a, "use_value"));
                let ok = self.d.i("ability", a, "menu_function_group_id") > 0 && c.mp >= cost;
                let col = if k == sel {
                    YELLOW
                } else if ok {
                    WHITE
                } else {
                    GREY
                };
                let content = self.d.content_of_ability(a);
                self.row_name(x, y, content, col);
                self.hi.text_r(x + 186, y, &cost.to_string(), col);
                if k == sel {
                    self.hand(x - 4, y, false);
                }
            }
            self.scroll_marks(RX, 84, RW, 272, top, PER, n.div_ceil(COLS));
            let t = spells.get(sel).map_or(String::new(), |&a| self.d.info(self.d.content_of_ability(a)).to_string());
            self.info_box(&t);
            self.bar_ok(&[]);
            self.end_frame();
            if let Some(m) = self.turn_member(w) {
                w = m;
                continue;
            }
            let nav = self.nav();
            if n > 0 && nav & pad::DIRS != 0 {
                self.move_sound();
                if nav & pad::UP != 0 {
                    sel = (sel + n.div_ceil(COLS) * COLS - COLS) % (n.div_ceil(COLS) * COLS);
                }
                if nav & pad::DOWN != 0 {
                    sel = (sel + COLS) % (n.div_ceil(COLS) * COLS);
                }
                if nav & (pad::LEFT | pad::RIGHT) != 0 {
                    sel ^= 1;
                }
                sel = sel.min(n - 1);
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return Flow::Go;
            }
            if self.hit(pad::OK) {
                let Some(&a) = spells.get(sel) else {
                    self.no_sound();
                    continue;
                };
                let fg = self.d.i("ability", a, "menu_function_group_id");
                let cost = c.mp_cost(&self.d, self.d.i("ability", a, "use_value"));
                if fg == 0 || c.mp < cost || c.cond.contains(&SILENCE()) {
                    self.no_sound();
                    continue;
                }
                self.ok_sound();
                let range = self.d.i("ability", a, "menu_renge_id");
                let power = self.d.i("ability", a, "standard_value");
                let t = if range == 2 { Some(9) } else { self.pick_member(MAGIC, Some(w)) };
                if let Some(t) = t {
                    if self.field_effect(fg, power, w, t) {
                        self.s.party[w].mp -= cost;
                        self.se(self.d.i("ability", a, "menu_se_asset_id").max(932));
                    } else {
                        self.no_sound();
                    }
                }
            }
        }
    }
}
