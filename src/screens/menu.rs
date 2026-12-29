//! The main menu and everything opened from it, the pause menu and the map view.
use crate::data::ways::Screens;
use crate::data::Kind;
use crate::device::platform as pad;
use crate::draw::gfx::{self, CYAN, GREY, WHITE, YELLOW};
use crate::game::ui::{Key, RW, RX};
use crate::game::{Game, W};
use crate::rules::*;
use crate::script::Flow;

/// Where each command stands in the left column.
const ITEMS: usize = 0;
pub(super) const MAGIC: usize = 1;
pub(super) const EQUIP: usize = 2;
pub(super) const STATUS: usize = 3;
pub const ORDER: usize = 4;
/// The words for the five places gear goes, in the game's own numbers.
const SLOT_WORDS: [i32; 6] = [71, 72, 74, 73, 75, 75];

impl Game {
    // ---- main menu --------------------------------------------------------
    pub fn main_menu(&mut self) -> Flow {
        self.in_menu = true;
        self.go_below();
        let r = self.main_menu_in();
        self.come_back();
        (self.in_menu, self.shut_menu) = (false, 0);
        r
    }
    fn main_menu_in(&mut self) -> Flow {
        let mut sel = 0usize;
        loop {
            self.screen = "menu";
            let items = self.menu_words();
            self.backdrop();
            self.party_panel(None);
            self.left_column_row(sel, false);
            // The arrows' word is the menu's own name for the order entry.
            let order = items[self.menu_row(4)].0.clone();
            let b = [(Key::Menu, self.t(105)), (Key::Dirs, order), (Key::Ok, self.t(184)), (Key::Back, self.t(2))];
            self.bar(&b);
            self.end_frame();
            let nav = self.nav();
            self.roll(nav, &mut sel, items.len());
            if self.hit(pad::BACK) || self.hit(pad::MENU) {
                self.back_sound();
                self.screen = "field";
                return Flow::Go;
            }
            // Sideways goes straight to changing places.
            // (FFVI: to the right alone, where the faces are; case `formation`)
            let side = nav & if self.d.ways.screens == Screens::Six { pad::RIGHT } else { pad::LEFT | pad::RIGHT } != 0;
            if side || self.hit(pad::OK) {
                if side {
                    sel = self.menu_row(ORDER);
                }
                if !items[sel].1 {
                    self.no_sound();
                    continue;
                }
                self.ok_sound();
                // The hand is back at the top after any page (case `menu-hand`).
                let sel = std::mem::take(&mut sel);
                let mut r = Flow::Go;
                // FFII's Key Terms and FFIII's Jobs are rows of their own;
                // FFV's Jobs and Abilities are rows 3 and 4.
                if self.d.ways.jobs && matches!(sel, 3 | 4) {
                    if sel == 3 {
                        self.jobs_menu(sel);
                    } else {
                        self.abilities_menu(sel);
                    }
                    if self.shut_menu > 0 {
                        return Flow::Go;
                    }
                    continue;
                }
                let Some(pick) = self.menu_cmd(sel) else { continue };
                match pick {
                    ITEMS => r = self.items_menu(),
                    MAGIC => r = self.magic_menu(),
                    EQUIP => {
                        if let Some(w) = self.pick_member(pick, None) {
                            self.equip_menu(w);
                        }
                    }
                    STATUS => {
                        if let Some(w) = self.pick_member(pick, None) {
                            self.status(w);
                        }
                    }
                    ORDER => self.order(),
                    5 => {
                        if self.config() {
                            r = Flow::Title;
                        }
                    }
                    6 => {
                        if self.ask_quick() {
                            self.store(crate::screens::save::QUICK);
                        }
                    }
                    7 => {
                        self.save_screen(false);
                    }
                    _ => {
                        if let Some(s) = self.save_screen(true) {
                            self.s = s;
                            r = Flow::Reload;
                        }
                    }
                }
                if !matches!(r, Flow::Go) || self.shut_menu > 0 {
                    return r;
                }
            }
        }
    }
    /// The hand moves over the party while command `cmd` waits.
    pub fn pick_member(&mut self, cmd: usize, start: Option<usize>) -> Option<usize> {
        let row = self.menu_row(cmd);
        self.pick_member_row(row, start.filter(|_| cmd == ORDER), start)
    }
    /// The same beside any row of the menu; `from`: whom another is to change places with.
    pub fn pick_member_row(&mut self, row: usize, from: Option<usize>, start: Option<usize>) -> Option<usize> {
        let mut sel = start.unwrap_or(0);
        self.screen = "member";
        loop {
            self.backdrop();
            self.party_panel(Some((sel, false)));
            self.left_column_row(row, true);
            if let Some(a) = from.filter(|&a| a != sel) {
                let (x, y) = self.row_hand(a);
                self.hand(x, y, true);
            }
            self.bar_ok(&[]);
            self.end_frame();
            let nav = self.nav();
            let n = self.s.party.len();
            self.roll(nav, &mut sel, n);
            if self.hit(pad::OK) {
                self.ok_sound();
                return Some(sel);
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return None;
            }
        }
    }
    /// FFIV's Order: the hand goes over all five places, empty ones too;
    /// choosing two swaps whoever stands there, and left or right changes
    /// the formation (every place's front and back swap, as
    /// `CorpsId GetChangeCorpsId(CorpsId)` does in the original).
    fn order4(&mut self) {
        let places = self.places();
        let mut sel = places.first().copied().unwrap_or(2);
        let mut picked: Option<usize> = None;
        loop {
            self.screen = "order";
            self.backdrop();
            self.party_panel(None);
            self.left_column(ORDER, true);
            let places = self.places();
            let row = |s: usize| 14 + s as i32 * 78;
            // The chosen member's frame shows where changing the formation
            // would move their face.
            if let Some(_k) = places.iter().position(|&p| p == sel) {
                let y = row(sel) + 4;
                let (ax, dir) = if self.front(sel) { (RX + 20, 3) } else { (RX + 12 + crate::game::ui::FRAME_W - 8, 1) };
                self.hi.tri(ax, y + 33, 6, dir, 0xffc8d8ff);
            }
            if let Some(p) = picked {
                self.hand(RX + 12, row(p) + 30, true);
            }
            self.hand(RX + 12, row(sel) + 30, false);
            let b = [(Key::Menu, self.t(105)), (Key::Sides, self.own(333)), (Key::Ok, self.t(184)), (Key::Back, self.t(2))];
            self.bar(&b);
            self.end_frame();
            let nav = self.nav();
            self.roll(nav, &mut sel, 5);
            if nav & (pad::LEFT | pad::RIGHT) != 0 {
                let now: Vec<i32> = (0..5).map(|s| if self.front(s) { 2 } else { 1 }).collect();
                self.s.corps = now;
                self.se(903);
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                if picked.take().is_none() {
                    return;
                }
                continue;
            }
            if self.hit(pad::OK) {
                match picked {
                    None if places.contains(&sel) => {
                        self.ok_sound();
                        picked = Some(sel);
                    }
                    None => self.no_sound(),
                    Some(p) => {
                        self.ok_sound();
                        // Everyone keeps their place from now on.
                        for (k, &pl) in places.iter().enumerate() {
                            let to = if pl == p {
                                sel
                            } else if pl == sel {
                                p
                            } else {
                                pl
                            };
                            self.s.party[k].slot = Some(to as u8);
                        }
                        // The one standing highest leads on the map.
                        self.s.party.sort_by_key(|c| c.slot.unwrap_or(9));
                        self.rebuild_men();
                        picked = None;
                    }
                }
            }
        }
    }
    fn order(&mut self) {
        if self.d.ways.screens == Screens::Four {
            return self.order4();
        }
        if self.d.ways.screens == Screens::Six {
            return self.order6();
        }
        let mut at = None;
        while let Some(a) = self.pick_member(ORDER, at) {
            if let Some(b) = self.pick_member(ORDER, Some(a)) {
                self.s.party.swap(a, b);
                self.rebuild_men();
                at = Some(b);
            } else {
                at = Some(a);
            }
        }
    }

