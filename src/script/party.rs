//! Naming heroes, teaching them, and switching between parties.
use super::*;
use crate::screens::six_party::Forming;

impl Game {
    /// Lets the player name a hero (FFVI's name entry in the story).
    pub(super) fn rename(&mut self, cid: i32) {
        let t = self.d.t("character_default_name");
        let def = t
            .ids
            .iter()
            .find(|&&i| t.i(i, "character_id") == cid)
            .map(|&i| crate::data::strip(self.d.msg(t.s(i, "mes_id_name"))))
            .unwrap_or_else(|| self.s.name_of(&self.d, cid));
        let ideas: Vec<String> = (1..=60).map(|n| self.d.msg(&format!("MSG_NAME_LIST_{n:02}")).to_string()).filter(|s| !s.starts_with("MSG_")).collect();
        let screen = self.screen;
        // Back keeps the name offered: a name must be given.
        let job = self.s.party.iter().chain(&self.s.reserve).find(|c| c.cid == cid).map_or_else(|| self.s.fresh(&self.d, cid).job, |c| c.job);
        let name = self.name_entry(Some((cid, job)), &def, &ideas).filter(|n| !n.trim().is_empty()).unwrap_or(def);
        self.screen = screen;
        for c in self.s.party.iter_mut().chain(self.s.reserve.iter_mut()).filter(|c| c.cid == cid) {
            c.name = name.clone();
        }
    }
    /// The Rename Card: one of the party, offered the name they have.
    pub fn rename_someone(&mut self) -> bool {
        let Some(k) = self.pick_member(0, None) else { return false };
        let (cid, now) = (self.s.party[k].cid, self.s.party[k].name.clone());
        self.rename(cid);
        if self.s.party[k].name.trim().is_empty() {
            self.s.party[k].name = now;
        }
        true
    }
    /// Someone learns a run of abilities at once.
    pub(super) fn learn_all(&mut self, cid: i32, abilities: std::ops::RangeInclusive<i32>) {
        if let Some(c) = self.s.party.iter_mut().chain(&mut self.s.reserve).find(|c| c.cid == cid) {
            for a in abilities {
                if !c.known.contains(&a) {
                    c.known.push(a);
                }
            }
        }
    }
    /// FFVI: leaves the party being played where it stands and takes up
    /// party `n` (where it was left, unless `stay`).
    pub fn switch_slot(&mut self, n: usize, stay: bool) {
        self.s.store_slot();
        while self.s.slots.len() < n {
            self.s.slots.push((vec![], None));
        }
        // One takes the other's place: nobody stays behind (Celes would bar
        // the way out of her dressing room).  Only parties that a scene has
        // placed, and that the player switches between, stand about.
        if stay {
            if let Some(s) = self.s.slot.checked_sub(1).and_then(|k| self.s.slots.get_mut(k)) {
                s.1 = None;
            }
        }
        self.s.slot = n;
        let (cids, at) = self.s.slots[n - 1].clone();
        if !cids.is_empty() {
            let (s, d) = (&mut self.s, &self.d);
            s.take_party(d, &cids);
        }
        match at {
            // On the same map only the party's own place changes.
            Some(at) if !stay && at.map == self.s.at.map && !self.f.men.is_empty() => {
                self.s.at = at;
                let e = &mut self.f.men[0];
                (e.x, e.y, e.layer, e.dir, e.mv) = (at.x as f32, at.y as f32, at.layer, at.dir, None);
            }
            Some(at) if !stay && at != self.s.at => {
                let m = match &self.f.map {
                    Some(m) if m.id == at.map => m.clone(),
                    _ => match crate::world::map::Map::load(&self.d, at.map) {
                        Ok(m) => std::rc::Rc::new(m),
                        Err(_) => return,
                    },
                };
                // The sets of the map left stay behind with it.
                if m.id != self.s.at.map {
                    self.s.events.clear();
                }
                self.put_on_map(m, at);
            }
            _ => {}
        }
        self.rebuild_men();
    }
}

impl Game {
    /// FFVI: who is in party n (character numbers; -2 an empty seat).
    pub(super) fn organize_slot(&mut self, op: &Op) {
        let i = &op.i;
        let n = i[0].max(1) as usize;
        let cids: Vec<i32> = i[1..5].iter().copied().filter(|&c| c > 0).collect();
        while self.s.slots.len() < n {
            self.s.slots.push((vec![], None));
        }
        self.s.slots[n - 1] = (cids.clone(), None);
        if self.s.slot == n || self.s.slot == 0 && n == 1 {
            let (s, d) = (&mut self.s, &self.d);
            s.take_party(d, &cids);
            self.rebuild_men();
        }
    }
}

