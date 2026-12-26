//! Naming heroes, teaching them, and switching between parties.
use super::*;

impl Game {
    /// Lets the player name a hero (FFVI's name entry in the story).
    pub(super) fn rename(&mut self, cid: i32) {
        let t = self.d.t("character_default_name");
        let def = t.ids.iter().find(|&&i| t.i(i, "character_id") == cid).map(|&i| crate::data::strip(self.d.msg(t.s(i, "mes_id_name")))).unwrap_or_else(|| self.s.name_of(&self.d, cid));
        let ideas: Vec<String> = (1..=60).map(|n| self.d.msg(&format!("MSG_NAME_LIST_{n:02}")).to_string()).filter(|s| !s.starts_with("MSG_")).collect();
        let screen = self.screen;
        // Back keeps the name offered: a name must be given.
        let name = self.name_entry(&def, &ideas).filter(|n| !n.trim().is_empty()).unwrap_or(def);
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
                    _ => match crate::map::Map::load(&self.d, at.map) {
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
