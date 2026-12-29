//! FFVI's own menu pages: Abilities (magicite, magic, the skills), whom to
//! use something on, Status, and the nine figures under the equipment
//! (cases `menus`, `magicite`, `magicites`, `skills`, `figures`).
use crate::battle::six_sums::{IMP_ARMOR, IMP_SPEAR};
use crate::data::{Data, Kind};
use crate::device::platform as pad;
use crate::draw::gfx::{self, CYAN, GREEN, GREY, RED, WHITE, YELLOW};
use crate::game::ui::{Key, BAR_Y, RW, RX, SIX_FACE};
use crate::game::{Game, W};
use crate::rules::*;
use crate::script::Flow;

/// `command` rows.
const ITEMS: i32 = 3;
pub const MAGIC: i32 = 7;
const TRANCE: i32 = 8;
const REVERT: i32 = 9;
pub const DUALCAST: i32 = 31;
/// Gogo and Umaro take no magicite (`StatusDetailsData.CanEquipMagicStone`).
pub(super) const NO_STONE: [i32; 2] = [13, 14];
/// Terra and Celes show MP before the first magicite, General Leo never
/// (`CharacterInfomationData.IsDisplayMp`).
const BORN_MAGES: [i32; 2] = [1, 7];
const LEO: i32 = 16;
/// Every hero's reach over a whole side when chosen (`menu_renge_id`).
const ONE_OR_ALL: i32 = 6;
const EVERYONE: i32 = 2;
const UMARO: i32 = 14;
/// Slept in only where a tent can be pitched (grey elsewhere: case `healing`).
const SLEEPING_BAG: i32 = 15;
const TENT: i32 = 5000;
const TELEPORT: i32 = 5001;
/// `pick_whom`'s answer for the whole party.
const ALL: usize = 9;

/// Rage abilities have no group, but a type (`type_id` 625), and go by
/// their monster (`data_a`).
pub(super) const RAGE: i32 = 8;
const RAGE_TYPE: i32 = 625;
/// `spell_order` for an order the player made.
const BY_HAND: u8 = 4;

