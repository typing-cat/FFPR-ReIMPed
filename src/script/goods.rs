//! Commands for the party's health, things and gil.
use super::*;

impl Game {
    pub(super) fn add_condition(&mut self, op: &Op) {
        let i = &op.i;
        // A condition's type and who.
        if let Some(k) = self.d.cond_of_type(i[0]) {
            for c in self.s.meant(i[1]) {
                c.cond.insert(k);
                if k == KO() {
                    c.hp = 0;
                }
            }
        }
    }
    pub(super) fn lose_hp(&mut self, op: &Op) {
        let r = &op.r;
        for c in self.s.party.iter_mut().filter(|c| c.hp > 0) {
            c.hp = (c.hp - r[0] as i32).max(1);
        }
    }
    pub(super) fn treasure_box(&mut self, op: &Op) {
        let i = &op.i;
        self.mark_box();
        let n = i[1].max(1);
        self.s.give(&self.d, i[0], n);
        self.f.blanks.item = self.d.plain_name(i[0]);
        self.f.blanks.num = n;
        if i[2] == 0 {
            self.se(909);
            let key = self.d.found_key(i[0] == 1).to_string();
            self.say_key(&key);
        }
    }
    pub(super) fn get_item(&mut self, op: &Op) {
        let i = &op.i;
        self.mark_box();
        // FFVI's magicite goes with the espers, not the bag.
        if let crate::data::Kind::Esper(n) = self.d.kind(i[0]) {
            self.s.espers.insert(n);
        } else {
            self.s.give(&self.d, i[0], i[1].max(1));
        }
        self.f.blanks.item = self.d.plain_name(i[0]);
    }
    pub(super) fn pay_gil(&mut self, op: &Op) {
        let i = &op.i;
        let cost = self.d.gil_group(i[0]);
        let ok = self.s.gil >= cost;
        if ok {
            self.s.gil -= cost;
            self.se(7);
        }
        self.f.vars[0] = i32::from(ok);
    }
    /// Amount (0: all), with the fallen, with the petrified, (MP)
    /// points instead of charges, who: `External.Misc`.
    pub(super) fn recover(&mut self, op: &Op) {
        let i = &op.i;
        let hp = op.name == "RecoveryHP";
        let charges = self.d.ways.charges;
        for c in self.s.meant(i[4]) {
            if c.cond.contains(&KO()) && i[1] == 0 || c.cond.contains(&STONE()) && i[2] == 0 {
                continue;
            }
            let more = |now: i32, most: i32| if i[0] > 0 { (now + i[0]).min(most) } else { most };
            if hp {
                c.cond.remove(&KO());
                c.hp = more(c.hp, c.mhp);
            } else if charges {
                for l in 0..8 {
                    c.charges[l] = more(c.charges[l], c.max_charges[l]);
                }
            } else {
                c.mp = more(c.mp, c.mmp);
            }
        }
    }
    /// A condition's type (0: all of them) and who.
    pub(super) fn remove_condition(&mut self, op: &Op) {
        let i = &op.i;
        let types = self.d.t("condition");
        for c in self.s.meant(i[1]) {
            c.cond.retain(|&k| i[0] != 0 && types.i(k, "condition_type") != i[0]);
            if c.hp == 0 && !c.cond.contains(&KO()) {
                c.hp = 1;
            }
        }
    }
    /// FFV: [kind, x, y]: the floor there hurts now; whoever
    /// stands on it takes the damage floor's harm (`tile_damage`
    /// row 1, 50 HP; estimated reading of the pyramid's traps).
    pub(super) fn damage_floor(&mut self, op: &Op) {
        let i = &op.i;
        if (self.s.at.x, self.s.at.y) == (i[1], i[2]) {
            let n = self.d.i("tile_damage", 1, "damage_value").max(1);
            for c in self.s.party.iter_mut().filter(|c| c.alive()) {
                c.hp = (c.hp - n).max(1);
            }
            self.f.flash = (0xffff0000, 0.3);
        }
    }
    /// Calls that open a shop; true if this was one.
    pub(super) fn shop_call(&mut self, name: &str) -> bool {
        // "Open the shop: <place>" (FFVI's Figaro Castle, South Figaro and
        // Mobliz after the fall, the Phantom Train, the lone peddler).  The
        // names are tied to their goods in the original's code; these are the
        // product groups no shop on the maps uses, matched by what they sell
        // and by their prices (Edgar leading halves Figaro's).
        if let Some(place) = name.strip_prefix("ショップを開く:").or_else(|| name.strip_prefix("ショップを開く：")) {
            if let Some(group) = six_shop(place) {
                self.shop(group, "", "");
            }
            return true;
        }
        false
    }
}

/// FFVI's shops opened by name: their product group.
fn six_shop(place: &str) -> Option<i32> {
    let edgar = place.contains("エドガー先頭");
    if place.starts_with("フィガロ城") {
        let left = place.ends_with("_左");
        let stage = if place.contains("崩壊後") {
            2
        } else if place.contains("城移動可能後") {
            1
        } else {
            0
        };
        let groups = [[(1, 2), (83, 84)], [(22, 23), (85, 86)], [(68, 69), (87, 88)]];
        let (l, r) = groups[stage][edgar as usize];
        return Some(if left { l } else { r });
    }
    let kind = |w, a, r, i| {
        if place.contains("武器屋") {
            Some(w)
        } else if place.contains("防具屋") {
            Some(a)
        } else if place.contains("アクセサリー屋") {
            Some(r)
        } else if place.contains("道具屋") {
            Some(i)
        } else {
            None
        }
    };
    if place.starts_with("サウスフィガロ") {
        return if edgar { kind(89, 90, 91, 92) } else { kind(64, 65, 66, 67) };
    }
    if place.starts_with("モブリズ") {
        return kind(10, 11, 12, 9);
    }
    match place {
        "魔列車" => Some(13),
        "一軒家_行商" => Some(8),
        _ => None,
    }
}
