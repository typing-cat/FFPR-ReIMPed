//! The Bestiary behind the settings: the monsters beaten, where in the world
//! they live, and a page about each (`LibraryMenuController`,
//! `LibraryInfoContent`, picture_book.csv; case `bestiary`).

use crate::battle::monster_picture;
use crate::device::platform as pad;
use crate::draw::gfx::{self, Img, CYAN, GREY, WHITE, YELLOW};
use crate::game::ui::Key;
use crate::game::Game;
use crate::world::worldmap;
use std::collections::BTreeMap;

/// Lines of the list on one page, and their height.
const PER: usize = 13;
const STEP: i32 = 28;
/// The list's width; the world stands beside it.
const LIST: i32 = 236;
/// The side of the world's picture, and the dots its places are measured in.
const SIDE: i32 = 368;
const WORLD: f32 = 4096.0;
/// The page about one monster: its left edge, width, and lines in sight.
const AT: i32 = 326;
const WIDE: i32 = 306;
const LINES: usize = 16;
/// The monster's middle on the 320 x 240 picture.
const MIDDLE: (i32, i32) = (82, 108);
/// The elements by their number in attribute.csv, and the kinds.
const ELEMENTS: [(i32, i32); 8] = [(1, 380), (2, 379), (3, 378), (4, 374), (5, 373), (6, 377), (7, 375), (8, 376)];
const SPECIES: [(i32, i32); 2] = [(2, 384), (1, 385)];

/// One number of the list: the monsters that share it (rows of picture_book).
struct Entry {
    number: i32,
    rows: Vec<i32>,
}
enum Line {
    Gap,
    Pair(String, String),
    Head(String),
    Item(String),
}

impl Game {
    fn beasts(&self) -> Vec<Entry> {
        let t = self.d.t("picture_book_group");
        let mut all: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
        for &i in &t.ids {
            all.entry(t.i(i, "group")).or_default().push(t.i(i, "picture_book_id"));
        }
        all.into_iter().map(|(number, rows)| Entry { number, rows }).collect()
    }
    fn beaten(&self, row: i32) -> i32 {
        *self.s.kills.get(&self.d.i("picture_book", row, "monster_id")).unwrap_or(&0)
    }
    fn beast_name(&self, row: i32) -> String {
        let m = self.d.i("picture_book", row, "monster_id");
        self.d.msg(self.d.s("monster", m, "mes_id_name")).to_string()
    }
    /// Where it lives: the world's number, the places' names and spots.
    fn lairs(&self, row: i32) -> Vec<(i32, i32, (f32, f32))> {
        let group = self.d.i("picture_book", row, "habitat_point_group_id");
        let (t, p) = (self.d.t("habitat_point_group"), self.d.t("habitat_point"));
        let of = t.ids.iter().filter(|&&i| t.i(i, "group_id") == group);
        of.flat_map(|&i| (t.i(i, "base_id")..t.i(i, "base_id") + t.i(i, "point_max")).map(move |k| (t.i(i, "asset_group_id"), k)))
            .map(|(w, k)| (w, p.i(k, "area_id").max(1), (p.i(k, "pos_x") as f32 / WORLD, p.i(k, "pos_y") as f32 / WORLD)))
            .collect()
    }
    /// The picture of a world as the story has it now; none before the story
    /// gets there.
    fn world_now(&self, world: i32) -> Option<String> {
        let t = self.d.t("habitat_asset");
        let come = |n: i32| n == 0 || worldmap::flag(&self.s, n);
        let row = t.ids.iter().rev().find(|&&i| t.i(i, "group_id") == world && come(t.i(i, "scenario_id")))?;
        Some(format!("{}_{}.png", t.s(*row, "asset_group_name"), t.s(*row, "asset_name")))
    }

