//! How people grow: experience, levels, what they learn, and what espers add.
use crate::base::rng::Rng;
use crate::data::{Data, Kind};
use crate::rules::Char;

impl Char {
    pub(super) fn learn(&mut self, ability: i32) {
        if ability > 0 && !self.known.contains(&ability) {
            self.known.push(ability);
        }
    }
    /// Spells learned on reaching a level (`learning.csv` kind 1: level, job, content).
    pub fn learn_by_level(&mut self, d: &Data) {
        let t = d.t("learning");
        for &i in &t.ids {
            if t.i(i, "type_id") == 1 && t.i(i, "job_id") == self.job && t.i(i, "value1") <= self.lv {
                if let Kind::Ability(a) = d.kind(t.i(i, "content_id")) {
                    self.learn(a);
                }
            }
        }
    }
    /// The member's rows in a growth or experience table; FFV's members
    /// all share group 1 (the others' groups, 23, 45 …, have no rows).
    pub(super) fn table_group(&self, d: &Data, table: &str) -> i32 {
        let t = d.t(table);
        let g = self.growth.max(1);
        if t.ids.iter().any(|&i| t.i(i, "group_id") == g) {
            g
        } else {
            1
        }
    }
    /// Experience needed in total for a level (0 when the table has no such level).
    pub(super) fn exp_at(&self, d: &Data, lv: i32) -> i32 {
        if d.ways.total_exp {
            return d.i("exp_table", lv, "total_exp");
        }
        let t = d.t("exp_table");
        let group = self.table_group(d, "exp_table");
        // FFV's job levels are type 101 rows in the same table.
        t.ids.iter().find(|&&i| t.i(i, "group_id") == group && t.i(i, "lv") == lv && t.i(i, "type_id") != 101).map_or(0, |&i| t.i(i, "total_exp"))
    }
    pub fn next_exp(&self, d: &Data) -> i32 {
        let need = self.exp_at(d, self.lv + 1);
        if self.lv >= 99 || need == 0 {
            0
        } else {
            (need - self.exp).max(0)
        }
    }
    /// Brings someone up to a level by the game's own growth, and to full
    /// health (tests start in the middle of the story this way).
    pub fn raise_to(&mut self, d: &Data, lv: i32, rng: &mut Rng) {
        while self.lv < lv {
            let need = self.exp_at(d, self.lv + 1) - self.exp;
            if need <= 0 || self.gain_exp(d, need, rng) == 0 {
                break;
            }
        }
        (self.hp, self.mp, self.charges) = (self.mhp, self.mmp, self.max_charges);
    }
    /// Adds experience; returns how many levels were gained.
    pub fn gain_exp(&mut self, d: &Data, n: i32, rng: &mut Rng) -> i32 {
        // FFII has no levels: its people grow by what they do.
        if d.ways.no_levels {
            return 0;
        }
        self.exp = (self.exp + n).min(d.constant("MAX_EXP", 9_999_999));
        let mut up = 0;
        loop {
            let need = self.exp_at(d, self.lv + 1);
            if self.lv >= 99 || need == 0 || self.exp < need {
                break;
            }
            if d.ways.total_exp {
                self.level_up(d, rng);
            } else {
                self.level_up_table(d, rng);
            }
            up += 1;
        }
        up
    }
    /// FFIII to FFVI: each level's row says what grows. Kind 1 adds the first
    /// value, kind 2 adds a random amount between the two, kind 3 sets a base
    /// that the game scales by stamina (FFV). Estimated from the tables' shape.
    pub(super) fn level_up_table(&mut self, d: &Data, rng: &mut Rng) {
        self.lv += 1;
        let t = d.t("growth_curve");
        let group = self.table_group(d, "growth_curve");
        let Some(row) = t.ids.iter().copied().find(|&i| t.i(i, "group_id") == group && t.i(i, "lv") == self.lv) else { return };
        let grow = |kind: i32, a: i32, b: i32, now: i32, base: i32, rng: &mut Rng| match kind {
            2 => now + rng.range(a.min(b), a.max(b)),
            3 => (a * (base + 32) / 32).max(now),
            _ => now + a,
        };
        let k = t.i(row, "insert_type_1");
        let (old_h, old_m) = (self.mhp, self.mmp);
        self.mhp = grow(k, t.i(row, "hp_value1"), t.i(row, "hp_value2"), self.mhp, self.vit, rng).min(9999);
        self.mmp = grow(k, t.i(row, "mp_value1"), t.i(row, "mp_value2"), self.mmp, self.magic, rng).min(999);
        self.hp = (self.hp + self.mhp - old_h).min(self.mhp);
        self.mp = (self.mp + self.mmp - old_m).min(self.mmp);
        self.str_ = (self.str_ + t.i(row, "strength")).min(99);
        self.vit = (self.vit + t.i(row, "vitality")).min(99);
        self.agi = (self.agi + t.i(row, "agility")).min(99);
        self.int = (self.int + t.i(row, "intelligence")).min(99);
        self.spirit = (self.spirit + t.i(row, "spirit")).min(99);
        self.magic = (self.magic + t.i(row, "magic")).min(99);
        self.luck = (self.luck + t.i(row, "luck")).min(99);
        self.acc = (self.acc + t.i(row, "accuracy_rate")).min(255);
        self.meva = (self.meva + t.i(row, "magic_evasion_rate")).min(255);
        if d.ways.magicite {
            self.esper_bonus(old_h, old_m);
        }
        self.learn_by_level(d);
    }
    /// FFVI's magicite bonus at a level-up, for the esper held.  The
    /// original keeps the table in its code (`MagicStoneData`, applied by
    /// `StatusUpProvider.Execution`).
    pub(super) fn esper_bonus(&mut self, old_h: i32, old_m: i32) {
        let Some(b) = esper_bonus(self.esper) else { return };
        let (gh, gm) = (self.mhp - old_h, self.mmp - old_m);
        match b {
            Bonus::Hp(p) => self.mhp = (self.mhp + gh * p / 100).min(9999),
            Bonus::Mp(p) => self.mmp = (self.mmp + gm * p / 100).min(999),
            Bonus::Str(n) => self.str_ = (self.str_ + n).min(128),
            Bonus::Spd(n) => self.agi = (self.agi + n).min(128),
            Bonus::Sta(n) => self.vit = (self.vit + n).min(128),
            Bonus::Mag(n) => self.magic = (self.magic + n).min(128),
        }
        self.hp = self.hp.min(self.mhp);
        self.mp = self.mp.min(self.mmp);
    }
    /// FFVI: learning from the magicite held after a won fight; the spells
    /// newly learnt.  Each spell gains AP × its rate (`learning`, kind 2),
    /// and is known at 100.
    pub fn learn_from_esper(&mut self, d: &Data, ap: i32) -> Vec<i32> {
        if ap <= 0 {
            return vec![];
        }
        let stone = if self.esper == 0 { 0 } else { esper_content(d, self.esper) };
        let t = d.t("learning");
        let mut got = vec![];
        // (type 4: some gear teaches too, as the Paladin's Shield does Ultima)
        for r in t.ids.iter().copied().filter(|&r| match t.i(r, "type_id") {
            2 => stone > 0 && t.i(r, "value1") == stone,
            4 => d.ways.relics && self.gear.contains(&t.i(r, "value1")),
            _ => false,
        }) {
            let ab = d.i("content", t.i(r, "content_id"), "type_value");
            if self.known.contains(&ab) {
                continue;
            }
            let v = self.learning.entry(ab).or_insert(0);
            *v = (*v + ap * t.i(r, "value2")).min(100);
            if *v >= 100 {
                self.learning.remove(&ab);
                self.known.push(ab);
                got.push(ab);
            }
        }
        got
    }
    pub(super) fn level_up(&mut self, d: &Data, rng: &mut Rng) {
        self.lv += 1;
        let t = d.t("growth_curve");
        let Some(row) = t.ids.iter().copied().find(|&i| t.i(i, "group_id") == self.job && t.i(i, "lv") == self.lv) else { return };
        let mut hp = self.vit / 4 + 1;
        if t.i(row, "hp_value1") == 1 || rng.range(1, 7) == 1 {
            hp += rng.range(20, 25);
        }
        self.mhp = (self.mhp + hp).min(999);
        self.hp = (self.hp + hp).min(self.mhp);
        let mut grow = |v: &mut i32, c: &str| {
            let g = t.i(row, c);
            *v = (*v + if g > 0 { g } else { i32::from(rng.range(1, 7) == 1) }).min(99);
        };
        grow(&mut self.str_, "strength");
        grow(&mut self.vit, "vitality");
        grow(&mut self.agi, "agility");
        grow(&mut self.int, "intelligence");
        grow(&mut self.luck, "luck");
        self.acc = (self.acc + t.i(row, "accuracy_rate")).min(255);
        self.meva = (self.meva + t.i(row, "magic_evasion_rate")).min(255);
        for l in 0..8 {
            let g = t.i(row, &format!("magical_times{}", l + 1));
            let new = (self.max_charges[l] + g).min(self.charge_cap());
            let d = (new - self.max_charges[l]).max(0);
            self.max_charges[l] += d;
            self.charges[l] += d;
        }
    }
}

