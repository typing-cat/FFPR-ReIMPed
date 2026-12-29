//! What a won fight of FFVI brought (cases `results`, `results-magic`): gil,
//! experience and Magic AP above, the party's shares or a new level below
//! them, what was learnt under both; the things found last. Measured on the
//! original's screen (1280x720), brought to ours: x*0.6-24, y*0.6+16.
use super::*;

const WIDE: i32 = 358;
/// Lines of the learnt in sight.
const LINES: usize = 9;

/// The upper windows, the same on every page.
pub(super) struct Spoils {
    pub gil: i32,
    pub exp: i32,
    pub ap: i32,
    pub learnt: Vec<String>,
    /// Who, before and after, and the levels gained.
    pub grown: Vec<(usize, Char, Char, i32)>,
    /// Things found, with their number.
    pub found: Vec<(String, i32)>,
}

impl Battle {
    /// Page after page until all is told.
    pub(super) fn six_spoils(&mut self, g: &mut Game, s: &Spoils) {
        for i in self.heroes_up() {
            self.units[i].pose = "Default_00";
        }
        // Away from the party: at the right when it stands at the left.
        let left = self.heroes().all(|i| self.units[i].x < W / 4);
        let x = if left { W - 16 - WIDE } else { 16 };
        let ups: Vec<&(usize, Char, Char, i32)> = s.grown.iter().filter(|u| u.3 > 0).collect();
        let more = |n: usize| n < ups.len() || !s.found.is_empty();
        let mut top = 0;
        self.six_shares(g, s, x, more(0), &mut top);
        for (n, u) in ups.iter().enumerate() {
            let i = self.hero_at(u.0);
            (self.units[i].hp, self.units[i].mhp) = (u.2.hp, u.2.mhp);
            self.six_page_of(g, s, x, more(n + 1), &mut top, |g| Self::six_risen(g, u, x));
        }
        for (n, page) in s.found.chunks(6).enumerate() {
            let last = (n + 1) * 6 >= s.found.len();
            let mut t = 0.0;
            loop {
                self.draw(g);
                gfx::set_scale(gfx::MEDIUM);
                g.hi.window(x, 62, WIDE, 36);
                let head = g.t(25);
                g.hi.text_c(x + WIDE / 2, 73, &head, WHITE);
                g.hi.window(x, 102, WIDE, 122);
                for (k, (name, n)) in page.iter().enumerate() {
                    let y = 113 + k as i32 * 17;
                    g.label(x + 13, y, name, WHITE);
                    g.hi.text(x + 230, y, &format!(": {n}"), WHITE);
                }
                self.hint(g, 229, if last { 1 } else { 26 }, x + WIDE - 2);
                if Self::six_told(g, &mut t, 0.23) {
                    break;
                }
            }
        }
    }
    /// The shares, running down as they are taken in; who reaches a new
    /// level has "LEVEL UP" in place of the experience still needed.
    fn six_shares(&mut self, g: &mut Game, s: &Spoils, x: i32, more: bool, top: &mut usize) {
        let mut t = 0.0f32;
        let rows: Vec<(String, i32, i32, i32)> = s.grown.iter().map(|(_, a, b, n)| (b.name.clone(), a.next_exp(&g.d), b.exp - a.exp, *n)).collect();
        loop {
            self.six_upper(g, s, x, more, top);
            let (b, c) = (g.t(24), g.t(78));
            g.hi.text_r(x + 180, 130, &b, CYAN);
            g.hi.text_r(x + 347, 130, &c, CYAN);
            for (k, (name, first, each, up)) in rows.iter().enumerate() {
                let got = (*each as f32 * ((t - 0.7) / 1.0).clamp(0.0, 1.0)) as i32;
                let y = 147 + k as i32 * 17;
                g.hi.text(x + 13, y, name, WHITE);
                g.hi.text_r(x + 180, y, &(each - got).to_string(), WHITE);
                if *up > 0 && got >= *first {
                    let t = g.own(107);
                    g.hi.text_r(x + 347, y, &t, YELLOW);
                } else {
                    g.hi.text_r(x + 347, y, &(first - got).max(0).to_string(), WHITE);
                }
            }
            if Self::six_told(g, &mut t, 0.3) {
                if t >= 1.7 {
                    return;
                }
                t = 1.7;
            }
        }
    }
    fn six_page_of(&mut self, g: &mut Game, s: &Spoils, x: i32, more: bool, top: &mut usize, page: impl Fn(&mut Game)) {
        let mut t = 0.0;
        g.se(911);
        loop {
            self.six_upper(g, s, x, more, top);
            page(g);
            if Self::six_told(g, &mut t, 0.23) {
                return;
            }
        }
    }
    /// Gil, experience and Magic AP, and what was learnt.
    fn six_upper(&mut self, g: &mut Game, s: &Spoils, x: i32, more: bool, top: &mut usize) {
        self.draw(g);
        gfx::set_scale(gfx::MEDIUM);
        g.hi.window(x, 62, WIDE, 53);
        g.hi.window(x, 118, WIDE, 106);
        for (k, (word, n)) in [(23, s.gil), (24, s.exp)].into_iter().enumerate() {
            let (y, t) = (73 + k as i32 * 18, g.t(word));
            g.hi.text(x + 13, y, &t, CYAN);
            g.hi.text_r(x + 166, y, &n.to_string(), WHITE);
        }
        // (`ResultGetPointController.SetData`: hidden before the first magicite)
        if !g.s.espers.is_empty() {
            let t = g.own(103);
            g.hi.text(x + 193, 73, &t, CYAN);
            g.hi.text_r(x + 347, 73, &s.ap.to_string(), WHITE);
        }
        let mut under = 229;
        if !s.learnt.is_empty() {
            g.hi.window(x, 228, WIDE, 174);
            let last = s.learnt.len().saturating_sub(LINES);
            let nav = if last > 0 { g.nav() } else { 0 };
            if nav & pad::UP != 0 {
                *top = top.saturating_sub(1);
            } else if nav & pad::DOWN != 0 {
                *top = (*top + 1).min(last);
            }
            for (k, l) in s.learnt.iter().skip(*top).take(LINES).enumerate() {
                // (the spell's picture stands before its name, in the line)
                let (y, at) = (239 + k as i32 * 17, l.find('<').unwrap_or(0));
                g.hi.text(x + 13, y, &l[..at], WHITE);
                g.label(x + 13 + gfx::text_w(&l[..at]), y, &l[at..], WHITE);
            }
            if *top > 0 {
                g.hi.tri(x + WIDE / 2, 230, 7, 0, WHITE);
            }
            if *top < last {
                g.hi.tri(x + WIDE / 2, 399, 7, 2, WHITE);
            }
            under = 407;
        }
        self.hint(g, under, if more { 26 } else { 1 }, x + WIDE - 2);
    }
    /// A new level: before and after, and the magicite's gift.
    fn six_risen(g: &mut Game, (_, a, b, _): &(usize, Char, Char, i32), x: i32) {
        g.hi.text(x + 13, 130, &b.name, WHITE);
        let mut rows = vec![(g.t(52), a.lv, b.lv), (g.t(53), a.mhp, b.mhp)];
        if g.six_shows_mp(b) {
            rows.push((g.t(283), a.mmp, b.mmp));
        }
        for (k, (word, was, is)) in rows.into_iter().enumerate() {
            let y = 147 + k as i32 * 17;
            g.hi.text(x + 13, y, &word, CYAN);
            g.hi.text_r(x + 98, y, &was.to_string(), WHITE);
            slant(g, x + 108, y + 2);
            g.hi.text_r(x + 167, y, &is.to_string(), GREEN);
        }
        if let Some(gift) = esper_bonus(b.esper) {
            let (word, gift) = (g.own(443), g.bonus_words(gift));
            g.hi.text(x + 13, 198, &word, CYAN);
            g.hi.text(x + 25 + gfx::text_w(&word), 198, &gift, WHITE);
        }
    }
    /// Ends a picture; true once a key may and does close it.
    fn six_told(g: &mut Game, t: &mut f32, wait: f32) -> bool {
        gfx::set_scale(2);
        g.end_frame();
        *t += g.dt;
        if *t > wait && (g.hit(pad::OK) || g.hit(pad::BACK)) {
            g.ok_sound();
            return true;
        }
        if *t > 20.0 {
            return true;
        }
        false
    }
}

/// The green arrow upwards between the old value and the new.
fn slant(g: &mut Game, x: i32, y: i32) {
    const ROWS: [&str; 10] =
        ["..#######.", "...######.", "....#####.", "...######.", "..#######.", ".#####.##.", "#####...#.", ".###......", "..#.......", ".........."];
    for (r, l) in ROWS.iter().enumerate() {
        for (c, _) in l.bytes().enumerate().filter(|b| b.1 == b'#') {
            g.hi.fill(x + c as i32, y + r as i32, 1, 1, GREEN);
        }
    }
}
