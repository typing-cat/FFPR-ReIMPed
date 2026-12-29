//! FFVI's leaps: Jump, and Sonic Dive, which takes the whole party up. Each is
//! two moves: up, out of anyone's reach (condition 28), and after a wait down
//! on a foe (function 41 names the second move).
use super::*;

/// In the air.
pub(super) const ALOFT: i32 = 28;
/// What kind of move goes up (`ability.type_id`).
pub(super) const UP: i32 = 15;
/// How high, in dots, and how long it takes.
const HIGH: f32 = 256.0;
const RISE: f32 = 0.3;
/// How far ahead it carries (case `fx-6`).
const AHEAD: f32 = 20.0;
/// The effects of a fall with a blade below, of the way back and of the next leap.
const ARMED: i32 = 1045;
const BACK: i32 = 1046;
const AGAIN: i32 = 1047;
/// Sonic Dive's second move.
const ALL_FALL: i32 = 104;

/// Which picture falls ahead with a weapon of this kind
/// (`JumpEffectActFunction.StartPlayEffect`), if any does.
fn blade(kind: i32) -> Option<usize> {
    Some(match kind {
        1 | 3 => 4,
        4 => 0,
        5 => 1,
        6 => 3,
        11 => 2,
        50 => 5,
        14 => usize::MAX,
        _ => return None,
    })
}

