//! Fights met on the way, and FFVI's Veldt.
use super::*;

impl Game {
    /// FFVI: on foot on the Veldt (footings 31 and 32).
    pub fn on_veldt(&self) -> bool {
        self.d.game == 6 && self.s.ride == 1 && self.map().world && matches!(self.terrain(), 31 | 32)
    }
    /// The Veldt has its own tune (18); off it the world's is back.
    pub(super) fn veldt_music(&mut self) {
        if self.d.game != 6 || !self.map().world || self.s.ride != 1 {
            return;
        }
        let playing = self.mixer().lock().unwrap().music_id;
        if self.on_veldt() {
            if playing != 18 {
                self.music(18);
            }
        } else if playing == 18 {
            let tune = self.world_tune();
            self.music(tune);
        }
    }
    /// The Veldt's fights: each comes from the next group of formations met
    /// before, one of them at random.
    fn veldt_party(&mut self) -> Option<i32> {
        let next = self.s.veldt_at + 1;
        let mut groups: Vec<(i32, Vec<i32>)> = self
            .d
            .misc_rows("beast_field_encount_table")
            .map(|g| {
                let met = g["party_table"].as_array().into_iter().flatten().filter(|p| self.s.veldt.contains(&(p["flag_index"].as_i64().unwrap_or(-1) as i32)));
                (g["group_id"].as_i64().unwrap_or(0) as i32, met.map(|p| p["monster_party_id"].as_i64().unwrap_or(0) as i32).collect::<Vec<i32>>())
            })
            .filter(|g| !g.1.is_empty())
            .collect();
        groups.sort_by_key(|g| g.0);
        let (at, list) = groups.iter().find(|g| g.0 >= next).or(groups.first())?.clone();
        self.s.veldt_at = at;
        Some(list[self.rng.range(0, list.len() as i32 - 1) as usize])
    }
    /// A formation met anywhere can be met on the Veldt from then on.
    pub fn met(&mut self, party: i32) {
        let same = |v: &serde_json::Value| v.as_i64() == Some(party as i64);
        let new: Vec<i32> = self
            .d
            .misc_rows("beast_field_encount_table")
            .flat_map(|g| g["party_table"].as_array().into_iter().flatten())
            .filter(|p| same(&p["encount_target_party_id"]) || p["encount_target_other_ids"].as_array().into_iter().flatten().any(same))
            .filter_map(|p| p["flag_index"].as_i64().map(|k| k as i32))
            .collect();
        self.s.veldt.extend(new);
    }
    pub(super) fn encounter(&mut self) -> crate::script::Flow {
        use crate::script::Flow;
        if !self.settings.encounters || self.f.need <= 0 || self.s.ride == 3 || self.s.ride == 5 {
            return Flow::Go;
        }
        // Areas a scene keeps free of battles (object kind 23,
        // "NonEncountArea": FFVI's Narshe before the world falls, whose
        // own encounters are the World of Ruin's).
        let (x, y) = (self.s.at.x, self.s.at.y);
        if self.f.ents.iter().any(|e| e.obj.kind() == 23 && e.covers(x, y)) {
            return Flow::Go;
        }
        let map = self.s.at.map;
        let m = self.map();
        let (set, sub, bg) = if m.world {
            let t = self.terrain();
            let cell = m.idx(self.s.at.x, self.s.at.y).and_then(|i| m.encounter_cells.get(i)).copied().unwrap_or(0);
            let row = self.d.t("encount_area").find("encount_area_grid_number", cell).unwrap_or(0);
            let f = self.d.t("foot_information").find("type_id", t).unwrap_or(0);
            (self.d.i("encount_area", row, &format!("foot{t:02}_monster_set")), self.d.i("foot_information", f, "subtract_steps"), self.d.i("foot_information", f, "battle_background_asset_id"))
        } else {
            (self.d.i("map", map, "monster_set_id"), self.d.i("map", map, "subtract_steps"), 0)
        };
        if set <= 0 {
            return Flow::Go;
        }
        // FFVI's Molulu's Charm keeps random battles away; the Ward Bangle
        // halves how often they come (SNES rule, estimated).
        let wears = |r: i32| self.s.party.iter().any(|c| c.wears(&self.d, r) > 0);
        if wears(crate::rules::relic::MOLULUS_CHARM) {
            return Flow::Go;
        }
        let sub = if wears(crate::rules::relic::WARD_BANGLE) { sub / 2 } else { sub };
        self.f.walked += sub;
        if self.f.walked < self.f.need {
            return Flow::Go;
        }
        self.roll_steps();
        let t = self.d.t("monster_set");
        let cols: Vec<(i32, i32)> = (1..=20).map(|n| (t.i(set, &format!("monster_set{n}")), t.i(set, &format!("monster_set{n}_rate")))).filter(|p| p.0 > 0).collect();
        if cols.is_empty() {
            return Flow::Go;
        }
        let rates: Vec<i32> = cols.iter().map(|c| c.1).collect();
        let party = cols[self.rng.weighted(&rates)].0;
        let party = self.on_veldt().then(|| self.veldt_party()).flatten().unwrap_or(party);
        match self.fight(party, bg, false, false) {
            crate::battle::Outcome::Lost => Flow::Title,
            _ => {
                self.f.fade = (0xff000000, 1.0);
                // A scene the fight has led to (Gau's first joining).
                if let Some(s) = self.after_fight.take() {
                    let map = self.s.at.map;
                    return self.run_script(&s, map);
                }
                self.fade_in(0.3);
                Flow::Go
            }
        }
    }
}
