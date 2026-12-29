//! FFVI's Items page: Use, Key Items and Sort (by kind or by hand), and the
//! pages of a piece of gear: its figures, and who can wear it (cases
//! `items-sort`, `gear-pages`, `healing`).
use crate::battle::six_orders::{is_bushido_blade, is_runic_blade};
use crate::data::Kind;
use crate::device::platform as pad;
use crate::draw::gfx::{CYAN, GREEN, GREY, RED, WHITE, YELLOW};
use crate::game::ui::{Key, RW, RX};
use crate::game::Game;
use crate::screens::six_menu::step;
use crate::script::Flow;

const COLS: usize = 2;
/// Rows on the page.
const PER: usize = 12;
/// The three words along the top.
const USE: usize = 0;
const KEYS: usize = 1;
const SORT: usize = 2;
/// Sort's four: the word and what it says of itself.
const ORDERS: [(i32, i32); 4] = [(230, 234), (221, 235), (231, 236), (232, 237)];
/// The elements in the order the page has them: `attribute` id, picture,
/// its size in dots, colour (sampled from recordings).
const ELEMENTS: [(i32, &str, (i32, i32), u32); 8] = [
    (1, "ui_ff6_attributeicon01", (11, 12), 0xffff4d00),
    (2, "ui_ff6_attributeicon03", (8, 12), 0xffbaffff),
    (3, "ui_ff6_attributeicon04", (10, 12), 0xffffff00),
    (6, "ui_ff6_attributeicon05", (10, 12), 0xffce30ff),
    (8, "ui_ff6_attributeicon07", (11, 12), 0xffbdffbd),
    (7, "ui_ff6_attributeicon08", (12, 12), 0xffffffff),
    (4, "ui_ff6_attributeicon06", (11, 9), 0xffad8239),
    (5, "ui_ff6_attributeicon02", (8, 12), 0xff006cff),
];
const NO_ELEMENT: u32 = 0xff848284;
/// What gear does about an element: the word, `attribute_group.type_id`.
const WARDS: [(i32, i32); 4] = [(168, 1), (166, 4), (167, 3), (165, 2)];
/// The heroes in the order pages list them (the order of `job`'s
/// releases: case `gear-pages`).
const HEROES: [i32; 14] = [1, 2, 5, 6, 3, 4, 7, 8, 9, 10, 11, 12, 13, 14];

/// Weapons that can be held with both hands: all but the Ultima Weapon, the
/// rods and other light things (`EquipmentAbilityData.IsTwoHanded`, by
/// content number).
pub fn both_hands(weapon: i32) -> bool {
    !matches!(weapon, 122 | 159..=161 | 163 | 165..=167 | 169..=183)
}

/// Where the page is.
struct Page {
    tab: usize,
    /// Which list shows: it changes only once its word is pressed.
    keys: bool,
    inside: bool,
    sel: usize,
    /// Sorting by hand, and what is picked up.
    by_hand: bool,
    held: Option<usize>,
}