impl Char {
    /// Strength, agility, stamina and magic with what the gear adds; Hyper
    /// Wrist gives half as much strength again (case `figures`).
    pub fn six_worn(&self, d: &Data) -> [i32; 4] {
        let mut v = [self.str_, self.agi, self.vit, self.magic];
        for &g in &self.gear {
            let (t, id) = match d.kind(g) {
                Kind::Weapon(w) => ("weapon", w),
                Kind::Armor(a) => ("armor", a),
                _ => continue,
            };
            for (v, k) in v.iter_mut().zip(["strength", "agility", "vitality", "magic"]) {
                *v += d.i(t, id, k);
            }
        }
        if self.wears(d, relic::HYPER_WRIST) > 0 {
            v[0] = v[0] * 3 / 2;
        }
        v.map(|n| n.clamp(0, 255))
    }
    /// The status page's nine: the four, attack, defence, evasion, magic
    /// defence, magic evasion. Two weapons add up (case `figures`).
    pub fn six_figures(&self, d: &Data) -> [i32; 9] {
        let [s, a, v, m] = self.six_worn(d);
        let own = |k: &str| d.i("character_status", self.cid, k);
        let mut f = [own("attack"), own("defense"), self.eva, own("ability_defense"), own("magic_evasion_rate") + self.six_ward(d)];
        let mut weapons = 0;
        // What imps wear well counts 1 for others, and the other way round
        // (case `imp-gear`).
        let imp = self.cond.contains(&IMP);
        let fit = |made_for_imps: bool, n: i32| if made_for_imps == imp { n } else { n.min(1) };
        for &g in &self.gear {
            match d.kind(g) {
                Kind::Weapon(w) => {
                    weapons += 1;
                    f[0] += fit(w == IMP_SPEAR, d.i("weapon", w, "attack"));
                    f[2] += d.i("weapon", w, "evasion_rate");
                }
                Kind::Armor(a) => {
                    f[1] += fit(IMP_ARMOR.contains(&a), d.i("armor", a, "defense"));
                    f[2] += d.i("armor", a, "evasion_rate");
                    f[3] += d.i("armor", a, "ability_defense");
                    f[4] += d.i("armor", a, "ability_evasion_rate");
                }
                _ => {}
            }
        }
        // (`OwnedCharacterData.HasTwohand`, `GetTwoHandedMagnification`; the cap
        // comes before the doubling: 356 in case `re-equip`)
        f[0] = f[0].min(255);
        let most = if weapons == 1 && self.six_grips(d) {
            f[0] *= 2;
            510
        } else {
            255
        };
        // Both hands empty: 10 more (`ParameterProvider.GetOffensivePower`).
        if self.gear[..2].iter().all(|&g| g == 0) {
            f[0] += 10;
        }
        let f = [f[0].clamp(0, most), f[1].clamp(0, 255), f[2].clamp(0, 255), f[3].clamp(0, 255), f[4].clamp(0, 255)];
        [s, a, v, m, f[0], f[1], f[2], f[3], f[4]]
    }
    /// Holds a lone weapon in both hands: the Gauntlet, the other hand empty,
    /// and a weapon that allows it.
    pub fn six_grips(&self, d: &Data) -> bool {
        let [r, l] = [self.gear[0], self.gear[1]];
        (r == 0) != (l == 0) && self.relic_fn(d, relic::GAUNTLET) && crate::screens::six_items::both_hands(r.max(l))
    }
    /// Magic evasion some blades give besides (function 62 names an ability,
    /// whose function 67 tells how much: `GetAbilityEvasionRateValue`).
    pub fn six_ward(&self, d: &Data) -> i32 {
        self.gear.iter().map(|&g| if let Kind::Weapon(w) = d.kind(g) { weapon_ward(d, w) } else { 0 }).sum()
    }
    /// The battle commands, relics' changes among them (function 61: Dragoon
    /// Boots make Attack Jump, Brigand's Glove Steal Mug …). The first
    /// magicite taken adds Magic for good (`EquipMagicStone`), before Items.
    pub fn six_commands(&self, d: &Data, trance: bool) -> Vec<i32> {
        let mut own: Vec<i32> = (1..=6).map(|n| d.i("character_status", self.cid, &format!("command_id{n}"))).filter(|&c| c > 0).collect();
        // (games saved before `took_stone` was kept tell by what they learnt)
        let took = self.took_stone || self.esper > 0 || !self.learning.is_empty() || self.known.iter().any(|&a| d.i("ability", a, "ability_group_id") == 1);
        if took && !own.iter().any(|c| [MAGIC, DUALCAST].contains(c)) {
            let at = own.iter().position(|&c| c == ITEMS).unwrap_or(own.len());
            own.insert(at, MAGIC);
        }
        // Once Terra has learnt it, Trance stands where Revert will.
        if let Some(at) = own.iter().position(|&k| k == REVERT).filter(|_| trance) {
            own.insert(at, TRANCE);
        }
        let changed = |id: i32| {
            self.gear.iter().find_map(|&g| match d.kind(g) {
                Kind::Armor(a) => d.functions(d.i("armor", a, "wear_function_group_id")).into_iter().find(|f| f[0] == 61 && f[1] == id).map(|f| f[2]),
                _ => None,
            })
        };
        own.into_iter().map(|id| changed(id).unwrap_or(id)).collect()
    }
    pub fn six_casts(&self, d: &Data) -> bool {
        self.six_commands(d, false).iter().any(|c| [MAGIC, DUALCAST].contains(c))
    }
    /// Known abilities of one group, in the order the player chose.
    pub fn six_known(&self, d: &Data, group: i32) -> Vec<i32> {
        let mut v: Vec<i32> = self
            .known
            .iter()
            .copied()
            .filter(|&a| if group == RAGE { d.i("ability", a, "type_id") == RAGE_TYPE } else { d.i("ability", a, "ability_group_id") == group })
            .collect();
        if group == 1 {
            let kind = |a: i32| (d.i("ability", a, "sort_id"), a);
            match self.spell_order {
                1 => {}
                // (spells learnt since come last)
                BY_HAND => v.sort_by_key(|a| self.spells_by_hand.iter().position(|b| a == b).unwrap_or(usize::MAX)),
                2 => v.sort_by_key(|&a| (d.i("ability", a, "use_value"), kind(a))),
                3 => v.sort_by_key(|&a| (-d.i("ability", a, "use_value"), kind(a))),
                _ => v.sort_by_key(|&a| kind(a)),
            }
        }
        v
    }
}

