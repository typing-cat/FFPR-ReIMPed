//! The windows along the bottom of a fight: names, points, gauges, conditions.
use super::*;

/// The party window's word for a condition (`Data::sys`).
pub(super) fn ail_word(c: i32) -> Option<i32> {
    Some(match cond_kind(c)? {
        Cond::Ko => 39,
        Cond::Stone => 33,
        Cond::Poison => 34,
        Cond::Dark => 35,
        Cond::Paralysis => 36,
        Cond::Sleep => 37,
        Cond::Silence => 38,
        Cond::Confuse => 336,
    })
}
/// Where line `k` of a battle window's `n` stands: four as in the original,
/// five (FFIV's party) closer together.
pub(super) fn line_at(k: usize, n: usize) -> i32 {
    WIN_Y + if n > 4 { 9 + k as i32 * 18 } else { 13 + k as i32 * 22 }
}
/// All of the battle menu has the menus' small letters, by the owner's wish
/// (the original's are large).
pub(super) use crate::draw::gfx::small;
/// "Now / most", its right edge at `right`, with room for `n` figures each.
pub(super) fn points(g: &mut Game, (right, y): (i32, i32), n: usize, (now, most): (i32, i32), (c, whole): (u32, u32)) {
    let slash = right - gfx::text_w(&"9".repeat(n)) - gfx::text_w("/") - 1;
    g.hi.text_r(slash - 2, y, &now.to_string(), c);
    g.hi.text(slash, y, "/", whole);
    g.hi.text_r(right, y, &most.to_string(), whole);
}
/// Whether the party's window shows someone's MP: in FFI and FFIII nobody's
/// (they have charges), in FFII and FFIV everyone's, in FFV of those with
/// Magic among their commands, in FFVI by a rule of its own.
pub(super) fn shows_mp(g: &Game, ch: &crate::rules::Char) -> bool {
    match g.d.ways.battle {
        _ if g.d.ways.charges => false,
        Rules::Six => ch.mmp > 0 && g.six_shows_mp(ch),
        Rules::Five => ch.mmp > 0 && (1..=6).any(|n| matches!(g.d.i("character_status", ch.cid, &format!("command_id{n}")), 7 | 31)),
        _ => true,
    }
}
/// One member's HP and MP in the party's window. The originals show the MP
/// left only (`BattlePlayerInfomationContentView` has no field for the most);
/// "/ most" is ours, by the owner's wish.
pub(super) fn health(g: &mut Game, k: usize, (px, yy): (i32, i32), (hp, mhp, c): (i32, i32, u32)) {
    // (all grey for who has fallen: case `results`)
    let whole = if c == GREY { GREY } else { WHITE };
    points(g, (px + 174, yy), 4, (hp, mhp), (c, whole));
    if let Some(mp) = g.s.party.get(k).filter(|ch| shows_mp(g, ch)).map(|ch| (ch.mp, ch.mmp)) {
        points(g, (px + 254, yy), 3, mp, (whole, whole));
    }
}
/// The same with the time gauge, silver while filling and gold when full.
pub(super) fn atb_row(g: &mut Game, k: usize, (px, yy): (i32, i32), hp: (i32, i32, u32), full: f32, trance: bool) {
    health(g, k, (px, yy), hp);
    let (gx, gy, gw, gh) = (px + 262, yy + 1, 72, 14);
    if let Some(f) = g.art("ui_common_atbgauge01", gw, gh) {
        g.hi.blit(&f, gx, gy);
    }
    let (fw, fh) = (gw - 8, gh - 8);
    // (green, what is left of a Trance: tests/cases/ff6/trance-gauge)
    let pic = if trance {
        "ui_common_atbgauge04"
    } else if full >= 1.0 {
        "ui_common_atbgauge03"
    } else {
        "ui_common_atbgauge02"
    };
    if let Some(p) = g.art(pic, fw, fh) {
        let w = (fw as f32 * full.clamp(0.0, 1.0)).round() as i32;
        if w > 0 {
            g.hi.part(&p, (0, 0, w, fh), gx + 4, gy + 4, O);
        }
    }
}

/// The battle windows over a scene of the field: FFVI's frozen esper, which
/// strikes the three soldiers there (`BattleDummyUIManager`: monster 277 and
/// the party as it stands; the empty gauges are estimated).
pub fn windows_only(g: &mut Game) {
    g.hi.window(FOES_X, WIN_Y, 162, 108);
    g.hi.window(PARTY_X, WIN_Y, 346, 108);
    let n = crate::data::strip(g.d.msg(g.d.s("monster", 277, "mes_id_name")));
    small(|| {
        let n = g.fit(&n, 128);
        g.hi.text(FOES_X + 12, line_at(0, 1), &n, WHITE);
        for k in 0..g.s.party.len().min(4) {
            let yy = line_at(k, 4);
            let (name, hp, mhp) = (g.s.party[k].name.clone(), g.s.party[k].hp, g.s.party[k].mhp);
            g.hi.text(PARTY_X + 14, yy, &name, WHITE);
            atb_row(g, k, (PARTY_X, yy), (hp, mhp, WHITE), 0.0, false);
        }
    });
}

