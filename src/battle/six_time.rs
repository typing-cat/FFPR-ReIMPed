//! Time in FFVI's fights: how fast the gauges fill, how long conditions
//! last and what they do as time goes by. Read from the original's code
//! (`BattleProgressATBFF6`, 2026-12-25); MECHANICS.md, "Time in FFVI's fights".
//! Conditions are told by their type (`condition.condition_type`).
use super::*;

pub(super) const SLEEP_T: i32 = 7;
const POISON_T: i32 = 10;
pub(super) const HASTE_T: i32 = 15;
const SLOW_T: i32 = 16;
pub(super) const STOP_T: i32 = 17;
const REGEN_T: i32 = 25;
/// The element poison harms with.
const POISON_ELEMENT: i32 = 6;
const DOOM_T: i32 = 404;
const SAP_T: i32 = 407;
pub(super) const FREEZE_T: i32 = 603;

/// What time has done to someone so far.
#[derive(Clone, Default)]
pub(super) struct Clock {
    /// How long each condition has been on (its row, seconds).
    held: Vec<(i32, f32)>,
    /// Seconds towards the next harm by poison, and by Sap or Regen.
    poison: f32,
    vital: f32,
    /// Doom: seconds towards the next count, and the counts left.
    count: f32,
    pub(super) doom: Option<i32>,
}
impl Battle {
    /// From an order to the deed (`BattleProgressATBFF6.GetChantingTime`):
    /// `ability_wait` × 20 / ((agility / 2 + 20) × 2 with Haste, half with
    /// Slow), in the clock's seconds. Bushido takes its number as it is.
    pub(super) fn six_wait(&self, d: &Data, i: usize, a: Act) -> f32 {
        let of = |ab: i32| d.i("ability", ab, "ability_wait") as f32;
        let begins = matches!(a, Act::Cast { .. }) && self.begins.contains(&i);
        let wait = match a {
            _ if begins => of(six_orders::FIRST_DANCE),
            Act::Attack(_) => of(1),
            Act::Cast { ab, .. } if d.i("ability", ab, "type_id") == 601 => return of(ab),
            Act::Cast { ab, .. } => of(ab),
            Act::Steal { mug, .. } => of(if mug { 9 } else { 8 }),
            Act::Tool { .. } => of(24),
            Act::Sketch(_) => of(12),
            Act::Jump(_) => of(21),
            Act::Fall { ab, .. } => of(ab),
            Act::Throw { content, .. } if matches!(d.kind(content), Kind::Weapon(_)) => of(10),
            _ => return 0.0,
        };
        let u = &self.units[i];
        let has = |k: i32| u.cond.iter().any(|c| d.i("condition", c.0, "condition_type") == k);
        let pace = if has(HASTE_T) { 2.0 } else { 1.0 } * if has(SLOW_T) { 0.5 } else { 1.0 };
        wait * 20.0 / ((u.agi as f32 / 2.0 + 20.0) * pace) + if begins { six_orders::DANCE_BEGINS } else { 0.0 }
    }
    /// The condition of a type that someone has.
    pub(super) fn cond_like(&self, d: &Data, i: usize, ty: i32) -> Option<i32> {
        self.units[i].cond.iter().map(|c| c.0).find(|&c| d.i("condition", c, "condition_type") == ty)
    }
    /// Nothing goes on in someone stopped, asleep or frozen.
    pub(super) fn stands_still(&self, d: &Data, i: usize) -> bool {
        [SLEEP_T, STOP_T, FREEZE_T].iter().any(|&t| self.has_type(d, i, t))
    }
    /// 100, and half more or less with Haste or Slow.
    fn haste(&self, d: &Data, i: usize) -> f32 {
        let by = |t| self.cond_like(d, i, t).map_or(0, |c| d.i("condition", c, "rate_value1"));
        (100 + by(HASTE_T) - by(SLOW_T)).clamp(50, 150) as f32
    }
    /// How much of a gauge fills in a second (`ATBCalc`).
    pub(super) fn six_rate(&self, g: &Game, i: usize) -> f32 {
        if self.stands_still(&g.d, i) {
            return 0.0;
        }
        let u = &self.units[i];
        let load: i32 = u.hero.and_then(|h| g.s.party.get(h)).map_or(0, |c| {
            c.gear
                .iter()
                .map(|&k| match g.d.kind(k) {
                    Kind::Weapon(w) => g.d.i("weapon", w, "weight"),
                    Kind::Armor(a) => g.d.i("armor", a, "weight"),
                    _ => 0,
                })
                .sum()
        });
        let foe = if u.hero.is_none() { 1.2 } else { 1.0 };
        0.054545 * ((u.agi - load).max(0) as f32 / 21.0 + 1.0) * self.haste(&g.d, i) / 100.0 / foe
    }
    /// How full the gauges are at the start (`SetPreeMptive`), by the opening
    /// (`battle_pattern`: 2 back attack, 3 pincer, 4 side attack, 5 first strike).
    pub(super) fn six_start(&self, g: &mut Game, hero: bool, first: bool, ambushed: bool) -> f32 {
        match (first, ambushed) {
            _ if self.opening == 3 => g.rng.range(if hero { 20 } else { 50 }, if hero { 50 } else { 80 }) as f32 / 100.0,
            (true, _) => {
                if hero {
                    1.0
                } else {
                    0.0
                }
            }
            (_, true) => {
                if hero {
                    0.0
                } else {
                    1.0
                }
            }
            _ => g.rng.range(50, 80) as f32 / 100.0,
        }
    }
    /// How the fight opens (`BattlePopPlug.GetWeight`): 1 as usual to 5.
    pub(super) fn six_opening(&self, g: &mut Game, allowed: &[bool]) -> usize {
        // Fights that surround or surprise whatever is worn; and one that
        // comes from the side at a single hero.
        const SURE: [i32; 6] = [176, 177, 438, 441, 3129, 3130];
        const ALONE: i32 = 470;
        use crate::rules::relic;
        let wears = |r: i32| g.s.party.iter().any(|c| c.wears(&g.d, r) > 0);
        let open = |k: usize| allowed.get(k - 1).copied().unwrap_or(false);
        let alert = wears(relic::ALARM_EARRING) && !SURE.contains(&self.formation);
        let hairpin = if open(5) && wears(relic::GALE_HAIRPIN) { 13 } else { 0 };
        let w = [
            if open(1) { 68 - hairpin } else { 0 },
            if open(2) && !alert { 13 } else { 0 },
            if open(3) && !alert && self.foes().count() > 1 { 3 } else { 0 },
            if open(4) && (self.heroes().count() > 1 || self.formation == ALONE) { 3 } else { 0 },
            if open(5) { 13 + hairpin } else { 0 },
        ];
        if w.iter().sum::<i32>() == 0 {
            1
        } else {
            g.rng.weighted(&w) + 1
        }
    }
    /// Whether someone's gauge is full who may act.
    pub(super) fn six_full(&self, i: usize) -> bool {
        let u = &self.units[i];
        self.atb.get(i).is_some_and(|&a| a >= 1.0) && u.can_act() && !u.away
    }
    /// The order list is left for a moment: a foe acts, an order given
    /// earlier is due, or time does its work.
    pub(super) fn six_breaks_in(&self, d: &Data) -> bool {
        self.six_game
            && (self.clock >= self.due_at
                || self.passed > 0.5
                || self.foes_up().iter().any(|&k| self.six_full(k) && !self.busy.contains(&k))
                || self.heroes_up().iter().any(|&k| self.six_full(k) && !self.busy.contains(&k) && self.own_will(d, k)))
    }
    /// Whether a hero acts without being asked.
    pub(super) fn own_will(&self, d: &Data, i: usize) -> bool {
        self.auto.iter().any(|a| a.0 == i) || self.units[i].has(OWN_WAY) || self.willful(d, i)
    }
    /// Asked once a picture by every list and the pointer: whether it steps
    /// aside, for the move being shown under it to go on or for someone's
    /// turn. It leaves its place in `trail`, as does each list below it, and
    /// is opened again there, so nobody sees it go.
    pub(super) fn steps_aside(&mut self, g: &Game) -> bool {
        if !self.six_game {
            return false;
        }
        if self.flowing {
            self.listed += g.dt * gauge_pace(g);
        }
        self.paused = match self.until {
            Some(t) => self.lived >= t,
            None => self.six_breaks_in(&g.d),
        } || ["end_fight", "do_act"].iter().any(|k| g.probe.contains_key(k));
        self.paused
    }
    /// The gauges fill while a move is shown and while the list of orders is
    /// open; not while a target, a spell or an item is chosen, unless the
    /// setting says so (`BattleProgressATBFF6.Update`), nor in a script's
    /// `BattlePause` (the talk before Ymir: tests/cases/ff6/ymir-talk).
    pub(super) fn six_fill(&mut self, g: &Game) {
        if !self.six_game || self.active.is_some() && !self.flowing || self.atb.len() < self.units.len() || self.story.forced > 0 || self.story.held {
            return;
        }
        let dt = g.dt * gauge_pace(g);
        self.passed += dt;
        for u in self.units.iter_mut().filter(|u| u.hero.is_some()) {
            u.rested += g.dt * self.speed;
        }
        self.clock += dt;
        if !self.script_clock_held {
            // Its seconds are longer than ours: ten of them last 13.3
            // (`BattleProgressATBFF6.TimeSpeedCorrectionValue`, 0.75).
            self.script_clock += dt * 0.75;
        }
        if self.active.is_none() && !g.auto_battle {
            self.owed = if self.heroes_up().iter().any(|&k| self.six_full(k) && !self.busy.contains(&k)) { self.owed + g.dt } else { 0.0 };
        }
        for i in 0..self.units.len() {
            if self.units[i].hero.is_none() && g.probe.get("still") == Some(&1) {
                self.atb[i] = 0.0;
            } else if self.units[i].up() && !self.units[i].hidden && !self.units[i].away && (self.units[i].hero.is_some() || !self.aloft(i)) {
                self.atb[i] = (self.atb[i] + dt * self.six_rate(g, i)).min(1.0);
            }
        }
    }
    /// What the time gone by does: conditions end, poison and Sap harm,
    /// Regen heals, Doom counts down. True if anyone was harmed or healed.
    pub(super) fn six_pass(&mut self, g: &mut Game) -> bool {
        if !self.six_game {
            return false;
        }
        let dt = std::mem::take(&mut self.passed);
        let mut told = false;
        for i in 0..self.units.len() {
            // (nothing reaches one in the air: `JumpConditionFunction`)
            if self.aloft(i) {
                continue;
            }
            let mut k = std::mem::take(&mut self.units[i].clock);
            self.six_refresh(&g.d, i);
            if !self.units[i].up() || self.units[i].hidden {
                self.units[i].clock = Clock::default();
                continue;
            }
            // How long each has been on; 7, 9 and 15 (frozen)
            // end after so many seconds.
            let have: Vec<i32> = self.units[i].cond.iter().map(|c| c.0).collect();
            k.held.retain(|h| have.contains(&h.0));
            for c in have {
                match k.held.iter_mut().find(|h| h.0 == c) {
                    Some(h) => h.1 += dt,
                    None => k.held.push((c, 0.0)),
                }
            }
            let over: Vec<i32> = k
                .held
                .iter()
                .filter(|h| matches!(g.d.i("condition", h.0, "until_type"), 7 | 9 | 15) && h.1 >= g.d.i("condition", h.0, "until_value") as f32)
                .map(|h| h.0)
                .collect();
            for c in over {
                self.six_lift(&g.d, i, c);
            }
            // Haste and Slow hurry and slow poison and Doom too.
            let quick = match self.haste(&g.d, i) as i32 {
                101.. => 2.0,
                ..=99 => 0.5,
                _ => 1.0,
            };
            if self.has_type(&g.d, i, STOP_T) {
                self.units[i].clock = k;
                continue;
            }
            let mhp = self.units[i].mhp;
            let mut harm = 0;
            if self.has_type(&g.d, i, POISON_T) {
                k.poison += dt * quick;
                // (the first after half the time)
                if k.poison >= 8.0 {
                    k.poison -= 16.0;
                    let el = |l: &[i32]| l.contains(&POISON_ELEMENT);
                    let u = &self.units[i];
                    let n = (mhp / 16).max(1);
                    harm += if el(&u.absorb) {
                        -n
                    } else if el(&u.null) {
                        0
                    } else if el(&u.weak) {
                        n * 2
                    } else if el(&u.resist) {
                        n / 2
                    } else {
                        n
                    };
                }
            } else {
                k.poison = 0.0;
            }
            let (regen, sap) = (self.has_type(&g.d, i, REGEN_T), self.has_type(&g.d, i, SAP_T));
            if regen || sap {
                k.vital += dt;
                if k.vital >= 3.0 {
                    k.vital -= 6.0;
                    let u = &self.units[i];
                    // Vitality, a monster's level (`RegenerationConditionFunction.Update`).
                    let base = u.hero.and_then(|h| g.s.party.get(h)).map_or(u.lv, |c| if g.d.ways.battle == Rules::Six { c.six_worn(&g.d)[2] } else { c.vit });
                    let (undead, tranced) = (u.undead(), u.has(TRANCE));
                    let mut roll = || (mhp as f32 / 1000.0 * base as f32 * g.rng.range(90, 110) as f32 / 100.0) as i32;
                    if regen {
                        let n = roll().clamp(1, 255) * if tranced { 2 } else { 1 };
                        harm += if undead { n } else { -n };
                    }
                    if sap {
                        harm += (roll() / 2).clamp(1, 127);
                    }
                }
            } else {
                k.vital = 0.0;
            }
            if harm != 0 {
                if std::env::var_os("FFPR_TRACE").is_some() {
                    eprintln!("  time {:.1} {} {harm}", self.clock, self.units[i].name);
                }
                self.hurt(i, harm);
                self.pop(i, harm.abs().to_string(), if harm < 0 { GREEN } else { WHITE });
                told = true;
            }
            // Doom counts down from its number, one every two seconds.
            if let Some(c) = self.cond_like(&g.d, i, DOOM_T).filter(|_| self.units[i].up()) {
                let left = k.doom.get_or_insert(g.d.i("condition", c, "until_value"));
                k.count += dt
                    * match quick {
                        q if q > 1.0 => 1.5,
                        q => q,
                    };
                while k.count >= 2.0 && *left > 0 {
                    k.count -= 2.0;
                    *left -= 1;
                }
                if *left <= 0 {
                    self.six_lift(&g.d, i, c);
                    k = Clock::default();
                    self.inflict(&g.d, i, KO());
                    told = true;
                }
            } else {
                (k.doom, k.count) = (None, 0.0);
            }
            self.units[i].clock = k;
        }
        told
    }
    /// A condition ends; whoever wakes starts with an empty gauge.
    pub(super) fn six_lift(&mut self, d: &Data, i: usize, c: i32) {
        self.units[i].cond.retain(|k| k.0 != c);
        self.six_refresh(d, i);
        if d.i("condition", c, "condition_type") == SLEEP_T && i < self.atb.len() {
            self.atb[i] = 0.0;
        }
    }
}
/// How fast moves are shown: the setting, or twice by itself. FFV and FFVI
/// show them at one pace; their setting is for the gauges.
pub(super) fn pace(g: &Game) -> f32 {
    if g.auto_battle {
        2.0
    } else if g.d.ways.gauges {
        1.5
    } else {
        [1.0, 1.5, 2.0][g.settings.battle_speed.clamp(0, 2) as usize]
    }
}
/// How fast the gauges fill (`GetBattleSpeedByConfigValue`), twice by itself.
/// FFV's own rates are measured for half more (estimated).
pub(super) fn gauge_pace(g: &Game) -> f32 {
    let own = if g.d.ways.battle == Rules::Six { 1.0 } else { 1.5 };
    own * [0.5, 0.75, 1.0, 1.5, 2.0][g.settings.atb_speed.clamp(0, 4) as usize] * if g.auto_battle { 2.0 } else { 1.0 }
}
