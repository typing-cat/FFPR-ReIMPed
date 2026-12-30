//! What is worn: places for it, who may wear it, and what relics do.
use crate::data::{Data, Kind};
use crate::rules::Char;
use serde::Deserialize;

pub fn is_empty_gear(d: &Data, content: i32) -> bool {
    match d.kind(content) {
        Kind::Weapon(w) => d.i("weapon", w, "type_id") == 2,
        Kind::Armor(a) => d.i("armor", a, "type_id") == 2,
        _ => true,
    }
}

/// The first of FFVI's two places for relics.
pub const FIRST_RELIC: usize = 4;

/// Which slot a piece of equipment goes in.
/// Whether this can go in that place.  FFIV's two hands each hold a weapon
/// or a shield.
/// FFVI's relics whose effect is the original's own code (the tables name
/// them only in their descriptions): their armour rows.
pub mod relic {
    pub const BERET: i32 = 23;
    pub const HYPNO_CROWN: i32 = 27;
    pub const EARRING: i32 = 98;
    pub const GIGAS_GLOVE: i32 = 99;
    pub const THIEFS_BRACER: i32 = 102;
    pub const HEROS_RING: i32 = 104;
    pub const HYPER_WRIST: i32 = 113;
    pub const DRAGON_HORN: i32 = 120;
    pub const MOLULUS_CHARM: i32 = 125;
    pub const WARD_BANGLE: i32 = 126;
    pub const ALARM_EARRING: i32 = 128;
    pub const GALE_HAIRPIN: i32 = 129;
    pub const SNIPER_EYE: i32 = 130;
    pub const GROWTH_EGG: i32 = 131;
    pub const TINTINNABULUM: i32 = 132;
    pub const SPRINT_SHOES: i32 = 133;
    /// Doubles the gil a fight gives (`PassiveContentProvider.GetGil`).
    pub const CAT_EAR_HOOD: i32 = 43;
    /// `wear_function_group` function 62 values.
    pub const GAUNTLET: i32 = 251;
    pub const GENJI_GLOVE: i32 = 252;
    pub const MASTERS_SCROLL: i32 = 253;
    /// Gear that raises maximum HP or MP: the passive ability, and how many
    /// eighths (from the items' own texts: 1/8, 25 %, 50 %).
    pub const MORE_HP: [(i32, i32); 3] = [(245, 1), (286, 2), (288, 4)];
    pub const MORE_MP: [(i32, i32); 3] = [(244, 1), (287, 2), (289, 4)];
    /// Changing one of these changes the gear with it, by content: Gauntlet,
    /// Genji Glove, Merit Award (`IsStrongestEquipAfterChangeEquip`).
    pub const RE_EQUIPS: [i32; 3] = [307, 308, 317];
    pub const MP_HALF: i32 = 291;
    pub const MP_ONE: i32 = 292;
}
impl Char {
    /// FFVI: how many of this relic (armour row) the member wears.
    pub fn wears(&self, d: &Data, armor: i32) -> usize {
        if !d.ways.relics {
            return 0;
        }
        self.gear[FIRST_RELIC..].iter().filter(|&&g| d.kind(g) == Kind::Armor(armor)).count()
    }
    /// FFVI's Tintinnabulum: a quarter of the wearer's stamina, in HP, with
    /// each step (`Tamanosuzu.CheckUseItem`).
    pub fn walks_well(&mut self, d: &Data) {
        if self.wears(d, relic::TINTINNABULUM) > 0 && self.alive() {
            self.hp = (self.hp + self.six_worn(d)[2] / 4).min(self.mhp);
        }
    }
    /// FFVI: whether this piece of armour is on, in any place.
    pub fn has_on(&self, d: &Data, armor: i32) -> bool {
        d.ways.relics && self.gear.iter().any(|&g| d.kind(g) == Kind::Armor(armor))
    }
    /// Takes a piece of gear in its place; what the other hand gives up for
    /// it: in FFVI one weapon and one shield at most, but for the Genji Glove
    /// (case `hands`).
    pub fn hold(&mut self, d: &Data, slot: usize, content: i32) -> i32 {
        self.gear[slot] = content;
        if !d.ways.relics || slot > 1 || content == 0 {
            return 0;
        }
        let (other, kind) = (self.gear[1 - slot], slot_of(d, content));
        if other == 0 || slot_of(d, other) != kind || kind == Some(0) && self.relic_fn(d, relic::GENJI_GLOVE) {
            return 0;
        }
        self.gear[1 - slot] = 0;
        other
    }
    /// FFVI: whether a worn relic's `wear_function_group` has function 62
    /// with this value (Genji Glove 252, Gold Hairpin 291 …).
    pub fn relic_fn(&self, d: &Data, v: i32) -> bool {
        d.ways.relics
            && self
                .gear
                .iter()
                .any(|&g| matches!(d.kind(g), Kind::Armor(a) if d.functions(d.i("armor", a, "wear_function_group_id")).iter().any(|f| f[0] == 62 && f[1] == v)))
    }
    /// FFVI: maximum HP and MP follow the gear worn. Several pieces add up
    /// (estimated).
    pub fn fit_worn(&mut self, d: &Data) {
        if !d.ways.relics || self.fitted == Some((self.gear, self.mhp, self.mmp)) {
            return;
        }
        let eighths = |list: &[(i32, i32)]| list.iter().filter(|m| self.relic_fn(d, m.0)).map(|m| m.1).sum::<i32>();
        let (hp, mp) = (self.mhp - self.worn_bonus.0, self.mmp - self.worn_bonus.1);
        let more = ((hp * eighths(&relic::MORE_HP) / 8).min(9999 - hp).max(0), (mp * eighths(&relic::MORE_MP) / 8).min(999 - mp).max(0));
        if more != self.worn_bonus {
            self.worn_bonus = more;
            (self.mhp, self.mmp) = (hp + more.0, mp + more.1);
            (self.hp, self.mp) = (self.hp.min(self.mhp), self.mp.min(self.mmp));
        }
        self.fitted = Some((self.gear, self.mhp, self.mmp));
    }
    /// What a spell costs this member: FFVI's Gold Hairpin halves it and
    /// the Celestriad makes it 1.
    pub fn mp_cost(&self, d: &Data, base: i32) -> i32 {
        if base > 0 && self.relic_fn(d, relic::MP_ONE) {
            1
        } else if self.relic_fn(d, relic::MP_HALF) {
            (base + 1) / 2
        } else {
            base
        }
    }
}
/// How many places for gear a member has: FFVI's second relic makes six.
pub fn gear_slots(d: &Data) -> usize {
    if d.ways.relics {
        6
    } else {
        5
    }
}
pub(super) fn gear_de<'de, D: serde::Deserializer<'de>>(de: D) -> Result<[i32; 6], D::Error> {
    let v: Vec<i32> = Vec::deserialize(de)?;
    let mut g = [0; 6];
    for (k, x) in v.into_iter().take(6).enumerate() {
        g[k] = x;
    }
    Ok(g)
}
/// Where FFVI's lists put a piece of gear: the highest `sort_id` first
/// (`ItemFilters.GetEquipItems`; cases `change-gear`, `re-equip`).
pub fn gear_order(d: &Data, content: i32) -> i32 {
    -match d.kind(content) {
        Kind::Weapon(w) => d.i("weapon", w, "sort_id"),
        Kind::Armor(a) => d.i("armor", a, "sort_id"),
        _ => 0,
    }
}
pub fn fits(d: &Data, slot: usize, content: i32) -> bool {
    if d.ways.relics && slot == 5 {
        return slot_of(d, content) == Some(4);
    }
    // (FFVI too: either hand holds a weapon or a shield, case `hands`)
    if (d.ways.either_hand || d.ways.relics) && slot < 2 {
        return matches!(slot_of(d, content), Some(0 | 1)) && !is_empty_gear(d, content);
    }
    slot_of(d, content) == Some(slot)
}

pub fn slot_of(d: &Data, content: i32) -> Option<usize> {
    match d.kind(content) {
        Kind::Weapon(_) => Some(0),
        Kind::Armor(a) => Some((d.i("armor", a, "parts_group_id") - 1).clamp(1, 4) as usize),
        _ => None,
    }
}
