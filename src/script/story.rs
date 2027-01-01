//! Commands that lead out of a scene: other maps, fights, titles; and the countdown.
use super::*;

impl Game {
    pub(super) fn set_timer(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        self.s.timer = Some((r[0], op.s[0].clone()));
        (self.s.timer_hidden, self.s.timer_held) = (i[0] == 1, false);
        // Stands still in fights; runs on in scenes.
        self.s.timer_ways = (i[1] == 1, i[3] == 1);
    }
    pub(super) fn change_map(&mut self, op: &Op) -> Option<End> {
        let i = &op.i;
        // The fifth number: the tune isn't faded out, as it plays through
        // several places (`LoadData.SkipFadeoutBgm`; FFVI's prologue).
        self.sounds_leave(i[0], i[4] > 0);
        if self.f.fade.1 < 1.0 {
            self.fade_out(0xff000000, 0.3);
        }
        let forced = op.s[0].clone();
        let title = std::mem::take(&mut self.f.title);
        // With it the party also stays on its chocobo (FFV: Bartz rides
        // Boko into the meteor site; estimated: the number is the tune's).
        let keep = i[4] == 1 && self.s.ride == 5;
        self.s.ride = 1;
        self.enter_map(i[0], i[1]);
        if keep {
            self.s.ride = 5;
        }
        if self.f.title.is_none() {
            self.f.title = title;
        }
        // The third number brings the scene onto a world map seen
        // from the air (FFIV's flight home to Baron); ChangeView 0
        // ends it as usual.
        if i[2] == 1 && self.f.map.as_ref().is_some_and(|m| m.wrap) {
            self.set_bird(true);
        }
        self.field_sounds();
        if forced.is_empty() {
            return Some(match self.map_script() {
                Flow::Go => End::Done,
                Flow::Title => End::Title,
                Flow::Reload => End::Reload,
            });
        }
        self.f.title = None;
        Some(End::Then(forced))
    }
    pub(super) fn encounter_line(&mut self, op: &Op) -> Option<End> {
        let i = &op.i;
        let bg = if self.d.is_world(self.s.at.map) { self.d.i("foot_information", self.terrain(), "battle_background_asset_id") } else { 0 };
        // A lost fight ends the game, unless the script that
        // follows asks how it went (FFVI: the story goes on).
        let asks = !op.s[0].is_empty()
            && Code::load(self, &op.s[0], self.s.at.map).is_some_and(|c| c.ops.iter().any(|o| o.name == "SysCall" && o.s[0] == "戦闘結果取得"));
        self.may_lose = asks;
        // One of up to four line-ups.
        let mut line = i[0];
        if op.name == "Encount" {
            let any: Vec<i32> = i[..4].iter().copied().filter(|&p| p > 0).collect();
            if any.len() > 1 {
                line = any[self.rng.range(0, any.len() as i32 - 1) as usize];
            }
        }
        self.fight_opens = if op.name == "Encount" { i[4] } else { 0 };
        let out = self.fight(line, bg, true, op.name == "EncountBoss");
        self.may_lose = false;
        self.battle_result = match out {
            crate::battle::Outcome::Won => 1,
            crate::battle::Outcome::Lost => 2,
            crate::battle::Outcome::Fled => 3,
        };
        if let (crate::battle::Outcome::Lost, false) = (out, asks) {
            return Some(End::Title);
        }
        self.f.fade = (0xff000000, 1.0);
        self.f.fade_to = (1.0, 1.0);
        if op.s[0].is_empty() {
            self.fade_in(0.3);
        } else {
            // The following script shows the picture again when it wants to.
            let has = Code::load(self, &op.s[0], self.s.at.map).is_some_and(|c| c.ops.iter().any(|o| o.name == "FadeIn"));
            if !has {
                self.f.fade_to = (0.0, 3.0);
            }
            // Companions the scene before had placed are gone after the fight: the
            // scenes that want them show or place them anew (seen in the data of
            // FFIV to FFVI: Terra stood on foot beside her own chocobo).
            for e in self.f.men.iter_mut().skip(1) {
                (e.alpha, e.alpha_to) = (0.0, 0.0);
            }
            // Map actors seated in a vehicle are companions of that scene too.
            // They leave after the fight; a following script may add them back.
            let next = Code::load(self, &op.s[0], self.s.at.map);
            let kept: std::collections::BTreeSet<i32> =
                next.as_ref().into_iter().flat_map(|code| &code.ops).filter(|op| op.name == "RideVehicleNPC" && op.i[1] != 0).map(|op| op.i[1]).collect();
            for e in self.f.ents.iter_mut().filter(|e| e.ride > 0 && !kept.contains(&e.id)) {
                (e.alpha, e.alpha_to, e.ride) = (0.0, 0.0, 0);
            }
            return Some(End::Then(op.s[0].clone()));
        }
        None
    }
    pub(super) fn cast_telepo(&mut self, op: &Op) -> Option<End> {
        let i = &op.i;
        let t = if i[0] != 0 { self.s.telepo.pop() } else { self.s.telepo.first().copied() };
        let Some([m, p, ..]) = t else {
            self.fade_in(0.3);
            return Some(End::Done);
        };
        if i[0] == 0 || self.d.is_world(m) {
            self.s.telepo.clear();
        }
        if self.f.fade.1 < 1.0 {
            self.fade_out(0xff000000, 0.3);
        }
        Some(match self.arrive(m, p) {
            Flow::Go => End::Done,
            Flow::Title => End::Title,
            Flow::Reload => End::Reload,
        })
    }
    pub(super) fn auto_save_line(&mut self) {
        self.sync_place();
        self.autosave();
    }
    pub(super) fn open_save_window(&mut self) {
        self.sync_place();
        self.save_screen(false);
    }
    pub(super) fn go_to_title(&mut self) -> Option<End> {
        if let Some(s) = self.loading.take() {
            self.s = *s;
            return Some(End::Reload);
        }
        Some(End::Title)
    }
}
