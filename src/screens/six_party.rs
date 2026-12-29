//! FFVI's page for forming one, two or three parties, and for the order of
//! the last battle (`PartySettingMenuController`; cases `party-page`,
//! `party-done`, `party-three`, `party-opera`, `last-order`).
//!
//! Everyone stands in the list above, the places are below. OK picks up what
//! is at the hand (an empty place too), OK somewhere else swaps the two.
use crate::device::platform as pad;
use crate::draw::gfx::{self, CYAN, WHITE};
use crate::game::ui::Key;
use crate::game::{Game, W};
use crate::rules::{Char, Place};

/// Places in the list: two rows of seven. The places below follow it.
const LIST: usize = 14;
const COLS: usize = 7;
/// In one party, and in the last battle.
const PARTY: usize = 4;
const LINE: usize = 12;

/// Which places are open below.
#[derive(Clone, Copy, PartialEq)]
pub enum Forming {
    Parties(usize),
    LastBattle,
}

struct Page {
    here: Vec<Char>,
    /// Who stands where: the list, then the places below by their number.
    cells: Vec<Option<usize>>,
    kind: Forming,
    /// Those who stay whatever the player does.
    fixed: Vec<usize>,
    sel: usize,
    picked: Option<usize>,
}

impl Page {
    /// The rows the hand goes over: each a line of cells and where they are.
    fn rows(&self) -> Vec<Vec<(usize, i32)>> {
        let n = self.here.len();
        let list = |r: usize| (r * COLS..n.min((r + 1) * COLS)).map(|k| (k, self.lies(k))).collect();
        let below = |r: usize| -> Vec<(usize, i32)> {
            let row: Vec<usize> = match self.kind {
                Forming::Parties(p) => (0..p).flat_map(|k| [k * PARTY + r * 2, k * PARTY + r * 2 + 1]).collect(),
                Forming::LastBattle => (r * 2..r * 2 + 2).chain(4 + r * 4..8 + r * 4).collect(),
            };
            row.into_iter().map(|k| (LIST + k, self.lies(LIST + k))).collect()
        };
        vec![list(0), list(1), below(0), below(1)]
    }
    /// How far to the right a cell lies in the original's wider page, which
    /// is what up and down go by.
    fn lies(&self, cell: usize) -> i32 {
        if cell < LIST {
            return 4 + (cell % COLS) as i32 * 41;
        }
        let k = cell - LIST;
        match self.kind {
            Forming::LastBattle if k >= PARTY => 173 + ((k - PARTY) % 4) as i32 * 71,
            _ => 16 + (k / PARTY) as i32 * 155 + (k % 2) as i32 * 70,
        }
    }
    /// The top left corner of a cell.
    fn at(&self, cell: usize) -> (i32, i32) {
        if cell < LIST {
            return (18 + (cell % COLS) as i32 * 58, 54 + (cell / COLS) as i32 * 70);
        }
        let k = cell - LIST;
        let (x, row) = match self.kind {
            Forming::LastBattle if k >= PARTY => (228 + ((k - PARTY) % 4) as i32 * 99, (k - PARTY) / 4),
            _ => (18 + (k / PARTY) as i32 * 210 + (k % 2) as i32 * 94, k % PARTY / 2),
        };
        (x, 214 + row as i32 * 104)
    }
    /// The hand goes round in its row, and up or down to the nearest cell; a
    /// row that has none in that column is passed over.
    fn step(&self, nav: u32) -> usize {
        self.next(self.sel, nav)
    }
    fn next(&self, sel: usize, nav: u32) -> usize {
        let rows = self.rows();
        let Some(r) = rows.iter().position(|r| r.iter().any(|c| c.0 == sel)) else { return 0 };
        let c = rows[r].iter().position(|c| c.0 == sel).unwrap_or(0);
        let n = rows[r].len();
        if nav & pad::LEFT != 0 {
            return rows[r][(c + n - 1) % n].0;
        } else if nav & pad::RIGHT != 0 {
            return rows[r][(c + 1) % n].0;
        }
        let x = rows[r][c].1;
        let mut to = r;
        loop {
            to = (to + if nav & pad::UP != 0 { 3 } else { 1 }) % 4;
            if to == r {
                return sel;
            }
            let near = |of: &[(usize, i32)]| of.iter().min_by_key(|c| (c.1 - x).abs()).map(|c| c.0);
            // (the second row of the list has the first one's columns)
            let found =
                if to == 1 { (0..COLS).min_by_key(|&k| (self.lies(k) - x).abs()).map(|k| k + COLS).filter(|&k| k < self.here.len()) } else { near(&rows[to]) };
            if let Some(k) = found {
                return k;
            }
        }
    }
    fn who(&self, cell: usize) -> Option<&Char> {
        self.cells[cell].map(|k| &self.here[k])
    }
    fn stays(&self, cell: usize) -> bool {
        self.cells[cell].is_some_and(|k| self.fixed.contains(&k))
    }
    fn placed(&self, of: std::ops::Range<usize>) -> Vec<usize> {
        of.filter_map(|k| self.cells[LIST + k]).collect()
    }
    /// Every party needs someone; the last battle too (estimated: anyone at all).
    fn enough(&self) -> bool {
        match self.kind {
            Forming::Parties(n) => (0..n).all(|p| !self.placed(p * PARTY..(p + 1) * PARTY).is_empty()),
            Forming::LastBattle => !self.placed(0..LINE).is_empty(),
        }
    }
    /// Back to the first free place of the list, which stays as it is.
    fn remove(&mut self, cell: usize) {
        if let Some(free) = (0..LIST).find(|&k| self.cells[k].is_none()) {
            self.cells.swap(cell, free);
        }
    }
    /// What a tester presses next to fill the places, `most` to a party.
    fn hint(&self, most: usize) -> u32 {
        let from = (0..LIST).find(|&k| self.cells[k].is_some());
        let to = match self.kind {
            Forming::LastBattle => (0..LINE).find(|&k| self.cells[LIST + k].is_none()),
            Forming::Parties(n) => {
                let most = most.min(self.here.len() / n).max(1);
                (0..n)
                    .find(|p| self.placed(p * PARTY..(p + 1) * PARTY).len() < most)
                    .and_then(|p| (p * PARTY..(p + 1) * PARTY).find(|&k| self.cells[LIST + k].is_none()))
            }
        };
        let (Some(from), Some(to)) = (from, to) else { return if self.picked.is_some() { pad::BACK } else { pad::MENU } };
        let aim = match self.picked {
            Some(p) if self.cells[p].is_none() => return pad::BACK,
            Some(_) => to + LIST,
            None => from,
        };
        let row = |k: usize| self.rows().iter().position(|r| r.iter().any(|c| c.0 == k));
        if aim == self.sel {
            pad::OK
        } else if row(aim) == row(self.sel) {
            pad::RIGHT
        } else {
            // Down, unless that row is passed over from this column.
            let mut at = self.sel;
            let there = (0..4).any(|_| {
                at = self.next(at, pad::DOWN);
                row(at) == row(aim)
            });
            if there {
                pad::DOWN
            } else {
                pad::LEFT
            }
        }
    }
}

