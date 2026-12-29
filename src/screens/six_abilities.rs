//! FFVI's Abilities page: magic, espers and each hero's own arts.
use super::six_menu::{DUALCAST, MAGIC, NO_STONE, RAGE};
use crate::device::platform as pad;
use crate::draw::gfx::{self, CYAN, GREY, WHITE, YELLOW};
use crate::game::ui::{Key, RW, RX};
use crate::game::Game;
use crate::rules::*;
use crate::screens::six_menu::step;
use crate::script::Flow;

/// The kinds of magic and skills: the command, the word, `ability_group_id`.
const SKILLS: [(&[i32], i32, i32); 6] = [(&[MAGIC, DUALCAST], 172, 1), (&[12], 173, 3), (&[15], 174, 4), (&[17], 175, 5), (&[23], 176, 8), (&[22], 177, 6)];
/// Blitz: its moves stand in rows, each with its buttons.
const BLITZ: i32 = 4;
/// One entry of the Abilities page's first window.
pub(super) struct Kinds {
    pub(super) word: i32,
    /// 0: the magicite.
    pub(super) group: i32,
    pub(super) list: Vec<i32>,
}

/// Where the hand is on the page.
struct Abilities {
    w: usize,
    kind: usize,
    sel: usize,
    inside: bool,
    /// What a magicite teaches is shown.
    taught: bool,
    /// Putting the spells in order by hand, and the one picked up (case `spells-sort`).
    by_hand: bool,
    held: Option<usize>,
}
/// What there is to see: the member, the kinds, the list of the chosen one,
/// and what the hand is on.
struct View {
    c: Char,
    kinds: Vec<Kinds>,
    group: i32,
    list: Vec<i32>,
    cols: usize,
    per: usize,
    at: i32,
    stone: bool,
}
impl Game {
    pub(super) fn kinds(&self, w: usize) -> Vec<Kinds> {
        let c = &self.s.party[w];
        let own = c.six_commands(&self.d, false);
        let mut v = Vec::new();
        if !self.s.espers.is_empty() && !NO_STONE.contains(&c.cid) {
            v.push(Kinds { word: 171, group: 0, list: (1..=27).collect() });
        }
        for (commands, word, group) in SKILLS {
            let list = c.six_known(&self.d, group);
            // (Magic shows once there is a spell: case `magicite`)
            if commands.iter().any(|k| own.contains(k)) && (group != 1 || !list.is_empty()) {
                v.push(Kinds { word, group, list });
            }
        }
        // With nothing at all there is a grey Magic (case `imp-menu`).
        if v.is_empty() {
            v.push(Kinds { word: SKILLS[0].1, group: SKILLS[0].2, list: Vec::new() });
        }
        v
    }
    /// The member's name, figure and MP at the top right.
    pub(super) fn six_head(&mut self, w: usize, turns: bool) {
        let c = self.s.party[w].clone();
        let (bx, bw) = (RX + 154, RW - 154);
        self.hi.window(bx, 8, bw, 80);
        let (job, mid) = (self.job_name(c.job), bx + bw / 2);
        let x = mid - (gfx::text_w(&c.name) + 60) / 2;
        self.hi.text(x, 17, &c.name, WHITE);
        self.hi.text_s(x + gfx::text_w(&c.name) + 8, 22, &job, 0xffc8ccf0, 1);
        if turns {
            self.hi.tri(bx + 14, 24, 6, 3, WHITE);
            self.hi.tri(bx + bw - 14, 24, 6, 1, WHITE);
        }
        self.hi.rule(bx + 12, 36, bw - 24);
        self.member(&c, "Default_00", bx + 40, 17);
        if self.six_shows_mp(&c) {
            let mp = self.own(148);
            self.hi.text(bx + 118, 46, &mp, CYAN);
            self.hi.text_r(bx + 262, 46, &format!("{} / {}", c.mp, c.mmp), WHITE);
        }
        self.signs(&c, bx + 8, 44);
        if c.esper > 0 {
            let n = self.d.plain_name(esper_content(&self.d, c.esper));
            self.hi.text_s(bx + 118, 70, &n, WHITE, 1);
        }
    }
    /// The description, with the cost at its right.
    pub(super) fn six_about(&mut self, t: &str, cost: Option<i32>) {
        self.info_box(t);
        if let Some(n) = cost {
            let word = self.own(179);
            self.hi.text_r(RX + RW - 16, 408, &n.to_string(), WHITE);
            self.hi.text_r(RX + RW - 56, 408, &word, CYAN);
        }
    }
    /// The Abilities page, from choosing whose on.
    pub fn six_abilities(&mut self) -> Flow {
        let mut who = None;
        while let Some(w) = self.pick_member(1, who) {
            match self.six_ability_page(w) {
                Ok(w) => who = Some(w),
                Err(f) => return f,
            }
        }
        Flow::Go
    }
    fn six_ability_page(&mut self, w: usize) -> Result<usize, Flow> {
        let mut p = Abilities { w, kind: 0, sel: 0, inside: false, taught: false, by_hand: false, held: None };
        loop {
            self.screen = if p.taught { "magicite" } else { "magic" };
            let v = self.ability_view(&mut p);
            self.draw_abilities(&p, &v);
            self.end_frame();
            if let Some(done) = self.ability_keys(&mut p, &v) {
                return done;
            }
        }
    }
    fn ability_view(&self, p: &mut Abilities) -> View {
        let c = self.s.party[p.w].clone();
        let kinds = self.kinds(p.w);
        p.kind = p.kind.min(kinds.len().saturating_sub(1));
        let (group, list) = kinds.get(p.kind).map_or((-1, Vec::new()), |k| (k.group, k.list.clone()));
        let (cols, per) = if group == BLITZ { (1, 6) } else { (3, 9) };
        p.sel = p.sel.min(list.len().saturating_sub(1));
        let at = list.get(p.sel).copied().filter(|_| p.inside).unwrap_or(0);
        let stone = group == 0 && self.s.espers.contains(&at);
        View { c, kinds, group, list, cols, per, at, stone }
    }
    fn draw_abilities(&mut self, p: &Abilities, v: &View) {
        let &Abilities { w, kind, inside, taught, by_hand, .. } = p;
        let &View { group, at, stone, .. } = v;
        let (c, kinds, list) = (&v.c, &v.kinds, &v.list);
        let n = list.len();
        self.backdrop();
        self.left_column(1, true);
        self.hi.window(RX, 8, 150, 80);
        for (k, x) in kinds.iter().enumerate() {
            let hand = by_hand && k == kind;
            let (y, t) = (18 + k as i32 * 21, self.own(if hand { 230 } else { x.word }));
            let col = if x.list.is_empty() {
                GREY
            } else if k == kind && !hand {
                YELLOW
            } else {
                WHITE
            };
            self.hi.text(RX + 40, y, &t, col);
            if k == kind {
                self.hand(RX + 36, y, inside);
            }
        }
        self.six_head(w, !(inside && group > 1) && !taught);
        self.hi.window(RX, 92, RW, 264);
        if n == 0 {
            let t = self.own(178);
            self.hi.text_c(RX + RW / 2, 210, &t, WHITE);
        }
        let cost = |g: &Game, a: i32| c.mp_cost(&g.d, g.d.i("ability", a, "use_value"));
        if taught {
            self.six_teaches(w, at);
        } else {
            self.ability_rows(p, v);
        }
        let spell = if group == 0 && stone {
            esper_summon(&self.d, at)
        } else if group > 0 {
            at
        } else {
            0
        };
        let price = (spell > 0 && [0, 1, 5].contains(&group)).then(|| cost(self, spell));
        let t = if spell > 0 { self.d.info(self.d.content_of_ability(spell)).to_string() } else { String::new() };
        self.six_about(&t, price);
        let mut bar = Vec::new();
        if inside && group == 0 {
            bar.push((Key::X, crate::data::strip(self.d.msg(if taught { "MSG_SYSTEM_CS_6_004" } else { "MSG_SYSTEM_CS_6_003" }))));
        } else if inside && group == 1 && !by_hand {
            bar.push((Key::X, self.own(150)));
        }
        if inside && group == 0 && !taught {
            // (cases `magicite`, `results-magic`)
            let held = stone && c.esper == at;
            bar.insert(0, (Key::Pages, self.own(223)));
            bar.extend([(Key::Ok, self.own(if held { 185 } else { 135 })), (Key::Back, self.t(2))]);
            self.bar(&bar);
        } else {
            self.bar_ok(&bar);
        }
    }
    fn ability_rows(&mut self, p: &Abilities, v: &View) {
        let &Abilities { sel, inside, held, .. } = p;
        let &View { cols, per, .. } = v;
        let list = &v.list;
        let n = list.len();
        let row = 252 / per as i32;
        let top = (sel / cols).saturating_sub(per - 1);
        for (k, &a) in list.iter().enumerate().skip(top * cols).take(per * cols) {
            let (x, y) = (RX + 36 + (k % cols) as i32 * 136, 104 + (k / cols - top) as i32 * row);
            let on = inside && k == sel;
            self.ability_row(p, v, (k, a), (x, y));
            if held == Some(k) {
                self.hand(x + 4, y, true);
            }
            if on {
                self.hand(x - 4, y, false);
            }
        }
        self.scroll_marks(RX, 92, RW, 264, top, per, n.div_ceil(cols));
    }
    /// One of them: an esper with the mark of who holds it, or a spell or art.
    fn ability_row(&mut self, p: &Abilities, v: &View, (k, a): (usize, i32), (x, y): (i32, i32)) {
        let &Abilities { sel, inside, held, .. } = p;
        let (group, c) = (v.group, &v.c);
        let on = inside && k == sel;
        if group == 0 {
            // Each magicite has its own place; the mark tells
            // whether this member holds it, or another.
            if self.s.espers.contains(&a) {
                if let Some(o) = self.s.party.iter().chain(&self.s.reserve).find(|o| o.esper == a).map(|o| o.cid) {
                    self.hi.tick(x - 2, y + 2, if o == c.cid { 0xff30a050 } else { 0xff3080d0 });
                }
                let t = self.d.plain_name(esper_content(&self.d, a));
                self.hi.text(x + 14, y, &t, if on { YELLOW } else { WHITE });
            }
        } else {
            let ok = !inside || self.six_usable(c, a);
            let col = if (on && held.is_none() || held == Some(k)) && ok {
                YELLOW
            } else if ok {
                WHITE
            } else {
                GREY
            };
            if group == RAGE {
                let m = self.d.i("ability", a, "data_a");
                let t = crate::data::strip(self.d.msg(self.d.s("monster", m, "mes_id_name")));
                let t = self.fit(&t, 124);
                self.hi.text(x, y, &t, col);
            } else {
                let content = self.d.content_of_ability(a);
                self.row_name(x, y, content, col);
            }
            if group == BLITZ {
                self.six_blitz_keys(a, x + 150, y - 6);
            }
        }
    }
    /// The buttons; `Some` when the page is left.
    fn ability_keys(&mut self, p: &mut Abilities, v: &View) -> Option<Result<usize, Flow>> {
        let &View { group, cols, per, at, stone, .. } = v;
        let (c, kinds, n) = (&v.c, &v.kinds, v.list.len());
        if !p.taught && !p.by_hand && !(p.inside && group > 1) {
            if let Some(m) = self.turn_member(p.w) {
                (p.w, p.kind, p.sel, p.inside) = (m, 0, 0, false);
                return None;
            }
        }
        let nav = self.nav();
        if !p.inside {
            if kinds.len() > 1 && nav & (pad::UP | pad::DOWN) != 0 {
                let m = kinds.len();
                p.kind = if nav & pad::UP != 0 { (p.kind + m - 1) % m } else { (p.kind + 1) % m };
                p.sel = 0;
                self.move_sound();
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return Some(Ok(p.w));
            }
            if self.hit(pad::OK) {
                if n > 0 {
                    (p.inside, p.sel) = (true, 0);
                    self.ok_sound();
                } else {
                    self.no_sound();
                }
            }
            return None;
        }
        if !p.taught && nav & pad::DIRS != 0 {
            self.move_sound();
            p.sel = step(p.sel, n, cols, nav);
        }
        // (as the page keys do in a fight's lists: `long-lists`)
        if !p.taught && n > 0 {
            let to = if self.hit(pad::PGDN) {
                (p.sel + per * cols).min(n - 1)
            } else if self.hit(pad::PGUP) {
                p.sel.saturating_sub(per * cols)
            } else {
                p.sel
            };
            if to != p.sel {
                self.move_sound();
                p.sel = to;
            }
        }
        if self.hit(pad::BACK) && p.by_hand {
            self.back_sound();
            if p.held.take().is_none() {
                (p.by_hand, p.sel) = (false, 0);
            }
            return None;
        }
        if p.by_hand {
            if self.hit(pad::OK) {
                self.ok_sound();
                match p.held.take() {
                    None => p.held = Some(p.sel),
                    Some(from) => self.s.party[p.w].spells_by_hand.swap(from, p.sel),
                }
            }
            return None;
        }
        if self.hit(pad::BACK) {
            self.back_sound();
            // (from what a stone teaches, too, straight out of the list)
            (p.inside, p.taught) = (false, false);
            return None;
        }
        if self.hit(pad::AUTO) {
            match group {
                0 if stone => {
                    p.taught = !p.taught;
                    self.ok_sound();
                }
                1 if !p.by_hand => {
                    self.ok_sound();
                    p.by_hand = self.six_sort(p.w);
                    if p.by_hand {
                        p.sel = 0;
                    }
                }
                _ => self.no_sound(),
            }
            return None;
        }
        if self.hit(pad::OK) {
            if group == 0 {
                if stone {
                    self.ok_sound();
                    self.six_take_stone(p.w, at);
                } else {
                    self.no_sound();
                }
            } else if !self.six_usable(c, at) {
                self.no_sound();
            } else {
                self.ok_sound();
                if let Some(f) = self.six_cast(p.w, at) {
                    return Some(Err(f));
                }
            }
        }
        None
    }
    /// The buttons a Blitz asks for in a fight.
    pub(super) fn six_blitz_keys(&mut self, a: i32, x: i32, y: i32) {
        use crate::battle::six_orders::{button, BLITZES, FIRST_BLITZ};
        let Some(keys) = BLITZES.get((a - FIRST_BLITZ) as usize) else { return };
        for (k, &b) in keys.iter().enumerate() {
            button(self, b, x + k as i32 * 28, y, WHITE);
        }
        self.key_cap(Key::Ok, x + keys.len() as i32 * 28 + 4, y + 4);
    }
    /// What a magicite teaches this member, how far they are, how fast it
    /// goes, and what it adds at a level.
    pub(super) fn six_teaches(&mut self, w: usize, esper: i32) {
        let stone = esper_content(&self.d, esper);
        let name = self.d.plain_name(stone);
        if let Some(o) = self.s.party.iter().chain(&self.s.reserve).position(|o| o.esper == esper) {
            self.hi.tick(RX + 34, 106, if o == w { 0xff30a050 } else { 0xff3080d0 });
        }
        self.hi.text(RX + 50, 104, &name, YELLOW);
        self.hand(RX + 32, 104, false);
        let (p, r) = (self.own(182), self.own(181));
        self.hi.text_r(RX + 280, 104, &p, CYAN);
        self.hi.text_r(RX + RW - 24, 104, &r, CYAN);
        let c = self.s.party[w].clone();
        let lt = self.d.t("learning");
        let rows: Vec<(i32, i32)> =
            lt.ids.iter().filter(|&&r| lt.i(r, "type_id") == 2 && lt.i(r, "value1") == stone).map(|&r| (lt.i(r, "content_id"), lt.i(r, "value2"))).collect();
        for (k, (content, rate)) in rows.into_iter().enumerate() {
            let y = 132 + k as i32 * 27;
            let ab = self.d.i("content", content, "type_value");
            let done = if c.known.contains(&ab) { 100 } else { c.learning.get(&ab).copied().unwrap_or(0) };
            self.row_name(RX + 50, y, content, WHITE);
            self.hi.text_r(RX + 280, y, &format!("{done} %"), WHITE);
            self.hi.text_r(RX + RW - 24, y, &format!("x {rate}"), WHITE);
        }
        if let Some(b) = esper_bonus(esper) {
            let (t, b) = (self.own(180), self.bonus_words(b));
            self.hi.text(RX + 50, 326, &t, CYAN);
            self.hi.text(RX + 200, 326, &b, WHITE);
        }
    }
    pub fn bonus_words(&self, b: Bonus) -> String {
        use Bonus::*;
        let n = match b {
            Hp(10) => 151,
            Hp(30) => 152,
            Hp(_) => 153,
            Mp(10) => 154,
            Mp(30) => 155,
            Mp(_) => 156,
            Str(1) => 159,
            Str(_) => 160,
            Spd(1) => 161,
            Spd(_) => 167,
            Sta(1) => 162,
            Sta(_) => 163,
            Mag(1) => 164,
            Mag(_) => 165,
        };
        crate::data::strip(self.d.msg(&format!("MSG_MAG_INF_{n}")))
    }
    /// OK on a magicite: takes it, from whoever holds it if the player says
    /// so, or puts one's own back.
    pub(super) fn six_take_stone(&mut self, w: usize, e: i32) {
        if self.s.party[w].esper == e {
            self.s.party[w].esper = 0;
            return;
        }
        let holder = self.s.party.iter().chain(&self.s.reserve).find(|c| c.esper == e).map(|c| c.name.clone());
        if let Some(h) = holder {
            let stone = self.d.plain_name(esper_content(&self.d, e));
            let q = self.d.msg("MSG_SYSTEM_183").replace("(BEAST_N)", &stone).replace("(CHR_N1)", &h).replace("(CHR_N2)", &self.s.party[w].name);
            if !self.ask_over(&crate::data::strip(&q), true) {
                return;
            }
            for c in self.s.party.iter_mut().chain(self.s.reserve.iter_mut()).filter(|c| c.esper == e) {
                c.esper = 0;
            }
        }
        (self.s.party[w].esper, self.s.party[w].took_stone) = (e, true);
    }
}
