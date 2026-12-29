//! Which button does what, and the pages that change it: Gamepad Settings,
//! Keyboard Settings and their lists of all controls (`ConfigKeysSettingController`;
//! case `button-pages`).

use crate::device::binds::{name, Binds};
use crate::device::platform as pad;
use crate::draw::gfx::{CYAN, WHITE, YELLOW};
use crate::game::ui::{Key, RW, RX};
use crate::game::Game;

/// The deeds' places in `binds::DEEDS`, as the pages list them.
const ORDER: [usize; 16] = [0, 1, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

const ESCAPE: u32 = 41;

/// A sign beside a line.
#[derive(Clone)]
enum Sign {
    Cap(Key),
    Text(String),
}
#[derive(Clone)]
enum Line {
    Head(String),
    /// A deed: its words, its sign and its place in `binds::DEEDS`.
    Deed(Vec<String>, Sign, usize),
    /// Everything back to the usual.
    Restore,
    /// The list of all controls.
    Controls,
}

/// Where the list stands.
const Y0: i32 = 48;
const TALL: i32 = 384;
fn line_height(l: &Line) -> i32 {
    match l {
        Line::Deed(w, ..) => 16 + 18 * w.len() as i32,
        _ => 34,
    }
}
impl Game {
    fn deed_words(&self, deed: usize) -> Vec<String> {
        let cf = |n: i32| self.d.msg(&format!("MSG_CFG_INF_{n}")).to_string();
        let cs = |n: i32| self.d.msg(&format!("MSG_SYSTEM_CS_0_{n:03}")).to_string();
        match deed {
            0 => vec![cf(19)],
            1 => vec![self.t(126), cf(110)],
            2 => vec![cf(114), cf(113)],
            3 => vec![cf(21)],
            4..=7 => vec![cf([29, 30, 31, 32][deed - 4])],
            8 | 9 => vec![cf(17 + deed as i32)],
            10 => vec![cf(23)],
            11 => vec![cf(24), cs(36)],
            12 => vec![cf(115)],
            13 => vec![cs(24)],
            14 => vec![cs(23)],
            _ => vec!["2nd Display: Menu/Map".into()],
        }
    }
    fn button_lines(&self, keyboard: bool, all: bool) -> Vec<Line> {
        let mut v = Vec::new();
        if keyboard {
            // (named 135 in the first games)
            let word = [145, 135].map(|n| self.d.msg(&format!("MSG_CFG_INF_{n}")).to_string()).into_iter().find(|t| t == "Keyboard");
            v.extend(word.map(Line::Head));
            v.extend(ORDER.map(|i| Line::Deed(self.deed_words(i), Sign::Text(self.p.binds.key_of(i)), i)));
        } else {
            let caps = [Key::Ok, Key::Back, Key::X, Key::Menu];
            v.extend(ORDER[..4].iter().map(|&i| Line::Deed(self.deed_words(i), Sign::Cap(caps[i]), i)));
            if all {
                v.push(Line::Deed(vec![self.t(287)], Sign::Cap(Key::Dirs), 4));
                for (i, t) in [(8, "LB"), (9, "RB"), (10, "LT"), (11, "RT"), (12, "SELECT"), (15, "RS")] {
                    v.push(Line::Deed(self.deed_words(i), Sign::Text(t.into()), i));
                }
            }
        }
        if !all {
            v.extend([Line::Restore, Line::Controls]);
        }
        v
    }
    /// Gamepad Settings or Keyboard Settings; `all`: the list behind it.
    pub fn button_page(&mut self, keyboard: bool, all: bool) {
        self.screen = "buttons";
        let title = self.d.msg(if keyboard { "MSG_CFG_INF_28" } else { "MSG_CFG_INF_18" }).to_string();
        let can = |l: &Line| !matches!(l, Line::Head(_));
        let (mut sel, mut top) = (0usize, 0usize);
        // The deed that waits for its new button.
        let mut waits = false;
        loop {
            let lines = self.button_lines(keyboard, all);
            let n = lines.len();
            let fits = |from: usize| {
                let mut left = TALL - 16;
                lines[from..]
                    .iter()
                    .take_while(|&l| {
                        left -= line_height(l);
                        left >= 0
                    })
                    .count()
            };
            if !can(&lines[sel]) {
                sel += 1;
            }
            if !all {
                // (the heading above the first line stays in sight)
                top = if sel <= 1 { 0 } else { top.min(sel) };
                while top + fits(top) <= sel {
                    top += 1;
                }
            }
            let per = fits(top);
            self.backdrop();
            self.page_side();
            self.hi.window(RX, 8, RW, 36);
            self.hi.text_c(RX + RW / 2, 19, &title, WHITE);
            self.hi.window(RX, Y0, RW, TALL);
            let mut y = Y0 + 14;
            for (k, l) in lines.iter().enumerate().skip(top).take(per) {
                self.button_line(l, y, (k == sel && !all, waits), keyboard, all);
                y += line_height(l);
            }
            self.scroll_marks(RX, Y0, RW, TALL, top, per, n);
            let mut keys = vec![];
            if !waits {
                if self.in_menu {
                    keys.push((Key::Menu, self.t(105)));
                }
                if !all {
                    keys.push((Key::Ok, self.t(184)));
                }
                keys.push((Key::Back, self.t(2)));
            }
            self.bar(&keys);
            // (a button that is given a task doesn't do its old one)
            self.p.listens = waits;
            self.end_frame();
            if self.p.quit {
                self.p.listens = false;
                return;
            }
            if waits {
                let Some((is_key, code)) = self.p.heard.take() else { continue };
                let Line::Deed(_, _, deed) = lines[sel] else { continue };
                // The other device's buttons and Escape call it off: whoever
                // has no keyboard couldn't get away otherwise.
                if is_key != keyboard || is_key && code == ESCAPE {
                    self.back_sound();
                    waits = false;
                    self.p.listens = false;
                    continue;
                }
                if is_key && name(code).is_none() || !is_key && code > 3 {
                    continue;
                }
                self.give_button(is_key, deed, code);
                waits = false;
                self.p.listens = false;
                continue;
            }
            let nav = self.nav();
            let was = (sel, top);
            if all {
                if nav & pad::UP != 0 {
                    top = top.saturating_sub(1);
                } else if nav & pad::DOWN != 0 && top + per < n {
                    top += 1;
                }
            } else if nav & pad::UP != 0 {
                sel = (0..sel).rev().find(|&i| can(&lines[i])).unwrap_or(sel);
            } else if nav & pad::DOWN != 0 {
                sel = (sel + 1).min(n - 1);
            }
            if was != (sel, top) {
                self.move_sound();
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
            if !all && self.hit(pad::OK) {
                self.ok_sound();
                match lines[sel] {
                    Line::Deed(..) => {
                        waits = true;
                        self.p.heard = None;
                    }
                    Line::Restore => {
                        let q = self.d.msg(if keyboard { "MSG_CFG_INF_109" } else { "MSG_CFG_INF_108" }).to_string();
                        if self.ask_over(&q, true) {
                            self.usual_buttons(keyboard);
                        }
                    }
                    Line::Controls => {
                        self.button_page(keyboard, true);
                        if self.shut_menu > 0 {
                            return;
                        }
                    }
                    Line::Head(_) => {}
                }
            }
        }
    }
    /// One line of the page; `on`: the hand is there, and whether it waits for a button.
    fn button_line(&mut self, l: &Line, y: i32, (on, waits): (bool, bool), keyboard: bool, all: bool) {
        let ink = if on { YELLOW } else { WHITE };
        match l {
            Line::Head(t) => {
                self.hi.text(RX + 14, y, t, CYAN);
            }
            Line::Deed(words, sign, _) => {
                let x = if all { RX + 110 } else { RX + 44 };
                for (i, t) in words.iter().enumerate() {
                    self.hi.text(x, y + 18 * i as i32, t, ink);
                }
                let mid = if all { RX + 62 } else { RX + 372 };
                let w = self.sign(sign, 0, -100);
                self.sign(sign, mid - w / 2, y - 3);
                self.hi.fill(RX + 30, y + line_height(l) - 9, RW - 60, 1, 0xff8890c0);
            }
            Line::Restore => {
                let t = self.t(131);
                self.hi.text(RX + 44, y, &t, ink);
            }
            Line::Controls => {
                let t = self.d.msg(if keyboard { "MSG_CFG_INF_34" } else { "MSG_CFG_INF_33" }).to_string();
                self.hi.text(RX + 44, y, &t, ink);
            }
        }
        if on {
            self.hand(RX + 40, y, waits);
            if waits {
                self.hand(RX + 338, y, false);
            }
        }
    }
    fn give_button(&mut self, is_key: bool, deed: usize, code: u32) {
        let b = &mut self.p.binds;
        Binds::give(if is_key { &mut b.keys[..] } else { &mut b.pad[..] }, deed, code);
        self.settings.binds = b.clone();
        crate::screens::save::save_options(&self.dirs.saves, &self.settings);
        // (what is still held has another task now)
        self.p.let_go();
        self.ok_sound();
    }
    fn usual_buttons(&mut self, keyboard: bool) {
        let usual = Binds::default();
        let b = &mut self.p.binds;
        if keyboard {
            b.keys = usual.keys
        } else {
            b.pad = usual.pad
        }
        self.settings.binds = b.clone();
        crate::screens::save::save_options(&self.dirs.saves, &self.settings);
        self.p.let_go();
    }
    fn sign(&mut self, s: &Sign, x: i32, y: i32) -> i32 {
        match s {
            Sign::Cap(k) => {
                // (the pad's sign, also when the keyboard is in use)
                let was = std::mem::replace(&mut self.p.pad_used, true);
                let w = self.key_cap(*k, x, y);
                self.p.pad_used = was;
                w
            }
            Sign::Text(t) => {
                let dark = matches!(t.as_str(), "LB" | "RB" | "LT" | "RT" | "SELECT" | "RS");
                self.cap(x, y, t, dark)
            }
        }
    }
}
