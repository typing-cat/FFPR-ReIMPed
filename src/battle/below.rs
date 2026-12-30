//! A fight on the 2nd display: everyone's numbers and conditions, and all
//! there is to know about the foes (`foe_facts.rs`). If the player wants, nothing
//! the game keeps to itself: a foe's HP only once Libra has told it, and of its
//! conditions those that came in the fight.
use super::panel::{ail_word, atb_row};
use super::*;
use crate::draw::gfx::CYAN;

/// The foes' window, and the party's right of it with the fights' own rows,
/// as in the main window.
const PARTY_W: i32 = 356;
const PARTY_X: i32 = W - 8 - PARTY_W;
const FOES_X: i32 = 8;
const FOES_W: i32 = PARTY_X - 4 - FOES_X;
const TALL: i32 = crate::game::ui::BAR_Y - 12;

impl Battle {
    /// The conditions worth a word: their sign and name, each once. The name
    /// is the data's own (`condition.mes_id_name`).
    pub(super) fn ails(&self, d: &crate::data::Data, i: usize, kept: bool) -> Vec<(i32, String)> {
        const NEAR_FALL_T: i32 = 4;
        let u = &self.units[i];
        let mut out: Vec<(i32, String)> = Vec::new();
        for &(c, _) in &u.cond {
            if u.hero.is_none() && kept && u.told != u.monster && u.born.1.contains(&c) || d.i("condition", c, "condition_type") == NEAR_FALL_T {
                continue;
            }
            let key = d.s("condition", c, "mes_id_name");
            // (without one the fight's own word)
            let name = if d.has_msg(key) { crate::data::strip(d.msg(key)) } else { ail_word(c).map_or(String::new(), |n| d.sys(n).to_string()) };
            let sign = d.i("condition", c, "icon_id");
            if (sign > 0 || !name.is_empty()) && !out.iter().any(|o| *o == (sign, name.clone())) {
                out.push((sign, name));
            }
        }
        out
    }
    pub(super) fn below(&mut self, g: &mut Game) {
        let show = |u: &Unit| u.up() && !u.hidden && !u.away;
        let mut foes: Vec<usize> = self.foes().filter(|&i| show(&self.units[i])).collect();
        let heroes: Vec<usize> = self.heroes().collect();
        // What a foe has from the start only Libra tells.
        for &i in &foes {
            let u = &mut self.units[i];
            if u.born.0 != u.monster {
                u.born = (u.monster, u.cond.iter().map(|c| c.0).collect());
            }
        }
        let kept = g.settings.foes_kept;
        if !kept {
            self.learn_facts(g, &foes);
        }
        // Foes the fight's own list keeps as one (Ymir and his shell) stay one,
        // but for the parts Libra has told, unless the player wants to know all.
        let one = |i: usize| g.d.ways.one_foe.iter().position(|w| !w.1 && w.0.contains(&self.units[i].monster));
        let told = |i: usize| self.units[i].told != 0 && self.units[i].told == self.units[i].monster;
        let all = foes.clone();
        foes.retain(|&i| {
            !kept
                || told(i)
                || one(i).is_none_or(|w| all.iter().find(|&&o| one(o) == Some(w)) == Some(&i) && !all.iter().any(|&o| one(o) == Some(w) && told(o)))
        });
        let gauge = |i: usize| {
            let u = &self.units[i];
            let trance = self.rules == Rules::Six && u.has(TRANCE) && self.trance > 0.0 && u.hp > 0;
            let full = if trance {
                self.trance / self.tranced.max(0.1)
            } else if self.rules == Rules::Six && u.hp == 0 {
                0.0
            } else {
                self.atb.get(i).copied().unwrap_or(0.0)
            };
            (full, trance)
        };
        let key: Vec<_> = heroes
            .iter()
            .chain(&foes)
            .map(|&i| {
                let u = &self.units[i];
                let own = u.hero.and_then(|k| g.s.party.get(k)).map(|c| (c.mp, c.mmp, c.charges));
                let ails: Vec<i32> = u.cond.iter().map(|c| c.0).collect();
                // (the gauge is 64 dots long)
                let full = if u.hero.is_some() { ((gauge(i).0 * 64.0) as i32, gauge(i).1) } else { (0, false) };
                (i, u.monster, u.hp, u.mhp, (u.told, u.mp, u.robbed, self.guards(i)), own, ails, full)
            })
            .collect();
        let me = &*self;
        // (a scene that puts the windows away puts these away too)
        let bare = self.hide_ui;
        g.draw_below((1, bare, kept, self.lores.len(), self.active, key), |g| {
            if bare {
                return g.tabs(2);
            }
            g.hi.window(PARTY_X, 8, PARTY_W, TALL);
            g.hi.window(FOES_X, 8, FOES_W, TALL);
            let step = (TALL - 20) / heroes.len().max(4) as i32;
            for (n, &i) in heroes.iter().enumerate() {
                if n > 0 {
                    g.hi.rule(PARTY_X + 12, 14 + n as i32 * step, PARTY_W - 24);
                }
                me.hero_below(g, i, 26 + n as i32 * step, gauge(i));
            }
            if !kept {
                me.foes_told(g, &foes, (FOES_X + 14, 24, FOES_W - 28, TALL - 20));
                return g.tabs(2);
            }
            let step = ((TALL - 20) / foes.len().max(1) as i32).min(66);
            for (n, &i) in foes.iter().enumerate() {
                let (x, y) = (FOES_X + 14, 24 + n as i32 * step);
                let u = &me.units[i];
                let told = told(i);
                g.hi.text(x, y, &u.name, WHITE);
                let mut left = x + 4;
                if told {
                    let t = format!("{} {}/{}", g.t(53), u.hp.max(0), u.mhp);
                    g.hi.text(left, y + 21, &t, if g.d.near_death(u.hp, u.mhp) { YELLOW } else { CYAN });
                    left += gfx::text_w(&t) + 12;
                }
                if told || one(i).is_none() {
                    me.signs_below(g, i, (left, y + 21), FOES_X + FOES_W - 14 - left);
                }
            }
            g.tabs(2);
        });
    }
    fn hero_below(&self, g: &mut Game, i: usize, y: i32, (full, trance): (f32, bool)) {
        let u = &self.units[i];
        let k = u.hero.unwrap();
        let ink = if u.hp == 0 {
            if self.rules == Rules::Six {
                GREY
            } else {
                RED
            }
        } else if g.d.near_death(u.hp, u.mhp) {
            if self.rules == Rules::Six {
                RED
            } else {
                YELLOW
            }
        } else {
            WHITE
        };
        g.hi.text(
            PARTY_X + 16,
            y,
            &u.name,
            if self.active == Some(i) {
                YELLOW
            } else if u.hp == 0 {
                ink
            } else {
                WHITE
            },
        );
        if !self.atb.is_empty() {
            atb_row(g, k, (PARTY_X + 2, y), (u.hp, u.mhp, ink), full, trance);
        } else {
            g.hi.text_r(PARTY_X + 206, y, &u.hp.to_string(), ink);
            g.hi.text(PARTY_X + 210, y, "/", WHITE);
            g.hi.text_r(PARTY_X + 264, y, &u.mhp.to_string(), WHITE);
        }
        let mut y = y + 26;
        // (a guest is no longer in the party once the fight is won)
        if let Some(c) = g.s.party.get(k).filter(|c| self.atb.is_empty() && (c.mmp > 0 || c.max_charges.iter().any(|&n| n > 0))) {
            let magic = if g.mp_game() { format!("{}/{}", c.mp, c.mmp) } else { c.charges.map(|n| n.to_string()).join("/") };
            g.hi.text(PARTY_X + 32, y, &g.t(283), CYAN);
            g.hi.text(PARTY_X + 62, y, &magic, WHITE);
            y += 20;
        }
        self.signs_below(g, i, (PARTY_X + 32, y), PARTY_W - 46);
    }
    /// Signs and names in a line, as many as there is room for.
    pub(super) fn signs_below(&self, g: &mut Game, i: usize, (x, y): (i32, i32), room: i32) {
        let mut at = x;
        for (sign, name) in self.ails(&g.d, i, g.settings.foes_kept) {
            let wide = if sign > 0 { 22 } else { 0 } + gfx::text_w(&name) + 10;
            if at + wide > x + room {
                g.hi.text(at, y, "..", YELLOW);
                return;
            }
            if sign > 0 {
                g.icon_s(&format!("UI_Condition_Icon{sign:02}"), at, y - 3, 20);
                at += 22;
            }
            g.hi.text(at, y, &name, YELLOW);
            at += wide - if sign > 0 { 22 } else { 0 };
        }
    }
}