impl Game {
    pub fn six_items(&mut self) -> Flow {
        let mut p = Page { tab: USE, keys: false, inside: false, sel: 0, by_hand: false, held: None };
        // (gear tells its words first here, its figures after the button)
        let was = std::mem::replace(&mut self.show_words, true);
        let out = self.six_items_page(&mut p);
        self.show_words = was;
        out
    }
    fn six_items_page(&mut self, p: &mut Page) -> Flow {
        loop {
            self.screen = "items";
            let list = self.six_bag(p.keys);
            let n = list.len();
            p.inside &= n > 0;
            p.by_hand &= p.inside;
            p.sel = p.sel.min(n.saturating_sub(1));
            self.six_items_draw(p, &list);
            let on = list.get(p.sel).map(|x| x.0).filter(|_| p.inside);
            let figures = on.is_some_and(|c| self.has_figures(c));
            let bar = match on {
                Some(_) if figures => vec![(Key::X, self.own(226))],
                Some(_) => vec![(Key::Pages, self.own(223))],
                None => vec![],
            };
            self.bar_ok(&bar);
            self.end_frame();
            let nav = self.nav();
            if !p.inside {
                if nav & (pad::LEFT | pad::RIGHT) != 0 {
                    self.move_sound();
                    p.tab = (p.tab + if nav & pad::LEFT != 0 { 2 } else { 1 }) % 3;
                    p.sel = 0;
                }
                if self.hit(pad::BACK) {
                    self.back_sound();
                    return Flow::Go;
                }
                if self.hit(pad::OK) {
                    if p.tab == SORT {
                        self.ok_sound();
                        self.six_sort_items(p);
                        continue;
                    }
                    p.keys = p.tab == KEYS;
                    p.inside = !self.six_bag(p.keys).is_empty();
                    if p.inside {
                        self.ok_sound();
                    } else {
                        self.no_sound();
                    }
                }
                continue;
            }
            let to = if self.hit(pad::PGDN) {
                (p.sel + PER * COLS).min(n - 1)
            } else if self.hit(pad::PGUP) {
                p.sel.saturating_sub(PER * COLS)
            } else if nav & pad::DIRS != 0 {
                step(p.sel, n, COLS, nav)
            } else {
                p.sel
            };
            if to != p.sel {
                self.move_sound();
                p.sel = to;
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                if p.held.take().is_none() {
                    (p.inside, p.by_hand) = (false, false);
                }
                continue;
            }
            if self.hit(pad::AUTO) && figures {
                self.move_sound();
                self.show_words = !self.show_words;
                continue;
            }
            if !self.hit(pad::OK) {
                continue;
            }
            let content = list[p.sel].0;
            if p.by_hand {
                self.ok_sound();
                match p.held.take() {
                    None => p.held = Some(p.sel),
                    Some(from) => self.six_swap_items(list[from].0, content),
                }
            } else if p.keys {
                self.no_sound();
            } else if matches!(self.d.kind(content), Kind::Weapon(_) | Kind::Armor(_)) {
                self.ok_sound();
                self.six_gear_pages(content);
                if self.shut_menu > 0 {
                    return Flow::Go;
                }
            } else if let Some(f) = self.six_item(content) {
                return f;
            }
        }
    }
    /// The bag, or the key items, in the bag's order.
    fn six_bag(&self, keys: bool) -> Vec<(i32, i32)> {
        self.s.items.iter().copied().filter(|x| self.d.is_key_item(x.0) == keys).collect()
    }
    fn has_figures(&self, content: i32) -> bool {
        matches!(self.d.kind(content), Kind::Weapon(_) | Kind::Armor(_)) && !self.about(content).is_empty()
    }
    /// The three words along the top.
    fn six_items_tabs(&mut self, p: &Page, parked: bool) {
        self.hi.window(RX, 8, RW - 100, 36);
        self.hi.window(RX + RW - 96, 8, 96, 36);
        for (k, word) in [149, 151, if p.by_hand { 230 } else { 150 }].into_iter().enumerate() {
            let t = self.own(word);
            let col = if k == p.tab { YELLOW } else { WHITE };
            if k == SORT {
                self.hi.text_c(RX + RW - 48, 19, &t, col);
            } else {
                self.hi.text(RX + 70 + k as i32 * 160, 19, &t, col);
            }
        }
        let hx = if p.tab == SORT { RX + RW - 78 } else { RX + 66 + p.tab as i32 * 160 };
        self.hand(hx, 19, parked);
    }
    fn six_items_draw(&mut self, p: &Page, list: &[(i32, i32)]) {
        let n = list.len();
        let top = (p.sel / COLS).saturating_sub(PER - 1);
        self.backdrop();
        self.left_column(0, true);
        self.six_items_tabs(p, p.inside);
        self.hi.window(RX, 48, RW, 308);
        if n == 0 {
            let t = self.own(if p.keys { 156 } else { 155 });
            self.hi.text_c(RX + RW / 2, 194, &t, WHITE);
        }
        for (k, &(c, many)) in list.iter().enumerate().skip(top * COLS).take(PER * COLS) {
            let (x, y) = (RX + 40 + (k % COLS) as i32 * 200, 62 + (k / COLS - top) as i32 * 24);
            let on = p.inside && k == p.sel || p.held == Some(k);
            // (gear is white, since it opens its pages: case `menus`)
            let usable = !p.keys && (!matches!(self.d.kind(c), Kind::Item(_)) || self.six_item_works(c));
            let col = if on && !p.keys {
                YELLOW
            } else if usable {
                WHITE
            } else {
                GREY
            };
            self.row_name(x, y, c, col);
            self.hi.text(x + 150, y, ":", col);
            self.hi.text_r(x + 172, y, &many.to_string(), col);
            if p.held == Some(k) {
                self.hand(x + 4, y, true);
            }
            if p.inside && k == p.sel {
                self.hand(x - 4, y, false);
            }
        }
        self.scroll_marks(RX, 48, RW, 308, top, PER, n.div_ceil(COLS));
        let t = match list.get(p.sel) {
            Some(x) if p.inside && self.has_figures(x.0) => self.gear_about(x.0),
            Some(x) if p.inside => self.d.info(x.0).to_string(),
            _ => String::new(),
        };
        self.info_box(&t);
    }
    /// Sort's four orders under its word. By kind puts that kind first and
    /// goes back to Use; by hand goes into the bag.
    fn six_sort_items(&mut self, p: &mut Page) {
        let mut sel = 0;
        loop {
            let list = self.six_bag(p.keys);
            self.six_items_draw(p, &list);
            self.dim();
            // (what isn't dark: Sort's word, its orders, the notice, the bar)
            let x = RX + RW - 96;
            self.hi.window(x, 8, 96, 36);
            let t = self.own(150);
            self.hi.text_c(x + 48, 19, &t, YELLOW);
            self.hand(x + 18, 19, true);
            self.hi.window(x, 48, 96, 112);
            for (k, o) in ORDERS.iter().enumerate() {
                let (y, t) = (60 + k as i32 * 24, self.own(o.0));
                self.hi.text(x + 24, y, &t, if k == sel { YELLOW } else { WHITE });
                if k == sel {
                    self.hand(x + 20, y, false);
                }
            }
            let t = self.own(ORDERS[sel].1);
            self.info_box(&t);
            self.bar_ok(&[]);
            self.end_frame();
            let nav = self.nav();
            if nav & (pad::UP | pad::DOWN) != 0 {
                self.move_sound();
                sel = step(sel, ORDERS.len(), 1, nav & (pad::UP | pad::DOWN));
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
            if self.hit(pad::OK) {
                p.sel = 0;
                if sel == 0 {
                    self.ok_sound();
                    p.keys = false;
                    (p.by_hand, p.inside) = (true, true);
                } else {
                    self.se(903);
                    self.six_sort_by(sel - 1);
                    (p.tab, p.keys) = (USE, false);
                }
                return;
            }
        }
    }
    /// Puts things, weapons or armour first, the highest `sort_id` of each
    /// kind of gear before the rest (`OwnedItemClient.Sort`, case `items-sort`).
    fn six_sort_by(&mut self, first: usize) {
        const KINDS: [[i32; 3]; 3] = [[0, 1, 2], [2, 0, 1], [2, 1, 0]];
        let d = &self.d;
        self.s.items.sort_by_key(|x| match d.kind(x.0) {
            Kind::Item(v) => (KINDS[first][0], d.i("item", v, "sort_id"), x.0),
            Kind::Weapon(v) => (KINDS[first][1], -d.i("weapon", v, "sort_id"), x.0),
            Kind::Armor(v) => (KINDS[first][2], -d.i("armor", v, "sort_id"), x.0),
            _ => (3, 0, x.0),
        });
    }
    fn six_swap_items(&mut self, a: i32, b: i32) {
        let at = |c: i32| self.s.items.iter().position(|x| x.0 == c);
        if let (Some(a), Some(b)) = (at(a), at(b)) {
            self.s.items.swap(a, b);
        }
    }

    // ---- a piece of gear ---------------------------------------------------
    /// Its figures, and on the second page who of those met can wear it.
    fn six_gear_pages(&mut self, content: i32) {
        let figures = self.has_figures(content);
        let mut page = 0;
        loop {
            self.screen = "gear";
            self.backdrop();
            self.left_column(0, true);
            self.six_items_tabs(&Page { tab: USE, keys: false, inside: true, sel: 0, by_hand: false, held: None }, true);
            self.hi.window(RX, 48, RW, 308);
            self.row_name(RX + 14, 58, content, YELLOW);
            self.hi.text(RX + 176, 58, ":", YELLOW);
            let many = self.s.count(content).to_string();
            self.hi.text_r(RX + 200, 58, &many, YELLOW);
            let right = RX + RW - 14;
            self.hi.tri(right - 118, 65, 6, 3, WHITE);
            self.key_cap(Key::Prev, right - 110, 56);
            self.hi.text_c(right - 60, 58, &format!("{} / 2", page + 1), WHITE);
            self.key_cap(Key::Next, right - 34, 56);
            self.hi.tri(right - 1, 65, 6, 1, WHITE);
            self.hi.rule(RX + 12, 78, RW - 24);
            if page == 0 {
                self.six_gear_figures(content);
            } else {
                self.six_gear_wearers(content);
            }
            let t = if figures { self.gear_about(content) } else { self.d.info(content).to_string() };
            self.info_box(&t);
            let mut bar = vec![(Key::Menu, self.t(105)), (Key::Back, self.t(2))];
            if figures {
                bar.insert(0, (Key::X, self.own(226)));
            }
            self.bar(&bar);
            self.end_frame();
            if self.hit(pad::PGUP) || self.hit(pad::PGDN) {
                self.move_sound();
                page = 1 - page;
            }
            if figures && self.hit(pad::AUTO) {
                self.move_sound();
                self.show_words = !self.show_words;
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
        }
    }
    fn six_gear_figures(&mut self, content: i32) {
        let (weapon, table, id) = match self.d.kind(content) {
            Kind::Weapon(w) => (true, "weapon", w),
            Kind::Armor(a) => (false, "armor", a),
            _ => return,
        };
        // The nine figures, by their words' numbers from 197.
        let adds = self.six_adds(table, id);
        for k in 0..9 {
            let (col, row) = if k < 4 { (0, k) } else { (1, k - 4) };
            let (x, y, w) = (RX + 14 + col * 134, 88 + row * 24, [112, 156][col as usize]);
            let t = self.own(197 + k);
            self.hi.text(x, y, &t, CYAN);
            let v = adds.iter().find(|a| a.0 == 197 + k).map_or(0, |a| a.1);
            let c = if v > 0 {
                GREEN
            } else if v < 0 {
                RED
            } else {
                WHITE
            };
            self.hi.text_r(x + w, y, &v.abs().to_string(), c);
            if v != 0 {
                self.hi.text_r(x + w - 28, y, if v > 0 { "+" } else { "-" }, c);
            }
        }
        self.hi.fill(RX + 14, 216, 292, 1, 0xffd8dcf0);
        let ok = self.own(163);
        for (k, (word, can)) in [(161, is_bushido_blade(content)), (162, is_runic_blade(content)), (159, weapon && both_hands(content))].into_iter().enumerate()
        {
            let (y, t) = (230 + k as i32 * 26, self.own(word));
            self.hi.text(RX + 14, y, &t, CYAN);
            self.hi.text(RX + 126, y, &ok, if can { WHITE } else { GREY });
        }
        // What it teaches its wearer, and how fast.
        let lt = self.d.t("learning");
        let taught: Vec<(i32, i32)> =
            lt.ids.iter().filter(|&&r| lt.i(r, "type_id") == 4 && lt.i(r, "value1") == content).map(|&r| (lt.i(r, "content_id"), lt.i(r, "value2"))).collect();
        for (k, (spell, rate)) in taught.into_iter().enumerate() {
            let (y, t) = (230 + k as i32 * 26, crate::data::strip(self.d.name(spell)));
            self.hi.text(RX + 168, y, &t, CYAN);
            self.hi.text_r(RX + 304, y, &format!("x {rate}"), WHITE);
        }
        // The elements it strikes with, and what it does about those that strike.
        let own = if weapon { self.d.i("weapon", id, "attribute_id") } else { 0 };
        let wards = if weapon { vec![] } else { self.d.attributes(self.d.i("armor", id, "resistance_attribute")) };
        for (row, (word, kind)) in std::iter::once((164, 0)).chain(WARDS).enumerate() {
            let (x, y) = (RX + 318, 84 + row as i32 * 54);
            let t = self.own(word);
            self.hi.text_s(x, y, &t, CYAN, 1);
            for (k, (e, art, size, colour)) in ELEMENTS.into_iter().enumerate() {
                let on = if kind == 0 { e == own } else { wards.contains(&(e, kind)) };
                self.six_element(art, size, x + k as i32 * 14, y + 16, if on { colour } else { NO_ELEMENT });
            }
        }
    }
    /// One element's picture, its white in `colour`.
    fn six_element(&mut self, art: &str, (w, h): (i32, i32), x: i32, y: i32, colour: u32) {
        let Some(i) = self.art(art, w, h) else { return };
        for (k, &px) in i.px.iter().enumerate() {
            if px >> 24 > 128 {
                let c = if px & 0xff > 128 { colour } else { 0xff000000 };
                self.hi.fill(x + k as i32 % w + (12 - w) / 2, y + k as i32 / w + (12 - h) / 2, 1, 1, c);
            }
        }
    }
    /// Everyone who has joined so far and can wear it, here or not.
    fn six_gear_wearers(&mut self, content: i32) {
        let all: Vec<_> = HEROES
            .iter()
            .filter_map(|&h| self.s.party.iter().chain(&self.s.reserve).find(|c| c.cid == h))
            .filter(|c| c.can_equip(&self.d, content))
            .cloned()
            .collect();
        if all.is_empty() {
            let t = self.own(158);
            self.hi.text_c(RX + RW / 2, 204, &t, WHITE);
        }
        for (k, c) in all.into_iter().enumerate() {
            let (x, y) = (RX + 52 + (k % 5) as i32 * 85, 88 + (k / 5) as i32 * 86);
            // (one not named yet has none here)
            if !c.name.starts_with('?') {
                self.hi.text_c(x, y, &c.name, WHITE);
            }
            self.member(&c, "Default_00", x - 16, y + 20);
        }
    }
}