impl Game {
    /// Whether this member's MP is shown.
    pub fn six_shows_mp(&self, c: &Char) -> bool {
        BORN_MAGES.contains(&c.cid) || c.cid != LEO && !self.s.espers.is_empty()
    }
    /// Puts `content` on in a place, or takes off what is there; a relic that
    /// goes with the gear changes that too, and says so (case `re-equip`).
    pub fn six_put_on(&mut self, w: usize, slot: usize, content: i32) {
        let was = self.s.party[w].gear[slot];
        self.s.equip(&self.d, w, slot, content);
        // (Umaro wears relics alone: `IsChangeEquipmentOnlyAccessory`)
        if was == content || self.s.party[w].cid == UMARO || ![was, content].iter().any(|c| relic::RE_EQUIPS.contains(c)) {
            return;
        }
        if self.settings.re_equip_none {
            for s in 0..4 {
                self.s.equip(&self.d, w, s, 0);
            }
        } else {
            self.s.equip_best(&self.d, w);
        }
        let t = self.own(if self.settings.re_equip_none { 194 } else { 193 });
        self.told_over(&t);
    }
    /// All that a piece of gear adds, by the figures' words, in the original's
    /// order (case `hands`).
    pub fn six_adds(&self, table: &str, id: i32) -> Vec<(i32, i32)> {
        const ADDS: [(i32, &str); 9] = [
            (201, "attack"),
            (202, "defense"),
            (203, "evasion_rate"),
            (204, "ability_defense"),
            (205, "ability_evasion_rate"),
            (197, "strength"),
            (198, "agility"),
            (199, "vitality"),
            (200, "magic"),
        ];
        let ward = if table == "weapon" { weapon_ward(&self.d, id) } else { 0 };
        ADDS.iter().map(|&(n, k)| (n, self.d.i(table, id, k) + if k == "ability_evasion_rate" { ward } else { 0 })).filter(|a| a.1 != 0).collect()
    }
    /// The same as a line of words.
    pub fn six_bonuses(&self, table: &str, id: i32) -> String {
        self.six_adds(table, id).into_iter().map(|(n, v)| format!("{} {}{}", self.own(n), if v > 0 { "+" } else { "-" }, v.abs())).collect::<Vec<_>>().join(" ")
    }
    /// A notice over the page, until it's closed.
    fn told_over(&mut self, t: &str) {
        let behind = self.hi.clone();
        let close = self.own(83);
        loop {
            self.hi.restore(&behind);
            self.dim();
            self.hi.window(100, 130, 440, 220);
            for (k, l) in crate::draw::gfx::wrap(t, 380).iter().enumerate() {
                self.hi.text_c(320, 176 + k as i32 * 24, l, WHITE);
            }
            self.hi.rule(116, 300, 408);
            self.hi.text_c(320, 316, &close, YELLOW);
            self.hand(276, 316, false);
            self.end_frame();
            if self.hit(pad::OK) || self.hit(pad::BACK) {
                self.ok_sound();
                return;
            }
        }
    }
    /// The order of a member's spells; whether it's to be made by hand.
    pub(super) fn six_sort(&mut self, w: usize) -> bool {
        const ROWS: [(u8, i32, i32); 5] = [(0, 456, 457), (BY_HAND, 230, 350), (1, 346, 351), (2, 347, 352), (3, 348, 353)];
        let behind = self.hi.clone();
        let mut sel = 0usize;
        loop {
            gfx::set_scale(gfx::MEDIUM);
            self.hi = behind.clone();
            self.hi.fill(0, 0, W, 480, 0x90000000);
            self.hi.window(130, 100, 380, 36);
            let t = self.own(349);
            self.hi.text(146, 111, &t, WHITE);
            self.hi.window(130, 140, 380, 216);
            for (k, r) in ROWS.iter().enumerate() {
                let (y, t) = (158 + k as i32 * 27, self.own(r.1));
                self.hi.text(176, y, &t, if k == sel { YELLOW } else { WHITE });
                if k == sel {
                    self.hand(172, y, false);
                }
            }
            let t = self.own(ROWS[sel].2);
            self.info_box(&t);
            self.hi.window(8, BAR_Y, W - 16, 32);
            self.bar_ok(&[]);
            self.end_frame();
            let nav = self.nav();
            if nav & (pad::UP | pad::DOWN) != 0 {
                self.move_sound();
                sel = (sel + if nav & pad::UP != 0 { ROWS.len() - 1 } else { 1 }) % ROWS.len();
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return false;
            }
            if self.hit(pad::OK) {
                let (order, now) = (ROWS[sel].0, self.s.party[w].six_known(&self.d, 1));
                if order == BY_HAND {
                    self.ok_sound();
                    self.s.party[w].spells_by_hand = now;
                } else {
                    self.se(903);
                }
                self.s.party[w].spell_order = order;
                return order == BY_HAND;
            }
        }
    }