impl Battle {
    /// Names and health along the bottom.
    pub(super) fn panel(&mut self, g: &mut Game) {
        if self.spoils || self.hide_ui {
            return;
        }
        if self.low == Low::List {
            return;
        }
        // (after a list the two windows stand to the left of the hero's own)
        let aim = self.low == Low::Aim;
        let (foes_x, party_x) = if aim { (4, 168) } else { (FOES_X, PARTY_X) };
        if aim {
            self.six_side(g);
        } else if !self.offered.0.is_empty() {
            orders::commands_window(g, &self.offered.0, self.offered.1, 0, true);
        }
        g.hi.window(foes_x, WIN_Y, 162, 108);
        g.hi.window(party_x, WIN_Y, 346, 108);
        const MARK: u32 = 0xff5070f0;
        let at: &[usize] = if aim || !self.offered.0.is_empty() { &self.aimed } else { &[] };
        // (by kind: the four Tentacles have a line each, tests/cases/ff6/open-pincer)
        let whole = |m: i32| g.d.ways.one_foe.iter().find(|w| w.0.contains(&m));
        let line = |m: i32| whole(m).map_or(m, |w| w.0[0]);
        let mut names: Vec<(i32, String, i32)> = Vec::new();
        for i in self.foes_up() {
            let m = line(self.units[i].monster);
            match names.iter_mut().find(|n| n.0 == m) {
                Some(n) => n.2 += 1,
                None => names.push((m, self.units[i].name.clone(), 1)),
            }
        }
        self.watch_list(&g.d, &names);
        small(|| {
            for (k, (m, n, c)) in names.iter().take(4).enumerate() {
                if at.iter().any(|&i| self.units[i].hero.is_none() && line(self.units[i].monster) == *m) {
                    g.hi.fill(foes_x + 8, line_at(k, 4) - 3, 146, 20, MARK);
                }
                let n = g.fit(n, 128);
                g.hi.text(foes_x + 12, line_at(k, 4), &n, WHITE);
                if *c > 1 && whole(*m).is_none_or(|w| w.1) {
                    g.hi.text_r(foes_x + 152, line_at(k, 4), &c.to_string(), WHITE);
                }
            }
        });
        let many = self.heroes().count();
        gfx::small(|| {
            for i in self.heroes().filter(|_| !self.story.memory) {
                let u = &self.units[i];
                let k = u.hero.unwrap();
                let yy = line_at(k, many);
                let six = g.d.ways.battle == Rules::Six;
                let c = if six && u.hp == 0 {
                    GREY
                } else if u.hp == 0 || u.has(STONE()) {
                    RED
                } else if g.d.near_death(u.hp, u.mhp) {
                    // (FFVI's is red: tests/cases/ff6/armor-fallen)
                    if six {
                        RED
                    } else {
                        YELLOW
                    }
                } else {
                    WHITE
                };
                if at.contains(&i) {
                    g.hi.fill(party_x + 8, yy - if many > 4 { 1 } else { 3 }, 330, if many > 4 { 17 } else { 20 }, MARK);
                }
                g.hi.text(
                    party_x + 14,
                    yy,
                    &u.name,
                    if self.active == Some(i) {
                        YELLOW
                    } else if u.hp == 0 && !six {
                        RED
                    } else {
                        WHITE
                    },
                );
                if !self.atb.is_empty() {
                    let trance = six && u.has(TRANCE) && self.trance > 0.0 && u.hp > 0;
                    let full = if trance {
                        self.trance / self.tranced.max(0.1)
                    } else if six && u.hp == 0 {
                        0.0
                    } else {
                        self.atb.get(i).copied().unwrap_or(0.0)
                    };
                    atb_row(g, k, (party_x, yy), (u.hp, u.mhp, c), full, trance);
                    continue;
                }
                health(g, k, (party_x, yy), (u.hp, u.mhp, c));
                let mark = u.cond.iter().find_map(|&(c, _)| ail_word(c));
                let (t, c) = match mark {
                    Some(m) => (g.d.sys(m).to_string(), YELLOW),
                    None => (self.said[k].clone(), WHITE),
                };
                let t = g.fit(&t, 74);
                g.hi.text(party_x + 264, yy, &t, c);
            }
        });
        self.captions(g);
    }
}
