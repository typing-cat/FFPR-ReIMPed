//! What the foes do: their scripts, reactions and talk.
use super::*;

/// One line of a script's table: its order, its numbers and their rates.
type AiLine = (String, Vec<i32>, Vec<i32>);

/// One of several moves, by their rates.
fn pick_move(g: &mut Game, abs: &[i32], rates: &[i32]) -> Option<i32> {
    let n = abs.len().min(rates.len());
    if n == 0 || rates[..n].iter().all(|&r| r <= 0) {
        return abs.first().copied();
    }
    Some(abs[g.rng.weighted(&rates[..n])])
}

impl Battle {
    // ---- FFVI's battle scripts: story_fight.rs --------------------------------
    /// A battle script's words: the field's message window, low on the
    /// screen with the speaker's name (story_cha), over the fight; each page
    /// waits for the button (the original at the Whelk: "Hold it!").
    pub(super) fn talk(&mut self, g: &mut Game, key: &str) {
        let who = g.d.speaker(key).map(str::to_string);
        let text = g.d.msg(key).to_string();
        crate::trace::event("msg", key);
        let at = std::mem::replace(&mut g.msg_at, 2);
        for (p, stops) in g.pages_stops(&text) {
            let total: usize = p.iter().map(|l| l.chars().count()).sum();
            let mut shown = 0.0f32;
            let mut stop = stops.iter().copied();
            let mut wait_at = stop.next().unwrap_or(total);
            loop {
                self.draw(g);
                g.draw_message_as(who.as_deref(), &p, shown as usize, false);
                g.end_frame();
                shown = (shown + 1.5).min(wait_at as f32);
                if g.hit(pad::OK) {
                    if (shown as usize) < wait_at {
                        shown = wait_at as f32;
                    } else if wait_at < total {
                        wait_at = stop.next().unwrap_or(total);
                    } else {
                        break;
                    }
                }
            }
        }
        g.msg_at = at;
    }
    // ---- fights the story plays by itself ------------------------------------
    /// The battle script of a fight marked Auto: `monster_party.script_name`
    /// names a row of `script`, whose file lies in `ai/`.
    pub(super) fn event_code(&self, g: &Game, party: i32) -> Option<Vec<(String, Vec<i32>, Vec<f32>)>> {
        let id = g.d.i("monster_party", party, "script_name");
        let name = g.d.s("script", id, "script_name").to_lowercase();
        if id == 0 || name.is_empty() || name == "none" {
            return None;
        }
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(crate::games::resolve(&g.d.root.join("ai").join(format!("{name}.json")))).ok()?).ok()?;
        let nums = |o: &serde_json::Value, k: &str| -> Vec<f64> { o[k].as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect() };
        let lines = v["Mnemonics"].as_array()?.iter().map(|m| {
            let o = &m["operands"];
            let mut i: Vec<i32> = nums(o, "iValues").iter().map(|&x| x as i32).collect();
            let mut r: Vec<f32> = nums(o, "rValues").iter().map(|&x| x as f32).collect();
            i.resize(8, 0);
            r.resize(8, 0.0);
            (m["mnemonic"].as_str().unwrap_or("").to_string(), i, r)
        });
        Some(lines.collect())
    }
    /// Who a battle script means: side 1 the party (by character number, 0
    /// for the first standing), side 2 the monsters (by their place 1-9, 0 for
    /// the first standing).
    fn script_unit(&self, g: &Game, side: i32, who: i32) -> Option<usize> {
        if side == 1 {
            let heroes = self.heroes_up();
            heroes
                .iter()
                .copied()
                .find(|&k| self.units[k].hero.is_some_and(|h| g.s.party.get(h).is_some_and(|c| c.cid == who)))
                .or_else(|| heroes.first().copied())
        } else {
            let foes = self.foes_up();
            foes.iter().copied().find(|&k| self.units[k].place as i32 == who - 1).or_else(|| foes.first().copied())
        }
    }
    /// Plays a fight's own script (FFIV's Red Wings fights in the opening):
    /// everyone does what it says, the player gives no orders.  `None` when
    /// the script leaves foes standing, so the fight goes on as usual.
    pub(super) fn run_event(&mut self, g: &mut Game, code: &[(String, Vec<i32>, Vec<f32>)]) -> Option<Outcome> {
        self.pause(g, 0.15);
        let mut pc = 0usize;
        let mut calls: Vec<usize> = Vec::new();
        let mut steps = 0;
        while pc < code.len() && steps < 500 {
            steps += 1;
            let (name, i, r) = &code[pc];
            pc += 1;
            match name.as_str() {
                "Exit" | "BattleForceExit" => break,
                "Call" => {
                    calls.push(pc);
                    pc = i[0].max(0) as usize;
                }
                "Return" => match calls.pop() {
                    Some(back) => pc = back,
                    None => break,
                },
                "Wait" => self.pause(g, r[0]),
                "PlaySE" => g.se(i[0]),
                // side, who, ability (1 = attack), target side, target
                "BattleAction" => {
                    let (Some(a), Some(t)) = (self.script_unit(g, i[0], i[1]), self.script_unit(g, i[3], i[4])) else { continue };
                    if i[2] <= 1 {
                        self.attack(g, a, t);
                    } else {
                        self.cast(g, a, i[2], t, None);
                    }
                    if self.heroes_up().is_empty() {
                        self.pause(g, 0.6);
                        return Some(Outcome::Lost);
                    }
                }
                // side, who (0 = all), condition: KO wipes the foes out.
                "BattleCondition" => {
                    let all: Vec<usize> = if i[0] == 1 { self.heroes_up() } else { self.foes_up() };
                    let hit: Vec<usize> = if i[1] == 0 { all } else { self.script_unit(g, i[0], i[1]).into_iter().collect() };
                    for k in hit {
                        self.inflict(&g.d, k, i[2]);
                    }
                    self.pause(g, 0.8);
                }
                _ => {}
            }
        }
        if !self.foes_up().is_empty() {
            return None;
        }
        self.falls_done(g);
        self.pause(g, 0.5);
        self.won(g);
        Some(Outcome::Won)
    }
    /// The hero a foe goes for, the front ones more often.
    pub(super) fn whom(&self, g: &mut Game, heroes: &[usize]) -> usize {
        let odds = |h: usize| g.d.constant(&format!("ENEMY_TARGET_RATE_{}", h + 1), 1).max(1);
        let w: Vec<i32> = heroes.iter().map(|&h| odds(self.units[h].hero.unwrap())).collect();
        heroes[g.rng.weighted(&w)]
    }
    /// What a foe does this time.
    pub(super) fn foe_choice(&mut self, g: &mut Game, i: usize) -> Act {
        let heroes = self.heroes_open();
        if heroes.is_empty() {
            return Act::Nothing;
        }
        let target = self.whom(g, &heroes);
        if let Some(a) = if self.six_game { self.six_will(g, i) } else { None } {
            return a;
        }
        if !self.six_game && self.units[i].has(CONFUSE()) {
            let all: Vec<usize> = (0..self.units.len()).filter(|&k| k != i && self.units[k].up()).collect();
            return Act::Attack(all[g.rng.range(0, all.len() as i32 - 1) as usize]);
        }
        let ai = g.d.i("monster", self.units[i].monster, "script_id");
        let name = g.d.s("monster_ai_script", ai, "script_name").to_lowercase();
        let script = std::fs::read(g.d.root.join("ai").join(format!("{name}.json"))).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        if g.d.ways.gauges {
            if let Some(v) = &script {
                if let Some(mut acts) = self.six_script(g, i, v, Ev::Turn, target) {
                    self.units[i].ai_acted = true;
                    if acts.is_empty() {
                        return Act::Nothing;
                    }
                    let first = acts.remove(0);
                    self.extra.extend(acts.into_iter().map(|a| (i, a)));
                    return first;
                }
            }
        }
        let table = script.and_then(|v| {
            let m = v["Mnemonics"].as_array()?.iter().find(|m| m["mnemonic"] == "Act")?.clone();
            let nums = |k: &str| -> Vec<i32> { m["operands"][k].as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) as i32).collect() };
            Some((nums("iValues"), nums("rValues")))
        });
        let Some(t) = table else { return Act::Attack(target) };
        self.ai_act(g, i, target, t)
    }
    /// What the monsters do before anyone's gauge runs: the first attacks that
    /// stand before the script's SyncAI (Ultros's speeches, Siegfried's).
    pub(super) fn foes_begin(&mut self, g: &mut Game, no_escape: bool) -> Option<Outcome> {
        for i in self.foes_up() {
            let Some(v) = self.script_of(g, i) else { continue };
            let heroes = self.heroes_up();
            if heroes.is_empty() {
                break;
            }
            let target = self.whom(g, &heroes);
            let acts = self.six_script(g, i, &v, Ev::Start, target).unwrap_or_default();
            for a in acts {
                self.units[i].ai_acted = true;
                if self.heroes_up().is_empty() || !self.units[i].can_act() {
                    break;
                }
                if let Some(o) = self.act(g, i, a, no_escape) {
                    return Some(o);
                }
            }
        }
        None
    }
    /// The battle script of unit `i`, if its monster has one.
    fn script_of(&self, g: &Game, i: usize) -> Option<serde_json::Value> {
        let ai = g.d.i("monster", self.units[i].monster, "script_id");
        let name = g.d.s("monster_ai_script", ai, "script_name").to_lowercase();
        std::fs::read(g.d.root.join("ai").join(format!("{name}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok())
    }
    /// FFVI's battle scripts (docs/ff6/BATTLE.md, "Monster scripts").  The
    /// script is read from the top each time the monster has a turn, is hit
    /// or falls.  Condition lines jump to the line their last number names
    /// when they hold (IsMyCondition 12 → its "混乱" (confused) label,
    /// IsCheckHp, IsVariableComparison, DamagedJump, IsRecevieAbility …) and
    /// fall through when not.  Every other line on the way is carried out,
    /// inside a table or not: Act and LoopAct on its turn, the CounterAct
    /// family when hit, FinalAttackAct when it falls.  Of the Act lines one is
    /// used each turn, in order: the monster counts its turns (`ai_turn`) and
    /// the lines are counted from each StartTable; EndTable goes on to the
    /// next or back to the first (`BattleAI.Act`, `StartTable`, `EndTable`).
    /// Returns None when no line of moves is reached on a turn.
    fn six_script(&mut self, g: &mut Game, i: usize, v: &serde_json::Value, ev: Ev, target: usize) -> Option<Vec<Act>> {
        let ms = v["Mnemonics"].as_array()?;
        let nums = |m: &serde_json::Value, k: &str| -> Vec<i32> {
            m["operands"][k].as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) as i32).collect()
        };
        let hit = match ev {
            Ev::Hit(h) => h,
            _ => Struck::default(),
        };
        let mut pc = 0usize;
        let mut any = false;
        let mut chosen: Vec<(i32, usize)> = Vec::new();
        let mut named: Vec<(i32, usize)> = Vec::new();
        // A first attack holds the ordinary move back.
        let first = !self.units[i].ai_acted;
        let mut opened = false;
        // So does a timed one (the Blue Dragon's Tsunami comes alone in its
        // turn: tests/cases/ff6/scripts-timer), but the turn counts.
        let mut timed = false;
        let mut seen: Vec<usize> = Vec::new();
        for _ in 0..4096 {
            let Some(m) = ms.get(pc) else { break };
            seen.push(pc);
            pc += 1;
            let name = m["mnemonic"].as_str().unwrap_or("");
            let iv = nums(m, "iValues");
            let rv = nums(m, "rValues");
            let words: Vec<String> =
                m["operands"]["sValues"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|x| !x.is_empty()).map(str::to_string).collect();
            if let Some((yes, to)) = self.script_asks(g, i, ev, &hit, name, &words, &iv, &rv) {
                if yes && to > 0 {
                    pc = to as usize;
                }
                continue;
            }
            let to = iv.first().copied().unwrap_or(0);
            match name {
                "JumpBattleAI" if to > 0 => pc = to as usize,
                "JumpBattleAI" | "Exit" => break,
                // Only FFVI's fights begin before the gauges do.
                "SyncAI" if matches!(ev, Ev::Start) => break,
                // [number]: another number than the last table's starts the
                // turns over (FFVI's tables all have 0).
                "StartTable" => {
                    any = true;
                    if !matches!(ev, Ev::Start) && self.units[i].ai_table != to {
                        (self.units[i].ai_table, self.units[i].ai_turn) = (to, 0);
                    }
                    self.units[i].ai_line = 0;
                }
                "EndTable" => {
                    if matches!(ev, Ev::Turn) && !opened {
                        let u = &mut self.units[i];
                        u.ai_turn = if u.ai_turn + 1 < u.ai_line { u.ai_turn + 1 } else { 0 };
                    }
                    break;
                }
                _ if self.script_sets(g, i, name, &words, &iv, &rv) => {}
                _ => {
                    let used = match (name, ev) {
                        ("FirstAttackAct" | "FirstLoopAttackAct", Ev::Turn | Ev::Start) => {
                            opened |= first;
                            first
                        }
                        ("TimerAttackAct", Ev::Turn) => {
                            let due = !opened && !timed && self.script_due(g.time, to);
                            timed |= due;
                            due
                        }
                        ("IsUsedConditionTargetAct", Ev::Turn) => !opened && !timed,
                        ("Act" | "LoopAct" | "ActForTarget" | "IsConditionAct" | "ActForConditionTarget" | "ActForConditionTargetOnTurn", Ev::Turn) => {
                            let u = &mut self.units[i];
                            u.ai_line += 1;
                            !opened && !timed && u.ai_line == u.ai_turn + 1
                        }
                        ("FinalAttackAct" | "FinalLoopAttackAct", Ev::Death) => true,
                        (_, Ev::Hit(h)) => {
                            self.script_answers(g, &h, name, &iv, &rv, target, &mut chosen);
                            false
                        }
                        _ => false,
                    };
                    any |= name.contains("Act");
                    if used {
                        let said: Vec<String> = words.into_iter().filter(|x| g.d.has_msg(x)).collect();
                        self.script_speaks(g, i, &said);
                        self.script_moves(g, i, &(name.to_string(), iv, rv), target, &mut chosen, &mut named);
                    }
                }
            }
        }
        if std::env::var_os("FFPR_COVER").is_some() {
            eprintln!("  lines {} {seen:?}", g.d.i("monster", self.units[i].monster, "script_id"));
        }
        if !any {
            return None;
        }
        if six_states::turns_on_its_own(&g.d, &self.units[i]) {
            for (ab, t) in chosen.iter_mut().chain(named.iter_mut()) {
                *t = self.six_muddled(g, *ab);
            }
        }
        let mut acts: Vec<Act> = chosen.into_iter().filter_map(|(ab, t)| self.ai_ability(g, i, t, ab)).collect();
        acts.extend(named.into_iter().map(|(ab, target)| Act::Cast { ab, target, level: -1 }));
        Some(acts)
    }
    /// The questions a script asks: whether it is so, and the line to go on from
    /// then; None when the line is no question.
    #[allow(clippy::too_many_arguments)]
    fn script_asks(&mut self, g: &Game, i: usize, ev: Ev, hit: &Struck, name: &str, words: &[String], iv: &[i32], rv: &[i32]) -> Option<(bool, i32)> {
        let op = words.first().map_or("", |w| w.as_str());
        let a = |k: usize| iv.get(k).copied().unwrap_or(0);
        let side = |s: i32| -> Vec<usize> {
            if s == 1 {
                self.heroes_up()
            } else {
                self.foes_up()
            }
        };
        match name {
            "IsMyCondition" => Some((self.units[i].has(a(0)), a(1))),
            "IsNotCondition" => Some((!self.has_type(&g.d, i, a(0)), a(1))),
            "IsCheckHp" => Some((compare(self.units[i].hp, op, a(0)), a(1))),
            "IsVariableComparison" => Some((compare(self.units[i].ai_vars[a(0).clamp(0, 15) as usize], op, a(1)), a(2))),
            // Only the others are looked at: it may be falling itself (the
            // last words of Long Arm and Visage).
            "IsOnlyAlive" => Some((self.foes_open().iter().all(|&k| k == i), a(0))),
            // Ymir's head goes in and comes out every ten seconds.
            "IsTimerJump" => Some((matches!(ev, Ev::Turn) && self.script_due(g.time, rv.first().copied().unwrap_or(0)), a(0))),
            // [side, who, condition, line, 1 has it / 0 hasn't]: side 2
            // with who 1-9 is the monster in that place of the formation
            // (Ymir's shell asks whether its head, place 2, is hidden);
            // otherwise read as about the monster itself (estimated).
            "IsCondition" => {
                let k = self.placed(a(0), a(1)).unwrap_or(i);
                Some((self.units[k].has(a(2)) == (a(4) == 1), a(3)))
            }
            // Weak to element n now, and struck by element n (Number 024
            // shifts its weakness when hit).
            "IsWeakCheck" => Some((self.units[i].weak.contains(&a(0)), a(1))),
            "IsReverseAttribute" => Some((hit.el != 0 && hit.el == a(0), a(1))),
            // The monster itself has just acted (the original asks whether
            // it chose a move): Ultros counts his turns by it.
            "IsEnemyAttackJump" => Some((matches!(ev, Ev::Turn), a(0))),
            "IsEnemyUnitIndex" => Some((self.units[i].place + 1 == a(0), a(1))),
            // [side, level, line]: the party's average level at most n (estimated).
            "IsLevelCheck" => Some((g.s.average_level() <= a(1), a(2))),
            // Reflect.
            "IsCheckEnemyConditionAllReflex" => Some((self.heroes_up().iter().all(|&k| self.has_type(&g.d, k, 413)), a(0))),
            "IsCheckPlayerConditionAll" => Some((self.heroes_up().iter().all(|&k| self.units[k].has(a(0))), a(1))),
            "IsCheckMp" => Some((compare(self.units[i].mp, op, a(0)), a(1))),
            // [side, slot, line, 2]: the monster in that place (counted
            // from 1) has fallen (estimated reading).
            "IsUnitAlive" => Some((self.foes().any(|k| self.units[k].place + 1 == a(1) && !self.units[k].up()) == (a(3) == 2), a(2))),
            "IsGroupAlive" => Some((self.foes().filter(|&k| self.units[k].monster == self.units[i].monster).all(|k| self.units[k].up()), a(0))),
            "IsUnitAliveCount" => Some((compare(side(a(0)).len() as i32, op, a(1)), a(2))),
            // [side, condition type, 1 has it / 0 hasn't, line]: anyone there.
            "IsCheckUnitStatus" => Some((
                side(a(0))
                    .iter()
                    .chain(self.heroes().filter(|&h| a(0) == 1 && !self.units[h].up()).collect::<Vec<_>>().iter())
                    .any(|&k| self.has_type(&g.d, k, a(1)) == (a(2) == 1)),
                a(3),
            )),
            // An ally in that place was struck: its friend answers.
            "IsReverseUnit" => Some((hit.who != usize::MAX && hit.who != i && self.placed(a(0), a(1)) == Some(hit.who), a(2))),
            "IsCheckPlayerId" => Some((self.heroes().any(|h| self.units[h].hero.is_some_and(|p| g.s.party.get(p).is_some_and(|c| c.cid == a(0)))), a(1))),
            "IsCheckMonsterPTId" => Some((self.formation == a(0), a(1))),
            "DamagedJump" => Some((hit.damaged, a(0))),
            // A theft that came off counts as a hit too (the merchant's and
            // the cadet's clothes).
            "IsRecevieAttackByHit" => Some((hit.damaged && hit.physical || hit.ab == 8 && self.units[i].robbed, a(0))),
            "IsRecevieAbility" | "IsRecevieAbilitySystem" => Some((hit.by != usize::MAX && hit.ab == a(0), a(1))),
            "IsRecevieItem" => Some((hit.item != 0 && hit.item == a(0), a(1))),
            "IsCheckReceiveCommand" | "IsReceiveCommand" => Some((hit.kind != 0 && hit.kind == a(0), a(1))),
            "IsCounterTypeId" => Some((hit.kind != 0 && (a(0) == 1 && hit.physical || a(0) == 2 && !hit.physical), a(1))),
            // FFV: [mode, line] when the script's mode is n (Metamorph's
            // shapes).
            "IsModeSelecting" => Some((self.units[i].ai_mode == a(0), a(1))),
            // FFV: [1 fight / 2 magic / 3 item, line] (estimated).
            "IsCounterTypeIdAllSystemType" => Some((
                hit.kind != 0
                    && match a(0) {
                        1 => hit.physical,
                        3 => hit.item != 0,
                        _ => !hit.physical && hit.item == 0,
                    },
                a(1),
            )),
            // FFV: [side, parameter, 0 = / 1 > / 2 <, value, line]; read
            // as the monster's own HP (estimated: Byblos's 800).
            "IsParameterValue" => Some((
                match a(2) {
                    0 => self.units[i].hp == a(3),
                    1 => self.units[i].hp > a(3),
                    _ => self.units[i].hp < a(3),
                },
                a(4),
            )),
            // FFV: [element, line] when struck by that element.
            "IsRecevieAttribute" => Some((hit.el != 0 && hit.el == a(0), a(1))),
            _ => None,
        }
    }
    /// What a script sets on the monster and those about it; false when the line
    /// is something else.
    #[allow(clippy::too_many_arguments)]
    fn script_sets(&mut self, g: &mut Game, i: usize, name: &str, words: &[String], iv: &[i32], rv: &[i32]) -> bool {
        let op = words.first().map_or("", |w| w.as_str());
        let a = |k: usize| iv.get(k).copied().unwrap_or(0);
        match name {
            "VariableAssign" => self.units[i].ai_vars[a(0).clamp(0, 15) as usize] = a(1),
            // [side, place, condition type]: Naked (668) leaves the
            // merchant or the cadet in his birthday suit, monster 316.
            "IsUnitAddCondition" if a(2) == 668 => {
                if let Some(k) = self.placed(a(0), a(1)) {
                    self.looks_like(g, k, 316);
                }
            }
            "IsUnitAddCondition" => {
                if let (Some(k), Some(c)) = (self.placed(a(0), a(1)), g.d.cond_of_type(a(2))) {
                    self.inflict(&g.d, k, c);
                }
            }
            // What it was about to do is off: its gauge starts over.
            "MonsterActRemove" => {
                if let Some(x) = self.atb.get_mut(i) {
                    *x = 0.0;
                }
            }
            "ModeSet" => self.units[i].ai_mode = a(0),
            "ModeCount" => self.units[i].ai_mode += 1,
            "ExecMsg" => self.units[i].ai_msg_secs = rv.first().copied().unwrap_or(2).max(1) as f32,
            "AttackAfterMes" if self.units[i].ai_after_said => {}
            "AttackAfterMes" => self.units[i].ai_after = words.to_vec(),
            "DeleteExecMsg" => {
                self.units[i].ai_after.clear();
                self.units[i].ai_msg_secs = 0.0;
            }
            // [seconds, variable]: it goes up by one once they are over
            // (the Flame Eater's bombs, Dadaluma's half minute).
            "TimerAddValiable" => {
                if self.script_due(g.time, a(0)) {
                    self.units[i].ai_vars[a(1).clamp(0, 15) as usize] += 1;
                }
            }
            "ValueCalc" => {
                let k = a(0).clamp(0, 15) as usize;
                let v = &mut self.units[i].ai_vars[k];
                *v = if op.contains('－') || op.contains('-') { *v - a(1) } else { *v + a(1) };
            }
            _ => return false,
        }
        true
    }
    /// Whether this many seconds are over on the scripts' clock. If so it goes
    /// back to 0 and stands still until the move now chosen is done. One clock
    /// serves all monsters of a fight (`BattlePlugManager.ElapsedTimeReset`,
    /// `BattleActExection.InitFinishingState`).
    fn script_due(&mut self, now: f32, secs: i32) -> bool {
        let due = self.script_clock >= secs as f32;
        if due {
            if std::env::var_os("FFPR_TOUR").is_some() {
                // (read by `compare.py`, timers)
                eprintln!("timer of {secs} at {now:.2}");
            }
            (self.script_clock, self.script_clock_held) = (0.0, true);
        }
        due
    }
    /// Its words first, if the script lets them show (ExecMsg).
    fn script_speaks(&mut self, g: &mut Game, i: usize, said: &[String]) {
        if said.is_empty() {
            return;
        }
        let secs = if self.units[i].ai_msg_secs > 0.0 { self.units[i].ai_msg_secs } else { 1.5 };
        for w in said {
            self.banner = g.fill_text(g.d.msg(w));
            self.wait(g, turns::speech(g, w, secs));
        }
        self.banner.clear();
        // (its window goes first: 2.3 s for words of 2, case `ymir-clock`)
        if self.six_game {
            self.wait(g, 0.3);
        }
    }
    /// The moves a line of a turn asks for, and at whom: `named` whatever the
    /// move's own reach.
    fn script_moves(&mut self, g: &mut Game, i: usize, (name, iv, rv): &AiLine, target: usize, chosen: &mut Vec<(i32, usize)>, named: &mut Vec<(i32, usize)>) {
        match name.as_str() {
            "LoopAct" | "FirstLoopAttackAct" | "FinalLoopAttackAct" => chosen.extend(iv.iter().map(|&ab| (ab, target))),
            "TimerAttackAct" => chosen.extend(pick_move(g, &iv[1.min(iv.len())..], &rv[1.min(rv.len())..]).map(|ab| (ab, target))),
            // [side, place, move]: at the monster in that place of
            // the formation, whatever the move's own reach (Ymir's
            // shell at its head); else at the hero.
            "ActForTarget" => match self.placed(iv[0], iv[1]) {
                Some(k) => named.push((iv.get(2).copied().unwrap_or(1), k)),
                None => chosen.push((iv.get(2).copied().unwrap_or(1), target)),
            },
            // [condition type, move] at those who have it.
            "IsUsedConditionTargetAct" => {
                if let Some(k) = self.heroes_up().into_iter().find(|&k| self.has_type(&g.d, k, iv[0])) {
                    chosen.push((iv.get(1).copied().unwrap_or(1), k));
                }
            }
            // [condition type, moves...] one of them, at a hero who has it.
            "ActForConditionTargetOnTurn" => {
                if let Some(k) = self.heroes_up().into_iter().find(|&k| self.has_type(&g.d, k, iv[0])) {
                    chosen.extend(pick_move(g, &iv[1..], &rv[1.min(rv.len())..]).map(|ab| (ab, k)));
                }
            }
            // FFV: [condition type, move] at a hero who has it.
            "ActForConditionTarget" => {
                if let Some(k) = self.heroes().find(|&k| self.has_type(&g.d, k, iv[0])) {
                    chosen.push((iv.get(1).copied().unwrap_or(1), k));
                }
            }
            "IsConditionAct" => {
                // 0 the monster itself, 1 the party, 2 its own side.
                let mut who: Vec<usize> = match iv[0] {
                    0 => vec![i],
                    1 => self.heroes().collect(),
                    _ => self.foes_up(),
                };
                who.retain(|&k| self.has_type(&g.d, k, iv[1]));
                if !who.is_empty() {
                    let k = who[g.rng.range(0, who.len() as i32 - 1) as usize];
                    chosen.push((iv.get(2).copied().unwrap_or(1), k));
                }
            }
            _ => chosen.extend(pick_move(g, iv, rv).map(|ab| (ab, target))),
        }
    }
    /// How a monster answers a blow by this line, if at all; every such line
    /// on the way adds its move.
    #[allow(clippy::too_many_arguments)]
    fn script_answers(&mut self, g: &mut Game, h: &Struck, name: &str, iv: &[i32], rv: &[i32], target: usize, chosen: &mut Vec<(i32, usize)>) {
        let by = if h.by < self.units.len() { h.by } else { target };
        // Help and harm by condition only (system 2 and 5: Haste, Steal) go
        // unanswered by the plain lines.
        let harm = !matches!(g.d.i("ability", h.ab, "system_id"), 2 | 5);
        let answers = match name {
            "CounterAct" | "CounterActRandom" | "CounterActAnyConditionTarget" => harm,
            "CounterActAll" | "CounterPlayerAct" | "AllActForCounter" => true,
            "DamagedCounterAct" => h.damaged,
            "CounterActByHit" => h.physical,
            "CounterActReceiveCommand" => h.kind == iv[0],
            "CounterActByAbility" => h.ab == iv[0],
            "CounterActAttribute" | "CounterActAttributeMultiAbility" => h.el != 0 && h.el == iv[0],
            "CounterActByForAiTypeId" => h.kind == iv[0],
            // FFV's own counters.
            "TargetedHitAllCounterAct" | "TargetedHitAllCounterActOne" | "AllActForCounterOne" => true,
            "DamagedCounterActOne" => h.damaged,
            "CounterActRecevieAbility" | "CounterActByAbilityOne" => h.ab == iv[0],
            _ => false,
        };
        if !answers {
            return;
        }
        // Those naming a command or an ability put it first, with
        // a rate of 0.
        let skip = match name {
            "CounterActReceiveCommand"
            | "CounterActByAbility"
            | "CounterActRecevieAbility"
            | "CounterActByAbilityOne"
            | "CounterActAttribute"
            | "CounterActAttributeMultiAbility"
            | "CounterActByForAiTypeId" => 1,
            "CounterActAnyConditionTarget" => 2,
            _ => 0,
        };
        // [side, condition, moves...]: at someone of that side who
        // has the condition, else back at the striker.
        let at = if name == "CounterActAnyConditionTarget" {
            let who: Vec<usize> = if iv[0] == 1 { self.heroes_up() } else { self.foes_up() };
            who.into_iter().find(|&k| self.units[k].has(iv[1])).unwrap_or(by)
        } else {
            by
        };
        chosen.extend(pick_move(g, &iv[skip.min(iv.len())..], &rv[skip.min(rv.len())..]).map(|ab| (ab, at)));
    }
    /// FFVI scripts' [side, place]: the monster in that place (1-9) of the
    /// formation, when side is 2.
    /// A foe wears another monster's picture and name from here on.
    fn looks_like(&mut self, g: &Game, k: usize, monster: i32) {
        let Some(p) = monster_picture(&g.d, monster) else { return };
        self.shadows.push(ground_shadow(&p));
        let feet = self.units[k].y;
        let u = &mut self.units[k];
        (u.w, u.h, u.sprite, u.y) = (p.w, p.h, self.pics.len(), feet);
        u.name = crate::data::strip(g.d.msg(g.d.s("monster", monster, "mes_id_name")));
        self.pics.push(p);
    }
    /// Has a condition of this type (`condition.csv`, condition_type): some
    /// script lines name the type, others the row.
    pub(super) fn has_type(&self, d: &Data, k: usize, ty: i32) -> bool {
        self.units[k].cond.iter().any(|c| d.i("condition", c.0, "condition_type") == ty)
    }
    fn placed(&self, side: i32, place: i32) -> Option<usize> {
        if side != 2 || !(1..=9).contains(&place) {
            return None;
        }
        self.foes().find(|&k| self.units[k].place == place - 1 && !self.units[k].gone && self.units[k].hp > 0)
    }
    /// What a monster's script line does after the battle so far: counters
    /// from those a hero struck, last attacks from those who fell.
    pub(super) fn six_react(&mut self, g: &mut Game, i: usize, act: Act, before: &[(i32, Vec<(i32, i32)>, bool)], no_escape: bool) -> Option<Outcome> {
        let mut hit = Struck { by: i, ..Struck::default() };
        match act {
            // Steal is a move of its own (8), not a blow: Locke's merchant
            // and soldier in South Figaro answer to it.
            Act::Steal { mug: false, .. } => (hit.kind, hit.ab) = (4, 8),
            Act::Attack(_) | Act::Jump(_) | Act::Fall { .. } | Act::Steal { .. } => (hit.kind, hit.ab, hit.physical) = (4, 1, true),
            Act::Cast { ab, .. } => {
                hit.ab = ab;
                hit.el = g.d.i("ability", ab, "attribute_id");
                hit.kind = g.d.i("ability", ab, "type_id");
            }
            Act::Throw { content, .. } => (hit.kind, hit.ab, hit.item, hit.physical) = (-1, 10, crate::data::kind_value(g.d.kind(content)), true),
            Act::Tool { content, .. } | Act::Item { content, .. } => (hit.kind, hit.item) = (-1, crate::data::kind_value(g.d.kind(content))),
            _ => return None,
        }
        if six_states::unanswered(&g.d, hit.ab) {
            return None;
        }
        for k in self.foes().collect::<Vec<_>>() {
            let Some((hp0, c0, up0)) = before.get(k) else { continue };
            let u = &self.units[k];
            let fell = *up0 && !u.up();
            // Whoever is aimed at notices, even when nothing changes (Gau at
            // full health, given dried meat).
            let aimed = matches!(act, Act::Steal { target, .. } | Act::Item { target, .. } | Act::Cast { target, .. } if target == k);
            if !fell && (!*up0 || (u.hp == *hp0 && u.cond == *c0 && !aimed)) {
                // Untouched, but a friend may answer for the one who was hit
                // (the Dream Stooges).
                if g.d.ways.battle == Rules::Six && u.can_act() {
                    let friend = self.foes().filter(|&j| j != k).find(|&j| before.get(j).is_some_and(|b| b.2 && self.units[j].hp < b.0));
                    if let (Some(j), Some(v)) = (friend, self.script_of(g, k)) {
                        let (side, place) = (2, self.units[j].place + 1);
                        let asks = v["Mnemonics"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|m| m["mnemonic"] == "IsReverseUnit" && m["operands"]["iValues"][0] == side && m["operands"]["iValues"][1] == place);
                        if asks {
                            let acts = self.six_script(g, k, &v, Ev::Hit(Struck { who: j, ..hit }), i).unwrap_or_default();
                            for a in acts {
                                if self.heroes_up().is_empty() {
                                    break;
                                }
                                if let Some(o) = self.act(g, k, a, no_escape) {
                                    return Some(o);
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let ev = if fell { Ev::Death } else { Ev::Hit(Struck { damaged: u.hp < *hp0, ..hit }) };
            if !fell && !u.can_act() {
                continue;
            }
            if fell && six_states::silenced(&g.d, u, hit.ab) {
                continue;
            }
            let Some(v) = self.script_of(g, k) else { continue };
            let acts = self.six_script(g, k, &v, ev, i).unwrap_or_default();
            if std::env::var_os("FFPR_TOUR").is_some() {
                eprintln!("tour: {} answers {ev:?} with {acts:?}", self.units[k].name);
            }
            for a in acts {
                if self.heroes_up().is_empty() {
                    break;
                }
                if let Some(o) = self.act(g, k, a, no_escape) {
                    return Some(o);
                }
            }
        }
        None
    }
    fn ai_act(&mut self, g: &mut Game, i: usize, target: usize, (acts, rates): (Vec<i32>, Vec<i32>)) -> Act {
        let n = acts.len().min(rates.len());
        if n == 0 {
            return Act::Attack(target);
        }
        let ab = acts[g.rng.weighted(&rates[..n])];
        self.ai_ability(g, i, target, ab).unwrap_or(Act::Nothing)
    }
    /// A monster's move by its ability number.  FFVI's 696 is "do nothing"
    /// (no name, no effect; the scripts give it as the other half of
    /// "counter 35% of the time").
    fn ai_ability(&mut self, g: &mut Game, i: usize, target: usize, ab: i32) -> Option<Act> {
        Some(match ab {
            696 if g.d.ways.battle == Rules::Six => return None,
            // FFV's "do nothing" is 673 (the Skip command's ability).
            673 if g.d.ways.battle == Rules::Five => return None,
            0 | 1 => Act::Attack(target),
            95 | 3 => {
                // Only the weak think of running from stronger people.
                if g.s.average_level() >= self.units[i].lv + 4 || self.units[i].hp * 2 < self.units[i].mhp {
                    Act::Flee
                } else {
                    Act::Attack(target)
                }
            }
            ab => {
                if !self.six_game && six_states::barred(&g.d, &self.units[i], ab) {
                    return Some(Act::Attack(target));
                }
                let target = match g.d.i("ability", ab, "battle_renge_id") {
                    1 | 2 | 5 if !six_states::turns_on_its_own(&g.d, &self.units[i]) => i,
                    _ => target,
                };
                Act::Cast { ab, target, level: -1 }
            }
        })
    }
    /// What the told move before this one left of everybody, as the
    /// original's driver says it: many of a kind are counted from these lines
    /// (`compare.py`, `blows`).
    fn say_left(&self, g: &mut Game, v: i32) {
        if let Some(told) = g.probe.insert("told", v) {
            let name = |k: i32| match k {
                0 => "heroes".to_string(),
                10 => "foes".to_string(),
                1..=9 => format!("h{k}"),
                _ => format!("f{}", k - 10),
            };
            let mut line = format!("left {} {} {}", told / 10_000, name(told / 100 % 100), name(told % 100));
            for (side, all) in [('h', self.heroes().collect::<Vec<_>>()), ('f', self.foes().collect())] {
                for (k, &i) in all.iter().enumerate() {
                    let u = &self.units[i];
                    let (mp, mmp) = u.hero.map_or((u.mp, g.d.i("monster", u.monster, "mp")), |h| (g.s.party[h].mp, g.s.party[h].mmp));
                    let took = self.took.iter().map(|c| 10_000 + c).filter(|_| side == 'f');
                    let ids: Vec<String> = u.cond.iter().map(|c| c.0).chain(took).map(|c| c.to_string()).collect();
                    line += &format!(" {side}{} {}/{} {mp}/{mmp} [{}]", k + 1, u.hp, u.mhp, ids.join(","));
                }
            }
            println!("{line}");
        }
    }
    /// `act MOVE WHO AT` in a tour: someone does that move at once.
    pub(super) fn act_told(&mut self, g: &mut Game, v: i32) -> Option<Outcome> {
        self.say_left(g, v);
        self.took.clear();
        // everyone well again, so that one move doesn't spoil the next
        for u in &mut self.units {
            if u.lost {
                (u.lost, u.fade) = (false, 1.0);
            }
            (u.hp, u.robbed) = (u.mhp, false);
            u.cond.clear();
            u.clock = Default::default();
            if u.hero.is_none() {
                u.mp = g.d.i("monster", u.monster, "mp");
            }
        }
        g.s.party.iter_mut().for_each(|c| c.mp = c.mmp);
        let (heroes, foes): (Vec<usize>, Vec<usize>) = (self.heroes().collect(), self.foes().collect());
        let one = |k: i32| match k {
            0 => heroes.first().map(|h| h + ALL),
            10 => foes.first().map(|f| f + ALL),
            1..=9 => heroes.get(k as usize - 1).copied(),
            _ => foes.get(k as usize - 11).copied(),
        };
        let (by, at) = (one(v / 100 % 100)? % ALL, one(v % 100)?);
        let ab = v / 10_000;
        let jump = self.units[by].hero.is_some() && self.six_game && g.d.i("ability", ab, "type_id") == six_jump::UP;
        let act = match ab {
            _ if jump => Act::Jump(at),
            12 if self.six_game => Act::Sketch(at),
            8 | 9 if self.six_game => Act::Steal { target: at, mug: ab == 9 },
            _ => Act::Cast { ab, target: at, level: -1 },
        };
        self.act(g, by, act, true)
    }
    /// The order a test wants given in place of a hero's own.
    pub(super) fn told(&mut self, g: &mut Game, i: usize, act: Act) -> Act {
        let hero = self.units[i].hero;
        // `cast MOVE [1]` in a tour: the next hero to act does this instead,
        // to a foe (1: to themselves).
        let act = match hero.and_then(|_| g.probe.remove("cast")) {
            Some(v) => Act::Cast { ab: v / 10, target: if v % 10 == 1 { i } else { self.foes_up().first().copied().unwrap_or(i) }, level: -1 },
            None => act,
        };
        // `use CONTENT` in a tour: the next hero to act uses that thing on a foe.
        let act = match hero.and_then(|_| g.probe.remove("use")) {
            Some(content) => Act::Item { content, target: self.foes_up().first().copied().unwrap_or(i) },
            None => act,
        };
        // The story robot offers Gau (monsters 549 and 550) dried meat.
        let act = match self.foes_up().into_iter().find(|&k| hero.is_some() && g.probe.contains_key("feed") && matches!(self.units[k].monster, 549 | 550)) {
            Some(k) if g.s.items.iter().any(|i| i.0 == 24) => Act::Item { content: 24, target: k },
            _ => act,
        };
        act
    }
}