impl Battle {
    /// A hero in Magitek armor.
    pub(super) fn clad(&self, i: usize) -> bool {
        self.mech.is_some() && self.units[i].hero.is_some()
    }
    pub(super) fn aloft(&self, i: usize) -> bool {
        self.rules == Rules::Six && self.units[i].has(ALOFT)
    }
    /// Those of the party a foe can reach.
    pub(super) fn heroes_open(&self) -> Vec<usize> {
        self.heroes_up().into_iter().filter(|&i| !self.aloft(i)).collect()
    }
    /// Whoever can't come down by themselves falls back to their place
    /// (`BattleConditionFunction.CheckJumpFaild`).
    pub(super) fn six_drops(&mut self, g: &mut Game, i: usize) {
        const DROPPED: i32 = 348;
        self.units[i].cond.retain(|c| c.0 != ALOFT);
        self.leaps = Some((self.units[i].x, self.units[i].y));
        self.effect(g, DROPPED, i, &[i]);
        self.leaps = None;
    }
    /// Everyone is on the ground again.
    pub(super) fn all_down(&mut self) {
        if self.rules == Rules::Six {
            for u in &mut self.units {
                u.cond.retain(|c| c.0 != ALOFT);
            }
        }
        self.later.clear();
    }
    /// Function 41: once up, the move that ends it comes by itself.
    pub(super) fn six_goes_on(&mut self, g: &Game, i: usize, t: usize, ab: i32) {
        if g.hush {
            return;
        }
        let who = if self.units[t].hero.is_some() == self.units[i].hero.is_some() { t } else { i };
        if !self.units[who].up() {
            return;
        }
        self.units[who].cond.retain(|c| c.0 != ALOFT);
        self.units[who].cond.push((ALOFT, 0));
        // (the wait counts from the leap's beginning: case `fx-7`)
        let fall = Act::Fall { ab, target: if who == t { usize::MAX } else { t } };
        self.later.push((who, fall, self.began + self.six_wait(&g.d, who, fall)));
    }
    /// Up out of sight.
    pub(super) fn six_rise(&mut self, g: &mut Game, i: usize, target: usize) {
        const JUMP: i32 = 21;
        self.step_out(g, i, true);
        self.se_at(g, g.d.i("battle_effect_asset", g.d.i("ability", JUMP, "battle_effect_asset_id"), "se_asset_id"), i);
        self.pause(g, 0.15);
        self.units[i].pose = "Win_00";
        let (x, y) = (self.units[i].x, self.units[i].y);
        let way = self.units[i].way();
        let mut t = 0.0;
        while t < RISE {
            let k = t / RISE;
            (self.units[i].x, self.units[i].y) = (x - (AHEAD * k * way) as i32, y - (HIGH * k) as i32);
            self.pause(g, 0.001);
            t += g.dt * self.speed / 1.5;
        }
        (self.units[i].x, self.units[i].y) = (x, y);
        self.units[i].pose = "Default_00";
        for f in g.d.functions(g.d.i("ability", JUMP, "battle_function_group_id")) {
            if f[0] == 41 {
                self.six_goes_on(g, i, target, f[1]);
            }
        }
        self.step_out(g, i, false);
    }
    /// Down on a foe, and back into line; with the Dragon Horn up and down
    /// again, up to four times.
    pub(super) fn six_fall(&mut self, g: &mut Game, i: usize, ab: i32, target: usize) {
        self.units[i].cond.retain(|c| c.0 != ALOFT);
        if self.units[i].hero.is_none() {
            return self.six_foe_fall(g, i, ab, target);
        }
        let mut a = self.units[i].clone();
        let kind = g.d.i("weapon", a.six.arm.max(1), "category_type");
        let armed = blade(if a.six.arm > 0 { kind } else { 0 });
        (a.six.jump, a.six.four, a.six.sure, a.six.bp2) = (if kind == 6 { 4 } else { 3 }, false, true, 0);
        let horn = ab != ALL_FALL && a.hero.is_some_and(|h| g.s.party[h].wears(&g.d, crate::rules::relic::DRAGON_HORN) > 0);
        // (one to three more: `JumpEffectActFunction.InitPrepareState`)
        let falls = if horn { g.rng.range(2, 4) } else { 1 };
        let home = (a.x, a.y);
        self.leaps = Some(home);
        for n in 1..=falls {
            // Whoever is gone by now: any other.
            let open = self.foes_open();
            let t = match open.get(g.rng.range(0, open.len() as i32 - 1).max(0) as usize) {
                _ if target < self.units.len() && n == 1 && open.contains(&target) => target,
                Some(&k) => k,
                None => break,
            };
            let on = (self.units[t].x, self.units[t].y);
            (self.units[i].x, self.units[i].y) = on;
            self.six_down(g, i, t, armed);
            (self.units[i].x, self.units[i].y) = (on.0, on.1 - 8);
            let rest = self.effect_part(g, if n < falls { AGAIN } else { BACK }, i, &[t]);
            if ab == ALL_FALL {
                let (fg, power) = (g.d.i("ability", ab, "battle_function_group_id"), g.d.i("ability", ab, "standard_value"));
                self.apply(g, i, t, ab, fg, power);
            } else {
                let h = physical(&g.d, &mut g.rng, &a, &self.units[t]);
                self.six_struck(g, t, &h);
                self.strike_shows(g, t, h.hits.max(1), h.dmg);
            }
            if let Some(rest) = rest {
                self.effect_rest(g, rest);
            }
        }
        self.leaps = None;
        let u = &mut self.units[i];
        (u.x, u.y, u.pose) = (home.0, home.1, "Default_00");
        self.wait(g, BETWEEN_SECS);
    }
    /// A foe leaps by the effect of its own move (`EnemyJumpEffectActFunction`).
    pub(super) fn six_foe_rise(&mut self, g: &mut Game, i: usize, ab: i32, target: usize) {
        self.leaps = Some((self.units[i].x, self.units[i].y));
        self.effect(g, g.d.i("ability", ab, "battle_effect_asset_id"), i, &[target]);
        self.leaps = None;
        for f in g.d.functions(g.d.i("ability", ab, "battle_function_group_id")) {
            if f[0] == 41 {
                self.six_goes_on(g, i, target, f[1]);
            }
        }
    }
    fn six_foe_fall(&mut self, g: &mut Game, i: usize, ab: i32, target: usize) {
        let open = self.heroes_open();
        let t = if open.contains(&target) {
            target
        } else if open.is_empty() {
            return;
        } else {
            open[g.rng.range(0, open.len() as i32 - 1) as usize]
        };
        let home = (self.units[i].x, self.units[i].y);
        self.leaps = Some(home);
        self.cast(g, i, ab, t, None);
        self.leaps = None;
        (self.units[i].x, self.units[i].y) = home;
    }
    /// The fall itself, up to where it strikes.
    fn six_down(&mut self, g: &mut Game, i: usize, t: usize, armed: Option<usize>) {
        let bare = g.d.i("ability", ALL_FALL, "battle_effect_asset_id");
        // (the wave of Sonic Dive in there stays off in the original too)
        self.falls_with = armed.filter(|&k| k != usize::MAX);
        self.effect(g, if armed.is_some() { ARMED } else { bare }, i, &[t]);
        self.falls_with = None;
    }
}
