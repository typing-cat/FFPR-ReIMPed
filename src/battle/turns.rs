//! Whose turn it is: rounds, gauges, one turn from step to step back, and when it is over.
use super::*;

/// Who waits for what while the gauges run.
#[derive(Default)]
struct Gauges {
    /// Orders given, in that order.
    queue: std::collections::VecDeque<(usize, Act)>,
    /// Heroes whose gauge is full, waiting to be given orders.
    ready: Vec<usize>,
    since_tick: f32,
    /// How long both shoulder buttons have been held.
    held: f32,
    idle: f32,
    looked: f32,
}

/// Where the fight's loop goes from here.
enum Next {
    On,
    Again,
    End(Outcome),
}

impl Battle {
    /// Lets time pass with the picture running.
    pub(super) fn pause(&mut self, g: &mut Game, secs: f32) {
        self.speed = six_time::pace(g);
        let mut t = 0.0;
        while t < secs {
            self.draw(g);
            g.end_frame();
            if g.hit(pad::AUTO) && !self.flags.contains(&AUTO) {
                g.auto_battle = !g.auto_battle;
            }
            t += g.dt * self.speed;
        }
    }
    // ---- the fight ----------------------------------------------------------
    pub(super) fn run(&mut self, g: &mut Game, no_escape: bool, scripted: bool) -> Outcome {
        let (first, ambushed) = self.open_with(g, scripted);
        if matches!(g.d.game, 5 | 6) {
            let out = self.run_atb(g, no_escape, first, ambushed);
            self.waits.clear();
            return out;
        }
        self.run_rounds(g, no_escape, first, ambushed)
    }
    /// Who has the better of the start: a first strike, an ambush, or for V
    /// and VI one of the formation's openings; it is said aloud.
    fn open_with(&mut self, g: &mut Game, scripted: bool) -> (bool, bool) {
        // Higher average level makes good openings more likely.
        let foes = self.foes_up();
        let their = foes.iter().map(|&i| self.units[i].lv).sum::<i32>() / foes.len().max(1) as i32;
        let high = g.s.average_level() > their;
        let running = g.settings.run && !g.d.is_world(g.s.at.map);
        let (mut first, mut ambushed) = (false, false);
        if !scripted {
            let mut w = match (high, running) {
                (false, _) => [90, 5, 5],
                (true, true) => [85, 10, 5],
                (true, false) => [75, 20, 5],
            };
            // FFVI's Alarm Earring stops ambushes; the Gale Hairpin doubles
            // first strikes (estimated).
            // FFV's Vigilance (Thief) stops back attacks and First Strike
            // (Ninja) makes first strikes likelier, as FFVI's relics do.
            let five = |a: i32| g.s.party.iter().any(|c| c.has_support(&g.d, a));
            let wears = |r: i32| match r {
                crate::rules::relic::ALARM_EARRING if g.d.game == 5 => five(crate::jobs::sup::VIGILANCE),
                crate::rules::relic::GALE_HAIRPIN if g.d.game == 5 => five(crate::jobs::sup::FIRST_STRIKE),
                r => g.s.party.iter().any(|c| c.wears(&g.d, r) > 0),
            };
            if wears(crate::rules::relic::ALARM_EARRING) {
                w[2] = 0;
            }
            if wears(crate::rules::relic::GALE_HAIRPIN) {
                w[1] *= 2;
            }
            match g.rng.weighted(&w) {
                1 => first = true,
                2 => ambushed = true,
                _ => {}
            }
        }
        // FFVI: the formation's `battle_pattern1-6` say which openings it
        // allows (1 normal, 2 back attack, 3 surrounded, 4 side attack, 5 a
        // first strike); a formation that allows only one always opens so.
        let mut said = None;
        if g.d.game == 6 || g.d.game == 5 && !scripted {
            let allowed: Vec<bool> = (1..=6).map(|k| g.d.i("monster_party", self.formation, &format!("battle_pattern{k}")) == 1).collect();
            let only = allowed.iter().filter(|&&a| a).count() == 1;
            let pick = if g.d.game == 6 {
                self.opening as usize
            } else if only {
                allowed.iter().position(|&a| a).unwrap_or(0) + 1
            } else {
                // Rates as the SNES game's, estimated: back and surrounded
                // 1 in 16 between them, side 1 in 32, first strike 1 in 16.
                let w = [
                    240,
                    if allowed[1] { 8 } else { 0 },
                    if allowed[2] { 8 } else { 0 },
                    if allowed[3] { 8 } else { 0 },
                    if allowed[4] { 16 } else { 0 },
                ];
                g.rng.weighted(&w) + 1
            };
            (first, ambushed) = (matches!(pick, 4 | 5), matches!(pick, 2 | 3));
            self.opening = pick as u8;
            if g.d.game == 5 && std::env::var_os("FF1_TOUR").is_some() {
                eprintln!("tour: opening {pick} (allowed {allowed:?})");
            }
            // "Back attack!", "Surrounded!", "Side attack!", "Preemptive strike!".
            said = match pick {
                // FFV: "Back attack!" 42, "Preemptive strike!" 41.
                2 if g.d.game == 5 => Some(42),
                5 if g.d.game == 5 => Some(41),
                2 => Some(36),
                3 => Some(38),
                4 => Some(37),
                5 => Some(35),
                _ => None,
            };
            // A back attack turns the rows about.
            if pick == 2 && g.d.game == 5 {
                for u in self.units.iter_mut().filter(|u| u.hero.is_some()) {
                    u.six.back = !u.six.back;
                }
            }
            // Surrounded or from the side, rows don't count.
            if matches!(pick, 3 | 4) && g.d.game == 5 {
                for u in self.units.iter_mut() {
                    u.six.back = false;
                }
            }
        }
        self.pause(g, 0.15);
        if let Some(n) = said {
            self.banner = g.d.msg(&format!("MSG_SYSTEM_{n:03}")).to_string();
            self.pause(g, 1.1);
            self.banner.clear();
        } else if first || ambushed {
            self.banner = g.d.sys(if first { 20 } else { 21 }).to_string();
            self.pause(g, 1.1);
            self.banner.clear();
        }
        (first, ambushed)
    }
    /// The turn-based fight: orders for everyone, then the round.
    fn run_rounds(&mut self, g: &mut Game, no_escape: bool, mut first: bool, mut ambushed: bool) -> Outcome {
        loop {
            self.round += 1;
            for u in &mut self.units {
                u.defending = false;
            }
            self.said.iter_mut().for_each(|s| s.clear());
            let mut acts: Vec<(usize, Act)> = Vec::new();
            if !ambushed {
                match self.commands(g, no_escape) {
                    Some(a) => {
                        for (i, act) in a {
                            if act == Act::Defend {
                                self.units[i].defending = true;
                            }
                            acts.push((i, act));
                        }
                    }
                    None => acts.clear(),
                }
            }
            if !first {
                for i in self.foes_up() {
                    acts.push((i, Act::Nothing));
                }
            }
            first = false;
            ambushed = false;
            let mut order: Vec<(i32, usize, Act)> = acts.into_iter().map(|(i, a)| ((self.units[i].agi + g.rng.range(0, 40)).min(255), i, a)).collect();
            order.sort_by(|a, b| b.0.cmp(&a.0));
            self.limit_streaks(&mut order);
            let mut k = 0;
            while k < order.len() {
                let (_, i, act) = order[k];
                k += 1;
                if !self.units[i].can_act() {
                    continue;
                }
                let act = if self.units[i].hero.is_none() { self.foe_choice(g, i) } else { act };
                if let Some(o) = self.act(g, i, act, no_escape) {
                    return o;
                }
                if let Some(o) = self.over(g) {
                    return o;
                }
            }
            if let Some(o) = self.end_of_round(g) {
                return o;
            }
        }
    }
    /// FFVI's active-time battle.  Everyone's gauge fills with their speed;
    /// a full monster acts, a full hero is asked for orders, and orders are
    /// carried out in the order given.  Measured in the original (Locke,
    /// speed 40, on Figaro's desert): a gauge refills in 6.85 s, steadily,
    /// from the end of the hero's action, so it fills at (speed + 20) / 411
    /// a second.  Time stands still while a hero chooses (the original
    /// stops it only in the lists and the pointing, not on the first
    /// command list: see docs/ff6/AUDIT.md).  Holding both shoulder buttons
    /// runs away, as in the original.
    /// What passing time does besides `six_pass`: those raised again wear
    /// their things, the fallen lose Rage and dances, Trance runs down, and a
    /// scene's countdown goes on (`secs`). True when that ran out.
    fn time_did(&mut self, g: &mut Game, gone: f32, secs: f32) -> bool {
        // Raised again: what is worn works again.
        for u in self.units.iter_mut().filter(|u| u.up() && !u.worn.is_empty() && u.fell) {
            u.fell = false;
            for k in u.worn.clone() {
                if !u.has(k) {
                    u.cond.push((k, 0));
                }
            }
        }
        for i in 0..self.units.len() {
            if self.units[i].has(KO()) {
                self.units[i].fell = true;
                // Rage and dances end there.
                self.auto.retain(|a| a.0 != i);
                if let Some(t) = self.units[i].tame.take() {
                    let u = &mut self.units[i];
                    [u.absorb, u.null, u.weak, u.resist, u.safe, u.species] = t;
                }
            }
        }
        self.six_trance_tick(g, gone);
        // FFVI: a scene's countdown keeps running through the fight; at
        // zero the fight ends and the field plays the countdown's script.
        if matches!(g.d.game, 5 | 6) && !g.s.timer_held && !g.s.timer_ways.0 {
            if let Some((t, _)) = g.s.timer.as_mut() {
                // (one that ran out before the fight waits for its end)
                if *t > 0.0 {
                    *t = (*t - secs).max(0.0);
                    return *t <= 0.0;
                }
            }
        }
        false
    }
    fn run_atb(&mut self, g: &mut Game, no_escape: bool, first: bool, ambushed: bool) -> Outcome {
        let mut n = self.units.len();
        self.atb = (0..n)
            .map(|i| match (self.units[i].hero.is_some(), first, ambushed) {
                (hero, ..) if self.six_game => self.six_start(g, hero, first, ambushed),
                (true, true, _) | (false, _, true) => 1.0,
                (true, _, true) | (false, true, _) => 0.0,
                _ => g.rng.range(0, 60) as f32 / 100.0,
            })
            .collect();
        if g.d.game == 6 {
            self.side_pass(g);
        }
        let mut at = Gauges::default();
        loop {
            if self.story.forced > 0 {
                return Outcome::Won;
            }
            // A scene may have brought someone in, or taken the orders back.
            n = self.units.len();
            self.atb.resize(n, 0.0);
            if std::mem::take(&mut self.story.drop_acts) {
                at.queue.clear();
                at.ready.clear();
            }
            // The first order given whose casting time is over is carried out.
            let due = at.queue.iter().position(|q| self.clock >= self.cast_at.get(q.0).copied().unwrap_or(0.0));
            self.busy = at.queue.iter().map(|q| q.0).collect();
            let next = due.and_then(|k| at.queue.remove(k));
            self.waits = at.queue.iter().map(|q| q.0).collect();
            if let Some((i, act)) = next {
                match self.carry_out(g, i, act, no_escape) {
                    Next::End(o) => return o,
                    _ => continue,
                }
            }
            // Running away: both shoulder buttons held for a second.
            if !no_escape && g.held(pad::PGUP) && g.held(pad::PGDN) {
                at.held += g.dt;
                if at.held > 1.0 {
                    at.held = 0.0;
                    if let Some(&h) = self.heroes_up().first() {
                        if let Some(o) = self.act(g, h, Act::Flee, no_escape) {
                            return o;
                        }
                    }
                }
            } else {
                at.held = 0.0;
            }
            // A hero with a full gauge is asked what to do.
            at.ready.retain(|&i| self.units[i].can_act() && !at.queue.iter().any(|q| q.0 == i));
            if let Some(was) = self.resume.filter(|w| at.ready.first() != Some(&w.0)) {
                if let Some(u) = self.units.get_mut(was.0) {
                    u.shift = 0.0;
                }
                self.resume = None;
            }
            self.due_at = at.queue.iter().map(|q| self.cast_at.get(q.0).copied().unwrap_or(0.0)).fold(f32::MAX, f32::min);
            if let Some(&i) = at.ready.first() {
                match self.give_orders(g, i, n, &mut at) {
                    Next::End(o) => return o,
                    Next::Again => continue,
                    Next::On => {}
                }
            }
            // The battle script looks on in between, too.
            at.idle += g.dt;
            if at.idle > 0.5 && g.d.game == 6 {
                at.idle = 0.0;
                self.side_pass(g);
                if self.story.forced > 0 || self.heroes_up().is_empty() || self.foes_up().is_empty() {
                    if let Some(o) = self.over(g) {
                        return o;
                    }
                }
                continue;
            }
            // Time passes.
            self.draw(g);
            g.end_frame();
            let dt = g.dt * six_time::gauge_pace(g) + std::mem::take(&mut self.listed);
            let gone = self.passed;
            if self.six_pass(g) {
                self.pause(g, 0.4);
                if let Some(o) = self.over(g) {
                    return o;
                }
                // (someone else may stand there now)
                continue;
            }
            self.fill_gauges(n, dt, &mut at);
            // Poison, regeneration and waking up go by time, as rounds would.
            at.since_tick += dt;
            if !self.six_game {
                self.clock += dt;
            }
            if self.time_did(g, gone, dt) {
                return Outcome::Fled;
            }
            if at.since_tick >= 6.0 {
                at.since_tick = 0.0;
                self.round += 1;
                if !self.six_game {
                    if let Some(o) = self.end_of_round(g) {
                        return o;
                    }
                }
            }
        }
    }
    /// One order carried out, with all that answers it.
    fn carry_out(&mut self, g: &mut Game, i: usize, act: Act, no_escape: bool) -> Next {
        if self.units[i].can_act() {
            let act = if self.units[i].hero.is_none() { self.foe_choice(g, i) } else { act };
            self.units[i].defending = act == Act::Defend;
            let before: Vec<(i32, Vec<(i32, i32)>, bool)> = self.units.iter().map(|u| (u.hp, u.cond.clone(), u.up())).collect();
            if let (6, Some(h), Act::Cast { ab, .. }) = (g.d.game, self.units[i].hero, act) {
                if g.d.i("ability", ab, "ability_group_id") == 1 {
                    self.story.casters.push(g.s.party[h].cid);
                }
            }
            let act = self.told(g, i, act);
            if let Some(o) = self.act(g, i, act, no_escape) {
                return Next::End(o);
            }
            if let Some(o) = self.follow_ups(g, i, act, &before, no_escape) {
                return Next::End(o);
            }
            if g.d.game == 6 {
                self.six_answer(g, i, act, &before);
                self.six_watch(g);
            }
            self.side_pass(g);
            if let Some(o) = self.over(g) {
                return Next::End(o);
            }
        }
        // (The last fight may have moved on to its next round.)
        if self.story.drop_acts || i >= self.units.len() {
            return Next::Again;
        }
        self.atb[i] = 0.0;
        if let Some(h) = self.units[i].hero {
            self.said[h].clear();
        }
        Next::Again
    }
    /// What comes straight after a move: a second spell, the rest of a
    /// monster's own, the answers of those it struck, and last words.
    fn follow_ups(&mut self, g: &mut Game, i: usize, act: Act, before: &[(i32, Vec<(i32, i32)>, bool)], no_escape: bool) -> Option<Outcome> {
        // FFVI: Dualcast's second spell, a controlled monster's move.
        while let Some(p) = self.twin.iter().position(|t| t.0 == i) {
            let (_, who, a) = self.twin.remove(p);
            if self.units[who].up() && !self.foes_up().is_empty() {
                if let Some(o) = self.act(g, who, a, no_escape) {
                    return Some(o);
                }
            }
        }
        // FFVI: the rest of a monster's LoopAct, then whatever
        // the struck monsters' scripts answer with.
        while let Some((k, a)) = self.extra.pop_front() {
            if self.units[k].can_act() && !self.heroes_up().is_empty() {
                if let Some(o) = self.act(g, k, a, no_escape) {
                    return Some(o);
                }
            }
        }
        if matches!(g.d.game, 5 | 6) && self.units[i].hero.is_some() {
            if let Some(o) = self.six_react(g, i, act, before, no_escape) {
                return Some(o);
            }
        }
        // FFVI: what a monster says after its move (AttackAfterMes:
        // Vargas's taunts), once.
        if matches!(g.d.game, 5 | 6) && self.units[i].hero.is_none() && !self.units[i].ai_after.is_empty() {
            let secs = if self.units[i].ai_msg_secs > 0.0 { self.units[i].ai_msg_secs } else { 1.5 };
            self.units[i].ai_after_said = true;
            for w in std::mem::take(&mut self.units[i].ai_after) {
                if g.d.has_msg(&w) {
                    self.banner = g.fill_text(g.d.msg(&w));
                    self.wait(g, secs);
                }
            }
            self.banner.clear();
        }
        None
    }
    /// The hero whose turn it is gets an order: from the player, or by the way
    /// they are in.
    fn give_orders(&mut self, g: &mut Game, i: usize, n: usize, at: &mut Gauges) -> Next {
        let k = self.units[i].hero.unwrap();
        let act = self.choose_order(g, i, k);
        self.active = None;
        if std::mem::take(&mut self.paused) {
            return self.while_listed(g, n, at);
        }
        match act {
            Some(a) => {
                at.ready.remove(0);
                self.last[k] = a;
                self.said[k] = self.word(g, a);
                // FFV's casting time (`ability.ability_wait`, 0.1 s
                // each, estimated); FFVI's: `six_wait`.
                let wait = match a {
                    Act::Attack(_) => g.d.i("ability", 1, "ability_wait"),
                    Act::Cast { ab, .. } => g.d.i("ability", ab, "ability_wait"),
                    _ => 0,
                };
                if self.cast_at.len() < n {
                    self.cast_at.resize(n, 0.0);
                }
                self.cast_at[i] = self.clock + if self.six_game { self.six_wait(&g.d, i, a) } else { wait as f32 * 0.1 };
                at.queue.push_back((i, a));
                return Next::Again;
            }
            // Back hands the turn to the next one waiting.
            None if at.ready.len() > 1 => at.ready.rotate_left(1),
            None => {}
        }
        Next::On
    }
    fn choose_order(&mut self, g: &mut Game, i: usize, k: usize) -> Option<Act> {
        let auto = self.auto.iter().find(|a| a.0 == i).map(|a| a.1);
        if self.six_game && self.six_will(g, i).is_some() {
            // (chosen as it is carried out)
            Some(Act::Nothing)
        } else if !self.six_game && self.units[i].has(CONFUSE()) {
            Some(Act::Attack(i))
        } else if g.d.game == 6 && self.units[i].has(OWN_WAY) {
            Some(self.six_umaro(g, i))
        } else if let Some(grp) = auto {
            Some(self.auto_move(g, i, grp))
        } else if g.alone {
            Some(self.own_mind(g, k))
        } else if g.auto_battle {
            {
                let again = self.repeat(g, k);
                Some(if self.six_game { self.six_again(g, k, again) } else { again })
            }
        } else {
            self.ask(g, k, false)
        }
    }
    /// The player waited with a list open.
    fn while_listed(&mut self, g: &mut Game, n: usize, at: &mut Gauges) -> Next {
        // Time's own work, and whoever is ready by now; then the
        // list opens where it was.
        let (gone, secs) = (self.passed, std::mem::take(&mut self.listed));
        let harm = self.six_pass(g);
        if self.time_did(g, gone, secs) {
            return Next::End(Outcome::Fled);
        }
        if harm {
            self.pause(g, 0.4);
            if let Some(o) = self.over(g) {
                return Next::End(o);
            }
        }
        for i in 0..self.units.len().min(n) {
            if self.six_full(i) && !at.ready.contains(&i) && !at.queue.iter().any(|q| q.0 == i) {
                if self.units[i].hero.is_some() { at.ready.push(i) } else { at.queue.push_back((i, Act::Nothing)) }
            }
        }
        if self.clock - at.looked > 0.5 {
            at.looked = self.clock;
            self.side_pass(g);
            if self.story.forced > 0 || self.heroes_up().is_empty() || self.foes_up().is_empty() {
                if let Some(o) = self.over(g) {
                    return Next::End(o);
                }
            }
        }
        Next::Again
    }
    /// Everyone's gauge goes up; a full one makes its owner ready.
    fn fill_gauges(&mut self, n: usize, dt: f32, at: &mut Gauges) {
        for i in 0..n {
            let u = &self.units[i];
            if !u.can_act() || u.away || at.queue.iter().any(|q| q.0 == i) || at.ready.contains(&i) {
                continue;
            }
            // (FFVI's fill as they are drawn: `six_fill`)
            if !self.six_game {
                let rate = (u.agi.clamp(0, 255) + 20) as f32 / 411.0;
                self.atb[i] = (self.atb[i] + dt * rate).min(1.0);
            }
            if self.atb[i] >= 1.0 {
                if std::env::var_os("FF1_TRACE").is_some() {
                    eprintln!("  full {:.1} {}", self.clock, u.name);
                }
                if u.hero.is_some() {
                    at.ready.push(i);
                } else {
                    at.queue.push_back((i, Act::Nothing));
                }
            }
        }
    }
    /// Foes may not act too many times in a row.
    fn limit_streaks(&self, order: &mut [(i32, usize, Act)]) {
        let n = order.iter().filter(|o| self.units[o.1].hero.is_none()).count();
        let max = [0, 1, 2, 3, 4, 4, 5, 5, 6, 6][n.min(9)];
        let mut streak = 0;
        for k in 0..order.len() {
            if self.units[order[k].1].hero.is_some() {
                streak = 0;
                continue;
            }
            streak += 1;
            if streak > max {
                if let Some(j) = (k + 1..order.len()).find(|&j| self.units[order[j].1].hero.is_some()) {
                    order[k..=j].rotate_right(1);
                    streak = 0;
                }
            }
        }
    }
    fn over(&mut self, g: &mut Game) -> Option<Outcome> {
        self.six_dead(g);
        self.six_reraise(g);
        if let Some(o) = self.side_over(g) {
            return Some(o);
        }
        // (zombies don't count: `condition.game_over_target`)
        if self.heroes_up().iter().all(|&k| self.units[k].zombie) {
            self.pause(g, 0.6);
            // Being blown away (Snort) isn't falling: condition 3 is no
            // `game_over_target`. The fight is over as if they had run
            // (estimated when some fell and others were blown away).
            if g.d.game == 6 && self.heroes().any(|i| self.units[i].away && self.units[i].hp > 0) {
                return Some(Outcome::Fled);
            }
            return Some(Outcome::Lost);
        }
        if self.foes_up().is_empty() && self.units.iter().any(|u| u.ends && u.fade > 0.0) {
            self.plays_done(g);
        }
        if self.foes_up().is_empty() && self.story_goes_on() {
            return None;
        }
        if self.foes_up().is_empty() && self.units.iter().any(|u| u.ends && u.monster == KEFKA) && g.d.game == 6 {
            // Nobody cheers: from the dimmed sky straight to black.
            return Some(Outcome::Won);
        }
        if self.foes_up().is_empty() {
            self.falls_done(g);
            self.pause(g, 0.5);
            self.won(g);
            return Some(Outcome::Won);
        }
        None
    }
    /// The end of a won fight: the spoils, or for the story's fights marked
    /// NoResultNoSave only the fanfare (and not even that with NoFanfare).
    pub(super) fn won(&mut self, g: &mut Game) {
        // The map's music playing on is not cut by the fanfare either.
        let quiet = self.keep_music || self.flags.contains(&NO_FANFARE) || self.flags.contains(&NO_FANFARE_NO_RESULT);
        if !(self.flags.contains(&NO_RESULT) || self.flags.contains(&NO_FANFARE_NO_RESULT)) {
            return self.victory(g);
        }
        g.auto_battle = false;
        if !quiet {
            if let n @ 1.. = g.d.bgm_constant("BGM_BATTLE_WIN") {
                g.music(n);
            }
            for i in self.heroes_up() {
                self.units[i].pose = "Win_00";
            }
            self.pause(g, 2.0);
        }
    }
    fn end_of_round(&mut self, g: &mut Game) -> Option<Outcome> {
        let mut hurt = false;
        for i in 0..self.units.len() {
            if !self.units[i].up() {
                continue;
            }
            if self.units[i].has(POISON()) {
                let n = (self.units[i].mhp / 16).max(1);
                self.hurt(i, n);
                self.pop(i, n.to_string(), GREEN);
                hurt = true;
            }
            if g.d.game == 1 && self.units[i].has(29) {
                // Beasts that knit their wounds.
                let n = (self.units[i].mhp / 20).max(1);
                let u = &mut self.units[i];
                if u.hp < u.mhp {
                    u.hp = (u.hp + n).min(u.mhp);
                }
            }
            // Sleep and the like wear off by themselves.
            let mut woke = Vec::new();
            for c in &mut self.units[i].cond {
                c.1 += 1;
                let v = match cond_kind(c.0) {
                    Some(Cond::Sleep) => 80,
                    Some(Cond::Paralysis) => 10,
                    Some(Cond::Confuse) => 25,
                    _ => 0,
                };
                if v > 0 && g.rng.range(0, 99) < v {
                    woke.push(c.0);
                }
            }
            self.units[i].cond.retain(|c| !woke.contains(&c.0));
        }
        if hurt {
            self.pause(g, 0.7);
        }
        self.over(g)
    }
    /// Carries one action out.
    pub(super) fn act(&mut self, g: &mut Game, i: usize, act: Act, no_escape: bool) -> Option<Outcome> {
        let hero = self.units[i].hero;
        let act = if self.six_game && hero.is_some() {
            self.six_will(g, i).unwrap_or(act)
        } else if hero.is_some() && self.units[i].has(CONFUSE()) {
            let all: Vec<usize> = (0..self.units.len()).filter(|&k| k != i && self.units[k].up()).collect();
            Act::Attack(all[g.rng.range(0, all.len() as i32 - 1) as usize])
        } else {
            act
        };
        if hero.is_some() && matches!(g.d.game, 5 | 6) && !matches!(act, Act::Nothing | Act::Flee) {
            self.last_hero = Some(act);
        }
        let act = self.desperation(g, i, act);
        if self.six_game {
            self.six_turn_to(i, act);
        }
        if self.six_game && self.dance_step(g, i, act) {
            return None;
        }
        match act {
            Act::Nothing | Act::Defend => {}
            Act::Tool { content, target } => self.use_thing(g, i, content, target, false),
            Act::Throw { content, target } => return self.throw(g, i, content, target),
            Act::Jump(target) => return self.jump(g, i, target),
            Act::Catch(target) => return self.catch(g, target),
            Act::Release(target) => return self.release(g, i, target),
            Act::Sketch(target) => self.six_draw(g, i, target),
            Act::Flee => return self.flee(g, i, no_escape),
            Act::Attack(t) if g.d.game == 6 && hero.is_some() => self.six_attack(g, i, t),
            Act::Attack(t) => self.attack(g, i, t),
            Act::Steal { target, mug } => self.steal(g, i, target, mug),
            Act::Cast { ab, target, level } => return self.pay_and_cast(g, i, ab, target, level),
            Act::Item { content, target } => return self.use_item(g, i, content, target),
        }
        None
    }
    /// A blade thrown strikes, anything else is used on its target.
    fn throw(&mut self, g: &mut Game, i: usize, content: i32, target: usize) -> Option<Outcome> {
        if !g.s.take(content, 1) {
            return None;
        }
        if let Kind::Weapon(w) = g.d.kind(content) {
            // A thrown blade: a sure blow with its battle power,
            // twice as hard as wielding it.
            let mut a = self.units[i].clone();
            (a.six.bp, a.six.arm, a.six.bp2, a.six.four, a.six.sure, a.six.raw) = (g.d.i("weapon", w, "attack"), w, 0, false, true, true);
            self.step_out(g, i, true);
            self.banner = g.d.plain_name(content);
            self.pause(g, 0.3);
            self.banner.clear();
            let t = if self.units[target].up() { target } else { self.foes_open().first().copied()? };
            let h = physical(&g.d, &mut g.rng, &a, &self.units[t]);
            self.six_struck(g, t, h.hits > 0);
            self.land(g, t, h.hits, h.dmg * 2);
            self.step_out(g, i, false);
        } else {
            self.use_thing(g, i, content, target, true);
        }
        None
    }
    /// Up out of sight, then down on the foe.
    fn jump(&mut self, g: &mut Game, i: usize, target: usize) -> Option<Outcome> {
        let mut t = if self.units[target].up() { target } else { self.foes_open().first().copied()? };
        let mut a = self.units[i].clone();
        if g.d.game == 6 {
            let spear = g.d.i("weapon", a.six.arm.max(1), "category_type") == 6;
            (a.six.jump, a.six.four, a.six.sure, a.six.bp2) = (if spear { 4 } else { 3 }, false, true, 0);
        } else {
            a.six.bp = a.six.bp * 3 / 2;
        }
        // Up out of sight, then down on the foe; the Dragon Horn
        // comes down two to four times on foes at random (SNES-like,
        // estimated).
        let horn = self.units[i].hero.is_some_and(|h| g.s.party[h].wears(&g.d, crate::rules::relic::DRAGON_HORN) > 0);
        let falls = if horn { g.rng.range(2, 4) } else { 1 };
        self.step_out(g, i, true);
        self.units[i].fade = 0.0;
        self.pause(g, 0.5);
        for n in 0..falls {
            if n > 0 {
                let foes = self.foes_up();
                let Some(&k) = foes.get(g.rng.range(0, foes.len() as i32 - 1).max(0) as usize) else { break };
                t = k;
                self.pause(g, 0.3);
            }
            let h = physical(&g.d, &mut g.rng, &a, &self.units[t]);
            self.six_struck(g, t, h.hits > 0);
            self.land(g, t, h.hits.max(1), h.dmg);
        }
        self.units[i].fade = 1.0;
        self.step_out(g, i, false);
        None
    }
    /// FFV's Catch: a monster below 1/8 of its HP (not a boss) is taken along,
    /// one at a time (SNES rule, estimated).
    fn catch(&mut self, g: &mut Game, target: usize) -> Option<Outcome> {
        let u = &self.units[target];
        if u.up() && !u.boss && u.hp * 8 < u.mhp.max(1) {
            g.s.caught = u.monster;
            self.units[target].gone = true;
            self.units[target].hp = 0;
            self.banner = g.d.msg("MSG_SYSTEM_050").to_string();
        } else {
            let k = if u.boss { "MSG_SYSTEM_079" } else { "MSG_SYSTEM_051" };
            self.banner = g.d.msg(k).to_string();
        }
        self.pause(g, 0.9);
        self.banner.clear();
        None
    }
    /// FFV's Release: the monster caught uses one of its
    /// `release_ability_random_group_id` moves on the foes and goes.
    fn release(&mut self, g: &mut Game, i: usize, target: usize) -> Option<Outcome> {
        let m = std::mem::take(&mut g.s.caught);
        let grp = g.d.i("monster", m, "release_ability_random_group_id");
        let t = g.d.t("ability_random_group");
        let rows: Vec<(i32, i32)> = t.ids.iter().copied().filter(|&r| t.i(r, "group_id") == grp).map(|r| (t.i(r, "ability_id"), t.i(r, "invocation_rate").max(1))).collect();
        self.banner = crate::data::strip(g.d.msg(g.d.s("monster", m, "mes_id_name")));
        self.pause(g, 0.6);
        self.banner.clear();
        if rows.is_empty() {
            let h = physical(&g.d, &mut g.rng, &self.units[i], &self.units[target]);
            self.six_struck(g, target, h.hits > 0);
            self.land(g, target, h.hits, h.dmg);
        } else {
            let w: Vec<i32> = rows.iter().map(|r| r.1).collect();
            let ab = rows[g.rng.weighted(&w)].0;
            self.cast(g, i, ab, target, None);
        }
        None
    }
    /// Runs away: a foe by itself, a hero with everyone.
    fn flee(&mut self, g: &mut Game, i: usize, no_escape: bool) -> Option<Outcome> {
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
    fn pay_and_cast(&mut self, g: &mut Game, i: usize, ab: i32, target: usize, level: i32) -> Option<Outcome> {
        let Some(ab) = self.foe_pays(g, i, ab) else { return None };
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
            if g.d.game == 6 && g.d.i("ability", ab, "ability_group_id") == 2 {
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
        if self.units[i].hero.is_none() && g.d.game == 5 {
            self.blue_learn(g, ab, target);
        }
        None
    }
    /// Uses a thing from the bag, or the spell some gear holds.
    fn use_item(&mut self, g: &mut Game, i: usize, content: i32, target: usize) -> Option<Outcome> {
        let Kind::Item(it) = g.d.kind(content) else {
            // Gear that holds a spell.
            let ab = match g.d.kind(content) {
                Kind::Weapon(w) => g.d.i("weapon", w, "trigger_ability_id"),
                Kind::Armor(a) => g.d.i("armor", a, "trigger_ability_id"),
                _ => 0,
            };
            if ab > 0 {
                self.cast(g, i, ab, target, Some(g.d.plain_name(content)));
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
        self.effect(g, g.d.i("item", it, "battle_effect_asset_id"), i, &targets);
        let (fg, v) = (g.d.i("item", it, "battle_function_group_id"), g.d.i("item", it, "standard_value"));
        let own = if g.d.game == 6 { -it } else { 0 };
        for &t in &targets {
            self.apply(g, i, t, own, fg, v);
        }
        self.units[i].pose = "Default_00";
        self.pause(g, 0.6);
        self.banner.clear();
        self.step_out(g, i, false);
        None
    }
    /// FFVI's desperation attacks: a hero below 1/8 of their HP who
    /// attacks may, 1 time in 16 and once a battle, use their own (Riot
    /// Blade … the 228-239 in the character's ability group; SNES rule,
    /// estimated).
    fn desperation(&mut self, g: &mut Game, i: usize, act: Act) -> Act {
        match (act, self.units[i].hero) {
            (Act::Attack(t), Some(h)) if g.d.game == 6 && !self.desperate && self.mech.is_none() && self.units[i].hp * 8 < self.units[i].mhp && self.units[t].hero.is_none() && g.rng.range(0, 15) == 0 => {
                let grp = g.d.i("character_status", g.s.party[h].cid, "ability_random_group_id");
                let t2 = g.d.t("ability_random_group");
                match t2.ids.iter().map(|&r| t2.i(r, "ability_id")).find(|&a| t2.ids.iter().any(|&r| t2.i(r, "group_id") == grp && t2.i(r, "ability_id") == a) && (228..=239).contains(&a)) {
                    Some(ab) => {
                        self.desperate = true;
                        Act::Cast { ab, target: t, level: -1 }
                    }
                    None => act,
                }
            }
            _ => act,
        }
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
        if self.mech.is_some() && self.units[i].hero.is_some() {
            let dest = if out { aim.map(|t| (self.units[t].x + self.units[t].w + 48, self.units[t].y)) } else { None };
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
                let n = 22;
                for k in 1..=n {
                    let f = k as f32 / n as f32;
                    self.units[i].shift = fx + (to_x - fx) * f;
                    self.units[i].y = (fy + (to_y as f32 - fy) * f).round() as i32;
                    self.units[i].pose = ["WalkL_00", "WalkL_01", "WalkL_02", "WalkL_01"][(k / 5) % 4];
                    self.pause(g, 0.016);
                }
                self.units[i].pose = "Default_00";
                return;
            }
        }
        let to = if !out {
            0.0
        } else if self.units[i].hero.is_some() {
            if self.six_game { self.six_step(i) } else { -18.0 }
        } else {
            // Foes never leave their places.
            0.0
        };
        let from = self.units[i].shift;
        let walks = self.six_game && self.mech.is_none() && self.units[i].hero.is_some() && from != to;
        for k in 1..=6 {
            if walks {
                self.units[i].pose = "WalkL_00";
            }
            self.units[i].shift = from + (to - from) * k as f32 / 6.0;
            if walks { self.wait(g, 0.0157) } else { self.pause(g, 0.016) }
        }
        if walks {
            self.units[i].pose = "Default_00";
        }
    }
    /// A fallen target hands over to the next one on its side.
    pub(super) fn stands_in(&self, t: usize) -> Option<usize> {
        if self.units[t].up() && !self.units[t].hidden {
            return Some(t);
        }
        if self.units[t].hero.is_some() { self.heroes_up() } else { self.foes_open() }.first().copied()
    }
    /// Waits `secs` seconds as the original takes them at the usual battle
    /// speed (shorter or longer with the "Battle Speed" setting).
    pub(super) fn wait(&mut self, g: &mut Game, secs: f32) {
        self.pause(g, secs * 1.5);
    }
}
