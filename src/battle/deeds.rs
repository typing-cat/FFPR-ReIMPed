//! What a fighter does when the turn comes: steps out, pays, casts, uses, flees.
use super::*;
use crate::note;

impl Battle {
    /// Carries one action out.
    pub(super) fn act(&mut self, g: &mut Game, i: usize, act: Act, no_escape: bool) -> Option<Outcome> {
        let hero = self.units[i].hero;
        self.began = self.clock;
        let act = if matches!(act, Act::Fall { .. }) {
            act
        } else if self.rules == Rules::Six && hero.is_some() {
            self.six_will(g, i).unwrap_or(act)
        } else if hero.is_some() && self.units[i].has(CONFUSE()) {
            let all: Vec<usize> = (0..self.units.len()).filter(|&k| k != i && self.units[k].up()).collect();
            Act::Attack(all[g.rng.range(0, all.len() as i32 - 1) as usize])
        } else {
            act
        };
        if hero.is_some() && g.d.ways.gauges && !matches!(act, Act::Nothing | Act::Flee | Act::Fall { .. }) {
            self.last_hero = Some(act);
        }
        let act = self.desperation(g, i, act);
        if self.rules == Rules::Six {
            self.six_turn_to(i, act);
        }
        if self.rules == Rules::Six && self.dance_step(g, i, act) {
            return None;
        }
        if self.rules == Rules::Six && self.order_barred(g, i, act) {
            return None;
        }
        match act {
            Act::Nothing | Act::Defend => {}
            Act::Tool { content, target } => self.use_thing(g, i, content, target, false),
            Act::Throw { content, target } => return self.throw(g, i, content, target),
            Act::Jump(target) => return self.jump(g, i, target),
            Act::Fall { ab, target } => self.six_fall(g, i, ab, target),
            Act::Catch(target) => return self.catch(g, target),
            Act::Release(target) => return self.release(g, i, target),
            Act::Sketch(target) => self.six_draw(g, i, target),
            Act::Flee => return self.flee(g, i, no_escape),
            Act::Attack(t) if g.d.ways.battle == Rules::Six && hero.is_some() => self.six_attack(g, i, t),
            Act::Attack(t) => self.attack(g, i, t),
            Act::Steal { target, mug } => self.steal(g, i, target, mug),
            Act::Cast { ab, target, .. } if self.rules == Rules::Six && hero.is_none() && g.d.i("ability", ab, "type_id") == six_jump::UP => {
                self.six_foe_rise(g, i, ab, target & !ALL)
            }
            Act::Cast { ab, target, level } => return self.pay_and_cast(g, i, ab, target, level),
            Act::Item { content, target } => return self.use_item(g, i, content, target),
        }
        None
    }
    /// Up out of sight, then down on the foe (FFVI: `six_jump`).
    pub(super) fn jump(&mut self, g: &mut Game, i: usize, target: usize) -> Option<Outcome> {
        if self.rules == Rules::Six {
            self.six_rise(g, i, target);
            return None;
        }
        let t = if self.units[target].up() { target } else { self.foes_open().first().copied()? };
        let mut a = self.units[i].clone();
        a.six.bp = a.six.bp * 3 / 2;
        self.step_out(g, i, true);
        self.units[i].fade = 0.0;
        self.pause(g, 0.5);
        let h = physical(&g.d, &mut g.rng, &a, &self.units[t]);
        self.land(g, t, h.hits.max(1), h.dmg);
        self.units[i].fade = 1.0;
        self.step_out(g, i, false);
        None
    }
    /// Runs away: a foe by itself, a hero with everyone.
    pub(super) fn flee(&mut self, g: &mut Game, i: usize, no_escape: bool) -> Option<Outcome> {
        if self.units[i].hero.is_none() {
            self.units[i].gone = true;
            self.banner = format!("{}: {}", self.units[i].name, g.d.sys(32));
            g.se(17);
            self.pause(g, 0.8);
            self.banner.clear();
            return None;
        }
        let foes = self.foes_up();
        let their = foes.iter().map(|&k| self.units[k].lv).sum::<i32>() / foes.len().max(1) as i32;
        let base = if g.s.average_level() > their { 50 } else { 30 };
        let ok = !no_escape && g.rng.range(0, 100) <= (self.units[i].luck + base).min(100);
        self.banner = g.d.sys(if ok { 18 } else { 19 }).to_string();
        if ok {
            self.fled = true;
            g.se(17);
            for k in 0..30 {
                for h in self.heroes_up() {
                    self.units[h].shift = k as f32 * 3.0 * self.units[h].way();
                }
                self.pause(g, 0.016);
            }
            return Some(Outcome::Fled);
        }
        self.pause(g, 0.8);
        self.banner.clear();
        None
    }
    /// Pays for a spell (MP, or a charge) and casts it.
    pub(super) fn pay_and_cast(&mut self, g: &mut Game, i: usize, ab: i32, target: usize, level: i32) -> Option<Outcome> {
        if self.six_barred(g, i, ab, target) {
            return None;
        }
        let ab = self.foe_pays(g, i, ab)?;
        // The later games pay with MP (`ability.use_value`).
        if let (Some(h), true) = (self.units[i].hero, level == MP_CAST) {
            if self.units[i].has(SILENCE()) {
                self.banner = g.d.sys(65).to_string();
                self.pause(g, 0.8);
                self.banner.clear();
                return None;
            }
            let cost = g.s.party[h].mp_cost(&g.d, g.d.i("ability", ab, "use_value"));
            let c = &mut g.s.party[h];
            if c.mp < cost {
                return None;
            }
            c.mp -= cost;
            if g.d.ways.battle == Rules::Six && g.d.i("ability", ab, "ability_group_id") == 2 {
                self.summoned.push(h);
            }
        }
        if let (Some(h), true) = (self.units[i].hero, level >= 0) {
            if self.units[i].has(SILENCE()) {
                self.banner = g.d.sys(65).to_string();
                self.pause(g, 0.8);
                self.banner.clear();
                return None;
            }
            let c = &mut g.s.party[h].charges[level as usize];
            if *c == 0 {
                return None;
            }
            *c -= 1;
        }
        self.cast(g, i, ab, target, None);
        if self.units[i].hero.is_none() && g.d.ways.battle == Rules::Five {
            self.blue_learn(g, ab, target);
        }
        None
    }
    /// Gear whose spell was used may break (`destroy_rate`, by
    /// `BattleActExection.FixedItemUse`: FFVI's rods and three shields always
    /// do): one from the bag, else the one in hand.
    pub(super) fn wear_out(&mut self, g: &mut Game, i: usize, content: i32) {
        let rate = match g.d.kind(content) {
            Kind::Weapon(w) => g.d.i("weapon", w, "destroy_rate"),
            Kind::Armor(a) => g.d.i("armor", a, "destroy_rate"),
            _ => 0,
        };
        if rate <= 0 || g.rng.range(0, 99) >= rate || g.s.take(content, 1) {
            return;
        }
        let Some(h) = self.units[i].hero else { return };
        if let Some(p) = g.s.party[h].gear.iter().position(|&c| c == content) {
            g.s.party[h].gear[p] = 0;
            if g.d.ways.battle == Rules::Six {
                six_sums::gear(&g.d, &g.s.party[h], &mut self.units[i]);
                self.six_refresh(&g.d, i);
            }
            note!(trace: "  {content} breaks in hand");
        }
    }
    /// Uses a thing from the bag, or the spell some gear holds.
    pub(super) fn use_item(&mut self, g: &mut Game, i: usize, content: i32, target: usize) -> Option<Outcome> {
        let Kind::Item(it) = g.d.kind(content) else {
            // Gear that holds a spell, unless a comrade has just broken it.
            let worn = self.units[i].hero.is_some_and(|h| g.s.party[h].gear.contains(&content));
            if !worn && g.s.count(content) == 0 {
                return None;
            }
            let ab = match g.d.kind(content) {
                Kind::Weapon(w) => g.d.i("weapon", w, "trigger_ability_id"),
                Kind::Armor(a) => g.d.i("armor", a, "trigger_ability_id"),
                _ => 0,
            };
            if ab > 0 {
                self.cast(g, i, ab, target, Some(g.d.plain_name(content)));
                self.wear_out(g, i, content);
            }
            return None;
        };
        if !g.s.take(content, 1) {
            return None;
        }
        let targets = self.reach(&mut g.rng, i, g.d.i("item", it, "battle_renge_id"), target);
        self.step_out(g, i, true);
        self.banner = g.d.plain_name(content);
        self.units[i].pose = "Win_00";
        let (fg, v) = (g.d.i("item", it, "battle_function_group_id"), g.d.i("item", it, "standard_value"));
        let own = if g.d.ways.battle == Rules::Six { -it } else { 0 };
        let (seen, seed) = (self.six_shown(g, i, &targets, own, fg, v), g.rng.0);
        if !seen.is_empty() {
            self.effect(g, g.d.i("item", it, "battle_effect_asset_id"), i, &seen);
        }
        if self.rules == Rules::Six {
            g.rng.0 = seed;
        }
        self.six_unshow();
        for &t in &targets {
            self.apply(g, i, t, own, fg, v);
        }
        self.units[i].pose = "Default_00";
        self.pause(g, 0.6);
        self.banner.clear();
        self.step_out(g, i, false);
        None
    }
    /// Moves a figure sideways to `to` over six frames.
    pub(super) fn slide_to(&mut self, g: &mut Game, i: usize, to: f32) {
        let from = self.units[i].shift;
        if from == to {
            return;
        }
        for k in 1..=6 {
            self.units[i].shift = from + (to - from) * k as f32 / 6.0;
            self.pause(g, 0.016);
        }
    }
    pub(super) fn step_out(&mut self, g: &mut Game, i: usize, out: bool) {
        let aim = self.aim.take();
        // In Magitek armor the machine walks up to the foe it fires at and
        // back (anim logs of the original at Narshe: it stops where its foot
        // is the foe's width and 48 dots right of the foe's, on the foe's
        // row, about 0.37 s each way, stepping WalkL_00, 01, 02, 01).
        if self.clad(i) {
            // Facing right (a back attack, or a foe to the right in a pincer)
            // it stops as far left of the foe; with a foe so near it still goes
            // a step of 16 its way (`FF6BattlePlayerAnimatorBase.MoveMagicArmorBeamSetting`,
            // measured in tests/cases/ff6/armor-pincer).
            let (own, right) = (self.units[i].x, self.units[i].turn);
            let dest = if out {
                aim.map(|t| {
                    let (u, far) = (&self.units[t], self.units[t].w + 48);
                    (if right { (u.x - far).max(own + 16) } else { (u.x + far).min(own - 16) }, u.y)
                })
            } else {
                None
            };
            let home = self.walked.iter().position(|w| w.0 == i);
            let walk = match (dest, home) {
                (Some((x, y)), _) => Some((x as f32 - self.units[i].x as f32, y)),
                (None, Some(k)) if !out => Some((0.0, self.walked.remove(k).1)),
                _ => None,
            };
            if let Some((to_x, to_y)) = walk {
                if out {
                    self.walked.push((i, self.units[i].y));
                }
                let (fx, fy) = (self.units[i].shift, self.units[i].y as f32);
                if !out {
                    // Home it goes facing the way it walks.
                    self.units[i].turn = to_x > fx;
                }
                let n = 22;
                for k in 1..=n {
                    let f = k as f32 / n as f32;
                    self.units[i].shift = fx + (to_x - fx) * f;
                    self.units[i].y = (fy + (to_y as f32 - fy) * f).round() as i32;
                    self.units[i].pose = ["WalkL_00", "WalkL_01", "WalkL_02", "WalkL_01"][(k / 5) % 4];
                    self.pause(g, 0.016);
                }
                self.units[i].pose = "Default_00";
                self.units[i].turn = right;
                return;
            }
        }
        let to = if !out {
            0.0
        } else if self.units[i].hero.is_some() {
            if self.rules == Rules::Six {
                self.six_step(i)
            } else {
                -18.0
            }
        } else {
            // Foes never leave their places.
            0.0
        };
        let from = self.units[i].shift;
        let walks = self.rules == Rules::Six && self.units[i].hero.is_some() && from != to;
        for k in 1..=6 {
            if walks {
                self.units[i].pose = "WalkL_00";
            }
            self.units[i].shift = from + (to - from) * k as f32 / 6.0;
            if walks {
                self.wait(g, 0.0157)
            } else {
                self.pause(g, 0.016)
            }
        }
        if walks {
            self.units[i].pose = "Default_00";
        }
    }
    /// A fallen target hands over to another on its side: the first foe, any
    /// hero (`TargetFunction.TargetAttackChangeByUnableFight`).
    pub(super) fn stands_in(&self, g: &mut Game, t: usize) -> Option<usize> {
        if self.units[t].up() && !self.units[t].hidden && !self.aloft(t) {
            return Some(t);
        }
        if self.units[t].hero.is_none() {
            return self.foes_open().first().copied();
        }
        let heroes = self.heroes_open();
        (!heroes.is_empty()).then(|| self.whom(g, &heroes))
    }
    /// Waits `secs` seconds as the original takes them at the usual battle
    /// speed (shorter or longer with the "Battle Speed" setting).
    pub(super) fn wait(&mut self, g: &mut Game, secs: f32) {
        self.pause(g, secs * 1.5);
    }
}