impl Game {
    /// Forms the parties. Everyone with the party or waiting is listed (not
    /// those who have gone their own way); `fixed` have their places already
    /// (Celes and Locke for the opera).
    pub fn form(&mut self, kind: Forming, fixed: &[i32]) {
        if self.s.slot > 0 {
            self.s.store_slot();
        }
        let mut all: Vec<Char> = std::mem::take(&mut self.s.party);
        all.append(&mut self.s.reserve);
        // The last battle is for those of the three parties.
        let line: Vec<i32> = self.s.slots.iter().flat_map(|s| s.0.iter().copied()).collect();
        let last = kind == Forming::LastBattle && !line.is_empty();
        let away = &self.s.away;
        let (mut here, mut gone): (Vec<_>, Vec<_>) = all.into_iter().partition(|c| !away.contains(&c.cid) && (!last || line.contains(&c.cid)));
        here.sort_by_key(|c| c.cid);
        gone.extend(here.split_off(here.len().min(LIST)));
        if here.is_empty() {
            self.s.party = gone.drain(..1.min(gone.len())).collect();
            self.s.reserve = gone;
            return;
        }
        let mut cells: Vec<Option<usize>> = (0..LIST + LINE).map(|k| Some(k).filter(|&k| k < here.len())).collect();
        let fixed: Vec<usize> = fixed.iter().filter_map(|f| here.iter().position(|c| c.cid == *f)).collect();
        for (k, &f) in fixed.iter().enumerate() {
            cells.swap(f, LIST + k);
        }
        let mut page = Page { here, cells, kind, fixed, sel: 0, picked: None };
        let keep = std::mem::replace(&mut self.screen, "formation");
        self.form_page(&mut page);
        self.probe.remove("form_key");
        self.screen = keep;
        let order = page.placed(0..LINE);
        let cids = |of: &[usize]| -> Vec<i32> { of.iter().map(|&k| page.here[k].cid).collect() };
        match kind {
            Forming::Parties(n) if n > 1 => {
                self.s.slots = (0..n).map(|p| (cids(&page.placed(p * PARTY..(p + 1) * PARTY)), None::<Place>)).collect();
                self.s.slot = 1;
            }
            _ => {}
        }
        // Four go; the others wait in their order, then those not chosen.
        let first = page.placed(0..PARTY);
        let first = if first.is_empty() { order[..PARTY.min(order.len())].to_vec() } else { first };
        let mut rest: Vec<Option<Char>> = page.here.into_iter().map(Some).collect();
        self.s.party = first.iter().filter_map(|&k| rest[k].take()).collect();
        self.s.reserve = order.iter().filter_map(|&k| rest[k].take()).collect();
        self.s.reserve.extend(rest.into_iter().flatten().chain(gone));
    }
    fn form_page(&mut self, p: &mut Page) {
        loop {
            self.draw_form(p);
            self.probe.insert("form_key", p.hint(self.probe.get("form_most").map_or(PARTY, |&n| n as usize)) as i32);
            self.end_frame();
            let nav = self.nav();
            if nav & pad::DIRS != 0 {
                let to = p.step(nav);
                if to != p.sel {
                    p.sel = to;
                    self.move_sound();
                }
            }
            if self.hit(pad::OK) {
                match p.picked.take() {
                    _ if p.stays(p.sel) => self.no_sound(),
                    None => {
                        self.ok_sound();
                        p.picked = Some(p.sel);
                    }
                    Some(from) => {
                        self.ok_sound();
                        p.cells.swap(from, p.sel);
                    }
                }
            } else if self.hit(pad::BACK) {
                if p.picked.take().is_some() {
                    self.back_sound();
                }
            } else if self.hit(pad::PAUSE | pad::PGDN) {
                if p.sel >= LIST && p.cells[p.sel].is_some() {
                    if p.stays(p.sel) {
                        self.no_sound();
                    } else {
                        self.ok_sound();
                        p.picked = None;
                        p.remove(p.sel);
                    }
                }
            } else if self.hit(pad::AUTO) {
                if let Some(k) = p.cells[p.sel] {
                    self.ok_sound();
                    // Their page shows the party's members: everyone here for now.
                    self.s.party = std::mem::take(&mut p.here);
                    self.six_status(k);
                    p.here = std::mem::take(&mut self.s.party);
                    self.screen = "formation";
                }
            } else if self.hit(pad::MENU) {
                if !p.enough() {
                    self.no_sound();
                    continue;
                }
                self.ok_sound();
                p.picked = None;
                self.draw_form(p);
                let q = self.own(if p.kind == Forming::LastBattle { 455 } else { 484 });
                self.screen = "confirm";
                let sure = self.ask_over(&q, false);
                self.screen = "formation";
                if sure {
                    return;
                }
            }
        }
    }
    fn draw_form(&mut self, p: &Page) {
        gfx::set_scale(gfx::MEDIUM);
        // Before the last battle the place shows behind, else nothing does.
        if p.kind == Forming::LastBattle {
            self.backdrop();
        } else {
            self.hi.clear(0xff000000);
        }
        let (head, told) = (
            self.own(320),
            self.own(match p.kind {
                Forming::Parties(n) => 325 + n as i32,
                Forming::LastBattle => 332,
            }),
        );
        self.hi.window(8, 8, 136, 36);
        self.hi.text_c(76, 18, &head, WHITE);
        self.hi.window(146, 8, W - 154, 36);
        self.hi.text(162, 18, &told, WHITE);
        self.hi.window(8, 46, 422, 156);
        self.hi.window(432, 46, W - 440, 156);
        match p.kind {
            Forming::Parties(n) => {
                for k in 0..3 {
                    self.hi.window(8 + k * 210, 204, 204, 232);
                    for q in 0..PARTY {
                        let (x, y) = p.at(LIST + k as usize * PARTY + q);
                        self.hi.slot(x, y, 90, 100);
                    }
                    if k >= n as i32 {
                        self.hi.fill(8 + k * 210, 204, 204, 232, 0xa0000008);
                    }
                }
            }
            Forming::LastBattle => {
                self.hi.window(8, 204, 204, 232);
                self.hi.window(214, 204, W - 222, 232);
                for q in 0..LINE {
                    let (x, y) = p.at(LIST + q);
                    self.hi.slot(x, y, 90, 100);
                    self.hi.text(x + 8, y + 6, &(q + 1).to_string(), WHITE);
                }
            }
        }
        for cell in 0..p.cells.len() {
            if let Some(who) = p.who(cell) {
                let ((x, y), low) = (p.at(cell), cell >= LIST);
                self.member(who, "Default_00", x + if low { 16 } else { 4 }, y + if low { 22 } else { 0 });
            }
        }
        let point = |cell: usize| {
            let (x, y) = p.at(cell);
            if cell >= LIST {
                (x + 24, y + 54)
            } else {
                (x + 16, y + 34)
            }
        };
        if let Some(from) = p.picked {
            let (x, y) = point(from);
            self.hand(x + if from == p.sel { 8 } else { 0 }, y, true);
        }
        let (x, y) = point(p.sel);
        self.hand(x, y, false);
        let mut b = vec![(Key::Menu, self.own(344)), (Key::Ok, self.t(184))];
        if let Some(c) = p.who(p.sel).cloned() {
            self.form_card(&c);
            b.insert(0, (Key::X, self.own(333)));
            if p.sel >= LIST {
                b.insert(0, (Key::Pause, self.own(185)));
            }
        }
        // (the original leaves Back out where "Remove" stands)
        if p.picked.is_some() && !(p.sel >= LIST && p.cells[p.sel].is_some()) {
            b.push((Key::Back, self.t(2)));
        }
        self.bar(&b);
    }
    /// The hero at the hand: name, class, face and figures.
    fn form_card(&mut self, c: &Char) {
        const X: i32 = 432;
        self.hi.text(X + 14, 56, &c.name, WHITE);
        let job = self.job_name(c.job);
        self.hi.text_s(X + 22 + gfx::text_w(&c.name), 61, &job, 0xffc8ccf0, 1);
        self.hi.rule(X + 12, 76, W - 440 - 24);
        self.six_face(c, X + 4, 90);
        let mp = self.six_shows_mp(c);
        for (k, (t, a, most)) in [(147, c.hp, c.mhp), (148, c.mp, c.mmp)].into_iter().enumerate().filter(|r| r.0 == 0 || mp) {
            let (y, t) = (88 + k as i32 * 22, self.own(t));
            self.hi.text(X + 88, y, &t, CYAN);
            self.hi.text_r(X + 146, y, &a.to_string(), WHITE);
            self.hi.text(X + 149, y, "/", WHITE);
            self.hi.text_r(X + 192, y, &most.to_string(), WHITE);
        }
        let lv = self.own(146);
        self.hi.text(X + 88, 132, &lv, CYAN);
        self.hi.text_r(X + 146, 132, &c.lv.to_string(), WHITE);
        if c.esper > 0 {
            let n = self.d.plain_name(crate::rules::esper_content(&self.d, c.esper));
            self.hi.text_s(X + 88, 160, &n, WHITE, 1);
        }
    }
}
