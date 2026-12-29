//! Fights met on the way.
use super::*;

impl Game {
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
            (
                self.d.i("encount_area", row, &format!("foot{t:02}_monster_set")),
                self.d.i("foot_information", f, "subtract_steps"),
                self.d.i("foot_information", f, "battle_background_asset_id"),
            )
        } else {
            (self.d.i("map", map, "monster_set_id"), self.d.i("map", map, "subtract_steps"), 0)
        };
        if set <= 0 {
            return Flow::Go;
        }
        // FFVI's Molulu's Charm keeps random battles away; the Ward Bangle
        // makes them half as rare again (`SpcialFlagData.GetEncountValue`).
        let wears = |r: i32| self.s.party.iter().any(|c| c.wears(&self.d, r) > 0);
        if wears(crate::rules::relic::MOLULUS_CHARM) {
            return Flow::Go;
        }
        let sub = if wears(crate::rules::relic::WARD_BANGLE) { sub * 2 / 3 } else { sub };
        self.f.walked += sub;
        if self.f.walked < self.f.need {
            return Flow::Go;
        }
        self.roll_steps();
        let t = self.d.t("monster_set");
        let cols: Vec<(i32, i32)> =
            (1..=20).map(|n| (t.i(set, &format!("monster_set{n}")), t.i(set, &format!("monster_set{n}_rate")))).filter(|p| p.0 > 0).collect();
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
