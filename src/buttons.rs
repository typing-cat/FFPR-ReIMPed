//! Which button does what, and the pages that change it: Gamepad Settings,
//! Keyboard Settings and their lists of all controls (`ConfigKeysSettingController`;
//! case `button-pages`).

use crate::game::Game;
use crate::gfx::{CYAN, WHITE, YELLOW};
use crate::platform as pad;
use crate::ui::{Key, RW, RX};
use serde::{Deserialize, Serialize};

/// What a button or key stands for; the first four are also the pad's A, B, X
/// and Y, in SDL's order.
const DEEDS: [(u32, u32); 16] = [
    (pad::OK, 40),
    (pad::BACK, 42),
    (pad::AUTO | pad::MAP, 20),
    (pad::MENU, 43),
    (pad::UP, 26),
    (pad::DOWN, 22),
    (pad::LEFT, 4),
    (pad::RIGHT, 7),
    (pad::PGUP, 31),
    (pad::PGDN, 32),
    (pad::PGUP, 29),
    (pad::PGDN | pad::PAUSE, 27),
    (pad::MINI | pad::HALT, 44),
    (pad::WALKRUN, 58),
    (pad::FIGHTS, 60),
    (pad::PAGE, 61),
];
/// The deeds' places in `DEEDS`, as the pages list them.
const ORDER: [usize; 16] = [0, 1, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
/// Keys that always work, unless they were given another task: the arrows,
/// Shift, Escape, the pad's Enter, Page Up and Page Down, Android's Back.
const ALSO: [(u32, u32); 11] = [
    (82, pad::UP),
    (81, pad::DOWN),
    (80, pad::LEFT),
    (79, pad::RIGHT),
    (88, pad::OK),
    (225, pad::BACK),
    (229, pad::BACK),
    (41, pad::BACK),
    (75, pad::PGUP),
    (78, pad::PGDN),
    (270, pad::BACK),
];

const ESCAPE: u32 = 41;

/// The buttons as the player set them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Binds {
    /// The pad button (SDL's number, 0 to 3) for each of the first four deeds.
    pub pad: Vec<u32>,
    /// The key (SDL's scancode) for each deed.
    pub keys: Vec<u32>,
}
impl Default for Binds {
    fn default() -> Self {
        Binds { pad: vec![0, 1, 2, 3], keys: DEEDS.map(|d| d.1).to_vec() }
    }
}
impl Binds {
    /// What was read from a file, or the usual where that makes no sense.
    pub fn sound(&self) -> Binds {
        let once = |l: &[u32]| (1..l.len()).all(|i| !l[..i].contains(&l[i]));
        let usual = Binds::default();
        let pad = self.pad.len() == 4 && once(&self.pad) && self.pad.iter().all(|&b| b < 4);
        // A file from before a deed was added: it gets its usual key, or one
        // that is free.
        let mut own = self.keys.clone();
        while (15..DEEDS.len()).contains(&own.len()) {
            let Some(k) = std::iter::once(DEEDS[own.len()].1).chain(58..=67).find(|k| !own.contains(k)) else { break };
            own.push(k);
        }
        let keys = own.len() == DEEDS.len() && once(&own) && own.iter().all(|&k| name(k).is_some());
        Binds { pad: if pad { self.pad.clone() } else { usual.pad }, keys: if keys { own } else { usual.keys } }
    }
    pub fn key(&self, code: u32) -> Option<u32> {
        let set = self.keys.iter().position(|&k| k == code).map(|i| DEEDS[i].0);
        set.or_else(|| ALSO.iter().find(|a| a.0 == code).map(|a| a.1))
    }
    /// One of the pad's four lettered buttons.
    pub fn letter(&self, button: u32) -> u32 {
        self.pad.iter().position(|&b| b == button).map_or(0, |i| DEEDS[i].0)
    }
    /// The letter on the pad's button for a deed.
    pub fn letter_of(&self, deed: usize) -> &'static str {
        ["A", "B", "X", "Y"][self.pad[deed] as usize & 3]
    }
    pub fn key_of(&self, deed: usize) -> String {
        name(self.keys[deed]).unwrap_or_default()
    }
    /// Gives a deed another button; whatever had it takes the old one
    /// (`KeyConfigSetting.SwitchGamePadKeyAssign`, `SwitchKeyAssign`).
    fn give(list: &mut [u32], deed: usize, code: u32) {
        let old = std::mem::replace(&mut list[deed], code);
        if let Some(i) = (0..list.len()).find(|&i| i != deed && list[i] == code) {
            list[i] = old;
        }
    }
}

