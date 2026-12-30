//! What the 2nd display tells of a foe beyond its HP: its level, what harms it
//! and what doesn't, what it can lose and what it leaves, the Lores it knows.
use super::*;
use crate::data::Data;
use crate::draw::gfx::CYAN;

/// One line's height.
const ROW: i32 = 18;

/// What stays the same for one kind of foe all through a fight.
pub(super) struct Facts {
    steals: Vec<String>,
    leaves: Vec<String>,
    /// Lores its script makes use of, as Strago would learn them.
    lores: Vec<i32>,
}

/// The names of the elements by number: FFIII to FFVI have them within their
/// words for a weakness, the older two nowhere (`Ways::elements`).
pub(super) fn elements(d: &Data) -> Vec<(i32, String)> {
    let own = d.ways.elements;
    if !own.is_empty() {
        return own.iter().enumerate().map(|(k, n)| (k as i32 + 1, n.to_string())).collect();
    }
    let t = d.t("attribute_group");
    let mut all: Vec<(i32, String)> = Vec::new();
    for &i in &t.ids {
        let (el, key) = (t.i(i, "attribute_id"), t.s(i, "mes_id_name"));
        if key.starts_with("MSG") && !all.iter().any(|a| a.0 == el) {
            all.push((el, d.msg(key).to_string()));
        }
    }
    // What all these sentences begin and end with isn't the element's name.
    let Some(first) = all.first().map(|a| a.1.chars().collect::<Vec<_>>()).filter(|_| all.len() > 1) else { return all };
    let same = |back: bool| {
        let nth = |s: &[char], k: usize| if back { s.iter().rev().nth(k).copied() } else { s.get(k).copied() };
        (0..first.len()).take_while(|&k| all.iter().all(|a| nth(&a.1.chars().collect::<Vec<_>>(), k) == nth(&first, k))).count()
    };
    // (whole words only, where there are words)
    let whole = |n: usize, back: bool| {
        let at = |k: usize| if back { first[first.len() - k] } else { first[k - 1] };
        if first.contains(&' ') {
            (1..=n).rev().find(|&k| !at(k).is_alphanumeric() && at(k) != '\'').unwrap_or(0)
        } else {
            n
        }
    };
    let (head, tail) = (whole(same(false), false), whole(same(true), true));
    for a in &mut all {
        let c: Vec<char> = a.1.chars().collect();
        let name: String = c[head.min(c.len())..c.len().saturating_sub(tail).max(head)].iter().collect();
        let mut rest = name.trim().chars();
        a.1 = rest.next().map_or(String::new(), |f| f.to_uppercase().chain(rest).collect());
    }
    all
}