    /// The description box at the foot of the right-hand side.
    pub fn info_box(&mut self, t: &str) {
        self.hi.window(RX, 360, RW, 76);
        let lines = gfx::wrap(&t.replace('\n', " "), RW - 32);
        let (y, step) = if lines.len() > 2 { (370, 20) } else { (374, 26) };
        for (k, l) in lines.iter().take(3).enumerate() {
            self.hi.text(RX + 16, y + k as i32 * step, l, WHITE);
        }
    }

    /// FFIV's items: Use, Key Items and Sort along the top, the bag in two
    /// columns with "name : count" (owner's screenshot 20261222-204549).
    /// Returns the item chosen to use.
    fn items4(&mut self, tab: &mut usize, sel: &mut usize) -> Option<i32> {
        const PER: usize = 12;
        let mut inside = false;
        loop {
            self.screen = "items";
            let key = *tab == 1;
            let items: Vec<(i32, i32)> = self.s.items.iter().copied().filter(|&(c, _)| self.d.is_key_item(c) == key).collect();
            let n = items.len();
            *sel = (*sel).min(n.saturating_sub(1));
            let top = (*sel / 2).saturating_sub(PER - 1);
            self.backdrop();
            self.left_column(ITEMS, true);
            self.hi.window(RX, 8, RW - 100, 36);
            let words = self.item_words();
            for (k, w) in [words[0], words[1]].into_iter().enumerate() {
                let x = RX + 70 + k as i32 * 160;
                let t = self.own(w);
                self.hi.text(x, 19, &t, if k == *tab { YELLOW } else { WHITE });
            }
            self.hi.window(RX + RW - 96, 8, 96, 36);
            let t = self.own(words[2]);
            self.hi.text_c(
                RX + RW - 48,
                19,
                &t,
                if *tab == 2 {
                    YELLOW
                } else if n == 0 {
                    GREY
                } else {
                    WHITE
                },
            );
            let hx = if *tab == 2 { RX + RW - 78 } else { RX + 66 + *tab as i32 * 160 };
            self.hand(hx, 19, inside);
            self.hi.window(RX, 48, RW, 308);
            if n == 0 {
                let t = self.own(if key { words[4] } else { words[3] });
                // The originals write it in white.
                self.hi.text_c(RX + RW / 2, 194, &t, WHITE);
            }
            for (k, &(c, m)) in items.iter().enumerate().skip(top * 2).take(PER * 2) {
                let (x, y) = (RX + 40 + (k % 2) as i32 * 200, 62 + (k / 2 - top) as i32 * 24);
                let usable = matches!(self.d.kind(c), Kind::Item(v) if self.d.i("item", v, "menu_function_group_id") > 0);
                let col = if inside && k == *sel {
                    YELLOW
                } else if usable {
                    WHITE
                } else {
                    GREY
                };
                self.row_name(x, y, c, col);
                if !key {
                    self.hi.text(x + 150, y, ":", col);
                    self.hi.text_r(x + 172, y, &m.to_string(), col);
                }
                if inside && k == *sel {
                    self.hand(x - 4, y, false);
                }
            }
            self.scroll_marks(RX, 48, RW, 308, top, PER, n.div_ceil(2));
            let t = if inside { items.get(*sel).map_or(String::new(), |x| self.d.info(x.0).to_string()) } else { String::new() };
            self.info_box(&t);
            self.bar_ok(&[]);
            self.end_frame();
            let nav = self.nav();
            if !inside {
                if nav & (pad::LEFT | pad::RIGHT) != 0 {
                    self.move_sound();
                    *tab = if nav & pad::LEFT != 0 { (*tab + 2) % 3 } else { (*tab + 1) % 3 };
                    *sel = 0;
                }
                if self.hit(pad::BACK) {
                    self.back_sound();
                    return None;
                }
                if self.hit(pad::OK) || nav & pad::DOWN != 0 && *tab < 2 && n > 0 {
                    if *tab == 2 {
                        // Sort: the bag in the game's own order.
                        self.se(903);
                        let d = &self.d;
                        let order = |c: i32| match d.kind(c) {
                            Kind::Item(v) => (0, d.i("item", v, "sort_id"), c),
                            Kind::Weapon(v) => (1, d.i("weapon", v, "sort_id"), c),
                            Kind::Armor(v) => (2, d.i("armor", v, "sort_id"), c),
                            _ => (3, 0, c),
                        };
                        self.s.items.sort_by_key(|x| order(x.0));
                    } else if n > 0 {
                        self.ok_sound();
                        inside = true;
                    } else {
                        self.no_sound();
                    }
                }
                continue;
            }
            if nav & pad::DIRS != 0 && n > 0 {
                self.move_sound();
                let rows = n.div_ceil(2) * 2;
                if nav & pad::UP != 0 {
                    if *sel < 2 {
                        inside = false;
                        continue;
                    }
                    *sel -= 2;
                }
                if nav & pad::DOWN != 0 {
                    *sel = (*sel + 2) % rows;
                }
                if nav & (pad::LEFT | pad::RIGHT) != 0 {
                    *sel ^= 1;
                }
                *sel = (*sel).min(n - 1);
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                inside = false;
                continue;
            }
            if self.hit(pad::OK) {
                if key {
                    self.no_sound();
                    continue;
                }
                self.ok_sound();
                return items.get(*sel).map(|x| x.0);
            }
        }
    }

