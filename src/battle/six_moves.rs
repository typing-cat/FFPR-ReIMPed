//! FFVI's moves: what each effect number (`function_group.functionN_id`) and
//! each routine of its own (`ability.process_prog`) does.  Read from the
//! original's code (`FunctionProvider`, `UniqueUpdateParameterProvider`);
//! MECHANICS.md, "FFVI's moves", has the list.
use super::*;

/// The foes that number 70 brings, four at a time: monster and place
/// (`BattleFunction70`'s own table).
const CALLED: [[(i32, i32); 4]; 3] = [[(223, 1), (223, 2), (223, 3), (223, 6)], [(295, 6), (353, 9), (354, 1), (355, 2)], [(2, 8), (2, 6), (2, 2), (2, 9)]];

/// The Blue Dragon's Rippler.
const RIPPLER: i32 = 159;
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
            if std::env::var_os("FFPR_TRACE").is_some() {
                eprintln!("  weapon {w} brings {ab}");
            }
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
                if std::env::var_os("FFPR_TRACE").is_some() {
                    eprintln!("  weapon {w} fells {}", u.name);
                }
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
        if std::env::var_os("FFPR_TRACE").is_some() {
            eprintln!("  Umaro's own way: {ab}");
        }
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
        if std::env::var_os("FFPR_TRACE").is_some() {
            eprintln!("  the dog keeps off {}", self.units[i].name);
        }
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
                if std::env::var_os("FFPR_TRACE").is_some() {
                    eprintln!("  {} strikes back", self.units[k].name);
                }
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
    fn six_ragnarok(&mut self, g: &mut Game, t: usize, item: bool) {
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
    fn six_share(&self, g: &mut Game, i: usize, t: usize, (who, how, n): (i32, i32, i32), power: i32) -> i32 {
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
    /// Harm with its number, and the fall that may come of it.
    fn six_harm(&mut self, g: &mut Game, t: usize, n: i32) {
        self.hurt(t, n);
        self.units[t].blink = 0.35;
        self.pop(t, n.to_string(), WHITE);
        if !self.units[t].up() && self.units[t].hero.is_none() {
            self.own_death(g, t);
        }
    }
    pub(super) fn six_harm_mp(&mut self, g: &mut Game, t: usize, n: i32) {
        let had = self.mp_of(g, t);
        let n = n.min(had).max(0);
        self.set_mp(g, t, had - n);
        self.pop(t, format!("{n} MP"), WHITE);
    }
    fn six_heal(&mut self, t: usize, n: i32) {
        let u = &mut self.units[t];
        u.hp = (u.hp + n).min(u.mhp);
        self.pop(t, n.to_string(), GREEN);
    }
    pub(super) fn six_miss(&mut self, g: &Game, t: usize) {
        self.pop(t, g.d.sys(40).to_string(), GREY);
        self.pops.iter_mut().rev().take(1).for_each(|p| p.miss = true);
    }
    pub(super) fn mp_of(&self, g: &Game, i: usize) -> i32 {
        self.units[i].hero.map_or(self.units[i].mp, |p| g.s.party[p].mp)
    }
    fn set_mp(&mut self, g: &mut Game, i: usize, mp: i32) {
        match self.units[i].hero {
            Some(p) => {
                let c = &mut g.s.party[p];
                c.mp = mp.clamp(0, c.mmp);
            }
            None => self.units[i].mp = mp.max(0),
        }
    }
    /// One of a move's effects on one target.  `None`: a number that
    /// `apply` knows itself.  Else whether it did something, or already
    /// said that it didn't.
    pub(super) fn six_effect(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, f: [i32; 4], power: i32, harmed: bool) -> Option<bool> {
        let there = self.units[t].up();
        Some(match f[0] {
            9 if ab == six_control::CONTROL => {
                self.win_over(g, i, t);
                true
            }
            // A whole group of conditions at once.
            10 | 63 => {
                // 63 only takes hold of those who have a condition already
                // (Reflect???: on whom Reflect lies).
                // (Who was harmed first, or fell of it, isn't "missed".)
                if !there || f[0] == 63 && !self.units[t].has(f[3]) {
                    if !harmed {
                        self.six_miss(g, t);
                    }
                    return Some(true);
                }
                let mine = self.units[i].hero.is_some() == self.units[t].hero.is_some();
                let mut any = false;
                for c in g.d.cond_group(f[1]) {
                    if mine || !self.units[t].safe.contains(&c) && (harmed || hits(&g.d, &mut g.rng, &self.units[t], ab)) {
                        self.inflict(&g.d, t, c);
                        any = true;
                    }
                }
                if !any && !harmed {
                    self.six_miss(g, t);
                }
                true
            }
            // Draining: harm by magic (69) or by a blow (77), of HP (1) or MP
            // (2), no more than the target has and the drainer lacks; from
            // the undead it goes the other way.  13 is the drainer's part.
            69 | 77 => {
                if !there {
                    return Some(true);
                }
                if !hits(&g.d, &mut g.rng, &self.units[t], ab) {
                    self.six_miss(g, t);
                    return Some(true);
                }
                let n = if f[0] == 69 {
                    magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power)
                } else {
                    let mut by = self.units[i].clone();
                    own_power(&g.d, &mut by, ab, power);
                    physical(&g.d, &mut g.rng, &by, &self.units[t]).dmg
                };
                let undead = self.units[t].undead();
                let (from, to) = if undead { (i, t) } else { (t, i) };
                if f[1] == 2 {
                    let room = self.units[to].hero.map_or(i32::MAX, |p| g.s.party[p].mmp - g.s.party[p].mp);
                    let n = n.min(self.mp_of(g, from)).min(room).max(0);
                    let (a, b) = (self.mp_of(g, from), self.mp_of(g, to));
                    self.set_mp(g, from, a - n);
                    self.set_mp(g, to, b + n);
                    self.pop(from, format!("{n} MP"), WHITE);
                    self.pop(to, format!("{n} MP"), GREEN);
                } else {
                    let n = n.min(self.units[from].hp).min(self.units[to].mhp - self.units[to].hp).max(0);
                    self.six_harm(g, from, n);
                    self.six_heal(to, n);
                }
                true
            }
            13 => true,
            // The two rows change places.
            17 => {
                self.six_row(g, t);
                true
            }
            32 => {
                if there {
                    let n = self.six_share(g, i, t, (f[1], f[2], f[3]), power);
                    self.six_heal(t, n.max(0));
                }
                there
            }
            // A part of the target's HP, or as much as the caster has (1) or
            // lacks (6).  Bosses and those safe from instant death are spared,
            // but not from Self-Destruct.
            33 => {
                if !there {
                    return Some(true);
                }
                let u = &self.units[t];
                let spared = u.hero.is_none() && (u.boss || u.safe.contains(&KO())) && ab != 163;
                if spared || !hits(&g.d, &mut g.rng, &self.units[t], ab) {
                    self.six_miss(g, t);
                    return Some(true);
                }
                let n = self.six_share(g, i, t, (f[1], f[2], f[3]), power).clamp(0, 9999);
                self.six_harm(g, t, n);
                true
            }
            // Raise's part: HP after waking.
            34 => {
                let n = self.six_share(g, i, t, (f[1], f[2], f[3]), power).max(1);
                let u = &mut self.units[t];
                if u.hp <= 0 && !u.has(KO()) {
                    u.hp = n.min(u.mhp);
                    self.pop(t, n.to_string(), GREEN);
                }
                true
            }
            // Heartless Angel.
            56 => {
                if there {
                    self.units[t].hp = self.units[t].hp.min(f[1].max(1));
                }
                true
            }
            // Rippler: the two swap what ails and helps them.
            64 => {
                let kappa = 13;
                if !there || self.units[t].safe.contains(&kappa) || !hits(&g.d, &mut g.rng, &self.units[t], ab) {
                    self.six_miss(g, t);
                } else {
                    let part = |u: &mut Unit| -> Vec<(i32, i32)> {
                        let (go, stay) = u.cond.iter().copied().partition(|c| c.0 < 34);
                        u.cond = stay;
                        go
                    };
                    let (a, b) = (part(&mut self.units[i]), part(&mut self.units[t]));
                    self.units[i].cond.extend(b);
                    self.units[t].cond.extend(a);
                }
                true
            }
            // Humbaba's breath takes one of the party away, as long as more
            // than two stand.
            66 => {
                let up = self.heroes_open();
                if up.len() > 2 {
                    let k = up[g.rng.range(0, up.len() as i32 - 1) as usize];
                    self.six_leave(k);
                    self.story.blown.extend(self.units[k].hero.map(|p| g.s.party[p].cid));
                } else {
                    self.six_miss(g, t);
                }
                true
            }
            // A hero blown out of the fight (Snort); a foe that leaves.
            16 if f[1] == 2 || self.units[i].hero.is_none() => {
                if self.units[t].hero.is_none() && self.units[t].boss && t != i {
                    self.six_miss(g, t);
                } else if there {
                    self.six_leave(t);
                }
                true
            }
            // Handled once for the whole move (`six_once`) or elsewhere.
            19 | 20 | 38 | 43 | 46 | 54 | 70 | 71 => true,
            41 => {
                self.six_goes_on(g, i, t, f[1]);
                true
            }
            _ => return None,
        })
    }
    /// A thing whose function (46) draws the move it does: the Chainsaw's
    /// blow, or one time in four the mask that fells at once.
    pub(super) fn six_drawn(&self, g: &mut Game, fg: i32) -> Option<i32> {
        if !self.six_game {
            return None;
        }
        let grp = g.d.functions(fg).iter().find(|f| f[0] == 46)?[1];
        let t = g.d.t("ability_random_group");
        let of: Vec<(i32, i32)> =
            t.ids.iter().copied().filter(|&r| t.i(r, "group_id") == grp).map(|r| (t.i(r, "ability_id"), t.i(r, "invocation_rate"))).collect();
        let mut roll = g.rng.range(0, of.iter().map(|o| o.1).sum::<i32>() - 1);
        of.into_iter()
            .find(|o| {
                roll -= o.1;
                roll < 0
            })
            .map(|o| o.0)
    }
    fn six_leave(&mut self, t: usize) {
        self.units[t].gone = true;
        self.units[t].away = self.units[t].hero.is_some();
    }
    /// A move that shows no name and no numbers: a scene's (type 35) or a
    /// monster's line (34, its name is the line).
    pub(super) fn six_quiet(&mut self, g: &mut Game, i: usize, ab: i32, targets: &[usize]) {
        let fg = g.d.i("ability", ab, "battle_function_group_id");
        for f in g.d.functions(fg) {
            for &t in targets {
                match f[0] {
                    9 if matches!(f[1], 67 | 84) => self.dive(t, f[1], true),
                    11 if matches!(f[1], 67 | 84) => self.dive(t, f[1], false),
                    9 => self.inflict(&g.d, t, f[1]),
                    11 => self.units[t].cond.retain(|c| c.0 != f[1]),
                    10 => {
                        for c in g.d.cond_group(f[1]) {
                            self.inflict(&g.d, t, c);
                        }
                    }
                    12 => {
                        let l = g.d.cond_group(f[1]);
                        self.units[t].cond.retain(|c| !l.contains(&c.0));
                    }
                    _ => {
                        self.six_effect(g, i, t, ab, f, g.d.i("ability", ab, "standard_value"), false);
                    }
                }
            }
        }
        self.six_once(g, i, ab, fg, targets);
    }
    /// What a move does once, whoever it is aimed at.
    pub(super) fn six_once(&mut self, g: &mut Game, i: usize, ab: i32, fg: i32, targets: &[usize]) {
        let fs = g.d.functions(fg);
        for f in &fs {
            match f[0] {
                20 => self.six_call(g, i, f[1], f[2], f[3] == 1),
                70 => {
                    for (m, p) in CALLED[(f[1] - 1).clamp(0, 2) as usize] {
                        self.six_call(g, i, m, p, false);
                    }
                }
                // On the one who acts: 5 falls with it, 62 as well.
                38 if f[3] == 1 => self.units[i].cond.retain(|c| c.0 != f[1]),
                38 if matches!(f[1], 5 | 62) => {
                    self.units[i].hp = 0;
                    self.units[i].cond = vec![(KO(), 0)];
                }
                38 if matches!(f[1], 66 | 69 | 28 | 45) => {}
                38 => self.inflict(&g.d, i, f[1]),
                _ => {}
            }
        }
        let prog = g.d.s("ability", ab, "process_prog").to_string();
        let [a, b, c] = ["data_a", "data_b", "data_c"].map(|n| g.d.i("ability", ab, n));
        let var = |k: i32| k.clamp(0, 15) as usize;
        let own = &mut self.units[i].ai_vars;
        match prog.as_str() {
            // The monsters' own counters, which their scripts look at.
            "ADD_VARIABLE_CALC" => own[var(b)] += c,
            "SET_VARIABLE_CALC" => own[var(b)] = c,
            "ADD_VARIABLE_CALC_TWO_DIMENTIONAL" => {
                own[var(a)] += c;
                own[var(b)] += c;
            }
            "CRANE_BATTLE_VARIABLE_CALC" => own[3] += 1,
            "VARGAS_BATTLE_VARIABLE_CALC" => own[2] += 1,
            "IFRIT_SHIVA_BATTLE_VARIABLE_CALC" => own[4] = 0,
            // A step to the side.
            "MOVE" => {
                let (from, to) = (self.units[i].x, self.units[i].x + a);
                let mut t = 0.0;
                while t < 0.3 {
                    t += g.dt;
                    self.units[i].x = from + ((to - from) as f32 * (t / 0.3).min(1.0)) as i32;
                    self.pause(g, 0.001);
                }
            }
            "BATTLE_FORCE" => self.story.forced = 2,
            "BATTLE_FORCE_ON_SAVE" => self.story.forced = 1,
            // The targets are gone at a stroke, seen or not.
            "SM_ERASER" => {
                // Meant for a whole side, it finds those out of sight too.
                let all: Vec<usize> = if targets.len() > 1 || matches!(g.d.i("ability", ab, "battle_renge_id"), 2 | 12) {
                    self.foes().filter(|&k| self.units[k].hero.is_some() == self.units[i].hero.is_some()).collect()
                } else {
                    targets.to_vec()
                };
                for t in all {
                    self.units[t].hidden = false;
                    self.units[t].hp = 0;
                    if !self.units[t].has(KO()) {
                        self.units[t].cond.push((KO(), 0));
                    }
                }
            }
            "ATB_CHANGE" => {
                for &t in targets {
                    if let Some(v) = self.atb.get_mut(t) {
                        *v = a.clamp(0, 100) as f32 / 100.0;
                    }
                }
            }
            // One element hurts from now on, another heals, the rest do
            // nothing.
            "BARRIERCHANGE" => {
                let mut left: Vec<i32> = (1..=8).collect();
                let w = left.remove(g.rng.range(0, 7) as usize);
                let h = left.remove(g.rng.range(0, 6) as usize);
                let u = &mut self.units[i];
                (u.weak, u.absorb, u.null) = (vec![w], vec![h], left);
                u.resist.clear();
            }
            // Those it had taken in are let go.
            "THROW_PLAYER" => {
                own[3] = 0;
                own[4] = 0;
                for k in self.heroes().collect::<Vec<_>>() {
                    self.units[k].cond.retain(|c| c.0 != GRIPPED);
                }
            }
            "SM_RAGNAROK" | "SM_RAGNAROK_ITEM" => {
                if let Some(&t) = targets.first() {
                    self.six_ragnarok(g, t, g.d.s("ability", ab, "process_prog") == "SM_RAGNAROK_ITEM");
                }
            }
            // Tapir: who sleeps is healed whole, a zombie by an eighth, and
            // both lose what ails them (`UniqueExection`).
            "BAKU" => {
                for &t in targets {
                    let u = &self.units[t];
                    if !u.up() || !u.has(SLEEP()) && !u.has(ZOMBIE) {
                        continue;
                    }
                    let n = if u.has(SLEEP()) { 9999 } else { u.mhp / 8 };
                    let l = g.d.cond_group(410);
                    self.units[t].cond.retain(|c| !l.contains(&c.0));
                    self.six_heal(t, n);
                }
            }
            "GOLEM" => self.golem = self.units[i].hp,
            // One more element that harms nobody.
            "ForceField" => {
                let left: Vec<i32> = (1..=8).filter(|e| !self.warded.contains(e)).collect();
                if !left.is_empty() {
                    self.warded.push(left[g.rng.range(0, left.len() as i32 - 1) as usize]);
                }
            }
            "DRAGON" => {
                // HP and MP of a foe for the whole of the dragoon's own
                // reckoning: as Drain and Osmose at once.
                for &t in targets {
                    for kind in [1, 2] {
                        self.six_effect(g, i, t, ab, [69, kind, 0, 0], g.d.i("ability", ab, "standard_value"), false);
                    }
                }
            }
            _ => {}
        }
        // Moves that lead on to others.
        for f in &fs {
            let next: &[i32] = match f[0] {
                71 => &f[1..4],
                54 => &f[2..3],
                _ => &[],
            };
            for &n in next.iter().filter(|&&n| n > 0 && n != ab) {
                if self.units[i].up() {
                    let mut t = targets.first().copied().unwrap_or(i);
                    if g.d.s("ability", ab, "process_prog") == "USE_HAMON_TARGET_HEIST_PLAYER" && n == RIPPLER {
                        // Only at someone with Haste, any of them.
                        let quick: Vec<usize> = self.heroes_up().into_iter().filter(|&h| self.cond_like(&g.d, h, six_time::HASTE_T).is_some()).collect();
                        if quick.is_empty() {
                            continue;
                        }
                        t = quick[g.rng.range(0, quick.len() as i32 - 1) as usize];
                    }
                    self.cast(g, i, n, t, None);
                }
            }
        }
    }
    /// A foe called into the fight: to its place of the nine, or the first
    /// one free.  Who lies there makes room.
    fn six_call(&mut self, g: &mut Game, by: usize, monster: i32, place: i32, same_hp: bool) {
        let taken = |b: &Battle, p: i32| b.foes().any(|k| b.units[k].place == p - 1 && b.units[k].up() && !b.units[k].hidden);
        let place = if place == 0 { (1..=9).find(|&p| !taken(self, p)).unwrap_or(0) } else { place };
        if place == 0 || taken(self, place) {
            return;
        }
        for k in self.foes().collect::<Vec<_>>() {
            if self.units[k].place == place - 1 {
                self.units[k].gone = true;
                self.units[k].place = -1;
            }
        }
        self.add_foe(g, monster, place);
        if same_hp {
            let hp = self.units[by].hp;
            if let Some(u) = self.units.last_mut() {
                u.hp = hp.min(u.mhp);
            }
        }
    }
    /// The routines that hurt or help each target (`process_prog`).
    pub(super) fn six_routine(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, power: i32) -> bool {
        let prog = g.d.s("ability", ab, "process_prog").to_string();
        let foes = if self.units[i].hero.is_some() { self.foes_up().len() } else { self.heroes_up().len() }.max(1) as i32;
        let n = match prog.as_str() {
            // 1000 Needles.
            "FixedDamage" => 1000 * power.max(1),
            // Traveler: steps ÷ 32.
            "WALK_COUNT" => g.s.steps / power.max(1),
            // Gil Toss: level × 30 gil thrown, or all there is, and twice
            // that in harm, shared (`HitCalcGilThrow`).
            "GIL_THROW" => {
                let spent = self.hurled.unwrap_or_else(|| self.hurl_gil(g, i));
                self.hurled = Some(spent);
                if spent <= 0 {
                    self.six_miss(g, t);
                    return true;
                }
                (spent * 2 / self.aims).max(1)
            }
            // The target's level × 80, shared by all it hits, and its
            // element is asked about.
            "FLARE_STAR" => {
                let n = self.units[t].lv.max(1) * 80 / foes;
                let el = g.d.i("ability", ab, "attribute_id");
                let u = &self.units[t];
                if u.null.contains(&el) {
                    0
                } else if u.weak.contains(&el) {
                    n * 2
                } else if u.wards(&g.d).contains(&el) {
                    n / 2
                } else {
                    n
                }
            }
            // Chakra: Sabin's HP, shared by the others.
            "CHAKRA" => {
                let others = (self.heroes().filter(|&k| !self.units[k].gone).count() as i32 - 1).max(1);
                if t != i {
                    let n = self.units[i].hp / others;
                    self.six_heal(t, n);
                }
                return true;
            }
            // Level down to half.
            "DISCHORD" => {
                if hits(&g.d, &mut g.rng, &self.units[t], ab) {
                    self.units[t].lv = (self.units[t].lv / 2).max(1);
                } else {
                    self.six_miss(g, t);
                }
                return true;
            }
            // Overcast: who falls gets up as undead.
            "GAST_SMOKE" => {
                self.inflict(&g.d, t, 34);
                return true;
            }
            // The others are the whole move's (`six_once`).
            _ => return true,
        };
        if n <= 0 {
            self.six_miss(g, t);
        } else {
            self.six_harm(g, t, n.min(9999));
        }
        true
    }
    /// Whether an attack that asks for a level finds it (Lv. 3/4/5; Lv. ?
    /// Holy takes the last digit of the gil, and misses on 0).
    pub(super) fn six_level(&self, g: &Game, t: usize, ab: i32) -> bool {
        let n = match g.d.s("ability", ab, "process_prog") {
            "LEVEL_RANDOM_HOLY" => g.s.gil % 10,
            p => match p.strip_prefix("LEVEL").and_then(|n| n.parse::<i32>().ok()) {
                Some(n) => n,
                None => return true,
            },
        };
        n > 0 && self.units[t].lv.max(1) % n == 0
    }
    /// The gil thrown, taken from who throws it.
    fn hurl_gil(&mut self, g: &mut Game, i: usize) -> i32 {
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