    // ---- using things -----------------------------------------------------
    /// Teleport works in dungeons, tents where saving is allowed.
    fn six_place_allows(&self, script: i32) -> bool {
        let map = self.s.at.map;
        match script {
            TENT => self.s.ride == 1 && self.may_save(),
            TELEPORT => !self.d.is_world(map) && !self.s.telepo.is_empty(),
            _ => true,
        }
    }
    pub(super) fn six_usable(&self, c: &Char, a: i32) -> bool {
        let fg = self.d.i("ability", a, "menu_function_group_id");
        self.d.i("ability", a, "ability_group_id") == 1
            && fg > 0
            && c.hp > 0
            && !c.cond.contains(&STONE())
            && c.mp >= c.mp_cost(&self.d, self.d.i("ability", a, "use_value"))
            && self.d.functions(fg).iter().all(|f| f[0] != 28 || self.six_place_allows(f[1]))
    }
    pub(super) fn six_cast(&mut self, w: usize, a: i32) -> Option<Flow> {
        let cost = self.s.party[w].mp_cost(&self.d, self.d.i("ability", a, "use_value"));
        let fg = self.d.i("ability", a, "menu_function_group_id");
        if let Some(f) = self.d.functions(fg).into_iter().find(|f| f[0] == 28) {
            self.s.party[w].mp -= cost;
            return Some(self.six_away(f[1]));
        }
        let range = self.d.i("ability", a, "menu_renge_id");
        let content = self.d.content_of_ability(a);
        let power = self.d.i("ability", a, "standard_value");
        let mut at = (0, false);
        while self.six_usable(&self.s.party[w], a) {
            let t = self.six_whom(content, range, Some((w, cost)), &mut at)?;
            if self.six_effect(fg, power, Some(w), t) {
                self.s.party[w].mp -= cost;
                let own = self.d.i("ability", a, "menu_se_asset_id");
                self.se(if own > 0 { own } else { 932 });
            } else {
                self.no_sound();
            }
        }
        None
    }
    fn six_away(&mut self, script: i32) -> Flow {
        let name = self.d.s("script", script, "script_name").to_string();
        self.screen = "field";
        let map = self.s.at.map;
        let r = self.run_script(&name, map);
        // The menu stays closed behind it (estimated).
        self.shut_menu = 1;
        r
    }
    /// Whether something in the bag is of use here (else it's grey); gear is
    /// white, though choosing it does nothing.
    pub fn six_item_works(&self, content: i32) -> bool {
        let Kind::Item(v) = self.d.kind(content) else { return false };
        let f = self.d.functions(self.d.i("item", v, "menu_function_group_id"));
        !f.is_empty() && f.iter().all(|f| f[0] != 28 || self.six_place_allows(f[1])) && (v != SLEEPING_BAG || self.six_place_allows(TENT))
    }
    /// An item from the menu; a flow when it leaves the menu.
    pub fn six_item(&mut self, content: i32) -> Option<Flow> {
        let Kind::Item(v) = self.d.kind(content) else {
            self.no_sound();
            return None;
        };
        let fg = self.d.i("item", v, "menu_function_group_id");
        let f = self.d.functions(fg);
        if !self.six_item_works(content) {
            self.no_sound();
            return None;
        }
        if f[0][0] == 76 {
            // (while naming, the Menu button means "done")
            let menu = std::mem::take(&mut self.in_menu);
            if self.rename_someone() {
                self.s.take(content, 1);
            }
            self.in_menu = menu;
            return None;
        }
        let power = self.d.i("item", v, "standard_value");
        if f[0][0] == 28 {
            self.s.take(content, 1);
            self.six_effect(fg, power, None, ALL);
            return Some(self.six_away(f[0][1]));
        }
        let range = self.d.i("item", v, "menu_renge_id");
        let mut at = (0, false);
        while self.s.count(content) > 0 {
            let t = self.six_whom(content, range, None, &mut at)?;
            if self.six_effect(fg, power, None, t) {
                self.s.take(content, 1);
                self.se(self.d.i("item", v, "menu_se_asset_id"));
            } else {
                self.no_sound();
            }
        }
        None
    }
    /// Whom a thing or a spell (`caster`, its cost) is for: figures, HP and
    /// MP of all; left and right take everyone where the spell allows it.
    fn six_whom(&mut self, content: i32, range: i32, caster: Option<(usize, i32)>, at: &mut (usize, bool)) -> Option<usize> {
        let n = self.s.party.len();
        let (mut sel, mut all) = (at.0.min(n - 1), range == EVERYONE || at.1);
        loop {
            self.backdrop();
            self.left_column(usize::from(caster.is_some()), true);
            let top = if let Some((w, cost)) = caster {
                self.hi.window(RX, 8, 150, 80);
                self.row_name(RX + 24, 24, content, YELLOW);
                let t = self.own(179);
                self.hi.text(RX + 24, 54, &t, CYAN);
                self.hi.text_r(RX + 132, 54, &cost.to_string(), WHITE);
                self.six_head(w, false);
                92
            } else {
                self.hi.window(RX, 8, RW, 36);
                self.row_name(RX + 130, 19, content, YELLOW);
                self.hi.text_r(RX + 310, 19, &format!(":  {}", self.s.count(content)), YELLOW);
                48
            };
            self.hi.window(RX, top, RW, 436 - top);
            let step = (436 - top - 12) / 4;
            let (hp, mp) = (self.own(147), self.own(148));
            for k in 0..n {
                let c = self.s.party[k].clone();
                let y = top + 8 + k as i32 * step;
                self.member(&c, self.pose_now(&c), RX + 40, y);
                self.hi.text(RX + 120, y + 12, &c.name, WHITE);
                self.signs(&c, RX + 120, y + 38);
                let col = hp_colour(&c);
                let mut line = |y: i32, t: &str, a: i32, b: i32, col: u32| {
                    self.hi.text(RX + 236, y, t, CYAN);
                    self.hi.text_r(RX + 340, y, &a.to_string(), col);
                    self.hi.text(RX + 346, y, "/", WHITE);
                    self.hi.text_r(RX + 410, y, &b.to_string(), if col == GREY { GREY } else { WHITE });
                };
                line(y + 12, &hp, c.hp, c.mhp, col);
                if self.six_shows_mp(&c) {
                    let rest = if c.hp == 0 { GREY } else { WHITE };
                    let mut line = |y: i32, t: &str, a: i32, b: i32| {
                        self.hi.text(RX + 236, y, t, CYAN);
                        self.hi.text_r(RX + 340, y, &a.to_string(), rest);
                        self.hi.text(RX + 346, y, "/", WHITE);
                        self.hi.text_r(RX + 410, y, &b.to_string(), rest);
                    };
                    line(y + 36, &mp, c.mp, c.mmp);
                }
                if all || k == sel {
                    self.hand(RX + 38, y + 26, false);
                }
            }
            let more = if range == ONE_OR_ALL { vec![(Key::Sides, self.own(if all { 253 } else { 252 }))] } else { vec![] };
            self.bar_ok(&more);
            self.end_frame();
            let nav = self.nav();
            if nav & (pad::UP | pad::DOWN) != 0 && !all {
                self.move_sound();
                sel = (sel + if nav & pad::UP != 0 { n - 1 } else { 1 }) % n;
            }
            if nav & (pad::LEFT | pad::RIGHT) != 0 && range == ONE_OR_ALL {
                self.move_sound();
                all = !all;
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return None;
            }
            if self.hit(pad::OK) {
                *at = (sel, all);
                return Some(if all { ALL } else { sel });
            }
        }
    }
    /// What a thing or a spell does outside a fight: the fight's own
    /// functions and sums (`OwnedCharacterClient.FixedUseAbility`).
    fn six_effect(&mut self, fg: i32, power: i32, caster: Option<usize>, who: usize) -> bool {
        let targets: Vec<usize> = if who == ALL { (0..self.s.party.len()).collect() } else { vec![who] };
        let from = caster.map(|w| {
            let c = &self.s.party[w];
            let up = (c.wears(&self.d, relic::EARRING) + c.wears(&self.d, relic::HEROS_RING)) as i32 * 25;
            (c.lv, c.six_worn(&self.d)[3], up)
        });
        let functions = self.d.functions(fg);
        let mut any = false;
        for &t in &targets {
            let mut woken = false;
            for f in &functions {
                let heal = match (f[1], from) {
                    // (`CalcExecuteFF6.MagicExecution`; MECHANICS.md)
                    (2, Some((lv, mag, up))) if f[0] == 1 => {
                        let n = (power * 4 + lv * mag * power * 2 / 64) * (100 + up) / 100;
                        (n * self.rng.range(224, 255) / 256 + 1) / if targets.len() > 1 { 2 } else { 1 }
                    }
                    _ => power,
                };
                let c = &mut self.s.party[t];
                let lies = c.hp <= 0 || c.cond.contains(&STONE());
                match f[0] {
                    1 if !lies && f[2] == 3 && c.mp < c.mmp => {
                        c.mp = (c.mp + heal).min(c.mmp);
                        any = true;
                    }
                    1 if !lies && f[2] == 2 && c.hp < c.mhp => {
                        c.hp = (c.hp + heal).min(c.mhp);
                        any = true;
                    }
                    // Imp turns an imp back; Float only lifts.
                    9 if !lies => any |= c.cond.insert(f[1]) || f[1] == IMP && c.cond.remove(&IMP),
                    11 | 12 => {
                        let gone = if f[0] == 11 { vec![f[1]] } else { self.d.cond_group(f[1]) };
                        let before = c.cond.len();
                        let dead = c.hp <= 0;
                        c.cond.retain(|k| !gone.contains(k));
                        if c.cond.len() < before {
                            woken = dead && !c.cond.contains(&KO());
                            any = true;
                        }
                    }
                    34 if woken => {
                        let n = f[3].max(1);
                        c.hp = (if f[2] == 4 { c.mhp * n / 100 } else { c.mhp / n }).clamp(1, c.mhp);
                    }
                    _ => {}
                }
            }
            let c = &mut self.s.party[t];
            if c.hp <= 0 && !c.cond.contains(&KO()) {
                c.hp = 1;
            }
        }
        any
    }

