//! After a won fight: experience, gil, things and new levels.
use super::*;

impl Battle {
    // ---- after the fight -------------------------------------------------
    pub(super) fn victory(&mut self, g: &mut Game) {
        self.spoils = true;
        self.won = Some(g.time);
        self.screen = "results";
        g.auto_battle &= g.settings.keep_auto;
        match g.d.bgm_constant("BGM_BATTLE_WIN") {
            0 => {}
            n => g.music(n),
        }
        for i in self.heroes_up() {
            self.units[i].pose = "Win_00";
            self.units[i].cond.retain(|c| [KO(), STONE(), POISON()].contains(&c.0));
        }
        let beaten: Vec<i32> = self.foes().filter(|&i| !self.units[i].gone).map(|i| self.units[i].monster).collect();
        let boost = |n: i32, k: i32| match k {
            0 => 0,
            1 => n / 2,
            k => n * (1 << (k - 2)),
        };
        let exp: i32 = if self.flags.contains(&NO_EXP) { 0 } else {
            let paid = |(k, &m): (usize, &i32)| beaten[..k].iter().filter(|&&o| o == m).count() < six_states::paid_for(&g.d, self.formation, m);
            beaten.iter().enumerate().filter(|&(k, m)| paid((k, m))).map(|(_, &m)| g.d.i("monster", m, "exp")).sum()
        };
        let doubled = g.s.party.iter().any(|c| c.has_on(&g.d, crate::rules::relic::CAT_EAR_HOOD));
        let gil = if self.flags.contains(&NO_GIL) { 0 } else { boost(beaten.iter().map(|&m| g.d.i("monster", m, "gill")).sum::<i32>() * if doubled { 2 } else { 1 }, g.settings.gil) };
        for (k, &m) in beaten.iter().enumerate() {
            if six_states::counts_once(&g.d, m) && beaten[..k].contains(&m) {
                continue;
            }
            *g.s.kills.entry(m).or_insert(0) += 1;
        }
        // The spoils are shared by those still standing.
        let up: Vec<usize> = self.heroes_up().iter().map(|&i| self.units[i].hero.unwrap()).collect();
        let each = boost(exp / up.len().max(1) as i32, g.settings.exp);
        g.s.give(1, gil);
        let found = self.finds(g, &beaten);
        // Everyone's share, before and after.
        let mut grown: Vec<(usize, Char, Char, i32)> = Vec::new();
        for &h in &up {
            g.s.party[h].hp = self.units[self.hero_at(h)].hp.min(g.s.party[h].mhp);
            let before = g.s.party[h].clone();
            // FFVI's Growth Egg doubles its wearer's share.
            let mine = if g.s.party[h].wears(&g.d, crate::rules::relic::GROWTH_EGG) > 0 { each * 2 } else { each };
            let n = {
                let (s, d, r) = (&mut g.s, &g.d, &mut g.rng);
                s.party[h].gain_exp(d, mine, r)
            };
            grown.push((h, before, g.s.party[h].clone(), n));
        }
        // FFVI: Magic AP for the formation (`get_value`; `get_ap` is 0 in
        // every row); each hero learns from the
        // magicite they hold ("(CHA_N) learned (MAGC_N)!").
        let ap = if g.d.ways.battle == Rules::Six && !self.flags.contains(&NO_EXP) { g.d.i("monster_party", self.formation, "get_value") } else { 0 };
        if g.s.trance && !g.alone && up.iter().any(|&h| g.s.party[h].cid == 1) {
            g.s.trance_ap = (g.s.trance_ap + ap).min(128);
        }
        // FFV: ABP for the job each standing member holds.
        let abp = if g.d.ways.battle == Rules::Five && !self.flags.contains(&NO_EXP) { g.d.i("monster_party", self.formation, "get_ap") } else { 0 };
        let learnt = self.learnt(g, &up, ap);
        let abp_lines = if abp > 0 { Self::job_lines(g, &up, abp) } else { vec![] };
        self.pause(g, 0.9);
        self.share_out(g, gil, boost(exp, g.settings.exp), each, &grown);
        if abp > 0 {
            let head = format!("{}  {abp}", crate::data::strip(g.d.msg("MSG_SYSTEM_144")));
            let mut lines = vec![];
            if !abp_lines.is_empty() {
                lines.extend(abp_lines);
            } else {
                lines.push(String::new());
            }
            self.results(g, &head, &lines);
        }
        if ap > 0 || !learnt.is_empty() {
            let head = format!("{}  {ap}", crate::data::strip(g.d.msg("MSG_SYSTEM_103")));
            let lines = if learnt.is_empty() { vec![String::new()] } else { learnt };
            self.results(g, &head, &lines);
        }
        if !found.is_empty() {
            let t = g.t(25);
            let found: Vec<String> = found.into_iter().map(|(n, k)| if k > 0 { format!("{n}\t{k}") } else { n }).collect();
            self.results(g, &t, &found);
        }
        self.level_ups(g, grown);
    }
    /// What the beaten leave behind, by name; goes into the bag.
    fn finds(&mut self, g: &mut Game, beaten: &[i32]) -> Vec<(String, i32)> {
        let mut found = Vec::new();
        let weights: Vec<i32> = (1..=8).map(|n| g.d.constant(&format!("MONSTER_DROP_RATE_{n}"), 0)).collect();
        let mut finds: Vec<(i32, i32)> = std::mem::take(&mut self.prizes).into_iter().map(|c| (c, 1)).collect();
        for &m in beaten {
            // Whether it has something on it, then which of up to eight
            // (`BattleItemDropPlug.Lot`).
            let rate = g.d.i("monster", m, "drop_rate");
            if rate > 0 && g.rng.range(1, 100) <= rate {
                let n = 1 + g.rng.weighted(&weights);
                let c = g.d.i("monster", m, &format!("drop_content_id{n}"));
                if c > 0 {
                    finds.push((c, g.d.i("monster", m, &format!("drop_content_id{n}_value")).max(1)));
                }
            }
        }
        for (c, n) in finds {
            {
                if g.s.give(c, n) {
                    // FFVI lists each find with its count, alike ones once.
                    let name = g.d.name(c).to_string();
                    if g.d.ways.battle == Rules::Six {
                        match found.iter_mut().find(|f: &&mut (String, i32)| f.0 == name) {
                            Some(f) => f.1 += n,
                            None => found.push((name, n)),
                        }
                    } else {
                        found.push((name, 0));
                    }
                }
            }
        }
        found
    }
    /// The spells and dances learnt in this fight, as lines to show.
    fn learnt(&mut self, g: &mut Game, up: &[usize], ap: i32) -> Vec<String> {
        let mut learnt = Vec::new();
        if ap > 0 {
            for &h in up {
                let got = {
                    let (s, d) = (&mut g.s, &g.d);
                    s.party[h].learn_from_esper(d, ap)
                };
                for ab in got {
                    let name = g.d.plain_name(g.d.content_of_ability(ab));
                    learnt.push(g.d.msg("MSG_SYSTEM_048").replace("(CHA_N)", &g.s.party[h].name).replace("(MAGC_N)", &name));
                }
            }
        }
        if g.d.ways.battle == Rules::Six && !g.alone {
            let mut new: Vec<(usize, i32)> = self.lores_learnt(g).into_iter().flat_map(|(h, l)| l.into_iter().map(move |ab| (h, ab))).collect();
            for &h in up {
                new.extend(self.dance_learnt(g, h).map(|ab| (h, ab)));
            }
            for (h, ab) in new {
                let name = g.d.plain_name(g.d.content_of_ability(ab));
                learnt.push(g.d.msg("MSG_SYSTEM_048").replace("(CHA_N)", &g.s.party[h].name).replace("(MAGC_N)", &name));
            }
        }
        learnt
    }
    /// "(CHA_N)'s job leveled up!", "Learned (MAGC_N)!", "(CHA_N)
    /// mastered (MAGC_N)!" (MSG_SYSTEM_091-093).
    fn job_lines(g: &mut Game, up: &[usize], abp: i32) -> Vec<String> {
        let mut abp_lines: Vec<String> = Vec::new();
        for &h in up {
            let job = g.s.party[h].job;
            let was = g.s.party[h].job_master(&g.d, job);
            let got = {
                let (s, d) = (&mut g.s, &g.d);
                s.party[h].gain_abp(d, abp)
            };
            let name = g.s.party[h].name.clone();
            if !got.is_empty() {
                abp_lines.push(crate::data::strip(&g.d.msg("MSG_SYSTEM_091").replace("(CHA_N)", &name)));
            }
            for c in got {
                abp_lines.push(crate::data::strip(&g.d.msg("MSG_SYSTEM_092").replace("(MAGC_N)", &g.d.plain_name(c))));
            }
            if !was && g.s.party[h].job_master(&g.d, job) {
                abp_lines.push(crate::data::strip(&g.d.msg("MSG_SYSTEM_093").replace("(CHA_N)", &name).replace("(MAGC_N)", &g.job_name(job))));
            }
        }
        abp_lines
    }
    /// A window for everyone who went up a level.
    fn level_ups(&mut self, g: &mut Game, grown: Vec<(usize, Char, Char, i32)>) {
        for (h, before, c, n) in grown {
            if n == 0 {
                continue;
            }
            g.se(911);
            let head = format!("{}  {}", c.name, g.d.sys(28));
            let mut l = vec![format!("{} {} > {}", g.d.sys(52), before.lv, c.lv)];
            for (t, a, b) in [(53, before.mhp, c.mhp), (79, before.str_, c.str_), (80, before.agi, c.agi), (81, before.int, c.int), (82, before.vit, c.vit), (83, before.luck, c.luck)] {
                if b > a {
                    l.push(format!("{} {} > {}", g.d.sys(t), a, b));
                }
            }
            for a in 0..8 {
                if c.max_charges[a] > before.max_charges[a] {
                    l.push(format!("{} {}{}: {} > {}", g.d.sys(43), g.d.sys(52), a + 1, before.max_charges[a], c.max_charges[a]));
                }
            }
            let i = self.hero_at(h);
            (self.units[i].hp, self.units[i].mhp) = (c.hp, c.mhp);
            self.results(g, &head, &l);
        }
    }
    /// The button that closes a window of spoils, just below it.
    fn close_hint(&self, g: &mut Game, y: i32) {
        self.hint(g, y, 1, 380);
    }
    /// A button and its word, right-aligned at `right`, `y` its top.
    fn hint(&self, g: &mut Game, y: i32, word: i32, right: i32) {
        let t = g.t(word);
        let x = right - gfx::text_w(&t);
        g.hi.text(x, y + 4, &t, WHITE);
        let w = g.key_cap(Key::Ok, x, -100);
        g.key_cap(Key::Ok, x - w - 6, y);
    }
    /// Money and experience; the shares run down as they are taken in.
    fn share_out(&mut self, g: &mut Game, gil: i32, exp: i32, each: i32, grown: &[(usize, Char, Char, i32)]) {
        for i in self.heroes_up() {
            self.units[i].pose = "Default_00";
        }
        let mut t = 0.0f32;
        let six = g.d.ways.battle == Rules::Six;
        loop {
            self.draw(g);
            if six {
                // FFVI's own: Gil and EXP on two rows; below, each member's
                // share and what the next level needs; "Next" under it
                // (measured on the original's screen at Narshe, 1280x720,
                // brought to our measure: x*0.6-24, y*0.6+16; the EXP column
                // a little left, as our letters are wider).
                g.hi.window(16, 62, 358, 53);
                g.hi.window(16, 118, 358, 106);
                let (a, b, c) = (g.t(23), g.t(24), g.t(78));
                g.hi.text(29, 73, &a, CYAN);
                g.hi.text_r(182, 73, &gil.to_string(), WHITE);
                g.hi.text(29, 91, &b, CYAN);
                g.hi.text_r(182, 91, &exp.to_string(), WHITE);
                g.hi.text_r(196, 130, &b, CYAN);
                g.hi.text_r(363, 130, &c, CYAN);
                let f = ((t - 0.7) / 1.0).clamp(0.0, 1.0);
                let got = (each as f32 * f) as i32;
                for (k, (_, before, after, _)) in grown.iter().enumerate() {
                    let y = 147 + k as i32 * 17;
                    let first = before.next_exp(&g.d);
                    let next = if got < first { first - got } else { after.next_exp(&g.d) + each - got };
                    g.hi.text(29, y, &after.name, WHITE);
                    g.hi.text_r(196, y, &(each - got).to_string(), WHITE);
                    g.hi.text_r(363, y, &next.to_string(), WHITE);
                }
                self.hint(g, 229, 26, 372);
                g.end_frame();
                t += g.dt;
                if t > 0.3 && (g.hit(pad::OK) || g.hit(pad::BACK)) {
                    g.ok_sound();
                    if t >= 1.7 {
                        return;
                    }
                    t = 1.7;
                }
                if t > 20.0 {
                    return;
                }
                continue;
            }
            g.hi.window(16, 96, 372, 40);
            g.hi.window(16, 138, 372, 134);
            let (a, b, c) = (g.t(23), g.t(24), g.t(78));
            g.pair(30, 109, 126, &a, &gil.to_string());
            g.pair(204, 109, 170, &b, &exp.to_string());
            g.hi.text_r(196, 152, &b, CYAN);
            g.hi.text_r(374, 152, &c, CYAN);
            let f = ((t - 0.7) / 1.0).clamp(0.0, 1.0);
            let got = (each as f32 * f) as i32;
            for (h, before, after, _) in grown {
                let y = 176 + *h as i32 * 22;
                let first = before.next_exp(&g.d);
                let next = if got < first { first - got } else { after.next_exp(&g.d) + each - got };
                g.hi.text(30, y, &after.name, WHITE);
                g.hi.text_r(196, y, &(each - got).to_string(), WHITE);
                g.hi.text_r(374, y, &next.to_string(), WHITE);
            }
            self.close_hint(g, 278);
            g.end_frame();
            t += g.dt;
            if t > 0.3 && (g.hit(pad::OK) || g.hit(pad::BACK)) {
                g.ok_sound();
                if t >= 1.7 {
                    return;
                }
                t = 1.7;
            }
            if t > 20.0 {
                return;
            }
        }
    }
    fn results(&mut self, g: &mut Game, head: &str, lines: &[String]) {
        for page in lines.chunks(9) {
            let mut t = 0.0;
            loop {
                self.draw(g);
                if g.d.ways.battle == Rules::Six {
                    // FFVI's: the heading in the middle of its own window,
                    // the list below with each count after a colon
                    // ("Potion : 1"), "Close" under it (the original at
                    // Narshe; measured as in `share_out`).
                    g.hi.window(16, 62, 358, 36);
                    g.hi.text_c(195, 73, head, WHITE);
                    let h = (page.len() as i32 * 17 + 22).max(122);
                    g.hi.window(16, 102, 358, h);
                    for (k, l) in page.iter().enumerate() {
                        let (name, n) = l.split_once('\t').unwrap_or((l.as_str(), ""));
                        let y = 113 + k as i32 * 17;
                        g.label(29, y, name, WHITE);
                        if !n.is_empty() {
                            g.hi.text(166, y, &format!(": {n}"), WHITE);
                        }
                    }
                    self.hint(g, 106 + h, 1, 372);
                } else {
                    let h = page.len() as i32 * 24 + 28;
                    g.hi.window(16, 96, 372, 40);
                    g.hi.text(30, 109, head, YELLOW);
                    g.hi.window(16, 138, 372, h);
                    for (k, l) in page.iter().enumerate() {
                        g.label(30, 153 + k as i32 * 24, l, WHITE);
                    }
                    self.close_hint(g, 144 + h);
                }
                g.end_frame();
                t += g.dt;
                if (t > 0.3 && (g.hit(pad::OK) || g.hit(pad::BACK))) || t > 20.0 {
                    g.ok_sound();
                    break;
                }
            }
        }
    }
    pub(super) fn leave(&mut self, g: &mut Game) {
        for k in 0..14 {
            self.draw(g);
            g.hi.fade(0xff000000, k as f32 / 13.0);
            g.end_frame();
        }
        let _ = self.zoom;
    }
}