/// What stands on a key; `None` for those that can't be given a task.
fn name(code: u32) -> Option<String> {
    Some(match code {
        4..=29 => ((b'A' + (code - 4) as u8) as char).to_string(),
        30..=38 => (code - 29).to_string(),
        39 => "0".into(),
        58..=69 => format!("F{}", code - 57),
        _ => match code {
            40 => "Enter",
            42 => "Backspace",
            43 => "Tab",
            44 => "Space",
            45 => "-",
            46 => "=",
            47 => "[",
            48 => "]",
            51 => ";",
            52 => "'",
            53 => "`",
            54 => ",",
            55 => ".",
            56 => "/",
            224 => "Ctrl",
            225 => "Shift",
            226 => "Alt",
            228 => "R Ctrl",
            229 => "R Shift",
            230 => "R Alt",
            _ => return None,
        }
        .into(),
    })
}

/// A sign beside a line.
#[derive(Clone)]
enum Sign {
    Cap(Key),
    Text(String),
}
#[derive(Clone)]
enum Line {
    Head(String),
    /// A deed: its words, its sign and its place in `DEEDS`.
    Deed(Vec<String>, Sign, usize),
    /// Everything back to the usual.
    Restore,
    /// The list of all controls.
    Controls,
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
        const Y0: i32 = 48;
        const TALL: i32 = 384;
        let title = self.d.msg(if keyboard { "MSG_CFG_INF_28" } else { "MSG_CFG_INF_18" }).to_string();
        let height = |l: &Line| match l {
            Line::Deed(w, ..) => 16 + 18 * w.len() as i32,
            _ => 34,
        };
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
                        left -= height(l);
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
                let ink = if k == sel && !all { YELLOW } else { WHITE };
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
                        self.hi.fill(RX + 30, y + height(l) - 9, RW - 60, 1, 0xff8890c0);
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
                if k == sel && !all {
                    self.hand(RX + 40, y, waits);
                    if waits {
                        self.hand(RX + 338, y, false);
                    }
                }
                y += height(l);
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
                let b = &mut self.p.binds;
                Binds::give(if is_key { &mut b.keys[..] } else { &mut b.pad[..] }, deed, code);
                self.settings.binds = b.clone();
                crate::save::save_options(&self.dirs.saves, &self.settings);
                // (what is still held has another task now)
                self.p.let_go();
                self.ok_sound();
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
                            let usual = Binds::default();
                            let b = &mut self.p.binds;
                            if keyboard {
                                b.keys = usual.keys
                            } else {
                                b.pad = usual.pad
                            }
                            self.settings.binds = b.clone();
                            crate::save::save_options(&self.dirs.saves, &self.settings);
                            self.p.let_go();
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_button_given_away_takes_the_old_one() {
        let mut b = Binds::default();
        Binds::give(&mut b.pad, 0, 1);
        assert_eq!(b.pad, [1, 0, 2, 3]);
        assert_eq!((b.letter(1), b.letter(0)), (pad::OK, pad::BACK));
        // A free key just replaces the old one; an arrow gives way to nothing.
        Binds::give(&mut b.keys, 3, 16);
        assert_eq!((b.key(16), b.key(43), b.key(82)), (Some(pad::MENU), None, Some(pad::UP)));
        assert_eq!(b.sound(), b);
        // One saved before the last deed was added keeps its keys.
        let old = Binds { keys: b.keys[..15].to_vec(), ..b.clone() };
        assert_eq!(old.sound(), b);
        assert_eq!(Binds { pad: vec![9; 4], keys: vec![1] }.sound(), Binds::default());
        Binds::give(&mut b.keys, 0, 0);
        assert_eq!(b.key(88), Some(pad::OK));
    }
}
