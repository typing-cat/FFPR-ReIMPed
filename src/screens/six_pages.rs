//! FFVI's Formation page and its list of saved games, as the original shows
//! them (cases `formation`, `load-page`).
use crate::device::platform as pad;
use crate::draw::gfx::{self, Img, Opt, CYAN, GREY, O, WHITE, YELLOW};
use crate::game::ui::{Key, RW, RX};
use crate::game::{Game, W};
use crate::rules::State;
use crate::screens::save;
use std::path::{Path, PathBuf};

/// The picture of the place kept beside a saved game, in the field's dots.
const PLACE: (i32, i32) = (110, 63);

impl Game {
    /// The faces change places or rows. OK picks one up; OK on the same one
    /// again changes their row, on another swaps the two. With nobody picked
    /// up, left and right change the row at once.
    pub fn order6(&mut self) {
        let mut sel = 0usize;
        let mut picked: Option<usize> = None;
        self.screen = "order";
        loop {
            self.backdrop();
            self.party_panel(None);
            self.left_column(crate::screens::menu::ORDER, true);
            let y = |k: usize| 48 + k as i32 * 97;
            // Where the face would go.
            let back = self.s.party[sel].back;
            if let Some(i) = self.art("ui_common_arrow01", 8, 13) {
                self.hi.part(&i, (0, 0, 8, 13), if back { RX + 15 } else { RX + 80 }, y(sel) + 2, Opt { flip: back, ..O });
            }
            if let Some(p) = picked {
                self.hand(RX + 12, y(p) - if p == sel { 8 } else { 0 }, true);
            }
            self.hand(RX + 12, y(sel), false);
            let mut b = vec![(Key::Menu, self.t(105)), (Key::Ok, self.t(184)), (Key::Back, self.t(2))];
            if picked.is_none() {
                b.insert(1, (Key::Sides, self.own(139)));
            }
            self.bar(&b);
            self.end_frame();
            let (nav, n) = (self.nav(), self.s.party.len());
            if nav & (pad::UP | pad::DOWN) != 0 {
                sel = (sel + if nav & pad::UP != 0 { n - 1 } else { 1 }) % n;
                self.move_sound();
            }
            if nav & (pad::LEFT | pad::RIGHT) != 0 && picked.is_none() {
                self.turn_row(sel);
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                if picked.take().is_none() || self.shut_menu > 0 {
                    return;
                }
            } else if self.hit(pad::OK) {
                match picked.take() {
                    None => {
                        self.ok_sound();
                        picked = Some(sel);
                    }
                    Some(p) if p == sel => self.turn_row(sel),
                    Some(p) => {
                        self.ok_sound();
                        self.s.party.swap(p, sel);
                        self.rebuild_men();
                    }
                }
            }
        }
    }
    fn turn_row(&mut self, k: usize) {
        self.s.party[k].back = !self.s.party[k].back;
        self.se(903);
    }
    /// The saved games, three to a page; the hand starts on the newest one.
    /// Saving returns `None`, loading the state picked.
    pub fn files6(&mut self, loading: bool) -> Option<State> {
        const PER: usize = 3;
        const TALL: i32 = 130;
        self.screen = if loading { "load" } else { "save" };
        let dir = self.dirs.saves.clone();
        let mut slots: Vec<usize> = (1..=save::SLOTS).collect();
        if loading {
            slots.splice(0..0, [0, save::QUICK]);
        }
        let n = slots.len();
        let mut files: Vec<Option<File>> = slots.iter().map(|&s| File::read(&dir, s)).collect();
        let mut sel = (0..n).filter(|&k| files[k].is_some()).max_by_key(|&k| files[k].as_ref().map_or(0, |f| f.at)).unwrap_or(0);
        let mut top = sel;
        // From the title and after a defeat there is no menu to stand beside
        // (the page's width there: estimated).
        let menu = self.in_menu;
        let (x, w) = if menu { (RX, RW) } else { (8, W - 16) };
        loop {
            top = top.min(sel).max((sel + 1).saturating_sub(PER)).min(n - PER);
            self.backdrop();
            if menu {
                self.left_column(if loading { 8 } else { 7 }, true);
                self.location_line();
            }
            self.hi.window(x, 8, w, 400);
            for k in top..top + PER {
                let y = 13 + (k - top) as i32 * TALL;
                let name = name_of(self, slots[k]);
                if let Some(f) = &files[k] {
                    self.file_row(f, x, y, w);
                } else {
                    let t = self.t(91);
                    self.hi.text(x + 120, y + 56, &t, GREY);
                }
                let c = if k == sel {
                    YELLOW
                } else if files[k].is_some() || !loading {
                    WHITE
                } else {
                    GREY
                };
                self.hi.text(x + 14, y + 6, &name, c);
                if k > top {
                    self.hi.rule(x + 8, y, w - 24);
                }
            }
            self.scroll_marks(x, 8, w, 400, top, PER, n);
            self.hand(x + 11, 19 + (sel - top) as i32 * TALL, false);
            let scroll = self.own(223);
            self.bar_ok(&[(Key::Pages, scroll)]);
            self.end_frame();
            let nav = self.nav();
            let was = sel;
            if nav & pad::UP != 0 {
                sel = (sel + n - 1) % n;
            } else if nav & pad::DOWN != 0 {
                sel = (sel + 1) % n;
            } else if self.hit(pad::PGUP) {
                sel = sel.saturating_sub(PER);
            } else if self.hit(pad::PGDN) {
                sel = (sel + PER).min(n - 1);
            }
            if was != sel {
                self.move_sound();
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return None;
            }
            if !self.hit(pad::OK) {
                continue;
            }
            if !loading {
                let q = self.t(213);
                if files[sel].as_ref().is_some_and(|f| !self.ask_file(f, 49, &name_of(self, slots[sel]), &q)) {
                    continue;
                }
                self.store(slots[sel]);
                return None;
            }
            if files[sel].is_none() {
                self.no_sound();
                continue;
            }
            self.ok_sound();
            let q = self.t(219);
            if files[sel].as_ref().is_some_and(|f| self.ask_file(f, 375, &name_of(self, slots[sel]), &q)) {
                return files[sel].take().map(|f| f.state);
            }
        }
    }
    /// One saved game: when, who leads, the party, where and how long, over
    /// a picture of the place that fades to the left.
    fn file_row(&mut self, f: &File, x: i32, y: i32, w: i32) {
        const TALL: i32 = 126;
        if let Some(p) = &f.place {
            let wide = PLACE.0 * 2;
            let left = x + w - 18 - wide;
            for c in 0..wide / 4 {
                let a = (c * 4 * 255 / (wide / 2)).min(255) as u32;
                self.hi.part(p, (c * 4, 0, 4, TALL), left + c * 4, y + 2, Opt { alpha: a * 200 / 255, ..O });
            }
        }
        self.hi.text(x + 14, y + 28, &f.when, 0xff7890e8);
        let s = &f.state;
        for (j, c) in s.party.iter().enumerate() {
            self.member(c, "Default_00", x + 122 + j as i32 * 52, y + 62);
        }
        if let Some(l) = s.party.first() {
            self.hi.text(x + 26, y + 72, &l.name, WHITE);
            let lv = self.t(52);
            self.hi.text(x + 26, y + 96, &lv, CYAN);
            self.hi.text_r(x + 90, y + 96, &l.lv.to_string(), WHITE);
        }
        let right = x + w - 24;
        let area = self.place_name(s.at.map);
        self.hi.text_r(right, y + 6, &area, WHITE);
        let t = s.secs as i64;
        let t = format!("{:02}:{:02}", t / 3600, t / 60 % 60);
        self.hi.text_r(right, y + 28, &t, WHITE);
        let word = self.t(51);
        self.hi.text_r(right - gfx::text_w(&t) - 12, y + 28, &word, CYAN);
    }
    /// Asks before a quick save, with the game as it is now.
    pub fn ask_quick(&mut self) -> bool {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let place = self.place_now().map(|px| {
            let mut p = Img::new(PLACE.0, PLACE.1);
            p.px.copy_from_slice(&px);
            twice(&p)
        });
        let f = File { state: self.s.clone(), at: now, when: local_time(now as i64), place };
        let (name, q) = (self.t(216), self.t(217));
        self.ask_file(&f, 216, &name, &q)
    }
    /// The question over a saved game (`SavePopup`; case `menu-hand`): what it
    /// is about, the game, Yes and No with the hand on No.
    fn ask_file(&mut self, f: &File, title: i32, name: &str, q: &str) -> bool {
        let (x, y, w) = (100, 54, 440);
        let behind = self.hi.clone();
        let title = self.t(title);
        let mut yes = false;
        loop {
            self.hi.restore(&behind);
            self.dim();
            gfx::set_scale(gfx::MEDIUM);
            self.hi.window(x, y, w, 38);
            self.hi.text(x + 14, y + 11, &title, WHITE);
            self.hi.window(x, y + 42, w, 238);
            self.file_row(f, x, y + 48, w);
            self.hi.text(x + 14, y + 54, name, YELLOW);
            self.hi.text_c(x + w / 2, y + 188, q, WHITE);
            self.hi.rule(x + 12, y + 212, w - 24);
            self.bar(&[(Key::Ok, self.t(184)), (Key::Back, self.t(2))]);
            if self.yes_no_row(y + 236, &mut yes) {
                return yes;
            }
        }
    }
    /// Keeps the picture of the place beside a game just saved.
    pub fn store_place(&self, slot: usize) {
        let path = place_path(&self.dirs.saves, slot);
        match self.place_now() {
            Some(px) => drop(crate::base::files::save_png(&path, &px, PLACE.0 as u32, PLACE.1 as u32)),
            None => drop(std::fs::remove_file(path)),
        }
    }
    /// The middle of the field's picture; one taken while the screen is dark
    /// says nothing.
    fn place_now(&self) -> Option<Vec<u32>> {
        let (w, h) = PLACE;
        let (x, y) = ((self.lo.w - w) / 2, (self.lo.h - h) / 2);
        if x < 0 || y < 0 {
            return None;
        }
        let px: Vec<u32> = (0..h).flat_map(|r| (0..w).map(move |c| (r, c))).map(|(r, c)| self.lo.px[((y + r) * self.lo.w + x + c) as usize]).collect();
        px.iter().any(|p| p & 0xf0f0f0 != 0).then_some(px)
    }
}
fn place_path(dir: &Path, slot: usize) -> PathBuf {
    save::slot_path(dir, slot).with_extension("png")
}
fn name_of(g: &Game, slot: usize) -> String {
    match slot {
        0 => g.t(215),
        save::QUICK => g.t(216),
        s => format!("{} {s}", g.t(89)),
    }
}
fn twice(p: &Img) -> Img {
    let mut big = Img::new(p.w * 2, p.h * 2);
    p.double_to(&mut big);
    big
}