impl Game {
    /// FFVI: everyone's (or the reserve's) equipment back into the
    /// bag, and the strongest put on everyone.
    pub(super) fn strip_gear(&mut self, name: &str) {
        let all = name == "全員の装備を外す";
        let mut back = Vec::new();
        let members = self.s.reserve.iter_mut().chain(if all { Some(self.s.party.iter_mut()) } else { None }.into_iter().flatten());
        for c in members {
            for g in c.gear.iter_mut().filter(|g| **g != 0) {
                back.push(std::mem::take(g));
            }
        }
        for g in back {
            self.s.give(&self.d, g, 1);
        }
    }
    pub(super) fn best_gear(&mut self) {
        for k in 0..self.s.party.len() {
            let (s, d) = (&mut self.s, &self.d);
            s.equip_best(d, k);
        }
    }
    /// Calls that put the fallen back on their feet; true if this was one.
    pub(super) fn revive_call(&mut self, name: &str) -> bool {
        // Back on their feet after a lost fight the story goes on from
        // ("revive if wiped out", "revive everyone knocked out"): 1 HP.
        if name == "全滅してたら蘇生" || name == "戦闘不能キャラを全て蘇生" {
            let all = name == "戦闘不能キャラを全て蘇生" || self.s.party.iter().all(|c| !c.alive());
            if all {
                for c in self.s.party.iter_mut().filter(|c| !c.alive()) {
                    c.revive(1);
                }
            }
            return true;
        }
        false
    }
    /// Calls that ask for a name; true if this was one.
    pub(super) fn name_call(&mut self, name: &str) -> bool {
        // "Name entry: <hero>" (FFVI names its heroes as they appear: Terra
        // at Arvis's house, Locke, Edgar ...).  The game's default name is
        // offered; a name must be given.
        if let Some(who) = name.strip_prefix("名前入力：").or_else(|| name.strip_prefix("名前入力:")) {
            if let Some(cid) = self.d.ja_names.iter().filter(|(_, n)| who.contains(n.as_str())).max_by_key(|(_, n)| n.chars().count()).map(|p| p.0) {
                self.rename(cid);
            }
            return true;
        }
        false
    }
    /// Calls by which someone joins or leaves; true if this was one.
    pub(super) fn join_call(&mut self, name: &str) -> bool {
        // Someone joins or leaves the party (FFII, FFIV, FFV, FFVI). The
        // request names them in Japanese; FFIII's companions only walk along.
        let joins = name.contains("加入");
        if (joins || name.contains("離脱") || name.starts_with("控えに移動")) && !name.contains("同行者") {
            // FFVI's groups and doubles: the ten moogles of the defence, the
            // two ghosts (both nameless), the Mog who chooses a scenario.
            let several: &[i32] = match name.split('：').nth(1) {
                _ if !self.d.ways.people_named => &[],
                Some("モーグリたち") => &[19, 20, 21, 22, 23, 24, 25, 26, 27, 28],
                Some("ゆうれい-１") => &[17],
                Some("ゆうれい-２") => &[18],
                Some("モグ（ナルシェSIM）") => &[29],
                _ => &[],
            };
            if !several.is_empty() {
                for &cid in several {
                    if joins {
                        self.s.join(&self.d, cid);
                    } else {
                        self.s.leave(cid);
                    }
                }
                self.rebuild_men();
                return true;
            }
            let who = self.d.ja_names.iter().filter(|(_, n)| name.contains(n.as_str())).max_by_key(|(_, n)| n.chars().count()).map(|p| p.0);
            if let Some(cid) = who {
                if joins {
                    self.s.join(&self.d, cid);
                } else {
                    self.s.leave(cid);
                    // FFII puts the leaver's gear in the bag: after the Black
                    // Knights, Leon's Broadsword, Buckler and Leather Armor
                    // are there (original, Altair).
                    if self.d.ways.leaver_gear {
                        if let Some(c) = self.s.reserve.iter_mut().find(|c| c.cid == cid) {
                            let mut gear: Vec<i32> = std::mem::take(&mut c.gear).into_iter().filter(|&g| g > 0).collect();
                            // Weapons first, then the rest, as the original lists them.
                            gear.sort_by_key(|&g| !matches!(self.d.kind(g), crate::data::Kind::Weapon(_)));
                            for g in gear {
                                self.s.give(&self.d, g, 1);
                            }
                        }
                    }
                }
                self.rebuild_men();
                return true;
            }
        }
        false
    }
    /// Calls that form parties; true if this was one.
    pub(super) fn form_call(&mut self, name: &str) -> bool {
        // "Form a party" (FFVI), one, two or three.
        if name.starts_with("パーティ編成") && self.d.ways.parties {
            let n = if name.contains('３') {
                3
            } else if name.contains('２') {
                2
            } else {
                1
            };
            let kind = if name.contains("ラストバトル") { Forming::LastBattle } else { Forming::Parties(n) };
            // (`OrganizeEnterOperaParty`: Celes and Locke go in any case)
            self.form(kind, if name.contains("オペラ") { &[7, 2] } else { &[] });
            self.rebuild_men();
            return true;
        }
        false
    }
    /// Calls that switch FFVI's parties in fights of several; true if this was one.
    pub(super) fn switch_call(&mut self, name: &str) -> bool {
        // "RTS: switch the party being played" (the field's party key runs
        // sc_sht_corps, which calls this between a fade out and in).
        // The fight belongs to the party the foe met, whose number is in the
        // map's variable 0; afterwards the one played before goes on.
        if name == "RTS：エンカウントパーティ切替" {
            self.f.before_fight = self.s.slot.max(1);
            let n = self.f.vars[0] as usize + 1;
            if n != self.s.slot.max(1) && self.s.slots.get(n - 1).is_some_and(|s| !s.0.is_empty()) {
                self.switch_slot(n, false);
            }
            return true;
        }
        if name == "RTS：エンカウント前パーティ復元" {
            let n = std::mem::take(&mut self.f.before_fight);
            if n > 0 && n != self.s.slot {
                // Where a scene put the beaten party is where it stays.
                if let Some(e) = self.f.men.first() {
                    (self.s.at.x, self.s.at.y, self.s.at.layer, self.s.at.dir) = (e.tx(), e.ty(), e.layer, e.dir);
                }
                self.switch_slot(n, false);
            }
            return true;
        }
        if name == "RTS：操作パーティ切替" {
            if let Some(n) = self.s.next_slot() {
                self.switch_slot(n, false);
            }
            return true;
        }
        false
    }
}
