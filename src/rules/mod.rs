//! The party and every number rule outside of battle.  See MECHANICS.md.
mod cond;
mod gear;
mod growth;
mod state;

use crate::data::{Data, Kind};
pub use cond::*;
pub use gear::*;
pub use growth::*;
use serde::{Deserialize, Serialize};
pub use state::*;
use std::collections::BTreeSet;
#[derive(Clone, Serialize, Deserialize, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Char {
    pub name: String,
    /// Row of `character_status` this member came from (who they are).
    pub cid: i32,
    pub job: i32,
    /// Magic points, for the games that use them (II to VI).
    pub mp: i32,
    pub mmp: i32,
    pub spirit: i32,
    pub magic: i32,
    /// Which growth and experience rows this member follows (FFII to FFVI).
    pub growth: i32,
    /// Spells and skills known, paid for with MP (FFII to FFVI).
    pub known: Vec<i32>,
    pub lv: i32,
    pub exp: i32,
    pub hp: i32,
    pub mhp: i32,
    pub str_: i32,
    pub vit: i32,
    pub agi: i32,
    pub int: i32,
    pub luck: i32,
    pub acc: i32,
    pub eva: i32,
    pub meva: i32,
    /// Content ids: weapon, shield, body, head, arms (FFVI: relic), and
    /// FFVI's second relic.  0 = nothing.  Saves of five still load.
    #[serde(deserialize_with = "gear_de")]
    pub gear: [i32; 6],
    /// FFVI: stands in the back row.
    pub back: bool,
    pub charges: [i32; 8],
    pub max_charges: [i32; 8],
    /// Ability ids, three per level.
    pub spells: [[i32; 3]; 8],
    /// Lasting conditions (KO, poison, stone …).
    pub cond: BTreeSet<i32>,
    /// FFIV: which of the five places this member stands in, once the
    /// player has set the order (none: the middle places, in turn).
    pub slot: Option<u8>,
    /// FFVI: the magicite held (the esper's number, 1 Ramuh … 27 Raiden; 0
    /// none).
    pub esper: i32,
    /// FFVI: has held one before, and so has Magic among the commands.
    pub took_stone: bool,
    /// FFVI: how the spells are sorted: by kind, as learnt, cheapest or
    /// dearest first.
    pub spell_order: u8,
    /// The order the player gave them (`spell_order` 4).
    pub spells_by_hand: Vec<i32>,
    /// FFVI: how far each spell is learnt from magicite, out of 100.
    pub learning: std::collections::BTreeMap<i32, i32>,
    /// FFVI: what worn gear adds to `mhp` and `mmp`, which include it.
    pub worn_bonus: (i32, i32),
    /// Gear and maximums this was last worked out for (`fit_worn` runs in every picture).
    #[serde(skip)]
    fitted: Option<([i32; 6], i32, i32)>,
    /// FFV: ABP in each job, the abilities learnt (content ids: commands
    /// and support abilities), and those set in the job's free places
    /// (0 an empty place).
    pub abp: std::collections::BTreeMap<i32, i32>,
    pub learned: Vec<i32>,
    pub set: Vec<i32>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stats4 {
    pub str_: i32,
    pub agi: i32,
    pub vit: i32,
    pub int: i32,
    pub spi: i32,
    pub atk: i32,
    pub atk_x: i32,
    pub acc: i32,
    pub def: i32,
    pub def_x: i32,
    pub eva: i32,
    pub mdef: i32,
    pub mdef_x: i32,
    pub meva: i32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stats {
    pub atk: i32,
    pub acc: i32,
    pub hits: i32,
    pub def: i32,
    pub eva: i32,
    pub meva: i32,
    pub crit: i32,
}

impl Char {
    pub fn new(d: &Data, job: i32, name: &str) -> Char {
        let t = d.t("character_status");
        let g = |c: &str| t.i(job, c);
        let mut ch = Char {
            name: name.into(),
            cid: job,
            job,
            lv: 1,
            hp: g("hp"),
            mhp: g("hp"),
            str_: g("strength"),
            vit: g("vitality"),
            agi: g("agility"),
            int: g("intelligence"),
            luck: g("luck"),
            acc: g("accuracy_rate"),
            eva: g("evasion_rate"),
            meva: g("magic_evasion_rate"),
            ..Char::default()
        };
        for l in 0..8 {
            ch.max_charges[l] = g(&format!("magical_times{}", l + 1));
        }
        ch.charges = ch.max_charges;
        for s in 0..5 {
            let c = g(&format!("content_id{}", s + 1));
            ch.gear[s] = if is_empty_gear(d, c) { 0 } else { c };
        }
        ch
    }
    /// A member as the game's own table describes them at the start: level,
    /// numbers, magic points and equipment (FFII to FFVI).
    pub fn from_status(d: &Data, cid: i32, name: &str) -> Char {
        let t = d.t("character_status");
        let g = |c: &str| t.i(cid, c);
        let mut ch = Char {
            name: name.into(),
            cid,
            job: g("job_id"),
            lv: g("lv").max(1),
            exp: g("exp"),
            hp: g("hp"),
            mhp: g("hp"),
            mp: g("mp"),
            mmp: g("mp"),
            str_: g("strength"),
            vit: g("vitality"),
            agi: g("agility"),
            int: g("intelligence"),
            spirit: g("spirit"),
            magic: g("magic"),
            growth: g("growth_curve_group_id"),
            luck: g("luck"),
            acc: g("accuracy_rate"),
            eva: g("evasion_rate"),
            meva: g("magic_evasion_rate"),
            ..Char::default()
        };
        for s in 0..5 {
            let c = g(&format!("content_id{}", s + 1));
            ch.gear[s] = if is_empty_gear(d, c) { 0 } else { c };
        }
        // FFVI: Strago's first Lores and Gau's first Rages, which no table
        // names (the original's own list on joining, at any level: own-2, own-4).
        if d.ways.own_lists {
            ch.known.extend_from_slice(match cid {
                8 => &[143, 147, 160],
                12 => &[811, 814, 819, 821, 825, 846, 854, 857, 866],
                _ => &[],
            });
        }
        // Spells the job knows from the start (INT_ABILITY_n: content, job).
        let t = d.t("initialize_data");
        for &i in &t.ids {
            if t.s(i, "key_name").starts_with("INT_ABILITY_") && t.i(i, "value2") == ch.job {
                if let Kind::Ability(a) = d.kind(t.i(i, "value1")) {
                    ch.learn(a);
                }
            }
        }
        // FFV keeps only a member's own small numbers: the job adds its
        // strength, stamina, agility and magic (job.csv), and HP and MP come
        // from the level's base scaled by stamina and magic:
        // base × (stat + 32) / 32. Bartz as a Freelancer at Lv. 1: 4+24 = 28
        // strength, 20 × 59 / 32 = 36 HP, 3 × 57 / 32 = 5 MP, as in the
        // original's menu.
        if d.ways.jobs && ch.mhp == 0 {
            let j = d.t("job");
            ch.str_ += j.i(ch.job, "strength");
            ch.vit += j.i(ch.job, "vitality");
            ch.agi += j.i(ch.job, "agility");
            ch.magic += j.i(ch.job, "magic");
            let t = d.t("growth_curve");
            // Everyone shares the one base table (group 1); the others'
            // groups (23, 45 …) have no rows.
            let group = ch.table_group(d, "growth_curve");
            if let Some(row) = t.ids.iter().copied().find(|&i| t.i(i, "group_id") == group && t.i(i, "lv") == ch.lv) {
                ch.mhp = t.i(row, "hp_value1") * (ch.vit + 32) / 32;
                ch.mmp = t.i(row, "mp_value1") * (ch.magic + 32) / 32;
                ch.hp = ch.mhp;
                ch.mp = ch.mmp;
            }
        }
        // FFVI's Terra already knows Cure and Fire, though learning.csv
        // starts at row 3 (her Lv. 6 Poisona): the original's Magic screen
        // in Narshe lists Cure, Fire.
        if d.ways.own_lists && cid == 1 {
            for content in [361, 370] {
                if let Kind::Ability(a) = d.kind(content) {
                    ch.learn(a);
                }
            }
        }
        ch.learn_by_level(d);
        ch
    }
    /// The member's name from the game's own text (FFII to FFVI).
    pub fn default_name(d: &Data, cid: i32) -> String {
        crate::data::strip(d.msg(d.s("character_status", cid, "mes_id_name")))
    }
    pub fn alive(&self) -> bool {
        self.hp > 0 && !self.cond.contains(&KO()) && !self.cond.contains(&STONE())
    }
    pub fn revive(&mut self, hp: i32) {
        self.cond.remove(&KO());
        self.hp = hp.clamp(1, self.mhp);
    }
    /// Knights and ninjas hold at most 4 charges, everybody else 9.
    pub fn charge_cap(&self) -> i32 {
        match self.job {
            7 | 8 => 4,
            _ => 9,
        }
    }
    pub fn is_monk(&self) -> bool {
        self.job == 3 || self.job == 9
    }
    pub fn knows(&self, ability: i32) -> bool {
        self.spells.iter().flatten().any(|&s| s == ability)
    }
    pub fn stats(&self, d: &Data) -> Stats {
        let mut s = Stats { def: 0, eva: self.eva + self.agi, meva: self.meva, ..Stats::default() };
        let mut acc = self.acc + self.agi;
        let weapon = match d.kind(self.gear[0]) {
            Kind::Weapon(w) => Some(w),
            _ => None,
        };
        if let Some(w) = weapon {
            s.atk = d.i("weapon", w, "attack") + self.str_ / 2 + i32::from(self.job % 3 == 0);
            acc += d.i("weapon", w, "accuracy_rate");
            s.eva += d.i("weapon", w, "evasion_rate") - d.i("weapon", w, "weight");
            s.crit = d.i("weapon", w, "critical_rate");
        } else {
            s.atk = match self.job {
                3 => self.str_ / 2 + self.vit * 3 / 4,
                9 => self.str_ / 2 + self.vit,
                _ => self.str_ / 2,
            };
            if self.is_monk() {
                s.crit = self.lv;
            }
        }
        for slot in 1..6 {
            if let Kind::Armor(a) = d.kind(self.gear[slot]) {
                s.def += d.i("armor", a, "defense");
                s.eva += d.i("armor", a, "evasion_rate") - d.i("armor", a, "weight");
                s.meva += d.i("armor", a, "ability_evasion_rate").max(d.i("armor", a, "ability_defense"));
            } else if self.is_monk() {
                // Bare slots still protect monks and masters.
                s.def += match slot {
                    2 => self.vit * if self.job == 9 { 4 } else { 3 } / 8,
                    _ => self.vit / 8,
                };
            }
        }
        s.hits = (acc / 32 + 1).min(8);
        if weapon.is_none() && self.is_monk() {
            s.hits = (s.hits * 2).min(16);
        }
        s.acc = acc.min(255);
        s.atk = s.atk.min(255);
        s.def = s.def.min(255);
        s.eva = s.eva.clamp(0, 255);
        s.meva = s.meva.clamp(0, 255);
        s
    }
    /// FFIV's menu numbers: strength, agility, stamina, intellect and spirit
    /// with the equipment's bonuses, then attack, accuracy, defence, evasion,
    /// magic defence and magic evasion.  Fitted to the original's screens;
    /// see MECHANICS.md.
    pub fn stats4(&self, d: &Data) -> Stats4 {
        let mut s = Stats4 { str_: self.str_, agi: self.agi, vit: self.vit, int: self.int, spi: self.spirit, ..Stats4::default() };
        let mut weapon: Option<(usize, i32)> = None;
        let mut shield = false;
        let fav = self.favored_slot(d);
        let bonus = |s: &mut Stats4, t: &str, id: i32| {
            s.str_ += d.i(t, id, "strength");
            s.agi += d.i(t, id, "agility");
            s.vit += d.i(t, id, "vitality");
            s.int += d.i(t, id, "intelligence");
            s.spi += d.i(t, id, "spirit");
        };
        for (slot, &c) in self.gear.iter().enumerate() {
            match d.kind(c) {
                Kind::Weapon(w) => {
                    if weapon.is_none() || slot == fav {
                        weapon = Some((slot, w));
                    }
                    bonus(&mut s, "weapon", w);
                }
                Kind::Armor(a) => {
                    s.def += d.i("armor", a, "defense");
                    s.eva += d.i("armor", a, "evasion_rate");
                    s.mdef += d.i("armor", a, "ability_defense");
                    s.meva += d.i("armor", a, "ability_evasion_rate");
                    shield |= d.i("armor", a, "parts_group_id") == 2;
                    bonus(&mut s, "armor", a);
                }
                _ => {}
            }
        }
        let (atk, acc) = weapon.map_or((0, 50), |(_, w)| (d.i("weapon", w, "attack"), d.i("weapon", w, "accuracy_rate")));
        s.atk = atk + s.str_ / 4 + self.lv / 4;
        s.atk_x = 1 + s.str_ / 8 + s.agi / 16;
        s.acc = (acc + self.lv / 4).min(99);
        s.def += s.vit / 2;
        s.def_x = if shield { s.agi / 8 } else { 0 };
        s.mdef_x = (s.agi + s.int) / 32;
        s.meva += s.spi / 2;
        s
    }
    /// The hand this member favours: 1 right, 2 left, 3 both (FFIV).
    pub fn hand(&self, d: &Data) -> i32 {
        d.i("character_status", self.cid, "dominant_arm").max(1)
    }
    pub fn favored_slot(&self, d: &Data) -> usize {
        usize::from(self.hand(d) == 2)
    }
    /// Elements this equipment protects from.
    pub fn resists(&self, d: &Data) -> Vec<i32> {
        let mut v = Vec::new();
        for s in 0..6 {
            if let Kind::Armor(a) = d.kind(self.gear[s]) {
                v.extend(d.attributes(d.i("armor", a, "resistance_attribute")).into_iter().filter(|x| x.1 == 2).map(|x| x.0));
            }
        }
        v
    }
    /// Elements the armour gives as this kind (`attribute_group.type_id`:
    /// 1 weak, 2 half, 3 none, 4 taken in as health).
    pub fn elements(&self, d: &Data, kind: i32) -> Vec<i32> {
        (0..6)
            .filter_map(|s| match d.kind(self.gear[s]) {
                Kind::Armor(a) => Some(d.attributes(d.i("armor", a, "resistance_attribute"))),
                _ => None,
            })
            .flatten()
            .filter(|x| x.1 == kind)
            .map(|x| x.0)
            .collect()
    }
    pub fn resists_cond(&self, d: &Data) -> Vec<i32> {
        (0..6)
            .filter_map(|s| match d.kind(self.gear[s]) {
                Kind::Armor(a) => Some(d.cond_group(d.i("armor", a, "resistance_condition"))),
                _ => None,
            })
            .flatten()
            .collect()
    }
    /// Whether the player may change what this member wears in a place:
    /// guests keep their gear, Umaro changes relics alone.
    pub fn may_change(&self, d: &Data, slot: usize) -> bool {
        !d.ways.fixed_gear.contains(&self.cid) && (slot >= FIRST_RELIC || !d.ways.relics_only.contains(&self.cid))
    }
    pub fn can_equip(&self, d: &Data, content: i32) -> bool {
        match d.kind(content) {
            Kind::Weapon(w) => d.job_allowed(d.i("weapon", w, "equip_job_group_id"), self.job) || self.may_wear(d, content),
            Kind::Armor(a) => d.job_allowed(d.i("armor", a, "equip_job_group_id"), self.job) || self.may_wear(d, content),
            _ => false,
        }
    }
    pub fn can_learn(&self, d: &Data, ability: i32) -> bool {
        d.job_allowed(d.i("ability", ability, "use_job_group_id"), self.job)
    }
}

/// How a job is promoted.
pub fn promoted(job: i32) -> i32 {
    if job <= 6 {
        job + 6
    } else {
        job
    }
}
