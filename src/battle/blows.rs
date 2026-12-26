//! Carrying out blows, spells and things, and what they leave behind.
use super::*;

impl Battle {
    /// "MISS" over someone.
    pub(super) fn miss(&mut self, g: &Game, i: usize) {
        self.pop(i, g.d.sys(40).to_string(), GREY);
        self.pops.iter_mut().rev().take(1).for_each(|p| p.miss = true);
    }
    pub(super) fn pop(&mut self, i: usize, text: String, color: u32) {
        self.units[i].fall.number = 0.0;
        let u = &self.units[i];
        // (FFVI's "Miss" is as white as its numbers)
        let color = if self.six_game && color == GREY { WHITE } else { color };
        self.pops.push(Pop { miss: false, text, color, x: u.x, y: u.y - u.h / 2, t: 0.0 });
    }
    /// Plays an effect from `by` onto `at` and waits for it to end.
    pub(super) fn effect(&mut self, g: &mut Game, fx_id: i32, by: usize, at: &[usize]) {
        g.se(g.d.i("battle_effect_asset", fx_id, "se_asset_id"));
        let Some(e) = g.effect(fx_id) else { return };
        let spots: Vec<(usize, fx::Spot)> = at.iter().map(|&i| (i, self.spot(&g.d, i))).collect();
        let reverse = self.units[by].hero.is_none() != self.units[by].turn;
        let show = fx::Show::new(e, (by, self.caster_spot(&g.d, by)), &spots, reverse, g.frame as u32 + 1);
        // FFVI's heroes jump, dash and pose as their moves say.
        let acts = self.six_game && self.mech.is_none() && self.units[by].hero.is_some();
        let was = if acts { self.six_begin(by, at, fx_id, g) } else { vec![] };
        // Some go on with a second sound once they arrive.
        let mut second = Some(g.d.i("battle_effect_asset", fx_id, "se_asset_id_2")).filter(|s| *s > 0);
        let arrives = show.arrives();
        self.show = Some(show);
        while let Some(t) = self.show.as_ref().map(|s| s.t) {
            if t >= arrives {
                if let Some(s) = second.take() {
                    g.se(s);
                }
            }
            self.pause(g, 0.001);
        }
        self.six_finish(g, was);
    }
    /// FFVI's Steal (`CalcExecuteFF6.StealExecution`, `BattleFunction52FF6`):
    /// (50 + own level - the target's) x 100 / 99, twice that with the
    /// Thief's Bracer, against 0-100. Then the second thing 32 times in 256
    /// if there is one, else the first. After that the monster has nothing
    /// more, even if the bag was full. Mug strikes first and must hit.
    pub(super) fn steal(&mut self, g: &mut Game, i: usize, t: usize, mug: bool) {
        let Some(t) = self.stands_in(t) else { return };
        let leaps = self.six_game && self.mech.is_none();
        if mug {
            self.attack(g, i, t);
            if !self.landed {
                return;
            }
        } else if leaps {
            // (a leap to the foe and back: the log of tests/cases/ff6/do-steal)
            self.wait(g, 0.23);
            self.effect(g, g.d.i("ability", 8, "battle_effect_asset_id"), i, &[t]);
        } else {
            self.step_out(g, i, true);
        }
        let m = self.units[t].monster;
        let (first, second) = if self.units[t].robbed { (0, 0) } else { (g.d.i("monster", m, "steal_content_id1"), g.d.i("monster", m, "steal_content_id2")) };
        let text = if first <= 0 && second <= 0 {
            g.d.msg("MSG_SYSTEM_002").to_string()
        } else {
            let mut chance = (self.units[i].lv + 50 - self.units[t].lv) * 100;
            if self.units[i].hero.is_some_and(|h| g.s.party[h].wears(&g.d, crate::rules::relic::THIEFS_BRACER) > 0) {
                chance *= 2;
            }
            let won = g.rng.range(0, 100) * 99 < chance;
            let got = match won {
                true if second > 0 && g.rng.range(0, 255) < 32 => second,
                true => first,
                false => 0,
            };
            self.units[t].robbed |= got > 0;
            if got > 0 && g.s.give(got, 1) {
                g.d.msg("MSG_SYSTEM_004").replace("(ITEM_N)", &g.d.plain_name(got))
            } else {
                g.d.msg("MSG_SYSTEM_003").to_string()
            }
        };
        self.banner = text;
        self.pause(g, 1.0);
        self.banner.clear();
        if !mug && !leaps {
            self.step_out(g, i, false);
        }
    }
    pub(super) fn hurt(&mut self, i: usize, n: i32) {
        if self.six_game {
            return self.six_hurt(i, n);
        }
        let u = &mut self.units[i];
        u.hp = (u.hp - n).clamp(0, u.mhp.max(u.hp));
        if u.hp == 0 {
            u.cond.clear();
            u.fell = true;
            u.cond.push((KO(), 0));
        } else if n > 0 {
            u.cond.retain(|c| c.0 != SLEEP() && c.0 != CONFUSE());
        }
    }
    pub(super) fn inflict(&mut self, d: &Data, i: usize, c: i32) {
        if self.six_game {
            return self.six_inflict(d, i, c);
        }
        let u = &mut self.units[i];
        if !u.has(c) {
            let kind = |k: i32| d.i("condition", k, "condition_type");
            // What one already is keeps some out (`condition_group_id`).
            if c != KO() && u.cond.iter().any(|k| d.cond_group(d.i("condition", k.0, "condition_group_id")).contains(&c)) {
                return;
            }
            // Haste and slow undo one another.
            match (d.game, kind(c)) {
                (1, 15) => u.cond.retain(|k| k.0 != 16 && k.0 != 17),
                (1, 16 | 105) if u.has(15) => {
                    u.cond.retain(|k| k.0 != 15);
                    return;
                }
                (5, 15) => u.cond.retain(|k| kind(k.0) != 16),
                (5, 16) => u.cond.retain(|k| kind(k.0) != 15),
                _ => {}
            }
            u.fell |= c == KO();
            u.cond.push((c, 0));
        } else if d.game <= 2 && matches!(c, 19..=22 | 12..=14) && u.cond.iter().filter(|k| k.0 == c).count() < 4 {
            u.cond.push((c, 0));
        }
        if d.game == 1 && c == 30 {
            u.mhp += 200;
            u.hp += 200;
        }
        if c == KO() || (c == STONE() && u.hero.is_none()) {
            u.hp = 0;
            u.cond = vec![(KO(), 0)];
        }
    }
    /// A blow's outcome on `t`: a miss, or the damage shown.
    pub(super) fn land(&mut self, g: &mut Game, t: usize, hits: i32, dmg: i32) {
        if hits == 0 {
            self.miss(g, t);
        } else {
            self.hurt(t, dmg);
            self.units[t].blink = 0.35;
            if dmg < 0 { self.pop(t, (-dmg).to_string(), GREEN) } else { self.pop(t, dmg.to_string(), WHITE) }
            if !self.units[t].up() && self.units[t].hero.is_none() {
                self.own_death(g, t);
            }
        }
        self.wait(g, POP_SECS);
    }
    /// An item or machine used on its target(s): all foes for ranges that
    /// reach them all (FFVI's Bioblaster, Auto Crossbow).  `spend` takes one
    /// from the bag first (Throw's scrolls); a tool is kept.
    pub(super) fn use_thing(&mut self, g: &mut Game, i: usize, content: i32, target: usize, spend: bool) {
        let Kind::Item(it) = g.d.kind(content) else { return };
        if spend && !g.s.take(content, 1) {
            return;
        }
        let targets = self.reach(&mut g.rng, i, g.d.i("item", it, "battle_renge_id"), target);
        if targets.is_empty() {
            return;
        }
        // (a machine moves its user itself: do-tools)
        let tool = self.six_game && self.mech.is_none() && g.d.i("item", it, "machine_flag") == 1;
        if tool {
            self.wait(g, 0.23);
        } else {
            self.step_out(g, i, true);
        }
        self.banner = g.d.plain_name(content);
        self.units[i].pose = if tool { "Default_00" } else { "Win_00" };
        let (mut fx, mut fg, mut v) = (g.d.i("item", it, "battle_effect_asset_id"), g.d.i("item", it, "battle_function_group_id"), g.d.i("item", it, "standard_value"));
        let mut own = if g.d.game == 6 { -it } else { 0 };
        if let Some(ab) = self.six_drawn(g, fg) {
            let a = |col| g.d.i("ability", ab, col);
            (own, fx, fg, v) = (ab, a("battle_effect_asset_id"), a("battle_function_group_id"), a("standard_value"));
        }
        self.effect(g, fx, i, &targets);
        self.shared = g.d.game == 6 && targets.len() > 1;
        for &t in &targets {
            self.apply(g, i, t, own, fg, v);
        }
        self.shared = false;
        self.units[i].pose = "Default_00";
        self.pause(g, 0.6);
        self.banner.clear();
        if !tool {
            self.step_out(g, i, false);
        }
    }
    pub(super) fn attack(&mut self, g: &mut Game, i: usize, t: usize) {
        let Some(t) = self.stands_in(t) else { return };
        self.aim = self.units[t].hero.is_none().then_some(t);
        // FFVI's heroes hop at their foe and back (six_poses.rs).
        let hops = self.six_game && self.mech.is_none() && self.units[i].hero.is_some();
        if !hops {
            self.step_out(g, i, true);
        }
        let mut h = physical(&g.d, &mut g.rng, &self.units[i], &self.units[t]);
        // Shadow's dog keeps off half the blows (`WildFangConditionFunction`),
        // and may strike back (`six_answer`).
        if g.d.game == 6 && h.hits > 0 && self.dog_blocks(g, i, t) {
            (h.hits, h.dmg, h.added) = (0, 0, false);
        }
        // The Golem takes the blow.
        let kept = self.golem > 0 && self.units[t].hero.is_some() && self.units[i].hero.is_none() && h.hits > 0;
        if kept {
            self.golem = (self.golem - h.dmg).max(0);
            h.dmg = 0;
            h.added = false;
        }
        if std::env::var_os("FF1_TRACE").is_some() {
            eprintln!("  blow {} on {}: {} x{}{}", self.units[i].name, self.units[t].name, h.dmg, h.hits, if h.crit { " critical" } else { "" });
        }
        self.landed = h.hits > 0;
        self.six_struck(g, t, h.hits > 0);
        if let (Some(p), true) = (self.units[i].hero, h.mp > 0) {
            g.s.party[p].mp = (g.s.party[p].mp - h.mp).max(0);
        }
        let had = self.units[t].hp;
        let edge = if self.plain && self.landed { self.six_edge(g, i, t) } else { None };
        let mut fx_id = g.d.constant("FIGHT_DEFAULT_EFFECT_ASSET", 124);
        if let Some(k) = self.units[i].hero {
            let gear = g.s.party[k].gear[0];
            let w = match g.d.kind(gear) {
                Kind::Weapon(w) => w,
                _ => 1,
            };
            fx_id = g.d.i("weapon", w, "battle_effect_asset_id");
            let sheet = g.d.s("battle_equipment_asset", g.d.i("weapon", w, "battle_equipment_asset_id"), "asset_name").to_string();
            let sheet = if gear == 0 { None } else { g.sheets.get(&sheet) };
            // One swing for every few blows (MECHANICS.md, "Battle animation"):
            // a raised pose (0.1 s, a frame or two for later swings) and a
            // strike of 0.13 s, the weapon sweeping through its frames, with a
            // hit spark at every strike (anim logs of the original).
            // The count of blows shows over the target from the first swing.
            if h.hits > 0 && !self.six_game {
                self.struck = Some((t, h.hits));
            }
            if hops {
                self.six_strike(g, i, t, &h);
            }
            let swings = if hops { 0 } else { swing_count(self.units[i].st.hits) };
            for n in 0..swings {
                let left = gear == 0 && n % 2 == 1;
                let poses = if left { ["LeftAttack_00", "LeftAttack_01"] } else { ["RightAttack_00", "RightAttack_01"] };
                self.units[i].pose = poses[0];
                self.weapon = sheet.clone().map(|s| (i, s, 0));
                self.wait(g, if n == 0 { POSE_SECS } else { RERAISE_SECS });
                self.units[i].pose = poses[1];
                if h.hits > 0 {
                    if n == 0 && h.crit {
                        self.critical(g, fx_id, i);
                    }
                    self.spark(g, fx_id, i, t);
                }
                for f in 1..=3 {
                    self.weapon = sheet.clone().map(|s| (i, s, f));
                    self.wait(g, STRIKE_SECS / 3.0);
                }
            }
            self.weapon = None;
            self.units[i].pose = "Default_00";
            while !self.echoes.is_empty() {
                self.pause(g, 0.001);
            }
        } else {
            fx_id = g.d.i("monster", self.units[i].monster, "battle_effect_asset_id");
            // A foe stays where it is and flashes twice before it strikes; the
            // count of blows is up from the first flash.
            if h.hits > 0 && !self.six_game {
                self.struck = Some((t, h.hits));
            }
            self.units[i].glow = FLASHES as f32 * FLASH_SECS;
            self.wait(g, FLASHES as f32 * FLASH_SECS);
            if self.six_game {
                self.wait(g, six_poses::AIM_SECS);
                if h.hits == 0 {
                    self.six_guard(g, t);
                }
            }
            if h.hits > 0 {
                if h.crit {
                    self.critical(g, fx_id, i);
                }
                if self.six_game {
                    self.six_reel(g, fx_id, i, t);
                } else {
                    self.effect(g, fx_id, i, &[t]);
                }
            }
        }
        // (more blows to come: they don't wait for the number to go)
        let more = self.blow.0 + 1 < self.blow.1;
        if h.hits == 0 {
            g.se(33);
            self.miss(g, t);
            self.wait(g, if more { six_poses::NEXT_BLOW } else { 0.35 });
        } else {
            if !self.six_game {
                self.wait(g, DAMAGE_DELAY);
            }
            self.struck = None;
            if let Some(fell) = edge {
                h.dmg = if fell { self.units[t].hp } else { self.units[t].hp - self.units[t].mhp };
                h.added = false;
            }
            self.hurt(t, h.dmg);
            self.units[t].blink = 0.35;
            if self.units[t].defending {
                g.se(34);
            }
            match edge {
                Some(true) => {}
                Some(false) => self.pop(t, (-h.dmg).to_string(), GREEN),
                None if h.dmg < 0 => self.pop(t, (-h.dmg).to_string(), GREEN),
                None => self.pop(t, h.dmg.to_string(), WHITE),
            }
            // The Blood Sword gives what it takes.
            let u = &self.units[i].six;
            if self.plain && [u.arm, u.arm2][u.hand.min(1)] == BLOOD_SWORD && h.dmg > 0 {
                let n = h.dmg.min(had);
                self.units[i].hp = (self.units[i].hp + n).min(self.units[i].mhp);
                self.pop(i, n.to_string(), GREEN);
            }
            if h.added && self.units[t].up() {
                let c = self.units[i].adds;
                self.inflict(&g.d, t, c);
                self.pause(g, 0.3);
                self.name_condition(g, t, c);
            }
            if !self.units[t].up() && self.units[t].hero.is_none() {
                self.own_death(g, t);
            }
            self.wait(g, if more { six_poses::NEXT_BLOW } else { POP_SECS });
            self.banner.clear();
        }
        self.weapon = None;
        self.units[i].pose = "Default_00";
        if !hops {
            self.step_out(g, i, false);
        }
        if self.blow.0 + 1 >= self.blow.1 {
            self.wait(g, BETWEEN_SECS);
        }
    }
    /// Starts the end a foe has of its own, if it has one.
    pub(super) fn own_death(&mut self, g: &mut Game, t: usize) {
        let own = self.own_end(&g.d, t);
        if own > 0 && !self.units[t].ends {
            // (the others' end begins by itself: `falls`)
            self.units[t].ends = true;
            if !(g.d.game == 6 && self.units[t].monster == KEFKA) {
                self.fall_sound(g, g.d.constant("SOUND_WHEN_DISAPPEAR_1", 15));
            }
            self.play(g, t, own, Some(t));
        }
    }
    pub(super) fn critical(&mut self, g: &mut Game, fx_id: i32, i: usize) {
        self.flash = 0.8;
        let own = g.d.i("battle_effect_asset", fx_id, "critical_se_asset_id");
        g.se(if own > 0 { own } else if self.units[i].hero.is_some() { 31 } else { 32 });
    }
    /// Starts a hit spark on `t` without waiting for it, so the sparks of
    /// several swings overlap as in the original.
    pub(super) fn spark(&mut self, g: &mut Game, fx_id: i32, by: usize, t: usize) {
        g.se(g.d.i("battle_effect_asset", fx_id, "se_asset_id"));
        let Some(e) = g.effect(fx_id) else { return };
        let show = fx::Show::new(e, (by, self.caster_spot(&g.d, by)), &[(t, self.spot(&g.d, t))], self.units[by].hero.is_none(), g.frame as u32 + 1);
        self.echoes.push(show);
    }
    fn name_condition(&mut self, g: &Game, t: usize, c: i32) {
        let k = g.d.s("condition", c, "mes_id_name").to_string();
        let s = match cond_kind(c) {
            Some(Cond::Confuse) => g.d.sys(336).to_string(),
            Some(Cond::Stone) => g.d.sys(33).to_string(),
            _ if k != "None" => crate::data::strip(g.d.msg(&k)),
            _ => return,
        };
        self.pop(t, s, YELLOW);
    }
    pub(super) fn cast(&mut self, g: &mut Game, i: usize, ab: i32, aimed: usize, shown: Option<String>) {
        let target = aimed & !ALL;
        if std::env::var_os("FF1_TRACE").is_some() {
            let (a, b) = (&self.units[i], &self.units[target]);
            eprintln!("  move {:.1} {} (place {}, {} HP) {ab} on {} vars {:?}", self.clock, a.name, a.place + 1, a.hp, b.name, &a.ai_vars[..12]);
        }
        if g.d.game == 6 && ab == 16 {
            // Leap: off into the foes; the battle script does the rest.
            self.play(g, i, 1025, None);
            self.plays_done(g);
            self.units[i].away = true;
            self.story.leapt = true;
            return;
        }
        if g.d.game == 6 && ab == 200 {
            let (fg, power) = (g.d.i("ability", ab, "battle_function_group_id"), g.d.i("ability", ab, "standard_value"));
            return self.six_throw(g, i, target, fg, power);
        }
        if g.d.game == 6 && self.draws_another(g, i, ab, aimed) {
            // (its own counter, which the monster's script looks at, still counts)
            let fg = g.d.i("ability", ab, "battle_function_group_id");
            return self.six_once(g, i, ab, fg, &[target]);
        }
        if g.d.game == 6 && ab == six_orders::BLITZ_FAILED {
            return self.blitz_spoilt(g, i);
        }
        // FFVI's Possess: the hero and the monster (not a boss) both go.
        if g.d.game == 6 && ab == g.d.i("command", 29, "ability_id") && self.units[i].hero.is_some() {
            if self.units[target].boss || !self.units[target].up() {
                self.pop(target, g.d.sys(17).to_string(), GREY);
                return;
            }
            let hp = self.units[target].hp;
            self.land(g, target, 1, hp);
            self.units[i].gone = true;
            self.units[i].hp = 0;
            return;
        }
        let d = &g.d;
        let range = d.i("ability", ab, "battle_renge_id");
        let mine = self.units[i].hero.is_some();
        let mut targets = self.reach(&mut g.rng, i, range, aimed);
        if targets.is_empty() {
            return;
        }
        // Ultros' tentacles go for someone he knows, while they stand.
        if g.d.game == 6 && g.d.s("ability", ab, "process_prog") == "ALIVE_PLAYER_TO_USE_TAKOASHI" {
            let who = g.d.i("ability", ab, "data_c");
            if let Some(k) = self.heroes_up().into_iter().find(|&k| self.units[k].hero.and_then(|p| g.s.party.get(p)).is_some_and(|c| c.cid == who)) {
                targets = vec![k];
            }
        }
        // FFVI: a scene's move is its effect, a line is said in the banner.
        let quiet = g.d.game == 6 && matches!(g.d.i("ability", ab, "type_id"), 34 | 35);
        if quiet {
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
            self.six_quiet(g, i, ab, &targets);
            return;
        }
        let targets = self.six_reflect(g, i, ab, targets);
        if targets.is_empty() {
            return;
        }
        self.aim = (targets.len() == 1 && self.units[targets[0]].hero.is_none()).then(|| targets[0]);
        self.step_out(g, i, true);
        self.banner = shown.unwrap_or_else(|| g.d.ability_name(ab));
        // (FFVI's hold their arms up all through: tests/cases/ff6/cast-step)
        let arms = if self.six_game { ["Win_00"; 2] } else { ["SkillReady_00", "SkillReady_01"] };
        if mine {
            self.units[i].pose = arms[0];
        } else {
            self.units[i].glow = FLASHES as f32 * FLASH_SECS;
            self.wait(g, FLASHES as f32 * FLASH_SECS);
        }
        // White and black magic gather around the caster first.
        match g.d.i("ability", ab, "type_id") {
            k @ (1 | 2) => self.effect(g, k, i, &[i]),
            // (what the reels bring comes at once, the arms still up: do-slot)
            613 if mine && self.six_game => self.wait(g, 0.14),
            _ if mine && self.six_game && self.mech.is_none() => {
                self.wait(g, six_poses::ARMS_UP);
                self.units[i].pose = "Default_00";
            }
            _ => self.pause(g, 0.25),
        }
        if mine && self.units[i].pose != "Default_00" {
            self.units[i].pose = arms[1];
        }
        let vis: Vec<usize> = targets.clone();
        // A foe's spell on heroes: they stand hurt until the numbers show.
        let reel: Vec<usize> = if self.six_game && !mine { targets.iter().copied().filter(|&t| self.units[t].hero.is_some() && self.units[t].up()).collect() } else { vec![] };
        for &t in &reel {
            self.units[t].pose = "Damage_00";
        }
        self.effect(g, g.d.i("ability", ab, "battle_effect_asset_id"), i, &vis);
        let fg = g.d.i("ability", ab, "battle_function_group_id");
        let power = g.d.i("ability", ab, "standard_value");
        // The spell's name stays up until the numbers show (anim logs).
        self.wait(g, DAMAGE_DELAY);
        self.banner.clear();
        for t in reel {
            self.units[t].pose = "Default_00";
        }
        if self.six_game {
            self.units[i].pose = "Default_00";
            self.step_out(g, i, false);
        }
        self.shared = targets.len() > 1 && (g.d.game == 6 || g.d.game != 1 && matches!(range, 6 | 14 | 20 | 21));
        for &t in &targets {
            self.apply(g, i, t, ab, fg, power);
        }
        self.shared = false;
        self.wait(g, POP_SECS);
        self.units[i].pose = "Default_00";
        self.step_out(g, i, false);
        self.wait(g, BETWEEN_SECS);
        if g.d.game == 6 {
            for &t in &targets {
                self.six_spelled(g, t, ab);
            }
            self.six_once(g, i, ab, fg, &targets);
        }
    }
    /// Magic that reaches more than one does half to each: read from
    /// FFVI's code, `CalcExecuteFF6.MagicExecution` (tools don't share);
    /// estimated for FFII to FFV.
    fn share(&self, n: i32) -> i32 {
        if self.shared { (n / 2).max(1) } else { n }
    }
    /// Libra (`ScanBattleFunction`): one line after another in the banner.
    /// `sure` works on those that resist too; `what` 1 tells the HP alone
    /// (FFV's Check), 3 the level first.
    fn scan(&mut self, g: &mut Game, t: usize, sure: bool, what: i32) {
        let u = &self.units[t];
        let d = &g.d;
        let word = |key: &str| {
            let c = d.t("message_conclusion");
            c.ids.iter().find(|&&i| c.s(i, "key_name") == key).map_or("", |&i| d.msg(c.s(i, "message_id"))).to_string()
        };
        let flags = d.group("monster_flag_group", d.i("monster", u.monster, "monster_flag_group_id"), "monster_flag_id");
        let foe = u.hero.is_none() && !sure;
        let mut say = Vec::new();
        if foe && flags.contains(&1) {
            say.push(word(if d.game == 6 { "BATTLE_NO_SCAN" } else { "BATTLE_NO_EFFECT" }));
        } else {
            let hp = word("BATTLE_HP_STATUS").replace("(FC_0)", &u.hp.max(0).to_string()).replace("(FC_9)", &u.mhp.to_string());
            if d.game == 6 || what == 3 {
                say.push(word("BATTLE_LV_STATUS").replace("(LV_V)", &u.lv.to_string()));
            }
            // FFIII's great foes keep theirs to themselves (flag 14).
            let hidden = foe && flags.contains(&14);
            say.push(if hidden { word("BATTLE_HP_UNKNOWN") } else { hp });
            if d.game == 6 {
                let (mp, most) = u.hero.map_or((u.mp, d.i("monster", u.monster, "mp")), |p| (g.s.party[p].mp, g.s.party[p].mmp));
                say.push(word("BATTLE_MP_STATUS").replace("(MC_0)", &mp.to_string()).replace("(MC_9)", &most.to_string()));
            }
            if what != 1 {
                let a = d.t("attribute_group");
                let mut weak = u.weak.clone();
                weak.sort_unstable();
                weak.dedup();
                let before = say.len();
                if hidden {
                    say.push(word("BATTLE_UNKNOWN_WEAK_POINT"));
                } else {
                    say.extend(weak.iter().filter_map(|&w| a.ids.iter().find(|&&i| a.i(i, "attribute_id") == w && a.s(i, "mes_id_name").starts_with("MSG")).map(|&i| d.msg(a.s(i, "mes_id_name")).to_string())));
                }
                if say.len() == before {
                    say.push(word("BATTLE_NO_WEAK_POINT"));
                }
                for c in [402, 401, 409, 10, 34, 32, 7, 8, 12, 410, 6, 14] {
                    if d.cond_of_type(c).is_some_and(|id| u.has(id)) {
                        say.push(word(&format!("BATTLE_GRANT_CONDITION_TYPE_{c}")));
                    }
                }
            }
        }
        for line in say.into_iter().filter(|l| !l.is_empty()) {
            self.banner = g.fill_text(&line);
            self.wait(g, SCAN_SECS);
        }
        self.banner.clear();
    }
    /// Applies a spell's or an item's effects to one target.
    pub(super) fn apply(&mut self, g: &mut Game, i: usize, t: usize, ab: i32, fg: i32, power: i32) {
        let mut done = false;
        // FFVI's Lv. 3/4/5 Lore only reach those whose level is a multiple
        // of it (`process_prog` LEVEL3, LEVEL4, LEVEL5).
        if g.d.game == 6 {
            if !self.six_level(g, t, ab) {
                self.miss(g, t);
                return;
            }
        }
        for f in g.d.functions(fg) {
            if g.d.game == 6 {
                if let Some(did) = self.six_effect(g, i, t, ab, f, power) {
                    done |= did;
                    continue;
                }
            }
            match f[0] {
                50 => {
                    self.scan(g, t, f[1] == 1, f[2]);
                    done = true;
                }
                1 => {
                    if f[2] == 20 {
                        if let Some(h) = self.units[t].hero {
                            let c = &mut g.s.party[h];
                            for l in 0..8 {
                                if power >= 999 || c.charges[l] < c.max_charges[l] {
                                    c.charges[l] = (c.charges[l] + power).min(c.max_charges[l]);
                                }
                            }
                            done = true;
                        }
                        continue;
                    }
                    if self.units[t].has(STONE()) || (self.units[t].hp <= 0 && !done) {
                        continue;
                    }
                    let n = if f[1] == 1 {
                        power
                    } else if g.d.game == 6 {
                        six_magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power, false, self.shared)
                    } else if g.d.game == 5 {
                        five_magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power, false)
                    } else {
                        heal_amount(&mut g.rng, self.units[i].int, power, f[3], self.units[t].luck)
                    };
                    let n = if f[1] == 1 || g.d.game == 6 { n } else { self.share(n) };
                    if g.d.game == 6 && self.units[t].undead() {
                        self.hurt(t, n);
                        self.units[t].blink = 0.35;
                        self.pop(t, n.to_string(), WHITE);
                        if !self.units[t].up() && self.units[t].hero.is_none() {
                            self.own_death(g, t);
                        }
                        done = true;
                        continue;
                    }
                    let u = &mut self.units[t];
                    let was = u.hp;
                    u.hp = (u.hp + n).min(u.mhp);
                    let got = u.hp - was;
                    self.pop(t, got.to_string(), GREEN);
                    done = true;
                }
                3 | 78 => {
                    if g.d.game == 6 && !six_moves::hits(&g.d, &mut g.rng, &self.units[t], ab) {
                        self.miss(g, t);
                        return;
                    }
                    let n = if g.d.game == 6 {
                        six_magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power, true, self.shared)
                    } else {
                        self.share(magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power))
                    };
                    if g.d.game == 6 && f[1] == 2 {
                        // Rasp: its MP go instead.
                        self.six_harm_mp(g, t, n);
                        done = true;
                        continue;
                    }
                    // Holy light only harms the undead and were-creatures it names.
                    let only_undead = move_i(&g.d, ab, "attribute_id") == 9 && self.units[t].hero.is_none() && !self.units[t].weak.contains(&9);
                    if only_undead {
                        self.pop(t, g.d.sys(17).to_string(), GREY);
                        done = true;
                        continue;
                    }
                    let el = move_i(&g.d, ab, "attribute_id");
                    if el > 0 && self.units[t].absorb.contains(&el) {
                        // The whole amount shows, whatever was missing (the
                        // original: 1145 on Kefka with 10 HP).
                        let u = &mut self.units[t];
                        u.hp = (u.hp + n).min(u.mhp);
                        self.pop(t, n.to_string(), GREEN);
                        done = true;
                        continue;
                    }
                    if el > 0 && (self.units[t].null.contains(&el) || self.warded.contains(&el)) {
                        self.miss(g, t);
                        done = true;
                        continue;
                    }
                    self.hurt(t, n);
                    self.units[t].blink = 0.35;
                    self.pop(t, n.to_string(), WHITE);
                    if !self.units[t].up() && self.units[t].hero.is_none() {
                        self.own_death(g, t);
                    }
                    done = true;
                }
                6 => {
                    self.units[t].st.eva = (self.units[t].st.eva - 20).max(0);
                    done = true;
                }
                9 if g.d.game == 6 && f[1] == 67 => {
                    let u = &mut self.units[t];
                    u.hidden = true;
                    if !u.has(67) {
                        u.cond.push((67, 0));
                    }
                    done = true;
                }
                11 if g.d.game == 6 && f[1] == 67 => {
                    let u = &mut self.units[t];
                    u.hidden = false;
                    u.cond.retain(|c| c.0 != 67);
                    done = true;
                }
                // Death gives the undead all their life back; what wakes the
                // fallen fells them.
                9 if g.d.game == 6 && f[1] == KO() && self.units[t].up() && self.units[t].undead() && !g.d.s("ability", ab, "process_prog").starts_with("LEVEL") => {
                    let u = &mut self.units[t];
                    let n = u.mhp - u.hp;
                    u.hp = u.mhp;
                    self.pop(t, n.to_string(), GREEN);
                    done = true;
                }
                11 | 12 if g.d.game == 6 && self.units[t].up() && self.units[t].undead() && (f[1] == KO() || f[0] == 12 && g.d.cond_group(f[1]).contains(&KO())) => {
                    if self.units[t].safe.contains(&KO()) {
                        self.miss(g, t);
                    } else {
                        self.inflict(&g.d, t, KO());
                        if self.units[t].hero.is_none() {
                            self.own_death(g, t);
                        }
                    }
                    return;
                }
                9 => {
                    let c = f[1];
                    // (FFVI's machines and its moves on all foes aren't named
                    // harmful by their range: there the sides tell)
                    let good = if g.d.game == 6 { self.units[i].hero.is_some() == self.units[t].hero.is_some() } else { helpful(&g.d, ab) || ab == 0 };
                    if good || afflicts(&g.d, &mut g.rng, &self.units[t], ab, c) {
                        if self.units[t].up() {
                            self.inflict(&g.d, t, c);
                            if !good {
                                self.name_condition(g, t, c);
                            }
                        }
                    } else {
                        self.miss(g, t);
                    }
                    done = true;
                }
                11 => {
                    let u = &mut self.units[t];
                    let had = u.has(f[1]);
                    u.cond.retain(|c| c.0 != f[1]);
                    if f[1] == KO() && had {
                        u.hp = 0;
                        done = true;
                    } else if f[1] == KO() {
                        // Nobody to wake: the cure after it does not apply either.
                        break;
                    } else {
                        done |= had;
                    }
                }
                12 => {
                    let l = g.d.cond_group(f[1]);
                    self.units[t].cond.retain(|c| !l.contains(&c.0));
                    done = true;
                }
                // FFII to FFVI: a blow (the Guard's "Critical"), made
                // stronger by the ability's own routine ("multiply" by
                // data_a percent).
                2 if g.d.game != 1 => {
                    if self.units[t].has(STONE()) || !self.units[t].up() {
                        continue;
                    }
                    let mut by = self.units[i].clone();
                    if g.d.game == 6 {
                        six_moves::own_power(&g.d, &mut by, ab, power);
                    }
                    let mut h = physical(&g.d, &mut g.rng, &by, &self.units[t]);
                    if g.d.game == 6 && h.hits > 0 && self.dog_blocks(g, i, t) {
                        h.hits = 0;
                    }
                    self.six_struck(g, t, h.hits > 0);
                    if h.hits == 0 {
                        self.miss(g, t);
                    } else {
                        let pct = if g.d.s("ability", ab, "process_prog") == "multiply" { g.d.i("ability", ab, "data_a").max(1) } else { 100 };
                        let n = (h.dmg * pct / 100).clamp(if g.d.game == 6 { -9999 } else { 1 }, 9999);
                        self.hurt(t, n);
                        self.units[t].blink = 0.35;
                        if n < 0 { self.pop(t, (-n).to_string(), GREEN) } else { self.pop(t, n.to_string(), WHITE) }
                        if !self.units[t].up() && self.units[t].hero.is_none() {
                            self.own_death(g, t);
                        }
                    }
                    done = true;
                }
                // There the ability's own routine (process_prog). FFVI's
                // always comes with an effect of its own ("multiply" is done
                // with the blow above). For FFII to FFV the routines that
                // hurt or heal (FFV's spells: ELEMENT_DAMAGE, HEAL …) do so
                // by the usual reckoning; the others are not done yet.
                23 if g.d.game != 1 => {
                    let prog = g.d.s("ability", ab, "process_prog").to_string();
                    if g.d.game == 6 {
                        if self.units[t].up() && !self.units[t].has(STONE()) {
                            done |= self.six_routine(g, i, t, ab, power);
                        }
                        done |= self.units[t].hero.is_none() || !self.units[t].up();
                        continue;
                    }
                    if self.units[t].has(STONE()) {
                        continue;
                    }
                    if prog.contains("HEAL") && self.units[t].up() {
                        let n = heal_amount(&mut g.rng, self.units[i].int, power.max(1), 1, self.units[t].luck);
                        let u = &mut self.units[t];
                        let was = u.hp;
                        u.hp = (u.hp + n).min(u.mhp);
                        let got = u.hp - was;
                        self.pop(t, got.to_string(), GREEN);
                        done = true;
                    } else if (prog.contains("DAMAGE") || prog.starts_with("BREATH") || prog == "MONSTER2" || prog == "MGC_PHY_ATTACK") && self.units[t].up() {
                        let n = self.share(magic(&g.d, &mut g.rng, &self.units[i], &self.units[t], ab, power.max(1)));
                        self.hurt(t, n);
                        self.units[t].blink = 0.35;
                        self.pop(t, n.to_string(), WHITE);
                        if !self.units[t].up() && self.units[t].hero.is_none() {
                            self.own_death(g, t);
                        }
                        done = true;
                    }
                }
                23 => {
                    let el = g.d.i("ability", ab, "attribute_id");
                    let warded = el > 0 && self.units[t].wards(&g.d).contains(&el);
                    if ab == 64 {
                        self.units[t].resist.clear();
                        self.units[t].safe.clear();
                        self.units[t].cond.retain(|c| c.0 < 12);
                        done = true;
                    } else if !warded && self.units[t].hp <= 300 {
                        let c = match ab {
                            52 => PARALYSIS(),
                            60 => DARK(),
                            _ => KO(),
                        };
                        self.inflict(&g.d, t, c);
                        self.name_condition(g, t, c);
                        done = true;
                    }
                }
                // A foe's own flight (the merchant without his clothes);
                // the party's is Teleport's, elsewhere.
                16 if self.units[i].hero.is_none() && self.units[t].hero.is_none() => {
                    self.units[t].gone = true;
                    done = true;
                }
                27 => {
                    // Fear: foes run.
                    if afflicts(&g.d, &mut g.rng, &self.units[t], ab, 0) && !self.units[t].boss {
                        self.units[t].gone = true;
                        done = true;
                    }
                }
                _ => {}
            }
        }
        if !done {
            self.pop(t, g.d.sys(17).to_string(), GREY);
        }
    }
}