    fn items_menu(&mut self) -> Flow {
        if self.d.ways.screens == Screens::Six {
            return self.six_items();
        }
        let (mut sel, mut tab) = (0, 0);
        loop {
            self.screen = "items";
            let Some(c) = self.items4(&mut tab, &mut sel) else { return Flow::Go };
            if let Some(f) = self.use_item(c) {
                return f;
            }
        }
    }
    /// Uses an item from the menu; a flow when it leaves the menu (tents).
    fn use_item(&mut self, c: i32) -> Option<Flow> {
        {
            let Kind::Item(v) = self.d.kind(c) else { return None };
            let fg = self.d.i("item", v, "menu_function_group_id");
            if fg == 0 {
                self.no_sound();
                return None;
            }
            let f = self.d.functions(fg);
            // Things that play a script of their own (FFVI's Rename Card).
            if let Some(f) = f.first().filter(|f| f[0] == 76) {
                let name = self.d.s("script", f[1], "script_name").to_string();
                if name == "sc_rnc" {
                    if self.rename_someone() {
                        self.s.take(c, 1);
                    }
                    return None;
                }
                let map = self.s.at.map;
                return Some(self.run_script(&name, map));
            }
            if f.first().is_some_and(|f| f[0] == 28) {
                // Tents and the like: only where saving is allowed.
                let ok = self.may_save();
                if !ok || self.s.ride != 1 {
                    self.no_sound();
                    return None;
                }
                self.s.take(c, 1);
                let n = self.d.s("script", f[0][1], "script_name").to_string();
                let name = if n.is_empty() || n == "None" { format!("sc_itm_{}", 16 + f[0][1] - 800) } else { n };
                self.screen = "field";
                let map = self.s.at.map;
                let heal = [30, 60, 999][(f[0][1] - 800).clamp(0, 2) as usize];
                for ch in self.s.party.iter_mut().filter(|c| c.alive()) {
                    ch.hp = (ch.hp + if heal == 999 { ch.mhp } else { heal }).min(ch.mhp);
                    if heal >= 60 {
                        let l = if heal == 999 { 8 } else { 4 };
                        for i in 0..l {
                            ch.charges[i] = ch.max_charges[i];
                        }
                    }
                }
                return Some(self.run_script(&name, map));
            }
            let power = self.d.i("item", v, "standard_value");
            let range = self.d.i("item", v, "menu_renge_id");
            if let Some(w) = if range == 2 { Some(9) } else { self.pick_member(ITEMS, None) } {
                if self.field_effect(fg, power, 0, w) {
                    self.s.take(c, 1);
                    self.se(self.d.i("item", v, "menu_se_asset_id"));
                } else {
                    self.no_sound();
                }
            }
            None
        }
    }
    /// Healing outside of battle.  `who` 9 means everyone.
    pub(super) fn field_effect(&mut self, fg: i32, power: i32, caster: usize, who: usize) -> bool {
        let targets: Vec<usize> = if who == 9 { (0..self.s.party.len()).collect() } else { vec![who] };
        let int = self.s.party.get(caster).map_or(0, |c| c.int);
        let mut any = false;
        for t in targets {
            for f in self.d.functions(fg) {
                let c = &mut self.s.party[t];
                match f[0] {
                    1 if f[2] == 20 => {
                        for l in 0..8 {
                            if c.charges[l] < c.max_charges[l] {
                                c.charges[l] = (c.charges[l] + power).min(c.max_charges[l]);
                                any = true;
                            }
                        }
                    }
                    1 => {
                        if c.hp > 0 && !c.cond.contains(&STONE()) && c.hp < c.mhp {
                            let n = if f[1] == 1 { power } else { crate::battle::heal_amount(&mut self.rng, int, power, f[3], c.luck) };
                            c.hp = (c.hp + n).min(c.mhp);
                            any = true;
                        }
                    }
                    11 => {
                        if c.cond.remove(&f[1]) {
                            if f[1] == KO() {
                                c.hp = 1;
                            }
                            any = true;
                        } else if f[1] == KO() {
                            break;
                        }
                    }
                    12 => {
                        let l = self.d.cond_group(f[1]);
                        let before = c.cond.len();
                        c.cond.retain(|k| !l.contains(k));
                        any |= before != c.cond.len();
                    }
                    _ => {}
                }
            }
        }
        any
    }
    /// The name bar with the marks for changing to the next member.
    pub fn member_head(&mut self, w: usize) {
        self.hi.window(RX, 8, RW, 36);
        self.member_line(w, 19);
    }
    pub(super) fn member_line(&mut self, w: usize, y: i32) {
        let c = &self.s.party[w];
        let (name, job) = (c.name.clone(), self.job_name(c.job));
        if self.d.ways.screens == Screens::Four {
            let x = RX + RW / 2 - gfx::text_w(&name) / 2 - 30;
            self.hi.text(x, y, &name, WHITE);
            self.hi.text_s(x + gfx::text_w(&name) + 8, y + 5, &job, 0xffc8ccf0, 1);
        } else {
            self.hi.text_c(RX + RW / 2, y, &format!("{name}  {job}"), WHITE);
        }
        let (l, r) = if self.p.on_glass() {
            ("L".into(), "R".into())
        } else if self.p.pad_used {
            ("LB".into(), "RB".into())
        } else {
            (self.p.binds.key_of(8), self.p.binds.key_of(9))
        };
        self.hi.tri(RX + 22, y + 7, 6, 3, WHITE);
        self.hi.text(RX + 34, y, &l, CYAN);
        self.hi.text_r(RX + RW - 34, y, &r, CYAN);
        self.hi.tri(RX + RW - 22, y + 7, 6, 1, WHITE);
    }
    /// The next or previous member when a page button was pressed.
    pub fn turn_member(&mut self, w: usize) -> Option<usize> {
        let n = self.s.party.len();
        let to = if self.hit(pad::PGUP) {
            (w + n - 1) % n
        } else if self.hit(pad::PGDN) {
            (w + 1) % n
        } else {
            return None;
        };
        self.move_sound();
        Some(to)
    }