    // ---- figures and status -------------------------------------------------
    /// The nine figures under the equipment, small; with `new`, how each
    /// would change.
    pub fn stat_box6(&mut self, now: [i32; 9], new: Option<[i32; 9]>) {
        self.hi.window(RX, 266, RW, 92);
        for (k, a) in now.into_iter().enumerate() {
            let (col, row) = if k < 4 {
                (0, k)
            } else if k < 7 {
                (1, k - 4)
            } else {
                (2, k - 7)
            };
            let (x, y) = (RX + 12 + [0, 134, 268][col], 274 + row as i32 * 20);
            let w = if col == 2 { 148 } else { 116 };
            let t = self.own(197 + k as i32);
            self.hi.text_s(x, y + 5, &t, CYAN, 1);
            let Some(b) = new.map(|n| n[k]) else {
                self.hi.text_r(x + w, y, &a.to_string(), WHITE);
                continue;
            };
            self.hi.text_r(x + w - 36, y, &a.to_string(), WHITE);
            let c = if b > a {
                GREEN
            } else if b < a {
                RED
            } else {
                WHITE
            };
            self.hi.text_r(x + w, y, &b.to_string(), c);
        }
        for x in [RX + 136, RX + 270] {
            self.hi.fill(x, 276, 1, 72, 0xffd8dcf0);
        }
    }
    pub fn six_status(&mut self, start: usize) {
        let mut w = start;
        self.screen = "status";
        loop {
            self.backdrop();
            self.left_column(3, true);
            let c = self.s.party[w].clone();
            self.member_head(w);
            self.hi.window(RX, 48, RW, 388);
            if !self.six_face(&c, RX + 106, 52) {
                self.member(&c, "Default_00", RX + 116, 56);
            }
            self.signs(&c, RX + 16, 64);
            let x = RX + 220;
            let mp = self.six_shows_mp(&c);
            for (k, (t, a, b)) in [(147, c.hp, c.mhp), (148, c.mp, c.mmp)].into_iter().enumerate().filter(|r| r.0 == 0 || mp) {
                let (y, t) = (60 + k as i32 * 24, self.own(t));
                self.hi.text(x, y, &t, CYAN);
                self.hi.text_r(x + 104, y, &a.to_string(), if k == 0 || c.hp == 0 { hp_colour(&c) } else { WHITE });
                self.hi.text(x + 110, y, "/", WHITE);
                self.hi.text_r(x + 174, y, &b.to_string(), if c.hp == 0 { GREY } else { WHITE });
            }
            let lv = self.own(146);
            self.hi.text(x, 108, &lv, CYAN);
            self.hi.text_r(x + 104, 108, &c.lv.to_string(), WHITE);
            self.hi.rule(RX + 14, 134, RW - 28);
            for (k, v) in c.six_figures(&self.d).into_iter().enumerate() {
                let t = self.own(197 + k as i32);
                self.pair(RX + 16, 142 + k as i32 * 24, 206, &t, &v.to_string());
            }
            self.hi.rule(RX + 14, 364, 212);
            let (e, n) = (self.own(195), self.own(196));
            self.pair(RX + 16, 374, 206, &e, &c.exp.to_string());
            self.pair(RX + 16, 398, 206, &n, &c.next_exp(&self.d).to_string());
            self.hi.fill(RX + 234, 142, 1, 280, 0xffd8dcf0);
            let t = self.own(206);
            self.hi.text(x + 24, 142, &t, CYAN);
            let shown = |k: &i32| self.d.i("command", *k, "release_type") != 3;
            let names: Vec<String> = c
                .six_commands(&self.d, self.s.trance)
                .iter()
                .filter(|k| shown(k))
                .map(|&k| crate::data::strip(self.d.msg(self.d.s("command", k, "mes_id_name"))))
                .collect();
            for (k, t) in names.iter().enumerate() {
                self.hi.text(x + 40, 166 + k as i32 * 24, t, WHITE);
            }
            self.hi.rule(x + 24, 290, RW - 258);
            if !self.s.espers.is_empty() && !NO_STONE.contains(&c.cid) {
                let (a, b) = (self.own(207), self.own(180));
                self.hi.text(x + 24, 300, &a, CYAN);
                self.hi.text(x + 24, 364, &b, CYAN);
                if c.esper > 0 {
                    let t = self.d.plain_name(esper_content(&self.d, c.esper));
                    self.hi.text_r(RX + RW - 16, 326, &t, WHITE);
                    let t = esper_bonus(c.esper).map_or(String::new(), |b| self.bonus_words(b));
                    self.hi.text_r(RX + RW - 16, 390, &t, WHITE);
                }
            }
            self.bar(&[(Key::Menu, self.t(105)), (Key::Back, self.t(2))]);
            self.end_frame();
            if let Some(n) = self.turn_member(w) {
                w = n;
                continue;
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return;
            }
        }
    }
    /// A member's face: it goes by their look (the soldiers share one).
    pub fn six_face(&mut self, c: &Char, x: i32, y: i32) -> bool {
        let a = self.look(c);
        let Some(n) = a.strip_prefix("bc_ff6_p") else { return false };
        match self.art(&format!("face/fa_ff6_p{n}_default_00"), SIX_FACE, SIX_FACE) {
            Some(i) => {
                self.hi.blit(&i, x, y);
                true
            }
            None => false,
        }
    }
}

