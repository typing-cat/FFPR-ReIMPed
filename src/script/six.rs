//! FFVI's own SysCalls.
use super::*;

/// The stretches of the Serpent Trench that end where the way forks (the
/// original has a function for each stretch; these three ask).
const FORKS: [&str; 3] = ["sc_e_0246_3", "sc_e_0246_6", "sc_e_1501_1"];
/// Seconds before such a stretch ends that its arrows show.
const FORK_SECS: f32 = 3.0;

impl Game {
    /// Scenes that may be skipped here though the original has no skip mark in
    /// them: Terra's memory of Kefka and the crown, on to the cave. Whatever
    /// the skipped part would have left behind is done here.
    pub(super) fn six_skips(&mut self, n: &str) {
        match n {
            "sc_e_0017_2" => self.skip_to = Some((318, 1, "sc_e_0017_4".to_string())),
            "sc_e_0017_4" => {
                self.skip_to = None;
                if let Some(k) = self.d.cond_of_type(crate::battle::IN_ARMOR) {
                    self.s.party.iter_mut().for_each(|c| c.cond.retain(|&c| c != k));
                }
            }
            _ => {}
        }
    }
    /// A scene was skipped, on to this one.
    pub(super) fn six_skipped(&mut self, script: &str) {
        // (what `sc_e_0017_3` does at its end)
        if self.d.game == 6 && script == "sc_e_0017_4" {
            self.end_tune(PLACE, 0.7);
        }
    }
    /// A stretch of the Serpent Trench; the script waits for its end. Before a
    /// fork its last seconds ask for a direction (left if nothing is pressed),
    /// and the map's first variable tells the script which way to go on.
    pub(super) fn ride_trench(&mut self, n: &str) {
        let Some(way) = crate::world::flight_paths::path(n).filter(|_| FORKS.contains(&n)) else {
            return self.fly_to(n);
        };
        let ui = self.d.root.join("ui");
        self.f.arrows =
            ["unselected", "selected02", "selected01"].iter().filter_map(|n| crate::draw::gfx::Img::load(&ui.join(format!("ui_ff6_arrow_{n}.png")))).collect();
        self.f.path = Some((way, 0.0));
        while let Some((_, t)) = self.f.path {
            let asked = t - (way.secs() - FORK_SECS);
            if asked >= 0.0 {
                let now = self.f.fork.is_some_and(|f| f.0);
                let to = if self.hit(crate::device::platform::LEFT) { false } else { now || self.hit(crate::device::platform::RIGHT) };
                if to != now {
                    self.move_sound();
                }
                self.f.fork = Some((to, asked));
            }
            self.field_frame();
            self.end_frame();
        }
        self.f.vars[0] = self.f.fork.take().is_some_and(|f| f.0) as i32;
    }
    /// The capital rises ahead of the airship while the scene holds.
    pub(super) fn capital_rises(&mut self) {
        if let Some(c) = &mut self.f.capital {
            c.0 = Some(0.0);
        }
        self.wait(CAPITAL_SECS);
    }
    /// FFVI's march on Narshe under the opening's staff roll: the low camera,
    /// Narshe's skybox picture, and the scene holds while the walkers go on
    /// (their Lerps take 117 s).
    pub(super) fn opening_march(&mut self) {
        self.march();
        let cards = read_staff(&self.d.root.join("message").join("op_staff.txt"));
        if !cards.is_empty() {
            self.f.staff = Some((cards, self.time));
        }
        while !self.f.jobs.is_empty() && !self.skipping {
            self.field_frame();
            self.end_frame();
        }
    }
    /// FFVI's ending: each hero's name fades or slides in and out,
    /// faces of those who join late, and the staff roll in seven
    /// pieces, each played and then waited for.
    pub(super) fn ending_name(&mut self, n: &str) {
        let who = self.d.ja_names.iter().filter(|(_, j)| n.contains(j.as_str())).max_by_key(|(_, j)| j.chars().count()).map(|p| p.0);
        let step = match n.get("ED名前".len().."ED名前".len() + 2) {
            Some("FI") => Some(crate::field::EdStep::NameIn),
            Some("SO") => Some(crate::field::EdStep::NameOut),
            Some("SI") => Some(crate::field::EdStep::FullIn),
            Some("FO") => Some(crate::field::EdStep::FullOut),
            _ => None,
        };
        self.f.ed_name = step.zip(who).map(|(s, c)| (s, c, 0.0));
    }
    pub(super) fn ending_face(&mut self, n: &str) {
        self.f.face = n.strip_prefix("顔グラ表示：").and_then(|w| self.d.ja_names.iter().find(|(_, j)| w.contains(j.as_str())).map(|p| p.0));
    }
    pub(super) fn ending_roll(&mut self, n: &str) {
        let k: usize = n["スタッフロール再生：".len()..]
            .chars()
            .filter_map(|c| c.to_digit(10).or_else(|| "０１２３４５６７８９".chars().position(|d| d == c).map(|d| d as u32)))
            .fold(0, |a, d| a * 10 + d as usize);
        let parts = read_roll(&self.d.root.join("message").join("roll"), 7);
        if let Some(lines) = parts.get(k.max(1) - 1).filter(|l| !l.is_empty()) {
            self.f.roll = Some((lines.clone(), self.time));
        }
    }
    pub(super) fn wait_for_roll(&mut self) {
        while self.f.roll.is_some() && !self.skipping {
            self.field_frame();
            self.end_frame();
        }
        self.f.roll = None;
    }
    /// Cid's health on the island (ScenarioVariable 2): the seconds
    /// left on the timer. The care script feeds him fish between the
    /// two checks; 29 or less and he dies, over 255 and he is well.
    /// Away on the world map the clock stands still.
    /// (Current.CheckHpAtCidTimer, CheckTimerAtCidTimer, ...)
    pub(super) fn cid_noted(&mut self, name: &str) {
        let left = self.s.timer.as_ref().map_or(0, |t| t.0 as i32);
        if self.s.svars.len() < 3 {
            self.s.svars.resize(3, 0);
        }
        // (A save loaded outside: the clock stands already, and what
        // is left of it was noted before.)
        if !(name.ends_with("停止") && self.s.timer.is_none()) {
            self.s.svars[2] = left;
        }
        if name.ends_with("停止") {
            self.s.timer = None;
        }
    }
    pub(super) fn cid_looked_at(&mut self, name: &str) {
        let left = self.s.svars.get(2).copied().unwrap_or(0);
        if name.ends_with("再開") && self.s.timer.is_some() {
            // Still running (a save loaded in the house).
        } else if (30..=255).contains(&left) || name.ends_with("再開") && left != 0 {
            self.s.timer = Some((left as f32, String::new()));
            (self.s.timer_hidden, self.s.timer_held, self.s.timer_ways) = (true, false, (true, false));
        } else if !name.ends_with("再開") {
            self.s.timer = None;
        }
    }
    pub(super) fn back_in_the_air(&mut self) {
        if let Some((_, x, y, heading, alt)) = self.s.hangs.take().filter(|h| h.0 == self.s.at.map) {
            (self.f.fly.heading, self.f.fly.alt) = (heading, alt);
            self.put_ship(x, y);
        }
    }
    pub(super) fn one_far_picture(&mut self, n: &str) {
        self.f.far_hidden = false;
        self.f.far_only = "１２３４".chars().position(|c| n.contains(c)).map(|i| i as u8 + 1);
        if n == "ファルコン号遠景４スクロール" {
            self.f.far_speed = (192.0, 0.0);
        }
    }
    pub(super) fn swap_puppets(&mut self, n: &str) {
        // "２", "３" name the party, "先頭" its leader alone and
        // "先頭以外" the others; the tower's "NPC" kinds are the
        // leaders' stand-ins. The fight's party (バトルパーティ) is
        // the one being played already; the opera's cast stays.
        let leads = n.contains("先頭") && !n.contains("以外");
        let picks: Vec<(usize, usize, usize)> = if n.contains("２・３") {
            vec![(1, 2, 0), (2, 3, 0)]
        } else if let Some(p) = if n.contains("スロット２") {
            Some(2)
        } else if n.contains("スロット３") {
            Some(3)
        } else {
            None
        } {
            (if n.contains("以外") { 1 } else { 0 }..if leads { 1 } else { 4 }).map(|k| (k, p, k)).collect()
        } else {
            vec![]
        };
        self.swap_cast(&picks);
        // Two story figures stand in for those leaders as they drop
        // on Kefka's Tower (sc_e_0966_4): -16 and -15.
        if n.contains("２・３") {
            self.dress_stand_ins();
        }
    }
    pub(super) fn banon_behind(&mut self) {
        if let Some(c) = self.s.party.iter_mut().find(|c| c.cid == 15) {
            c.back = true;
        }
    }
    /// The best gear for one who joins with nothing on.
    pub(super) fn best_gear_for(&mut self, name: &str) {
        let cid = if name.ends_with("ティナ") { 1 } else { 4 };
        if let Some(k) = self.s.party.iter().position(|c| c.cid == cid) {
            let (s, d) = (&mut self.s, &self.d);
            s.equip_best(d, k);
        }
    }
    /// Cyan's dream: one member goes on alone and finds the others.
    pub(super) fn dream_begins(&mut self) {
        let cids: Vec<i32> = self.s.party.iter().map(|c| c.cid).collect();
        self.s.slots = vec![(cids[..1].to_vec(), None), (cids.get(1).copied().into_iter().collect(), None), (cids.get(2..).unwrap_or(&[]).to_vec(), None)];
        self.s.slot = 1;
        let (s, d) = (&mut self.s, &self.d);
        s.take_party(d, &cids[..1]);
        self.rebuild_men();
    }
    pub(super) fn dream_joins(&mut self, name: &str) {
        let n = if name.contains('１') { 1 } else { 2 };
        if let Some(slot) = self.s.slots.get_mut(n) {
            let more = std::mem::take(&mut slot.0);
            let mut cids: Vec<i32> = self.s.party.iter().map(|c| c.cid).collect();
            cids.extend(more);
            let (s, d) = (&mut self.s, &self.d);
            s.take_party(d, &cids);
            s.slots[0].0 = cids;
            if n == 2 {
                s.slots.clear();
                s.slot = 0;
            }
            self.rebuild_men();
        }
    }
    pub(super) fn coliseum_begins(&mut self) -> Option<End> {
        if self.coliseum() {
            return Some(End::Then("sc_e_0676_1".to_string()));
        }
        None
    }
    /// After the fight everyone is well again.
    pub(super) fn coliseum_heals(&mut self) {
        for c in &mut self.s.party {
            c.cond.clear();
            (c.hp, c.mp) = (c.mhp, c.mmp);
        }
    }
    /// FFVI's own places: the empire's tents, floors and doors that move, Deathgaze.
    pub(super) fn six_call(&mut self, name: &str) -> bool {
        match name {
            "デスゲイズ配置" => self.place_deathgaze(),
            "長老の木影非表示" => self.show_near(1, false),
            n if n.starts_with("帝国軍陣地マスク") => self.tent_roofs(n),
            // Something of the map's that goes on by itself every few seconds:
            // the floors that come and go in the Cave to the Sealed Gate, the
            // doors of Owzer's mansion (`Current.SetGimmickTimer...`).
            "ギミック開始：sc_e_0443" => self.f.start_gimmick("sc_e_0443_t", 3.0),
            "ギミック開始：sc_e_0444" => self.f.start_gimmick("sc_e_0444_t", 3.0),
            "ギミック開始：アウザーの館" => self.f.start_gimmick("sc_e_1063_t", 1.0),
            "ギミック解除：sc_e_0443" => self.f.gimmicks.retain(|g| g.0 != "sc_e_0443_t"),
            "ギミック解除：sc_e_0444" => self.f.gimmicks.retain(|g| g.0 != "sc_e_0444_t"),
            "ギミック解除：アウザーの館" => self.f.gimmicks.retain(|g| g.0 != "sc_e_1063_t"),
            _ => return false,
        }
        true
    }
}