    // ---- equipment ----------------------------------------------------------
    /// The Magic screen's words in this game's numbering: the command,
    /// "MP", "Cannot use magic." and FFII's "Forget" (0: none).
    pub(super) fn magic_words(&self) -> [i32; 4] {
        match self.d.game {
            2 => [60, 58, 14, 69],
            5 => [132, 143, 154, 0],
            6 => [172, 148, 178, 0],
            _ => [136, 147, 160, 0],
        }
    }
    /// The Items screen's words in this game's numbering: Use, Key Items,
    /// Sort, "No items." and "No key items.".
    fn item_words(&self) -> [i32; 5] {
        match self.d.game {
            1 => [56, 54, 55, 60, 61],
            2 => [60, 59, 61, 65, 66],
            3 => [264, 263, 265, 269, 270],
            5 => [146, 145, 147, 151, 152],
            _ => [149, 148, 150, 154, 155],
        }
    }
    /// One of this game's own numbered words (FFII to FFVI number theirs
    /// differently from FFI).
    pub fn own(&self, n: i32) -> String {
        crate::data::strip(self.d.msg(&format!("MSG_SYSTEM_{n:03}"))).replace("(HALF_SPACE)", " ")
    }
    /// A small cyan heading in FFIV, a full-size one elsewhere.
    pub(super) fn label_word(&mut self, x: i32, y: i32, t: &str) {
        if self.d.ways.screens == Screens::Four {
            self.hi.text_s(x, y + 8, t, CYAN, 1);
        } else {
            self.hi.text(x, y, t, CYAN);
        }
    }
    pub(super) fn slot_place(&self, s: usize) -> (i32, i32) {
        slot_place(s)
    }
    /// The name of a place for gear; FFIV marks the favoured hand.
    pub(super) fn slot_word(&self, w: usize, s: usize) -> String {
        // FFVI's own words: R. Hand, L. Hand, Body, Head, then Relics twice.
        if self.d.ways.screens == Screens::Six {
            let n = [189, 190, 192, 191, 136, 136][s.min(5)];
            return crate::data::strip(self.d.msg(&format!("MSG_SYSTEM_{n:03}")));
        }
        if self.d.ways.screens != Screens::Four {
            return self.t(SLOT_WORDS[s]);
        }
        // Right hand, left hand, body, head, arms.
        let t = self.own([168, 169, 171, 170, 172][s]);
        let hand = self.s.party[w].hand(&self.d);
        if s < 2 && (hand == 3 || hand as usize == s + 1) {
            return format!("{t}{}", self.own(189));
        }
        t
    }
    /// The small menu on the pause button.
    pub fn pause_menu(&mut self) -> Flow {
        self.screen = "pause";
        let mut sel = 0usize;
        loop {
            self.backdrop();
            let head = self.d.msg("MSG_SYSTEM_CS_0_037").to_string();
            let items = [self.d.msg("MSG_SYSTEM_CS_0_038").to_string(), self.t(47), self.d.msg("MSG_CFG_INF_06").to_string()];
            self.hi.window(170, 130, 300, 36);
            self.hi.text_c(W / 2, 141, &head, WHITE);
            self.hi.window(170, 170, 300, 120);
            for (k, t) in items.iter().enumerate() {
                let y = 190 + k as i32 * 32;
                self.hi.text(214, y, t, if k == sel { YELLOW } else { WHITE });
            }
            self.hand(210, 190 + sel as i32 * 32, false);
            self.bar_ok(&[]);
            self.end_frame();
            let nav = self.nav();
            self.roll(nav, &mut sel, 3);
            if self.hit(pad::BACK) || self.hit(pad::PAUSE) || self.hit(pad::OK) && sel == 0 {
                self.back_sound();
                self.screen = "field";
                return Flow::Go;
            }
            if self.hit(pad::OK) {
                self.ok_sound();
                if if sel == 1 { self.config() } else { self.ask_leave(106) } {
                    return Flow::Title;
                }
                self.screen = "pause";
            }
        }
    }
    /// The guide to the buttons, shown once when a new game begins.
    pub fn controls_help(&mut self) {
        self.screen = "help";
        let cs = |g: &Game, n: i32| g.d.msg(&format!("MSG_SYSTEM_CS_0_{n:03}")).to_string();
        let cf = |g: &Game, n: i32| g.d.msg(&format!("MSG_CFG_INF_{n:02}")).to_string();
        let rows: Vec<(Key, Vec<String>)> = vec![
            (Key::Ok, vec![cf(self, 19)]),
            (Key::Back, vec![self.t(2), cf(self, 110)]),
            (Key::Menu, vec![cf(self, 21)]),
            (Key::X, vec![cf(self, 114), cf(self, 113)]),
            (Key::Dirs, vec![self.t(287)]),
            (Key::Members, vec![cf(self, 25), cf(self, 26)]),
            (Key::Pause, vec![cs(self, 36)]),
            (Key::Mini, vec![cf(self, 115)]),
        ];
        // (no touch button for the small map: the settings have it)
        let rows = &rows[..rows.len() - self.p.on_glass() as usize];
        loop {
            self.backdrop();
            self.hi.window(90, 16, 460, 392);
            let mut y = 30;
            for (i, (k, words)) in rows.iter().enumerate() {
                if i > 0 {
                    self.hi.rule(104, y - 9, 432);
                }
                let h = words.len() as i32 * 24;
                self.key_cap(*k, 112, y + h / 2 - 13);
                for (j, w) in words.iter().enumerate() {
                    self.hi.text(232, y + j as i32 * 24, w, WHITE);
                }
                y += h + 14;
            }
            let t = self.t(1);
            self.bar(&[(Key::Ok, t)]);
            self.end_frame();
            if self.hit(pad::OK) || self.hit(pad::BACK) || self.hit(pad::PAUSE) {
                self.ok_sound();
                self.screen = "field";
                return;
            }
        }
    }
    /// Whether the party stands on a save point, which opens the menu's Save
    /// (`SavePointEventEntity`, `FieldMapProvisionInformation.IsSavePoint`).
    pub fn on_save_point(&self) -> bool {
        self.f
            .ents
            .iter()
            .any(|e| e.obj.kind() == 9 && e.alpha_to > 0.0 && e.layer == self.f.men.first().map_or(e.layer, |m| m.layer) && e.covers(self.s.at.x, self.s.at.y))
    }
    /// Whether the party may save, and pitch a tent, where it stands.
    pub fn may_save(&self) -> bool {
        self.d.i("map", self.s.at.map, "save_availability") != 0 || self.d.is_world(self.s.at.map) || self.on_save_point()
    }
    pub fn save_point(&mut self) {
        self.save_screen(false);
        self.screen = "field";
    }
}
/// Rates are kept out of 255 and shown as a percentage.
pub(super) fn percent(v: i32) -> i32 {
    v * 100 / 255
}
/// Where each gear slot is drawn.
fn slot_place(s: usize) -> (i32, i32) {
    match s {
        0 => (RX + 18, 92),
        1 => (RX + 18, 148),
        4 => (RX + 18, 204),
        3 => (RX + 256, 92),
        5 => (RX + 256, 204),
        _ => (RX + 256, 148),
    }
}