/// A magicite's level-up bonus (FFVI).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bonus {
    Hp(i32),
    Mp(i32),
    Str(i32),
    Spd(i32),
    Sta(i32),
    Mag(i32),
}

/// FFVI: each esper's level-up bonus, by its number (1 Ramuh … 27 Raiden;
/// `MagicStoneData..ctor`). Those not here give none.
pub fn esper_bonus(esper: i32) -> Option<Bonus> {
    use Bonus::*;
    Some(match esper {
        1 => Sta(1),  // Ramuh
        3 => Hp(10),  // Siren
        4 => Mag(1),  // Cait Sith
        5 => Str(1),  // Ifrit
        8 => Mag(1),  // Maduin
        9 => Hp(10),  // Catoblepas
        10 => Mp(10), // Phantom
        12 => Str(2), // Bismarck
        13 => Sta(2), // Golem
        14 => Mag(2), // Zona Seeker
        16 => Spd(1), // Quetzalli
        17 => Mp(30), // Fenrir
        18 => Mag(2), // Valigarmanda
        19 => Hp(30), // Midgardsormr
        20 => Sta(2), // Lakshmi
        21 => Str(2), // Alexander
        23 => Spd(2), // Odin
        24 => Hp(50), // Bahamut
        26 => Mp(50), // Crusader
        27 => Spd(2), // Raiden
        _ => return None,
    })
}

/// FFVI: the content row of an esper's magicite (type 9, value = its number).
pub fn esper_content(d: &Data, esper: i32) -> i32 {
    let t = d.t("content");
    t.ids.iter().copied().find(|&c| t.i(c, "type_id") == 9 && t.i(c, "type_value") == esper).unwrap_or(0)
}

/// FFVI: the esper's summon, an ability of group 2 named as the magicite is.
pub fn esper_summon(d: &Data, esper: i32) -> i32 {
    let stone = esper_content(d, esper);
    let name = d.s("content", stone, "mes_id_name").to_string();
    let t = d.t("content");
    t.ids
        .iter()
        .copied()
        .find(|&c| t.i(c, "type_id") == 4 && t.s(c, "mes_id_name") == name && d.i("ability", t.i(c, "type_value"), "ability_group_id") == 2)
        .map_or(0, |c| t.i(c, "type_value"))
}
