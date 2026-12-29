//! FFI's own SysCalls.
use super::*;

impl Game {
    pub(super) fn church_counts(&mut self) {
        let dead: Vec<usize> = (0..self.s.party.len()).filter(|&i| self.s.party[i].cond.contains(&KO()) || self.s.party[i].cond.contains(&STONE())).collect();
        self.f.vars[0] = dead.len().min(2) as i32;
        self.f.church = dead.first().copied();
        self.f.blanks.who = dead.first().map_or(String::new(), |&i| self.s.party[i].name.clone());
    }
    pub(super) fn church_asks(&mut self) -> Option<End> {
        let dead: Vec<usize> = (0..self.s.party.len()).filter(|&i| self.s.party[i].cond.contains(&KO()) || self.s.party[i].cond.contains(&STONE())).collect();
        let names: Vec<String> = dead.iter().map(|&i| self.s.party[i].name.clone()).collect();
        let t = self.d.msg("MSG_MAP0A01_07").to_string();
        self.say(&t, None);
        match self.choose(420, 120, 190, &names, 0, &mut |g| g.field_frame()) {
            Some(k) => {
                self.f.church = Some(dead[k]);
                self.f.blanks.who = names[k].clone();
            }
            None => return Some(End::Done),
        }
        None
    }
    pub(super) fn church_revives(&mut self) {
        if let Some(c) = self.f.church.and_then(|i| self.s.party.get_mut(i)) {
            c.cond.clear();
            c.hp = c.mhp;
        }
    }
    pub(super) fn class_change(&mut self) {
        for c in &mut self.s.party {
            c.job = crate::rules::promoted(c.job);
        }
        self.rebuild_men();
    }
    pub(super) fn opening_words(&mut self, n: &str) {
        let k = n.chars().last().and_then(|c| "１２３４５６７８".chars().position(|d| d == c)).unwrap_or(0);
        // The second one is used twice; its other showing is the raging sea.
        let key = match k {
            1 if self.f.vars[30] == 1 => "MSG_OP_07",
            1 => {
                self.f.vars[30] = 1;
                "MSG_OP_02"
            }
            0 => "MSG_OP_01",
            3 => "MSG_OP_08",
            4 => "MSG_OP_03",
            5 => "MSG_OP_04",
            6 => "MSG_OP_05",
            _ => "MSG_OP_06",
        };
        let t = self.d.msg(key).to_string();
        self.caption(&t);
    }
    /// FFI's ship, canoe and airship as they are handed over, and its two hidden shops.
    pub(super) fn one_call(&mut self, name: &str) -> bool {
        match name {
            "船の入手" => self.s.ship = Some((203, 146)),
            "カヌーの入手" => {
                self.s.canoe = true;
                self.s.give(&self.d, 58, 0);
            }
            "飛行船の入手" => {
                self.s.airship = Some((212, 234));
            }
            "妖精の瓶ショップ" => self.shop(37, "", ""),
            "キャラバンショップ" => self.shop(38, "", ""),
            _ => return false,
        }
        true
    }
}