/// HP is low at an eighth, and red then; a fallen hero's is grey (case
/// `healing`).
const LOW: i32 = 8;
pub fn hp_colour(c: &Char) -> u32 {
    if c.hp == 0 {
        GREY
    } else if c.hp * LOW <= c.mhp {
        RED
    } else {
        WHITE
    }
}

/// `condition` 13.
const IMP: i32 = 13;

/// The next place in a list of rows of `cols`, going round at its ends.
pub fn step(sel: usize, n: usize, cols: usize, nav: u32) -> usize {
    let rows = n.div_ceil(cols);
    let (r, c) = (sel / cols, sel % cols);
    let to = if nav & pad::UP != 0 {
        (r + rows - 1) % rows * cols + c
    } else if nav & pad::DOWN != 0 {
        (r + 1) % rows * cols + c
    } else if nav & pad::LEFT != 0 {
        (sel + n - 1) % n
    } else {
        (sel + 1) % n
    };
    to.min(n - 1)
}

/// The magic evasion a weapon's powers add (functions 62, then 67).
fn weapon_ward(d: &Data, weapon: i32) -> i32 {
    let abilities = d.functions(d.i("weapon", weapon, "wear_function_group_id")).into_iter().filter(|f| f[0] == 62).map(|f| f[1]);
    abilities.flat_map(|a| d.functions(d.i("ability", a, "menu_function_group_id"))).filter(|f| f[0] == 67).map(|f| f[1]).sum()
}
