//! What an ability does to whom it reaches: one function for each of the games'
//! functions (`battle_function`).
use super::*;

/// What came of one effect of a move on one target.
pub(super) enum Did {
    Yes,
    No,
    /// Nor does what follows it apply.
    NoMore,
    /// It is over, and has been told.
    Enough,
}

impl Battle {
    /// Applies a spell's or an item's effects to one target.
    pub(super) fn apply(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, fg: i32, power: i32) {
        let mut done = false;
        // FFVI's Lv. 3/4/5 Lore only reach those whose level is a multiple
        // of it (`process_prog` LEVEL3, LEVEL4, LEVEL5).
        if g.d.ways.battle == Rules::Six && !self.six_level(g, t, ab) {
            self.miss(g, t);
            return;
        }
        // (FFVI: some that don't strike wake as blows do)
        let before = (self.rules == Rules::Six && !g.d.functions(fg).iter().any(|f| f[0] == 2))
            .then(|| (self.units[t].hp, self.units[t].cond.clone(), self.mp_of(g, t)));
        for f in g.d.functions(fg) {
            if g.d.ways.battle == Rules::Six {
                let harmed = before.as_ref().is_some_and(|b| self.units[t].hp < b.0);
                if let Some(did) = self.six_effect(g, i, t, ab, f, power, harmed) {
                    done |= did;
                    continue;
                }
            }
            let did = match f[0] {
                50 => self.effect_tell(g, t, f),
                1 => self.effect_cure(g, i, t, ab, f, power, done),
                3 | 78 => self.effect_harm(g, i, t, ab, f, power),
                6 => self.effect_slow_down(t),
                9 if g.d.ways.battle == Rules::Six && f[1] == UNSEEN => self.effect_hide(t),
                11 if g.d.ways.battle == Rules::Six && f[1] == UNSEEN => self.effect_show(t),
                9 if g.d.ways.battle == Rules::Six
                    && f[1] == KO()
                    && self.units[t].up()
                    && self.units[t].undead()
                    && !g.d.s("ability", ab, "process_prog").starts_with("LEVEL") =>
                {
                    self.effect_life_to_undead(t)
                }
                11 | 12
                    if g.d.ways.battle == Rules::Six
                        && self.units[t].up()
                        && self.units[t].undead()
                        && (f[1] == KO() || f[0] == 12 && g.d.cond_group(f[1]).contains(&KO())) =>
                {
                    self.effect_wake_undead(g, t)
                }
                9 => {
                    // FFVI: a move that harmed has hit; its condition isn't rolled again,
                    // and who is safe from that one, or fell, isn't "missed".
                    let hit = before.as_ref().is_some_and(|b| self.units[t].hp < b.0);
                    let safe = !self.units[t].up() || self.units[t].safe.contains(&f[1]);
                    match hit {
                        true if safe => Did::Yes,
                        _ => self.effect_afflict(g, i, t, ab, f, hit),
                    }
                }
                11 => self.effect_wake(t, f),
                12 => self.effect_heal_group(g, t, f),
                2 if g.d.ways.battle != Rules::One => self.effect_strike(g, i, t, ab, power),
                23 if g.d.ways.battle != Rules::One => self.effect_own_routine(g, i, t, ab, power),
                23 => self.effect_first_routine(g, t, ab),
                16 if self.units[i].hero.is_none() && self.units[t].hero.is_none() => self.effect_flee(t),
                27 => self.effect_frighten(g, t, ab),
                _ => Did::No,
            };
            match did {
                Did::Yes => done = true,
                Did::No => {}
                Did::NoMore => break,
                Did::Enough => return,
            }
        }
        if let Some((hp, cond, mp)) = before {
            let landed = (hp, mp) != (self.units[t].hp, self.mp_of(g, t)) || cond != self.units[t].cond;
            let held: Vec<i32> = cond.iter().map(|c| c.0).collect();
            let fire = move_i(&g.d, ab, "attribute_id") == six_states::FIRE;
            if six_states::as_a_blow(&g.d, ab) {
                self.six_struck_of(g, t, (landed, fire), &held);
            } else if landed && fire {
                self.six_warmed(g, t);
            }
        }
        if !done && self.rules == Rules::Six {
            self.miss(g, t);
        } else if !done {
            self.pop(t, g.d.sys(17).to_string(), GREY);
        }
    }
    /// What a scan tells.
    pub(super) fn effect_tell(&mut self, g: &mut Game, t: usize, f: [i32; 4]) -> Did {
        self.scan(g, t, f[1] == 1, f[2]);
        Did::Yes
    }
    /// Gives back HP, or charges (FFI, FFIII).
    pub(super) fn effect_cure(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, f: [i32; 4], power: i32, done: bool) -> Did {
        if f[2] == 20 {
            if let Some(h) = self.units[t].hero {
                let c = &mut g.s.party[h];
                for l in 0..8 {
                    if power >= 999 || c.charges[l] < c.max_charges[l] {
                        c.charges[l] = (c.charges[l] + power).min(c.max_charges[l]);
                    }
                }
                return Did::Yes;
            }
            return Did::No;
        }
        if self.units[t].has(STONE()) || (self.units[t].hp <= 0 && !done) {
            return Did::No;
        }
        let n = if f[1] == 1 {
            power
        } else if g.d.ways.battle == Rules::Six {
            six_magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power, false, self.shared)
        } else if g.d.ways.battle == Rules::Five {
            five_magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power, false)
        } else {
            heal_amount(&mut g.rng, self.units[i].int, power, f[3], self.units[t].luck)
        };
        let n = if f[1] == 1 || g.d.ways.battle == Rules::Six { n } else { self.share(n) };
        if g.d.ways.battle == Rules::Six && self.units[t].undead() {
            self.hurt(t, n);
            self.units[t].blink = 0.35;
            self.pop(t, n.to_string(), WHITE);
            if !self.units[t].up() && self.units[t].hero.is_none() {
                self.own_death(g, t);
            }
            return Did::Yes;
        }
        let u = &mut self.units[t];
        let was = u.hp;
        u.hp = (u.hp + n).min(u.mhp);
        let got = u.hp - was;
        self.pop(t, got.to_string(), GREEN);
        Did::Yes
    }
    /// Hurts by magic.
    pub(super) fn effect_harm(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, f: [i32; 4], power: i32) -> Did {
        if g.d.ways.battle == Rules::Six && !six_moves::hits(&g.d, &mut g.rng, &self.units[t], ab) {
            self.miss(g, t);
            return Did::Enough;
        }
        let n = if g.d.ways.battle == Rules::Six {
            six_magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power, true, self.shared)
        } else {
            self.share(magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power))
        };
        if g.d.ways.battle == Rules::Six && f[1] == 2 {
            // Rasp: its MP go instead.
            self.six_harm_mp(g, t, n);
            return Did::Yes;
        }
        // Holy light only harms the undead and were-creatures it names.
        let only_undead = move_i(&g.d, ab, "attribute_id") == 9 && self.units[t].hero.is_none() && !self.units[t].weak.contains(&9);
        if only_undead {
            self.pop(t, g.d.sys(17).to_string(), GREY);
            return Did::Yes;
        }
        let el = move_i(&g.d, ab, "attribute_id");
        if el > 0 && self.units[t].absorb.contains(&el) {
            // The whole amount shows, whatever was missing (the
            // original: 1145 on Kefka with 10 HP).
            let u = &mut self.units[t];
            u.hp = (u.hp + n).min(u.mhp);
            self.pop(t, n.to_string(), GREEN);
            return Did::Yes;
        }
        if el > 0 && (self.units[t].null.contains(&el) || self.warded.contains(&el)) {
            self.miss(g, t);
            return Did::Yes;
        }
        self.hurt(t, n);
        self.units[t].blink = 0.35;
        self.pop(t, n.to_string(), WHITE);
        if !self.units[t].up() && self.units[t].hero.is_none() {
            self.own_death(g, t);
        }
        Did::Yes
    }
    /// Lowers evasion.
    pub(super) fn effect_slow_down(&mut self, t: usize) -> Did {
        self.units[t].st.eva = (self.units[t].st.eva - 20).max(0);
        Did::Yes
    }
    /// FFVI: gone from sight.
    pub(super) fn effect_hide(&mut self, t: usize) -> Did {
        let u = &mut self.units[t];
        u.hidden = true;
        if !u.has(UNSEEN) {
            u.cond.push((UNSEEN, 0));
        }
        Did::Yes
    }
    /// FFVI: back in sight.
    pub(super) fn effect_show(&mut self, t: usize) -> Did {
        let u = &mut self.units[t];
        u.hidden = false;
        u.cond.retain(|c| c.0 != UNSEEN);
        Did::Yes
    }
    /// Death gives the undead all their life back; what wakes the
    /// fallen fells them.
    pub(super) fn effect_life_to_undead(&mut self, t: usize) -> Did {
        let u = &mut self.units[t];
        let n = u.mhp - u.hp;
        u.hp = u.mhp;
        self.pop(t, n.to_string(), GREEN);
        Did::Yes
    }
    /// What wakes the fallen fells the undead.
    pub(super) fn effect_wake_undead(&mut self, g: &mut Game, t: usize) -> Did {
        if self.units[t].safe.contains(&KO()) {
            self.miss(g, t);
        } else {
            self.inflict(&g.d, t, KO());
            if self.units[t].hero.is_none() {
                self.own_death(g, t);
            }
        }
        Did::Enough
    }
    /// Puts a condition on.
    pub(super) fn effect_afflict(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, f: [i32; 4], hit: bool) -> Did {
        let c = f[1];
        // (FFVI's machines and its moves on all foes aren't named
        // harmful by their range: there the sides tell)
        let good = if g.d.ways.battle == Rules::Six { self.units[i].hero.is_some() == self.units[t].hero.is_some() } else { helpful(&g.d, ab) || ab == 0 };
        if good || hit || afflicts(&g.d, &mut g.rng, &self.units[t], ab, c) {
            if self.units[t].up() {
                self.inflict(&g.d, t, c);
                if !good {
                    self.name_condition(g, t, c);
                }
            }
        } else {
            self.miss(g, t);
        }
        Did::Yes
    }
    /// Takes a condition off.
    pub(super) fn effect_wake(&mut self, t: usize, f: [i32; 4]) -> Did {
        let u = &mut self.units[t];
        if u.lost {
            return Did::NoMore;
        }
        let had = u.has(f[1]);
        u.cond.retain(|c| c.0 != f[1]);
        if f[1] == KO() && had {
            u.hp = 0;
            Did::Yes
        } else if f[1] == KO() {
            // Nobody to wake: the cure after it does not apply either.
            Did::NoMore
        } else if had {
            Did::Yes
        } else {
            Did::No
        }
    }
    /// Takes a group of conditions off.
    pub(super) fn effect_heal_group(&mut self, g: &mut Game, t: usize, f: [i32; 4]) -> Did {
        if self.units[t].lost {
            return Did::NoMore;
        }
        let l = g.d.cond_group(f[1]);
        // (FFVI: who stands and has none of them is missed, `RecoveryConditionMultiFunction.Calc`)
        if self.rules == Rules::Six && self.units[t].up() && !self.units[t].cond.iter().any(|c| l.contains(&c.0)) {
            return if l.contains(&KO()) { Did::NoMore } else { Did::No };
        }
        self.units[t].cond.retain(|c| !l.contains(&c.0));
        Did::Yes
    }
    /// FFII to FFVI: a blow (the Guard's "Critical"), made
    /// stronger by the ability's own routine ("multiply" by
    /// data_a percent).
    pub(super) fn effect_strike(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, power: i32) -> Did {
        if self.units[t].has(STONE()) || !self.units[t].up() {
            return Did::No;
        }
        let mut by = self.units[i].clone();
        if g.d.ways.battle == Rules::Six {
            six_moves::own_power(&g.d, &mut by, ab, power);
        }
        let mut h = physical(&g.d, &mut g.rng, &by, &self.units[t]);
        if g.d.ways.battle == Rules::Six && h.hits > 0 && self.dog_blocks(g, i, t) {
            h.hits = 0;
        }
        if six_states::as_a_blow(&g.d, ab) {
            self.six_struck(g, t, &h);
        } else if self.rules == Rules::Six && h.hits > 0 && h.fire {
            self.six_warmed(g, t);
        }
        if h.hits == 0 {
            self.miss(g, t);
        } else {
            let pct = if g.d.s("ability", ab, "process_prog") == "multiply" { g.d.i("ability", ab, "data_a").max(1) } else { 100 };
            let n = (h.dmg * pct / 100).clamp(if g.d.ways.battle == Rules::Six { -9999 } else { 1 }, 9999);
            self.hurt(t, n);
            self.units[t].blink = 0.35;
            if n < 0 {
                self.pop(t, (-n).to_string(), GREEN)
            } else {
                self.pop(t, n.to_string(), WHITE)
            }
            if !self.units[t].up() && self.units[t].hero.is_none() {
                self.own_death(g, t);
            }
        }
        Did::Yes
    }
    /// There the ability's own routine (process_prog). FFVI's
    /// always comes with an effect of its own ("multiply" is done
    /// with the blow above). For FFII to FFV the routines that
    /// hurt or heal (FFV's spells: ELEMENT_DAMAGE, HEAL …) do so
    /// by the usual reckoning; the others are not done yet.
    pub(super) fn effect_own_routine(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, power: i32) -> Did {
        let prog = g.d.s("ability", ab, "process_prog").to_string();
        if g.d.ways.battle == Rules::Six {
            let did = self.units[t].up() && !self.units[t].has(STONE()) && self.six_routine(g, i, t, ab, power);
            return if did || self.units[t].hero.is_none() || !self.units[t].up() { Did::Yes } else { Did::No };
        }
        if self.units[t].has(STONE()) {
            return Did::No;
        }
        if prog.contains("HEAL") && self.units[t].up() {
            let n = heal_amount(&mut g.rng, self.units[i].int, power.max(1), 1, self.units[t].luck);
            let u = &mut self.units[t];
            let was = u.hp;
            u.hp = (u.hp + n).min(u.mhp);
            let got = u.hp - was;
            self.pop(t, got.to_string(), GREEN);
            return Did::Yes;
        } else if (prog.contains("DAMAGE") || prog.starts_with("BREATH") || prog == "MONSTER2" || prog == "MGC_PHY_ATTACK") && self.units[t].up() {
            let n = self.share(magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power.max(1)));
            self.hurt(t, n);
            self.units[t].blink = 0.35;
            self.pop(t, n.to_string(), WHITE);
            if !self.units[t].up() && self.units[t].hero.is_none() {
                self.own_death(g, t);
            }
            return Did::Yes;
        }
        Did::No
    }
    /// FFI's moves with a routine of their own.
    pub(super) fn effect_first_routine(&mut self, g: &mut Game, t: usize, ab: i32) -> Did {
        let el = g.d.i("ability", ab, "attribute_id");
        let warded = el > 0 && self.units[t].wards(&g.d).contains(&el);
        if ab == 64 {
            self.units[t].resist.clear();
            self.units[t].safe.clear();
            self.units[t].cond.retain(|c| c.0 < 12);
            return Did::Yes;
        } else if !warded && self.units[t].hp <= 300 {
            let c = match ab {
                52 => PARALYSIS(),
                60 => DARK(),
                _ => KO(),
            };
            self.inflict(&g.d, t, c);
            self.name_condition(g, t, c);
            return Did::Yes;
        }
        Did::No
    }
    /// A foe's own flight (the merchant without his clothes);
    /// the party's is Teleport's, elsewhere.
    pub(super) fn effect_flee(&mut self, t: usize) -> Did {
        self.units[t].gone = true;
        Did::Yes
    }
    /// Fear: foes run.
    pub(super) fn effect_frighten(&mut self, g: &mut Game, t: usize, ab: i32) -> Did {
        // Fear: foes run.
        if afflicts(&g.d, &mut g.rng, &self.units[t], ab, 0) && !self.units[t].boss {
            self.units[t].gone = true;
            return Did::Yes;
        }
        Did::No
    }
}
