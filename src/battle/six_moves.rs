//! FFVI's moves: what each effect number (`function_group.functionN_id`) and
//! each routine of its own (`ability.process_prog`) does.  Read from the
//! original's code (`FunctionProvider`, `UniqueUpdateParameterProvider`);
//! MECHANICS.md, "FFVI's moves", has the list.
use super::*;
use crate::note;

/// The Chainsaw's two moves.
const CHAINSAW: i32 = 206;
const CHAINSAW_KO: i32 = 205;

/// The attack a move strikes with (`CalcExecuteFF6.PhysicalExecution`):
/// a hero's is the move's own power in place of the weapon's, a foe's comes on
/// top of the monster's.  `ab` is the ability, or a thing's row below 0.
pub(super) fn own_power(d: &Data, by: &mut Unit, ab: i32, power: i32) {
    let six = &mut by.six;
    (six.plain, six.four, six.bp2) = (false, false, 0);
    let flags = move_flags(d, ab);
    // (the Chainsaw's moves are the thing's still: MECHANICS.md)
    let item = if matches!(ab, CHAINSAW | CHAINSAW_KO) { 33 } else { -ab };
    let machine = item > 0 && d.i("item", item, "machine_flag") != 0;
    six.sure |= flags.contains(&SURE) || machine;
    six.pierce = flags.contains(&PIERCES) || matches!(item, 33 | 35);
    six.element = move_i(d, ab, "attribute_id");
    if by.hero.is_none() {
        six.bp += power;
        return;
    }
    if power == 0 {
        return;
    }
    six.front =
        six.arm > 0 && d.i("weapon", six.arm, "back_flag") == 1 || machine || move_i(d, ab, "type_id") == 602 || matches!(ab, 124 | 127 | 130 | 1383..=1388);
    if six.arm == 0 {
        // (bare hands have odds of 3)
        (six.bp, six.own) = (power, 0);
        return;
    }
    // (its own power: the Gauntlet's two hands don't count)
    (six.bp, six.own, six.odds_of, six.arm, six.grip) = (power, 0, six.arm, 0, false);
}

/// Whether magic or a status takes hold (`CalcExecuteFF6.MagicExecution`,
/// `AddConditionExection`): a rate of 255 always does; else twice the
/// target's magic evasion off 256, times the rate.  Who sleeps, stands
/// frozen or can't move is always hit.
pub(super) fn hits(d: &Data, rng: &mut crate::base::rng::Rng, t: &Unit, ab: i32) -> bool {
    // Quakes and the like go under who floats (`IsForceMissAbilityForLeviteto`).
    if matches!(ab, 61 | 107 | 211 | 226 | 227 | 325 | 374) && t.afloat(d) {
        return false;
    }
    let rate = move_i(d, ab, "accuracy_rate").min(255);
    // A scroll thrown always hits.
    let sure = move_flags(d, ab).contains(&1) || ab < 0 && d.i("item", -ab, "throw_flag") != 0;
    if rate == 255 || sure || six_states::open_to_magic(d, t) {
        return true;
    }
    let open = (256 - t.st.meva * 2).clamp(1, 255);
    rng.range(0, 255) * 100 / 256 < open * rate / 256
}

/// Where a painted monster's foot stands, from its painter's (`do-sketch`).
pub(super) const PAINTED: (i32, i32) = (12, -3);

/// Who goes from where to where, and how high the bow is.
type Hop = (usize, (f32, f32), (f32, f32), f32);