impl Battle {
    /// Gathers what there is to know about the foes in sight, each kind once.
    pub(super) fn learn_facts(&mut self, g: &Game, foes: &[usize]) {
        if self.elements.is_empty() {
            self.elements = elements(&g.d);
        }
        for &i in foes {
            let m = self.units[i].monster;
            if self.facts.iter().any(|f| f.0 == m) {
                continue;
            }
            let named = |col: &str, most: i32| {
                let mut v: Vec<String> = Vec::new();
                for c in (1..=most).map(|n| g.d.i("monster", m, &format!("{col}{n}"))).filter(|&c| c > 0) {
                    let name = g.d.plain_name(c);
                    if !v.contains(&name) {
                        v.push(name);
                    }
                }
                v
            };
            let leaves = if g.d.i("monster", m, "drop_rate") > 0 { named("drop_content_id", 8) } else { Vec::new() };
            let lores = self.script_of(g, i).map_or(Vec::new(), |v| lores_in(&g.d, &v));
            self.facts.push((m, Facts { steals: named("steal_content_id", 4), leaves, lores }));
        }
    }
    /// Its level and what harms it and doesn't, all of which can change in a fight.
    pub(super) fn guards(&self, i: usize) -> (i32, [Vec<i32>; 4]) {
        let u = &self.units[i];
        (u.lv, [&u.weak, &u.absorb, &u.null, &u.resist].map(Vec::clone))
    }
    /// The lines on these foes of one kind, the most useful first.
    fn told_lines(&self, g: &Game, those: &[usize]) -> Vec<(&'static str, String, u32)> {
        let u = &self.units[those[0]];
        let Some((_, f)) = self.facts.iter().find(|f| f.0 == u.monster) else { return Vec::new() };
        let names = |v: &[i32]| -> String {
            let on = self.elements.iter().filter(|e| v.contains(&e.0)).map(|e| e.1.as_str());
            on.collect::<Vec<_>>().join(", ")
        };
        let new: Vec<String> = self.new_lores(g, &f.lores).into_iter().map(|a| g.d.plain_name(g.d.content_of_ability(a))).collect();
        let steals = if those.iter().all(|&i| self.units[i].robbed) { String::new() } else { f.steals.join(", ") };
        let all = [
            ("New Lore", new.join(", "), GREEN),
            ("Weak", names(&u.weak), WHITE),
            ("Absorbs", names(&u.absorb), WHITE),
            ("Steal", steals, WHITE),
            ("Drops", f.leaves.join(", "), WHITE),
            ("Immune", names(&u.null), WHITE),
            ("Resists", names(&u.resist), WHITE),
        ];
        all.into_iter().filter(|l| !l.1.is_empty()).collect()
    }
    /// Everything about the foes: each kind's name and level, each one's
    /// numbers and conditions, and as many of the lines on the kind as there is
    /// room for, the same number for every kind.
    pub(super) fn foes_told(&self, g: &mut Game, foes: &[usize], (x, y, w, h): (i32, i32, i32, i32)) {
        let mut kinds: Vec<(i32, Vec<usize>)> = Vec::new();
        for &i in foes {
            let m = self.units[i].monster;
            match kinds.iter_mut().find(|k| k.0 == m && self.guards(k.1[0]) == self.guards(i)) {
                Some(k) => k.1.push(i),
                None => kinds.push((m, vec![i])),
            }
        }
        let mut y = y;
        if self.new_here {
            g.hi.text(x, y, "New for the Veldt", GREEN);
            y += ROW + 4;
        }
        let end = h + 14;
        let gap = 6;
        let set: Vec<Vec<(&str, Vec<String>, u32)>> = kinds
            .iter()
            .map(|k| {
                let lines = self.told_lines(g, &k.1).into_iter();
                lines.map(|(label, text, ink)| (label, gfx::wrap(&text, w - gfx::text_w(label) - 8), ink)).collect()
            })
            .collect();
        let ailing = |i: usize| !self.ails(&g.d, i, false).is_empty();
        let ill: Vec<usize> = foes.iter().copied().filter(|&i| ailing(i)).collect();
        let ailing = |i: usize| ill.contains(&i);
        let tall = |most: usize| -> i32 {
            let rows: usize =
                kinds.iter().zip(&set).map(|(k, s)| 1 + k.1.len() + s.iter().take(most).map(|l| l.1.len()).sum::<usize>()).sum::<usize>() + ill.len();
            rows as i32 * ROW + gap * kinds.len() as i32
        };
        let most = (0..=7).rev().find(|&n| y + tall(n) <= end).unwrap_or(0);
        for ((_, those), lines) in kinds.iter().zip(&set) {
            let u = &self.units[those[0]];
            g.hi.text(x, y, &u.name, WHITE);
            if u.lv > 0 {
                g.hi.text_r(x + w, y, &format!("Lv {}", u.lv), CYAN);
            }
            y += ROW;
            for &i in those {
                let u = &self.units[i];
                let hp = format!("{} {}/{}", g.t(53), u.hp.max(0), u.mhp);
                g.hi.text(x + 4, y, &hp, if g.d.near_death(u.hp, u.mhp) { YELLOW } else { CYAN });
                let left = x + 4 + gfx::text_w(&hp) + 10;
                if g.mp_game() && u.mp > 0 {
                    let mp = format!("{} {}", g.t(283), u.mp);
                    g.hi.text(left, y, &mp, CYAN);
                }
                y += ROW;
                if ailing(i) {
                    self.signs_below(g, i, (x + 4, y), w - 4);
                    y += ROW;
                }
            }
            for (label, text, ink) in lines.iter().take(most) {
                g.hi.text(x + 4, y, label, GREY);
                for t in text {
                    g.hi.text(x + 8 + gfx::text_w(label), y, t, *ink);
                    y += ROW;
                }
            }
            y += gap;
        }
    }
}

/// The Lores among a script's moves.
fn lores_in(d: &Data, script: &serde_json::Value) -> Vec<i32> {
    let mut v: Vec<i32> = Vec::new();
    let lines = script["Mnemonics"].as_array().into_iter().flatten();
    for m in lines.filter(|m| m["mnemonic"].as_str().is_some_and(|n| n.contains("Act"))) {
        for ab in m["operands"]["iValues"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as i32) {
            if let Some(l) = six_lore::teaches(d, ab).filter(|l| !v.contains(l)) {
                v.push(l);
            }
        }
    }
    v
}