/// A saved game as the list shows it.
struct File {
    state: State,
    /// When it was written, in seconds and in words.
    at: u64,
    when: String,
    place: Option<Img>,
}
impl File {
    fn read(dir: &Path, slot: usize) -> Option<File> {
        let state = save::read(dir, slot)?;
        let at = std::fs::metadata(save::slot_path(dir, slot)).and_then(|m| m.modified()).ok()?;
        let at = at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let place = Img::load(&place_path(dir, slot)).filter(|p| (p.w, p.h) == PLACE).map(|p| twice(&p));
        Some(File { state, at, when: local_time(at as i64), place })
    }
}

/// The C library's broken-down time: what every system has in common of it.
#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    rest: [i32; 8],
}
extern "C" {
    #[cfg_attr(windows, link_name = "_localtime64")]
    fn localtime(t: *const i64) -> *const Tm;
}
/// "02/27/2025 21:54" or "03/28/2022 0:20", by the clock on the wall.
fn local_time(at: i64) -> String {
    // SAFETY: `localtime` returns null or its own static record, which starts
    // with these six numbers everywhere; it is read at once, on one thread.
    unsafe {
        match localtime(&at).as_ref() {
            Some(t) => format!("{:02}/{:02}/{} {}:{:02}", t.mon + 1, t.mday, t.year + 1900, t.hour, t.min),
            None => String::new(),
        }
    }
}