impl Battle {
    /// The weapons in a hero's hands: their rows.
    pub(super) fn six_arms(&self, g: &Game, i: usize) -> Vec<i32> {
        let Some(h) = self.units[i].hero else { return vec![] };
        g.s.party[h].gear[..2].iter().filter_map(|&c| if let Kind::Weapon(w) = g.d.kind(c) { Some(w) } else { None }).collect()
    }
    /// A hero's plain Attack, a blow at a time: each weapon in turn, and
    /// four times over with the Master's Scroll, whose later blows go at
    /// anyone (`CreateContinuousActData`, `CheckRandamAct`). Some weapons
    /// make something else of their blow, or follow it with a spell of their
    /// own (`battle_extra_data.json`,
    /// `FunctionProvider.CheckAndChangeStealAttackAbility`), never with the
    /// Scroll.
    pub(super) fn six_attack(&mut self, g: &mut Game, i: usize, t: usize) {
        let list = |g: &Game, name: &str, ab: &str, w: i32| -> Option<(i32, i32)> {
            let row = g.d.extra_rows(name).find(|r| r["weapon_id"].as_i64() == Some(w as i64))?;
            Some((row[ab].as_i64()? as i32, row["ability_per"].as_i64()? as i32))
        };
        let foe = self.units[t].hero.is_none();
        let arms = self.six_arms(g, i);
        let four = self.units[i].six.four;
        let count = arms.len().max(1) * if four { 4 } else { 1 };
        // (MP blades ask for someone who can use magic: a magicite, or
        // the command Magic or Dualcast)
        let casts = self.units[i].hero.is_some_and(|h| {
            let c = &g.s.party[h];
            c.six_casts(&g.d)
        });
        let (mut at, mut any) = (t, false);
        for k in 0..count {
            let left = if foe { self.foes_open() } else { self.heroes_open() };
            if !self.units[i].up() || left.is_empty() {
                break;
            }
            if k > 0 && four {
                at = left[g.rng.range(0, left.len() as i32 - 1) as usize];
            } else if k > 0 && !left.contains(&at) {
                at = left[0];
            }
            // (the one chosen may have fallen, and the next stand on the other side)
            let Some(who) = self.stands_in(g, at) else { break };
            at = who;
            self.six_turn_to(i, Act::Attack(at));
            let hand = k % arms.len().max(1);
            let w = arms.get(hand).copied().unwrap_or(0);
            if w > 0 && foe && g.d.s("weapon", w, "process_prog") == "THIEFS_KNIFE" && g.rng.range(0, 100) < 25 {
                self.steal(g, i, at, true);
                any |= self.landed;
                continue;
            }
            if let Some((ab, per)) = list(g, "change_ability_by_weapon", "change_ability_id", w) {
                if g.rng.range(0, 100) < per {
                    self.cast(g, i, ab, at, None);
                    continue;
                }
            }
            self.plain = true;
            self.blow = (k, count);
            let mp = if casts { self.mp_of(g, i) } else { 0 };
            let six = &mut self.units[i].six;
            (six.plain, six.hand, six.mp) = (true, hand, mp);
            self.attack(g, i, at);
            self.plain = false;
            self.blow = (0, 1);
            let six = &mut self.units[i].six;
            (six.plain, six.hand) = (false, 0);
            any |= self.landed;
            let Some((ab, per)) = list(g, "add_ability_weapon", "ability_id", w).filter(|_| !four) else { continue };
            if !self.landed || !self.units[at].up() || self.units[at].hidden || g.rng.range(0, 100) >= per {
                continue;
            }
            note!(trace: "  weapon {w} brings {ab}");
            let (fx, fg, power) =
                (g.d.i("ability", ab, "battle_effect_asset_id"), g.d.i("ability", ab, "battle_function_group_id"), g.d.i("ability", ab, "standard_value"));
            self.effect(g, fx, i, &[at]);
            self.wait(g, DAMAGE_DELAY);
            self.apply(g, i, at, ab, fg, power);
            self.wait(g, POP_SECS);
        }
        self.landed = any;
        // (nobody left to strike before the last blow)
        if self.mech.is_none() {
            self.six_home(g, i);
        }
    }
    /// Blades that fell at a blow (`HitCalcAssasinWeapon`,
    /// `HitCalcSwordThatCutsIron`): 25 in 101, unless the target is safe from
    /// it. Assassins' weapons always give the undead all their HP. Some(true):
    /// it falls, Some(false): it is healed.
    pub(super) fn six_edge(&self, g: &mut Game, i: usize, t: usize) -> Option<bool> {
        let u = &self.units[t];
        for w in self.six_arms(g, i).into_iter().skip(u.six.hand).take(1) {
            let prog = g.d.s("weapon", w, "process_prog");
            let bar = match prog {
                "ASSASIN_WEAPON" if u.undead() && !u.safe.contains(&103) => return Some(false),
                "ASSASIN_WEAPON" if !u.undead() => KO(),
                "SWORD_THAT_CUTS_IRON" => 72,
                _ => continue,
            };
            if !u.safe.contains(&bar) && g.rng.range(0, 100) < 25 {
                note!(trace: "  weapon {w} fells {}", u.name);
                return Some(true);
            }
        }
        None
    }
    /// Umaro's turn (`ActSelectUmalo`): a blow, the charge (201), a comrade
    /// thrown (200, with the Berserker Ring) or the snowstorm (199, with the
    /// Blizzard Orb), at the original's odds. In the armour its three beams.
    pub(super) fn six_umaro(&mut self, g: &mut Game, i: usize) -> Act {
        let foes = self.foes_open();
        if foes.is_empty() {
            return Act::Nothing;
        }
        let foe = foes[g.rng.range(0, foes.len() as i32 - 1) as usize];
        let gear = self.units[i].hero.map_or([0; 6], |h| g.s.party[h].gear);
        let odds = match (self.mech.is_some(), gear.contains(&297), gear.contains(&296)) {
            (true, ..) => vec![(218, 1), (219, 1), (220, 1)],
            (_, false, false) => vec![(1, 50), (201, 50)],
            (_, true, false) => vec![(1, 50), (201, 75), (200, 75)],
            (_, false, true) => vec![(1, 50), (201, 75), (199, 75)],
            _ => vec![(1, 13), (201, 29), (200, 29), (199, 29)],
        };
        let w: Vec<i32> = odds.iter().map(|o| o.1).collect();
        let ab = odds[g.rng.weighted(&w)].0;
        note!(trace: "  Umaro's own way: {ab}");
        if ab == 1 {
            return Act::Attack(foe);
        }
        Act::Cast { ab, target: foe, level: CMD_CAST }
    }
    /// Umaro throws a comrade, or himself (`ThrowAtActFunction`): he hops up
    /// to them (0.3 s, 16 high), they fly straight to the foe (0.4 s), the
    /// harm shows, he hops home, they come back in a bow 32 high, awake.
    pub(super) fn six_throw(&mut self, g: &mut Game, i: usize, t: usize, fg: i32, power: i32) {
        let t = if self.units[t].up() && !self.units[t].hidden {
            t
        } else if let Some(&k) = self.foes_open().first() {
            k
        } else {
            return;
        };
        let up: Vec<usize> = self.heroes_open().into_iter().filter(|&k| !self.units[k].away && !self.units[k].hidden).collect();
        let k = if up.is_empty() { i } else { up[g.rng.range(0, up.len() as i32 - 1) as usize] };
        let at = |b: &Battle, k: usize| (b.units[k].x as f32 + b.units[k].shift, b.units[k].y as f32);
        let (home, seat) = (at(self, i), at(self, k));
        let beside = (seat.0 + 8.0 * self.units[k].way(), seat.1);
        if k != i {
            self.six_hop(g, &[(i, home, beside, 16.0)], 0.3);
        }
        let foe = (self.units[t].x as f32 + (self.units[t].w as f32 + 5.0) * self.units[k].way(), self.units[t].y as f32);
        self.six_hop(g, &[(k, seat, foe, 0.0)], 0.4);
        self.apply(g, i, t, 200, fg, power);
        self.wait(g, 0.2);
        if k != i {
            self.six_hop(g, &[(i, beside, home, 16.0)], 0.3);
        }
        self.six_hop(g, &[(k, foe, seat, 32.0)], 0.4);
        self.units[k].cond.retain(|c| c.0 != SLEEP() && c.0 != CONFUSE());
        self.wait(g, POP_SECS);
    }
    /// Moves fighters from one place to another in a bow.
    fn six_hop(&mut self, g: &mut Game, ways: &[Hop], secs: f32) {
        let n = (secs * 60.0).round() as i32;
        for s in 1..=n {
            let f = s as f32 / n as f32;
            for &(k, a, b, high) in ways {
                let u = &mut self.units[k];
                u.shift = a.0 + (b.0 - a.0) * f - u.x as f32;
                u.y = (a.1 + (b.1 - a.1) * f - high * 4.0 * f * (1.0 - f)).round() as i32;
            }
            self.wait(g, secs / n as f32);
        }
    }
    /// Interceptor steps in front of half the blows meant for Shadow; not in
    /// a few of the story's places.
    pub(super) fn dog_blocks(&mut self, g: &mut Game, i: usize, t: usize) -> bool {
        let out = matches!(g.s.at.map, 431 | 432 | 601 | 607 | 608 | 631 | 641);
        if out || !self.units[t].has(DOG) || !self.units[t].up() || g.rng.range(0, 99) >= 50 {
            return false;
        }
        note!(trace: "  the dog keeps off {}", self.units[i].name);
        if self.units[i].hero.is_none() {
            self.dog = Some((t, i));
        }
        true
    }
    /// Rage lends the monster's strengths and weaknesses and the conditions
    /// it is born with (`RampageConditionFunction`).
    pub(super) fn six_rage(&mut self, g: &Game, i: usize, monster: i32) {
        let m = monster_unit(&g.d, monster);
        let u = &mut self.units[i];
        if u.tame.is_none() {
            u.tame = Some([u.absorb.clone(), u.null.clone(), u.weak.clone(), u.resist.clone(), u.safe.clone(), u.species.clone()]);
        }
        (u.absorb, u.null, u.weak, u.resist, u.species) = (m.absorb, m.null, m.weak, m.resist, m.species);
        u.safe.extend(m.safe);
        for c in m.cond {
            if !u.has(c.0) {
                u.cond.push(c);
            }
        }
    }
    /// The Black Belt strikes back at 75 of 100 blows from the other side
    /// (`ActUtility.GetBlackBeltCounterAct`).
    pub(super) fn six_answer(&mut self, g: &mut Game, i: usize, act: Act, before: &[Before]) {
        let dog = self.dog.take();
        let drew_blow = std::mem::take(&mut self.drew_blow);
        if i >= self.units.len() || self.units[i].hero.is_some() {
            return;
        }
        // Having kept a blow off, the dog strikes back every other time:
        // Takedown or Wild Fang, and then no Black Belt.
        if let Some((k, foe)) = dog.filter(|d| d.0 < self.units.len()) {
            if foe == i && self.units[k].up() && self.units[i].up() && !self.units[i].hidden && g.rng.range(0, 99) < 50 {
                let ab = if g.rng.range(0, 1) == 0 { 226 } else { 227 };
                return self.cast(g, k, ab, i, None);
            }
        }
        let blow = match act {
            Act::Attack(_) => true,
            Act::Cast { ab, .. } => g.d.functions(g.d.i("ability", ab, "battle_function_group_id")).iter().any(|f| f[0] == 2),
            _ => false,
        } || drew_blow;
        for k in self.heroes_up() {
            let hit = before.get(k).is_some_and(|b| self.units[k].hp < b.hp) || self.landed && act == Act::Attack(k);
            if blow && hit && self.units[k].has(COUNTERS) && self.units[k].can_act() && self.units[i].up() && !self.units[i].hidden && g.rng.range(0, 99) < 75 {
                note!(trace: "  {} strikes back", self.units[k].name);
                self.six_attack(g, k, i);
            }
        }
    }
    /// After each move: the rings that guard who is nearly fallen (conditions
    /// 46 Shell and 47 Protect, once a fight), and Trance's start and end.
    pub(super) fn six_watch(&mut self, g: &mut Game) {
        for k in self.heroes_up() {
            for (ring, ab) in [(46, 242), (47, 243)] {
                let u = &self.units[k];
                let who = (u.hero.unwrap_or(0), ring);
                if u.has(ring) && u.hp <= u.mhp / 8 && !self.rings.contains(&who) {
                    self.rings.push(who);
                    self.cast(g, k, ab, k, None);
                }
            }
        }
        let on = self.heroes().find(|&k| self.units[k].has(TRANCE));
        if let Some(k) = on.filter(|&k| self.trance <= 0.0 && g.s.trance_ap <= 0 && !self.units[k].has(TRANCE_LASTING)) {
            self.units[k].cond.retain(|c| c.0 != TRANCE);
        } else if on.is_some_and(|k| !self.units[k].has(TRANCE_LASTING)) && self.trance <= 0.0 {
            self.trance = g.s.trance_ap as f32 * trance_rate(g);
            self.tranced = self.trance;
        } else if on.is_none() && self.trance > 0.0 {
            // Reverted: what is left is kept.
            g.s.trance_ap = (self.trance / trance_rate(g)) as i32;
            self.trance = 0.0;
        }
    }
    /// The Trance runs down by one each second and ends at nothing.
    pub(super) fn six_trance_tick(&mut self, g: &mut Game, dt: f32) {
        if self.trance <= 0.0 {
            return;
        }
        self.trance -= dt;
        g.s.trance_ap = (self.trance.max(0.0) / trance_rate(g)) as i32;
        if self.trance <= 0.0 {
            self.trance = 0.0;
            for u in &mut self.units {
                u.cond.retain(|c| c.0 != TRANCE);
            }
        }
    }
    /// Ragnarok turns a foe into a thing (`monster_exchange_item`).
    pub(super) fn six_ragnarok(&mut self, g: &mut Game, t: usize, item: bool) {
        let m = self.units[t].monster as i64;
        let row = g.d.extra_rows("monster_exchange_item").find(|r| r["monster_id"].as_i64() == Some(m)).cloned();
        let won = row.and_then(|r| {
            let per = g.d.extra_rows("monster_exchange_weight").find(|w| w["weight_id"] == r["weight_id"])?["weight"].as_f64()?;
            let things: Vec<i32> = r["exchange_content_ids"].as_array()?.iter().filter_map(|v| v.as_i64()).map(|v| v as i32).collect();
            let k = if item { g.rng.range(0, 1) * 2 } else { g.rng.range(0, 3) };
            if (g.rng.range(0, 9999) as f64) < per * 100.0 {
                things.get(k as usize).copied()
            } else {
                None
            }
        });
        match won {
            Some(thing) if self.units[t].up() && self.units[t].hero.is_none() => {
                self.prizes.push(thing);
                let hp = self.units[t].hp;
                self.hurt(t, hp);
                self.own_death(g, t);
            }
            _ => self.six_miss(g, t),
        }
    }
    /// Sketch (`do-sketch`): a step, the monster painted behind the hero, and
    /// 1.4 s later one of the two moves its group gives
    /// (`release_ability_random_group_id`), by their rates, where one stands.
    pub(super) fn six_draw(&mut self, g: &mut Game, i: usize, target: usize) {
        let Some(target) = self.stands_in(g, target) else { return };
        self.step_out(g, i, true);
        self.units[i].pose = "Default_00";
        self.drawn = (Some(i), self.units[target].sprite);
        self.effect(g, g.d.i("ability", 12, "battle_effect_asset_id"), i, &[target]);
        self.drawn.0 = None;
        let grp = g.d.i("monster", self.units[target].monster, "release_ability_random_group_id");
        let t = g.d.t("ability_random_group");
        let rows: Vec<i32> = t.ids.iter().copied().filter(|&r| t.i(r, "group_id") == grp).collect();
        if rows.is_empty() || !self.six_sketch(g, i, target) {
            self.step_out(g, i, false);
            self.miss(g, target);
            self.wait(g, POP_SECS);
            return;
        }
        self.wait(g, 1.4);
        let t = g.d.t("ability_random_group");
        let w: Vec<i32> = rows.iter().map(|&r| t.i(r, "invocation_rate").max(1)).collect();
        let ab = t.i(rows[g.rng.weighted(&w)], "ability_id");
        let to = if ab == 1 { self.foes_up().first().copied().unwrap_or(target) } else { target };
        // The drawing has the monster's own strength.
        let own = (self.units[i].six, self.units[i].lv, self.units[i].st);
        let m = &self.units[target];
        (self.units[i].six, self.units[i].lv, self.units[i].st) = (Six { back: own.0.back, ..m.six }, m.lv, m.st);
        // (a monster's vigor, which its table doesn't hold)
        self.units[i].six.vig = 56 + g.rng.range(0, 7);
        if ab == 1 {
            let h = physical(&g.d, &mut g.rng, &self.units[i], &self.units[to]);
            self.blow = (0, 1);
            if self.mech.is_none() {
                self.six_strike(g, i, to, &h);
            }
            self.six_struck(g, to, &h);
            self.land(g, to, h.hits, h.dmg);
            self.wait(g, POP_SECS);
        } else {
            self.sketches = true;
            self.cast(g, i, ab, to, None);
            self.sketches = false;
        }
        (self.units[i].six, self.units[i].lv, self.units[i].st) = own;
        self.step_out(g, i, false);
    }
    /// Whether a sketch comes off (`UniqueUpdateParameterProvider.HitCalc`).
    pub(super) fn six_sketch(&self, g: &mut Game, i: usize, t: usize) -> bool {
        let u = &self.units[t];
        let kind = |c: i32| g.d.i("condition", c, "condition_type");
        if u.cond.iter().any(|c| kind(c.0) == 604) || u.safe.iter().any(|&c| kind(c) == 620) {
            return false;
        }
        let beret = self.units[i].hero.is_some_and(|h| g.s.party[h].has_on(&g.d, crate::rules::relic::BERET));
        let chance = (20 + self.units[i].lv - u.lv) * 5 * if beret { 2 } else { 1 };
        g.rng.range(0, 100) < chance
    }
    /// HP that number 32, 33 and 34 speak of: of whom (1 the one who acts,
    /// 2 the target), how it is reckoned, and by how much
    /// (`BaseValueFixedHPFunction`).
    pub(super) fn six_share(&self, g: &mut Game, i: usize, t: usize, (who, how, n): (i32, i32, i32), power: i32) -> i32 {
        let u = &self.units[if who == 1 { i } else { t }];
        let n1 = n.max(1);
        match how {
            1 => u.hp,
            2 => u.hp * n / 100,
            3 => u.hp / n1,
            4 => u.mhp * n / 100,
            5 => u.mhp / n1,
            6 => u.mhp - u.hp,
            7 => g.rng.range(0, u.mhp / n1),
            8 => u.mhp * power / 16,
            _ => 0,
        }
    }
    /// The gil thrown, taken from who throws it.
    pub(super) fn hurl_gil(&mut self, g: &mut Game, i: usize) -> i32 {
        let u = &self.units[i];
        let own = if u.hero.is_some() { g.s.gil } else { g.d.i("monster", u.monster, "gill") - u.thrown };
        let spent = (u.lv.max(1) * 30).min(own);
        if u.hero.is_some() {
            g.s.gil -= spent;
        } else {
            self.units[i].thrown += spent;
        }
        spent
    }
    /// FFVI's last-gasp attacks: who has 1/8 of their HP or less and
    /// attacks may, 1 time in 16, use their own (Riot Blade … the 228-239 in
    /// the character's ability group), but not before 25.6 s have gone since
    /// the fight began or since the last one
    /// (`BattleProgressATBFF6.CheckAndChangeDyingSpecialAbility`).
    pub(super) fn desperation(&mut self, g: &mut Game, i: usize, act: Act) -> Act {
        const RESTED: f32 = 25.6;
        const BARS: [i32; 8] = [34, 604, 13, 14, 33, 12, 630, 501];
        match (act, self.units[i].hero) {
            (Act::Attack(t), Some(h))
                if g.d.ways.battle == Rules::Six
                    && self.units[i].rested >= RESTED
                    && self.mech.is_none()
                    && self.units[i].hp * 8 <= self.units[i].mhp
                    && self.units[t].hero.is_none()
                    && !six_states::has_any(&g.d, &self.units[i], &BARS)
                    && g.rng.range(0, 15) == 0 =>
            {
                let grp = g.d.i("character_status", g.s.party[h].cid, "ability_random_group_id");
                let t2 = g.d.t("ability_random_group");
                match t2
                    .ids
                    .iter()
                    .map(|&r| t2.i(r, "ability_id"))
                    .find(|&a| t2.ids.iter().any(|&r| t2.i(r, "group_id") == grp && t2.i(r, "ability_id") == a) && (228..=239).contains(&a))
                {
                    Some(ab) => {
                        self.units[i].rested = 0.0;
                        Act::Cast { ab, target: t, level: -1 }
                    }
                    None => act,
                }
            }
            _ => act,
        }
    }
    /// Moves that go their own way from the start: Leap, Throw, those that draw
    /// another, a Blitz gone wrong, Possess. True when that was all.
    pub(super) fn six_cast(&mut self, g: &mut Game, i: usize, ab: i32, aimed: usize) -> bool {
        let target = aimed & !ALL;
        self.six_watched(g, ab);
        if ab == 16 {
            // Leap: off into the foes; the battle script does the rest.
            self.play(g, i, 1025, None);
            self.plays_done(g);
            self.units[i].away = true;
            self.story.leapt = true;
            return true;
        }
        if ab == 200 {
            let (fg, power) = (g.d.i("ability", ab, "battle_function_group_id"), g.d.i("ability", ab, "standard_value"));
            self.six_throw(g, i, target, fg, power);
            return true;
        }
        if self.draws_another(g, i, ab, aimed) {
            // (its own counter, which the monster's script looks at, still counts)
            let fg = g.d.i("ability", ab, "battle_function_group_id");
            self.six_once(g, i, ab, fg, &[target]);
            return true;
        }
        if ab == six_orders::BLITZ_FAILED {
            self.blitz_spoilt(g, i);
            return true;
        }
        // Possess: the hero and the monster (not a boss) both go.
        if ab == g.d.i("command", 29, "ability_id") && self.units[i].hero.is_some() {
            if self.units[target].boss || !self.units[target].up() {
                self.pop(target, g.d.sys(17).to_string(), GREY);
                return true;
            }
            self.six_possess(g, i, target, ab);
            return true;
        }
        false
    }
    /// Ultros' tentacles go for someone he knows, while they stand.
    pub(super) fn takes_aim_at(&self, g: &Game, ab: i32) -> Option<usize> {
        if g.d.ways.battle != Rules::Six || g.d.s("ability", ab, "process_prog") != "ALIVE_PLAYER_TO_USE_TAKOASHI" {
            return None;
        }
        let who = g.d.i("ability", ab, "data_c");
        self.heroes_up().into_iter().find(|&k| self.units[k].hero.and_then(|p| g.s.party.get(p)).is_some_and(|c| c.cid == who))
    }
    /// A scene's move is its effect, a line is said in the banner.
    pub(super) fn scene_move(&mut self, g: &mut Game, i: usize, ab: i32, targets: &[usize]) {
        let line = g.d.ability_name(ab);
        if !line.is_empty() {
            self.banner = g.fill_text(&line);
            self.pause(g, LINE_SECS);
            self.banner.clear();
        }
        let fx_id = g.d.i("ability", ab, "battle_effect_asset_id");
        if fx_id > 0 {
            self.play(g, i, fx_id, targets.first().copied());
            self.plays_done(g);
        }
        self.six_quiet(g, i, ab, targets);
    }
}
/// Seconds of Trance for a point: half, and one after flag 1:41.
fn trance_rate(g: &Game) -> f32 {
    if g.s.flag(1, 41) {
        1.0
    } else {
        0.5
    }
}
