//! FFVI's Control: a foe won over stands still, its back to its own side, and
//! the hero's menu holds its commands instead of their own, turn after turn
//! (`ManipulateConditionFunction`, `EnemyManipulateConditionFunction`; case
//! `control`).
use super::six_states::has_any;
use super::*;

/// The move that wins a foe over.
pub(super) const CONTROL: i32 = 13;
/// The states that lie on the hero and on the foe meanwhile.
const HOLDS: i32 = 66;
const HELD: i32 = 85;
/// Types of states that keep a foe from being won over, and that end it on
/// either side (`CancelConditions`).
const ENDS: [i32; 18] = [3, 5, 7, 8, 10, 11, 12, 17, 34, 410, 511, 603, 604, 625, 628, 630, 659, 660];

impl Battle {
    /// Whether a foe is won over by Control
    /// (`UserAddConditionFunctionSerial.CheckHittable`).
    pub(super) fn six_control(&self, g: &mut Game, i: usize, t: usize) -> bool {
        let u = &self.units[t];
        if u.boss
            || self.is_held(t)
            || g.d.extra_rows("not_manipulate_monster_list").any(|r| r["monster_id"].as_i64() == Some(u.monster as i64))
            || u.cond.iter().any(|c| ENDS.contains(&g.d.i("condition", c.0, "condition_type")))
        {
            return false;
        }
        let crown = self.units[i].hero.is_some_and(|h| g.s.party[h].has_on(&g.d, crate::rules::relic::HYPNO_CROWN));
        let chance = (100 - (u.lv - self.units[i].lv) * 5) * if crown { 2 } else { 1 };
        chance >= 100 || g.rng.range(0, 100) < chance
    }
    /// The foe this hero holds.
    pub(super) fn held_by(&self, i: usize) -> Option<usize> {
        self.units[i].holds.filter(|&m| self.units[i].has(HOLDS) && self.units[m].has(HELD))
    }
    /// Whether some hero holds this foe.
    pub(super) fn is_held(&self, m: usize) -> bool {
        self.units.iter().any(|u| u.holds == Some(m))
    }
    /// Other foes come: nobody is held any more.
    pub(super) fn let_go(&mut self) {
        for u in self.units.iter_mut().filter(|u| u.holds.is_some()) {
            u.holds = None;
            u.cond.retain(|c| c.0 != HOLDS);
        }
    }
    /// The foe is the hero's from now on, or the try fails.
    pub(super) fn win_over(&mut self, g: &mut Game, i: usize, t: usize) {
        if !self.units[t].up() || !self.six_control(g, i, t) {
            return self.six_miss(g, t);
        }
        self.inflict(&g.d, i, HOLDS);
        self.inflict(&g.d, t, HELD);
        self.units[i].holds = Some(t);
    }
    /// A held foe's commands (`command_group`), by their own names.
    pub(super) fn foes_commands(&self, g: &Game, m: usize) -> Vec<(i32, String, bool)> {
        let kind = g.d.i("monster", self.units[m].monster, "command_group_type");
        let t = g.d.t("command_group");
        let own = t.ids.iter().filter(|&&r| t.i(r, "group_type") == kind).map(|&r| t.i(r, "command_id"));
        own.filter(|&c| g.d.i("command", c, "ability_id") > 0).map(|c| (c, crate::data::strip(g.d.msg(g.d.s("command", c, "mes_id_name"))), true)).collect()
    }
    /// The hero spends the turn, the foe does what it is told right after.
    pub(super) fn order_foe(&mut self, g: &mut Game, me: usize, m: usize, command: i32) -> Option<Act> {
        let ab = g.d.i("command", command, "ability_id");
        let act = if ab == 1 { Act::Attack(self.pick_blow(g)?) } else { Act::Cast { ab, target: self.pick_ability(g, ab, me)?, level: CMD_CAST } };
        self.twin.retain(|t| t.0 != me);
        self.twin.push((me, m, act));
        Some(Act::Nothing)
    }
    /// On auto-battle: a blow at the first foe, which frees the held one if
    /// that is the first (case `control-auto`; `command.auto_execution_ability_id` 1).
    pub(super) fn foe_by_itself(&mut self, me: usize) -> Option<Act> {
        let m = self.held_by(me)?;
        let first = self.foes_open().first().copied()?;
        self.twin.retain(|t| t.0 != me);
        self.twin.push((me, m, Act::Attack(first)));
        Some(Act::Nothing)
    }
    /// It is over once one of the two is out, or in a state that ends it; a
    /// blow on the foe takes its own state away (`condition.until_type` 16).
    pub(super) fn control_ends(&mut self, d: &Data) {
        for i in 0..self.units.len() {
            let Some(m) = self.units[i].holds else { continue };
            let lost = |u: &Unit| !u.up() || has_any(d, u, &ENDS);
            if self.held_by(i).is_some() && !lost(&self.units[i]) && !lost(&self.units[m]) {
                continue;
            }
            self.units[i].holds = None;
            self.twin.retain(|t| t.1 != m);
            self.six_lift(d, i, HOLDS);
            self.six_lift(d, m, HELD);
            // Its gauge begins again (estimated).
            if let Some(a) = self.atb.get_mut(m) {
                *a = 0.0;
            }
        }
    }
}