    pub fn bestiary(&mut self) {
        let all = self.beasts();
        let known: Vec<bool> = all.iter().map(|e| e.rows.iter().any(|&r| self.beaten(r) > 0)).collect();
        let met = known.iter().filter(|k| **k).count();
        let (mut sel, mut top) = (0usize, 0usize);
        let mut world = 1;
        let mut picture: Option<(String, Img)> = None;
        loop {
            self.screen = "bestiary";
            top = top.clamp((sel + 1).saturating_sub(PER), sel).min(all.len().saturating_sub(PER));
            let lairs = if known[sel] { self.lairs(all[sel].rows[0]) } else { vec![] };
            // The worlds it lives in that the story has reached.
            let mut worlds: Vec<i32> = lairs.iter().map(|l| l.0).filter(|&w| self.world_now(w).is_some()).collect();
            worlds.dedup();
            if !worlds.is_empty() && !worlds.contains(&world) {
                world = worlds[0];
            }
            if let Some(file) = self.world_now(world).filter(|f| picture.as_ref().is_none_or(|p| p.0 != *f)) {
                picture = Img::load(&self.dirs.data.join("effect").join(&file)).map(|i| (file, i.scaled(SIDE, SIDE)));
            }
            self.backdrop();
            self.hi.window(8, 8, LIST, 36);
            let t = self.own(283);
            self.hi.text_c(8 + LIST / 2, 19, &t, WHITE);
            let (rx, rw) = (12 + LIST, 620 - LIST);
            self.hi.window(rx, 8, rw, 36);
            let t = self.own(359);
            self.pair(rx + 14, 19, rw - 28, &t, &format!("{met}/{}", all.len()));
            self.hi.window(8, 48, LIST, 384);
            for (k, e) in all.iter().enumerate().skip(top).take(PER) {
                let y = 48 + 16 + (k - top) as i32 * STEP;
                let ink = if k == sel {
                    YELLOW
                } else if known[k] {
                    WHITE
                } else {
                    GREY
                };
                let t = if known[k] { self.beast_name(e.rows[0]) } else { self.own(360) };
                self.hi.text(24, y, &format!("{:03}", e.number), ink);
                self.hi.text(58, y, &t, ink);
                if k == sel {
                    self.hand(24, y, false);
                }
            }
            self.scroll_marks(8, 48, LIST, 384, top, PER, all.len());
            self.hi.window(rx, 48, rw, 384);
            let (mx, my) = (rx + (rw - SIDE) / 2, 56);
            if let Some((_, i)) = &picture {
                self.hi.blit(i, mx, my);
            }
            if known[sel] {
                for (_, _, (u, v)) in lairs.iter().filter(|l| l.0 == world) {
                    let (x, y) = (mx + (u * SIDE as f32) as i32, my + (v * SIDE as f32) as i32);
                    self.hi.disc(x, y, 4, 0xff302000);
                    self.hi.disc(x, y, 3, 0xffffc818);
                }
            } else {
                self.hi.fill(rx, 48, rw, 384, 0x80000010);
            }
            let mut keys = vec![(Key::Pages, self.t(104))];
            if worlds.len() > 1 {
                keys.insert(0, (Key::X, self.own(426)));
            }
            keys.extend([(Key::Ok, self.t(184)), (Key::Back, self.t(2))]);
            self.bar(&keys);
            self.end_frame();
            let nav = self.nav();
            let (was, n) = (sel, all.len());
            if nav & pad::UP != 0 {
                sel = (sel + n - 1) % n;
            } else if nav & pad::DOWN != 0 {
                sel = (sel + 1) % n;
            } else if self.hit(pad::PGUP) {
                sel = sel.saturating_sub(PER);
                top = sel;
            } else if self.hit(pad::PGDN) {
                sel = (sel + PER).min(n - 1);
                top = sel;
            }
            if was != sel {
                self.move_sound();
            }
            if worlds.len() > 1 && self.hit(pad::AUTO) {
                let at = worlds.iter().position(|&w| w == world).unwrap_or(0);
                world = worlds[(at + 1) % worlds.len()];
                self.move_sound();
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
            if self.hit(pad::OK) {
                if known[sel] {
                    self.ok_sound();
                    let row = all[sel].rows.iter().position(|&r| self.beaten(r) > 0).unwrap_or(0);
                    sel = self.beast_page(&all, (sel, row));
                    if self.shut_menu > 0 {
                        return;
                    }
                } else {
                    self.no_sound();
                }
            }
        }
    }

    /// The page about a monster; the shoulder buttons go to the next one
    /// beaten. Returns the entry last shown.
    fn beast_page(&mut self, all: &[Entry], start: (usize, usize)) -> usize {
        let stops: Vec<(usize, usize)> =
            all.iter().enumerate().flat_map(|(e, x)| (0..x.rows.len()).map(move |r| (e, r))).filter(|&(e, r)| self.beaten(all[e].rows[r]) > 0).collect();
        let mut at = stops.iter().position(|s| *s == start).unwrap_or(0);
        loop {
            let (e, r) = stops[at];
            let row = all[e].rows[r];
            let ground = self.d.s("battle_background_asset", self.d.i("picture_book", row, "battle_backgroud_id"), "asset_name").to_string();
            let ground = Img::load(&self.d.root.join("monster").join(format!("{ground}.png")));
            let beast = match self.d.i("picture_book", row, "overwrite_asset_id") {
                0 => monster_picture(&self.d, self.d.i("picture_book", row, "monster_id")),
                a => crate::battle::monster_asset(&self.d, a),
            };
            let total = all[e].rows.iter().map(|&r| self.beaten(r)).sum::<i32>();
            let lines = self.beast_lines(row, total);
            let title = format!("{:03}  {}", all[e].number, self.beast_name(row));
            let last = lines.len().saturating_sub(LINES);
            let mut top = 0usize;
            loop {
                gfx::set_scale(gfx::MEDIUM);
                self.lo.ox = 0;
                self.lo.clear(0xff000000);
                if let Some(b) = &ground {
                    crate::battle::ground(&mut self.lo, b);
                }
                if let Some(i) = &beast {
                    self.lo.blit(i, MIDDLE.0 - i.w / 2, MIDDLE.1 - i.h / 2);
                }
                self.enlarge();
                self.hi.window(AT, 8, WIDE, 36);
                self.hi.text_c(AT + WIDE / 2, 19, &title, WHITE);
                self.hi.tri(AT + 14, 26, 6, 3, WHITE);
                self.hi.tri(AT + WIDE - 14, 26, 6, 1, WHITE);
                self.hi.window(AT, 48, WIDE, 384);
                for (k, l) in lines.iter().skip(top).take(LINES).enumerate() {
                    let y = 48 + 16 + k as i32 * 22;
                    match l {
                        Line::Gap => {}
                        Line::Pair(a, b) => self.pair(AT + 14, y, WIDE - 44, a, b),
                        Line::Head(t) => {
                            self.hi.text(AT + 14, y, t, CYAN);
                        }
                        Line::Item(t) => self.label(AT + 30, y, t, WHITE),
                    }
                }
                self.scroll_marks(AT, 48, WIDE, 384, top, LINES, lines.len());
                let (a, b) = if self.p.on_glass() {
                    ("L".into(), "R".into())
                } else if self.p.pad_used {
                    ("LB".into(), "RB".into())
                } else {
                    (self.p.binds.key_of(8), self.p.binds.key_of(9))
                };
                self.cap(AT + 26, 16, &a, self.p.pad_used);
                self.cap(AT + WIDE - 46, 16, &b, self.p.pad_used);
                let keys = [(Key::Dirs, self.own(425)), (Key::Back, self.t(2))];
                self.bar(&keys);
                self.end_frame();
                let nav = self.nav();
                if nav & pad::UP != 0 {
                    top = top.saturating_sub(1);
                } else if nav & pad::DOWN != 0 {
                    top = (top + 1).min(last);
                }
                if self.hit(pad::BACK) {
                    self.back_sound();
                    return e;
                }
                let n = stops.len();
                let to = (at + if self.hit(pad::PGUP) { n - 1 } else { usize::from(self.hit(pad::PGDN)) }) % n;
                if to != at {
                    self.move_sound();
                    at = to;
                    break;
                }
            }
        }
    }

    fn beast_lines(&self, row: i32, total: i32) -> Vec<Line> {
        let (d, m) = (&self.d, self.d.i("picture_book", row, "monster_id"));
        // Some keep their numbers to themselves ("???").
        let told = d.i("picture_book", row, "status_display") != 0;
        let secret = self.own(360);
        let num = |c: &str| if told { d.i("monster", m, c).to_string() } else { secret.clone() };
        let pair = |w: i32, c: &str| Line::Pair(self.own(w), num(c));
        let mut v = vec![Line::Pair(self.own(366), total.min(99999).to_string()), pair(146, "lv"), Line::Gap];
        v.extend([Line::Pair(self.t(53), num("hp")), Line::Pair(self.t(283), num("mp"))]);
        v.extend(
            [(201, "attack"), (202, "defense"), (203, "evasion_rate"), (204, "ability_defense"), (200, "ability_attack"), (205, "magic_evasion_rate")]
                .map(|(w, c)| pair(w, c)),
        );
        v.extend([Line::Gap, Line::Pair(self.t(23), num("gill")), Line::Pair(self.t(24), num("exp"))]);
        let list = |v: &mut Vec<Line>, head: i32, mut what: Vec<String>, none: i32| {
            v.push(Line::Head(self.own(head)));
            what = what.into_iter().fold(vec![], |mut l, t| {
                if !l.contains(&t) {
                    l.push(t)
                }
                l
            });
            if !told {
                what = vec![secret.clone()];
            } else if what.is_empty() {
                what = vec![self.own(none)];
            }
            v.extend(what.into_iter().map(Line::Item));
        };
        let goods = |kind: &str, n: i32| {
            (1..=n).map(|k| d.i("monster", m, &format!("{kind}_content_id{k}"))).filter(|&c| c > 0).map(|c| d.name(c).to_string()).collect::<Vec<_>>()
        };
        list(&mut v, 403, goods("steal", 4), 371);
        list(&mut v, 402, goods("drop", 8), 371);
        v.push(Line::Gap);
        let kinds = d.species(d.i("monster", m, "species"));
        list(&mut v, 372, SPECIES.iter().filter(|s| kinds.contains(&s.0)).map(|s| self.own(s.1)).collect(), 371);
        let wards = d.attributes(d.i("monster", m, "resistance_attribute"));
        for (word, kind) in [(368, 1), (369, 2), (370, 4), (447, 3)] {
            v.push(Line::Gap);
            list(&mut v, word, ELEMENTS.iter().filter(|e| wards.contains(&(e.0, kind))).map(|e| self.own(e.1)).collect(), 371);
        }
        v.push(Line::Gap);
        list(&mut v, 367, self.lairs(row).into_iter().map(|l| d.msg(d.s("area", l.1, "area_name")).to_string()).collect(), 371);
        v
    }
}
