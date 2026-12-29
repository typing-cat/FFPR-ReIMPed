//! What FFVI's conditions do to blows, magic and turns, and how they undo one
//! another. Read from the original's code (`…ConditionFunction`,
//! `ConditionUtility`, `ActSelect…`, 2026-12-25); MECHANICS.md, "FFVI's
//! conditions". Conditions are told by their type (`condition_type`).
use super::six_time::{FREEZE_T, SLEEP_T, STOP_T};
use super::*;
use crate::note;

const PETRIFY_T: i32 = 11;
const CONTROLLED_T: i32 = 515;
const CONFUSE_T: i32 = 12;
const IMAGE_T: i32 = 14;
const ZOMBIE_T: i32 = 34;
const BERSERK_T: i32 = 410;
const REFLECT_T: i32 = 413;
const INVISIBLE_T: i32 = 604;
pub(super) const FIRE: i32 = 1;
const RERAISE_T: i32 = 602;
/// The raise it brings about.
const RAISES: i32 = 290;
/// What stays on someone who falls (the rows KO's own `erase_condition_group`
/// spares: petrified, imp, zombie, Reraise …).
const KEPT: [i32; 12] = [11, 13, 15, 31, 52, 53, 59, 67, 78, 84, 99, 108];

pub(super) fn has_any(d: &Data, u: &Unit, types: &[i32]) -> bool {
    u.cond.iter().any(|c| types.contains(&d.i("condition", c.0, "condition_type")))
}
/// Who can't get out of the way, and whom magic finds because no blow does.
pub(super) fn open_to_magic(d: &Data, t: &Unit) -> bool {
    has_any(d, t, &[SLEEP_T, PETRIFY_T, STOP_T, FREEZE_T, INVISIBLE_T])
}
/// No blow finds the invisible, nor those with images of themselves.
pub(super) fn no_blow_lands(d: &Data, t: &Unit) -> bool {
    has_any(d, t, &[INVISIBLE_T, IMAGE_T])
}
/// Drawn as an outline only.
pub(super) fn unseen(d: &Data, u: &Unit) -> bool {
    has_any(d, u, &[INVISIBLE_T])
}
/// The rows of `erase_condition_group` a condition names: (kind, condition).
fn undoes(d: &Data, c: i32) -> Vec<(i32, i32)> {
    let grp = d.i("condition", c, "erase_condition_group_id");
    let t = d.t("erase_condition_group");
    t.ids.iter().filter(|&&r| t.i(r, "group_id") == grp).map(|&r| (t.i(r, "type_id"), t.i(r, "erase_condition"))).collect()
}
/// The invisible: only the edge of the picture (the original's `_HollowOut`;
/// heroes, drawn from their sheets, are see-through here: estimated).
pub(super) fn outline(p: &Img) -> Img {
    let mut o = p.clone();
    let clear = |x: i32, y: i32| x < 0 || y < 0 || x >= p.w || y >= p.h || p.px[(y * p.w + x) as usize] >> 24 < 128;
    for y in 0..p.h {
        for x in 0..p.w {
            if !(clear(x - 1, y) || clear(x + 1, y) || clear(x, y - 1) || clear(x, y + 1)) {
                o.px[(y * p.w + x) as usize] = 0;
            }
        }
    }
    o
}
/// Type of the condition Banish, Snare and the like bring.
const BANISHED_T: i32 = 659;
/// Whether one of misc.json's plain lists of numbers names this one.
fn in_list(d: &Data, list: &str, n: i32) -> bool {
    d.misc[list].as_array().is_some_and(|l| l.iter().any(|v| *v == n))
}
/// The same for its lists of rows, by the column that tells.
fn in_rows(d: &Data, list: &str, key: &str, n: i32) -> bool {
    d.misc[list].as_array().is_some_and(|l| l.iter().any(|v| v[key] == n))
}
/// Whether a confused monster takes its own side for the other. Those of
/// condition type 630 don't (`BattleUnitData.IsDenialConfusionTarget`).
pub(super) fn turns_on_its_own(d: &Data, u: &Unit) -> bool {
    d.ways.battle == Rules::Six && u.hero.is_none() && has_any(d, u, &[CONFUSE_T]) && !has_any(d, u, &[630])
}
/// A confused monster, or one under Control, looks the other way, but for a few
/// (`ConfusionMonsterProcessingProvider`).
pub(super) fn looks_away(d: &Data, u: &Unit) -> bool {
    u.hero.is_none() && has_any(d, u, &[CONFUSE_T, CONTROLLED_T]) && !in_rows(d, "not_turned_monster", "monster_id", u.monster)
}
/// Whether a move (an item: below 0) wakes, clears the mind and takes an
/// image with it as a blow does: by its kind (`chanting.for_ai_type_id` 1), but
/// for a few (`BattleBasicFunction.CountUpBattleConditionFunctionsForPhysical`).
pub(super) fn as_a_blow(d: &Data, ab: i32) -> bool {
    let (word, content) = if ab < 0 { ("Item", d.content_of_item(-ab)) } else { ("Ability", d.content_of_ability(ab)) };
    let kind = d.i("ability", ab, "type_id");
    if ab > 0 && (matches!(ab, 125 | 136 | 138) || kind == 3 && d.i("ability", ab, "system_id") == 5) {
        return in_list(d, "special_physics_ability_list", ab);
    }
    let c = d.t("chanting");
    ab > 0 && c.ids.iter().any(|&r| c.i(r, "ability_type_id") == kind && c.i(r, "for_ai_type_id") == 1)
        || d.misc["condition_release_excepition_act"].as_array().is_some_and(|l| l.iter().any(|v| v["content_type"] == word && v["content_id"] == content))
}
/// Whoever is banished is out as the fallen are, but can't be raised.
pub(super) fn banished(d: &Data, u: &Unit) -> bool {
    has_any(d, u, &[BANISHED_T])
}
/// Moves nobody answers (`CounterModule.SetCounter`).
pub(super) fn unanswered(d: &Data, ab: i32) -> bool {
    in_list(d, "not_counter_ability_id", ab)
}
/// Whoever is banished says no last words, unless Snare did it or it is one of
/// two monsters (`CounterModule.SetFinalAttack`, `ActSelectEnemy.ActSelectFinalAttack`).
pub(super) fn silenced(d: &Data, u: &Unit, ab: i32) -> bool {
    banished(d, u)
        && !in_rows(d, "dejong_tolerance_finalattack_ability", "ability_id", ab)
        && !in_rows(d, "dejong_tolerance_finalattack_monster", "monster_id", u.monster)
}
/// How many of a formation's monsters of one kind give experience
/// (`BattleAddExpPlug.GetExp`): some call others without end.
pub(super) fn paid_for(d: &Data, formation: i32, monster: i32) -> usize {
    let row = d.misc["monster_party_max_exp"].as_array().into_iter().flatten().find(|v| v["monster_party_id"] == formation);
    row.and_then(|r| r["monster_max_exp_value"].as_array()?.iter().find(|v| v["monster_id"] == monster)?["max_value"].as_u64())
        .map_or(usize::MAX, |n| n as usize)
}
/// Monsters that count as one beaten, however many there were.
pub(super) fn counts_once(d: &Data, monster: i32) -> bool {
    in_rows(d, "one_defeat_count_monster_in_battle", "monster_id", monster)
}
/// A state that keeps this one from the move: the move names the states
/// itself (`ability.condition_group_id`).
pub(super) fn barred(d: &Data, u: &Unit, ab: i32) -> bool {
    let by = d.i("ability", ab, "condition_group_id");
    by > 0 && d.cond_group(by).iter().any(|&c| u.has(c))
}
impl Battle {
    /// FFVI: a barred move comes to nothing (`UnexplodedActFunction`), but a
    /// monster that is an imp strikes someone at random instead, always hard
    /// (`FunctionProvider.CreateAlwaysCriticalFightActData`). Not in place of
    /// what a script does by itself (kinds 34 and 35); while it is controlled
    /// it strikes its own side, the one it was sent at if it was one.
    pub(super) fn six_barred(&mut self, g: &mut Game, i: usize, ab: i32, aimed: usize) -> bool {
        if self.rules != Rules::Six || !barred(&g.d, &self.units[i], ab) {
            return false;
        }
        note!(trace: "  {} can't do {ab} now", self.units[i].name);
        let of_scripts = matches!(g.d.i("ability", ab, "type_id"), 34 | 35);
        let sent = has_any(&g.d, &self.units[i], &[CONTROLLED_T]);
        let at = if sent { self.foes_open() } else { self.heroes_open() };
        if self.units[i].hero.is_none() && self.units[i].has(IMP) && !of_scripts && !at.is_empty() {
            let t = if sent && at.contains(&aimed) { aimed } else { at[g.rng.range(0, at.len() as i32 - 1) as usize] };
            self.units[i].six.hard = true;
            self.drew_blow = true;
            self.attack(g, i, t);
            self.units[i].six.hard = false;
        }
        true
    }
    /// The same for a hero's orders that aren't moves in ours: the command
    /// names the states (`command.condition_group_id`).
    pub(super) fn order_barred(&self, g: &Game, i: usize, act: Act) -> bool {
        let command = match act {
            Act::Steal { mug, .. } => 10 + mug as i32,
            Act::Throw { .. } => 13,
            Act::Tool { .. } => 14,
            Act::Sketch(_) => 18,
            Act::Jump(_) => 30,
            _ => return false,
        };
        let by = g.d.cond_group(g.d.i("command", command, "condition_group_id"));
        self.units[i].hero.is_some() && by.iter().any(|&c| self.units[i].has(c))
    }
    /// What the figure's conditions mean for it, kept at hand.
    pub(super) fn six_refresh(&mut self, d: &Data, i: usize) {
        self.units[i].still = self.stands_still(d, i) || self.has_type(d, i, CONTROLLED_T);
        self.units[i].muddled = turns_on_its_own(d, &self.units[i]);
        self.units[i].zombie = has_any(d, &self.units[i], &[ZOMBIE_T]);
        self.units[i].ghost = unseen(d, &self.units[i]);
        self.units[i].lost = banished(d, &self.units[i]);
    }
    /// A condition takes hold, unless one already there keeps it out.
    pub(super) fn six_inflict(&mut self, d: &Data, i: usize, c: i32) {
        let rows = undoes(d, c);
        let held: Vec<i32> = self.units[i].cond.iter().map(|k| k.0).collect();
        let kept_out = held.iter().any(|&k| d.cond_group(d.i("condition", k, "condition_group_id")).contains(&c) || undoes(d, k).contains(&(6, c)));
        if kept_out {
            return;
        }
        // Both go: Imp on an imp, Sap on Regen.
        let both: Vec<i32> = rows.iter().filter(|r| r.0 == 4 && held.contains(&r.1)).map(|r| r.1).collect();
        let u = &mut self.units[i];
        if !both.is_empty() {
            u.cond.retain(|k| !both.contains(&k.0));
            return self.six_refresh(d, i);
        }
        if held.contains(&c) {
            return;
        }
        u.cond.retain(|k| !rows.contains(&(3, k.0)));
        if rows.iter().any(|r| r.0 == 5) {
            u.cond.retain(|k| rows.contains(&(5, k.0)));
        }
        let lost = d.i("condition", c, "condition_type") == BANISHED_T;
        u.fell |= c == KO() || lost;
        u.cond.push((c, 0));
        if lost && u.hero.is_none() {
            u.fade = 0.0;
        }
        if c == KO() || lost || c == STONE() && u.hero.is_none() {
            u.hp = 0;
            if !u.has(KO()) {
                u.cond.push((KO(), 0));
            }
        }
        self.six_refresh(d, i);
        // A zombie has nothing left to lose (0 HP there, 1 here).
        if self.units[i].zombie && self.units[i].up() {
            self.units[i].hp = 1;
        }
    }
    /// Harm or healing, as numbers. Zombies don't fall.
    pub(super) fn six_hurt(&mut self, i: usize, n: i32) {
        let u = &mut self.units[i];
        u.hp = (u.hp - n).clamp(i32::from(u.zombie), u.mhp.max(u.hp));
        if u.hp == 0 {
            u.cond.retain(|c| KEPT.contains(&c.0));
            u.fell = true;
            u.still = false;
            u.cond.push((KO(), 0));
        }
    }
    /// Monsters that are all zombies have lost (`condition.game_over_target`).
    pub(super) fn six_dead(&mut self, g: &Game) {
        let up = self.foes_up();
        if self.rules != Rules::Six || up.is_empty() || !up.iter().all(|&k| self.units[k].zombie) {
            return;
        }
        for k in up {
            let u = &mut self.units[k];
            (u.hp, u.cond, u.fell) = (0, vec![(KO(), 0)], true);
            self.six_refresh(&g.d, k);
        }
    }
    /// Whoever falls with Reraise on gets up again, once
    /// (`ReraiseConditionFunction.ExecuteReraise`).
    pub(super) fn six_reraise(&mut self, g: &mut Game) {
        if self.rules != Rules::Six {
            return;
        }
        while let Some(i) = (0..self.units.len()).find(|&i| self.units[i].has(KO()) && !self.units[i].away && has_any(&g.d, &self.units[i], &[RERAISE_T])) {
            self.units[i].cond = vec![(KO(), 0)];
            self.six_refresh(&g.d, i);
            self.cast(g, i, RAISES, i, None);
        }
    }
    /// A blow aimed at someone: an image may go with it, and one that lands
    /// ends sleep and confusion (`condition.until_type` 16, 8 and 9). Fire
    /// thaws who is frozen (15), but for one with Reflect
    /// (`BattleConditionFunction.UpdateCondtitonRecovery`).
    pub(super) fn six_struck(&mut self, g: &mut Game, t: usize, h: &Hit) {
        let held: Vec<i32> = self.units[t].cond.iter().map(|c| c.0).collect();
        self.six_struck_of(g, t, (h.hits > 0, h.fire), &held);
    }
    /// The same, for the conditions there before the move.
    pub(super) fn six_struck_of(&mut self, g: &mut Game, t: usize, (landed, fire): (bool, bool), held: &[i32]) {
        if self.rules != Rules::Six {
            return;
        }
        for &c in held {
            let ends = match g.d.i("condition", c, "until_type") {
                8 | 9 => landed,
                15 => landed && fire && !has_any(&g.d, &self.units[t], &[REFLECT_T]),
                16 => g.rng.range(0, 99) < g.d.i("condition", c, "until_value"),
                _ => false,
            };
            if ends {
                self.six_lift(&g.d, t, c);
            }
        }
    }
    /// Fire that doesn't strike as a blow thaws too, and does nothing else
    /// of that kind (`CountUpBattleConditionFunctionsForMagic`).
    pub(super) fn six_warmed(&mut self, g: &mut Game, t: usize) {
        let frozen: Vec<i32> = self.units[t].cond.iter().map(|c| c.0).filter(|&c| g.d.i("condition", c, "until_type") == 15).collect();
        self.six_struck_of(g, t, (true, true), &frozen);
    }
    /// Magic shows the invisible again (`until_type` 19).
    pub(super) fn six_spelled(&mut self, g: &Game, t: usize, ab: i32) {
        // (songs and the like, and the spell that hides them, don't)
        if matches!(g.d.i("ability", ab, "type_id"), 603 | 636 | 638) || ab == 125 {
            return;
        }
        if let Some(c) = self.cond_like(&g.d, t, INVISIBLE_T).filter(|&c| g.d.i("condition", c, "until_type") == 19) {
            self.six_lift(&g.d, t, c);
        }
    }
    /// Whom a move reaches once those with Reflect have thrown it back: from
    /// the other side to its caster, from one's own to any of the other side.
    /// It isn't thrown back twice.
    pub(super) fn six_reflect(&self, g: &mut Game, i: usize, ab: i32, targets: Vec<usize>) -> Vec<usize> {
        if self.rules != Rules::Six || g.d.i("ability", ab, "invalid_reflection") != 0 {
            return targets;
        }
        let mine = self.units[i].hero.is_some();
        targets
            .into_iter()
            .filter_map(|t| {
                let u = &self.units[t];
                if !has_any(&g.d, u, &[REFLECT_T]) || unseen(&g.d, u) {
                    return Some(t);
                }
                if u.hero.is_some() != mine {
                    return Some(i);
                }
                let others = if mine { self.foes_open() } else { self.heroes_open() };
                (!others.is_empty()).then(|| others[g.rng.range(0, others.len() as i32 - 1) as usize])
            })
            .collect()
    }
    /// Whom a confused monster's move is for: the sides are changed over. One
    /// standing monster of all, itself among them, where a hero would be; a hero
    /// for what it would do for itself (`ActSelect.GetAttackTargetDecisionConfusion`).
    pub(super) fn six_muddled(&self, g: &mut Game, ab: i32) -> usize {
        let of = if matches!(g.d.i("ability", ab, "battle_renge_id"), 1 | 2 | 5) { self.heroes_open() } else { self.foes_open() };
        if of.is_empty() {
            0
        } else {
            of[g.rng.range(0, of.len() as i32 - 1) as usize]
        }
    }
    /// Whether `six_will` decides for someone.
    pub(super) fn willful(&self, d: &Data, i: usize) -> bool {
        [ZOMBIE_T, CONFUSE_T, BERSERK_T].iter().any(|&t| self.has_type(d, i, t))
    }
    /// The turn of someone who isn't their own master: going berserk, a
    /// zombie, a confused hero. (Confused monsters have a line in their
    /// scripts for it.)
    pub(super) fn six_will(&mut self, g: &mut Game, i: usize) -> Option<Act> {
        let me = self.units[i].hero;
        let any = |g: &mut Game, l: Vec<usize>| if l.is_empty() { None } else { Some(l[g.rng.range(0, l.len() as i32 - 1) as usize]) };
        let (friends, others) = if me.is_some() { (self.heroes_open(), self.foes_open()) } else { (self.foes_open(), self.heroes_open()) };
        if self.has_type(&g.d, i, ZOMBIE_T) {
            let all = friends.into_iter().chain(others).filter(|&k| k != i).collect();
            return Some(any(g, all).map_or(Act::Nothing, Act::Attack));
        }
        if self.has_type(&g.d, i, CONFUSE_T) {
            let k = me?;
            // Any order one could give, with the sides changed over.
            // (for this one move: nobody goes on dancing, raging or casting
            // after it; the choice is made again as it is carried out)
            let kept = (self.auto.clone(), self.twin.clone(), self.danced.clone(), self.units[i].clone());
            let own = self.own_mind(g, k);
            (self.auto, self.twin, self.danced, self.units[i]) = kept;
            let swap = |g: &mut Game, t: usize| if self.units[t].hero.is_some() { any(g, others.clone()) } else { any(g, friends.clone()) }.unwrap_or(i);
            let act = match own {
                Act::Attack(t) => Act::Attack(swap(g, t)),
                Act::Cast { ab, target, level } => Act::Cast { ab, target: swap(g, target & !ALL), level },
                // (nothing to steal among friends)
                _ => Act::Attack(swap(g, others.first().copied().unwrap_or(i))),
            };
            return Some(act);
        }
        if self.has_type(&g.d, i, BERSERK_T) {
            return Some(any(g, others).map_or(Act::Nothing, Act::Attack));
        }
        None
    }
}
