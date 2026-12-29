//! FFVI: whom a move's effect is shown on. The original works a move out
//! before it is shown (`FunctionGroupInfo.HitCalc`).
use super::*;

/// An effect whose numbers come before it is over: what it still has to do.
pub(super) struct Going {
    was: Vec<Stood>,
    second: Option<i32>,
    arrives: f32,
    /// Whose picture it shows, and which pose that has now.
    wears: Option<(usize, &'static str)>,
    /// When what it brings about is to be seen (`EffectReactionPreset`).
    brings: f32,
    /// where between left and right it sounds
    side: f32,
}

/// A foe's own line in one of misc.json's lists: 263 is hit 65 dots to the
/// side, 270 and 271 at the middle where a move goes for the foot
/// (`EffectEntityController.GetCustomEffectOffset`, `EffectEntity.Init`).
pub(super) fn listed<'a>(d: &'a Data, list: &str, u: &Unit) -> Option<&'a serde_json::Value> {
    d.misc[list].as_array()?.iter().find(|v| u.hero.is_none() && v["monster_id"] == u.monster)
}

impl Battle {
    /// The targets it plays on: not those it misses
    /// (`EffectEntityController.PlayTargets`, hit type Miss), unless the
    /// command is Bushido, Tools, Blitz or Sketch
    /// (`SerialBattleUtility.IsPlayMissActEffect`); Oblivion never does
    /// (`IsNotContainMissActEffectTarget`).
    pub(super) fn six_shown(&mut self, g: &mut Game, i: usize, targets: &[usize], ab: i32, fg: i32, power: i32) -> Vec<usize> {
        const OBLIVION: i32 = 131;
        let always = self.sketches || matches!(g.d.i("ability", ab, "type_id"), 601 | 602 | 604) && ab != OBLIVION;
        if self.rules != Rules::Six || always {
            return targets.to_vec();
        }
        // Everything is worked out as it will be, and then put back.
        let seed = g.rng.0;
        let (units, atb, state, blown, prizes, dog) =
            (self.units.clone(), self.atb.clone(), g.s.clone(), self.story.blown.clone(), self.prizes.clone(), self.dog);
        let (pops, banner) = (std::mem::take(&mut self.pops), self.banner.clone());
        self.come = false;
        g.hush = true;
        let seen = targets
            .iter()
            .copied()
            .filter(|&t| {
                self.pops.clear();
                self.apply(g, i, t, ab, fg, power);
                self.pops.is_empty() || !self.pops.iter().all(|p| p.miss)
            })
            .collect();
        g.hush = false;
        // (each one once: several Reflects can send it to the same)
        self.coming = targets.iter().enumerate().filter(|(k, t)| !targets[..*k].contains(t)).map(|(_, &t)| (t, self.units[t].cond.clone())).collect();
        self.banner = banner;
        (self.units, self.atb, g.s, self.story.blown, self.prizes, self.dog, self.pops) = (units, atb, state, blown, prizes, dog, pops);
        self.hurled = None;
        g.rng.0 = seed;
        seen
    }
    /// Plays an effect up to its end, or up to the moment its numbers show
    /// (`EffectReactionUnique`, DAMAGE_CALC); true then.
    pub(super) fn effect_part(&mut self, g: &mut Game, fx_id: i32, by: usize, at: &[usize]) -> Option<Going> {
        // (at several at once it is in the middle, estimated)
        let side = if let [one] = at { self.side(*one) } else { 0.0 };
        g.se_side(g.d.i("battle_effect_asset", fx_id, "se_asset_id"), side);
        let e = g.effect(fx_id)?;
        let mut spots: Vec<(usize, fx::Spot)> = at.iter().map(|&i| (i, self.spot(&g.d, i))).collect();
        if let [(t, spot)] = &mut spots[..] {
            if let Some(o) = listed(&g.d, "battle_effect_offsets", &self.units[*t]) {
                (spot.x, spot.y) = (spot.x + o["x"].as_f64().unwrap_or(0.0) as f32, spot.y + o["y"].as_f64().unwrap_or(0.0) as f32);
            }
        }
        let reverse = self.units[by].hero.is_none() != self.units[by].turn;
        let mut show = fx::Show::new(e, (by, self.spot(&g.d, by)), &spots, reverse, g.frame as u32 + 1);
        if let Some(blade) = self.falls_with.take() {
            show.falls(blade);
        }
        // FFVI's heroes jump, dash and pose as their moves say.
        let acts = self.rules == Rules::Six && !self.clad(by) && (self.units[by].hero.is_some() || self.leaps.is_some());
        let was = if acts { self.six_begin(by, at, fx_id, g) } else { vec![] };
        if self.leaps.is_some() {
            // (up in the air from the first picture on)
            self.play_story(g, 0.0);
        }
        // Some go on with a second sound once they arrive.
        let second = Some(g.d.i("battle_effect_asset", fx_id, "se_asset_id_2")).filter(|s| *s > 0);
        let (arrives, calc) = (show.arrives(), show.calc_at().filter(|_| self.rules == Rules::Six));
        let brings = show.brings_at().unwrap_or(f32::INFINITY);
        let wears = show.wears().then_some((by, ""));
        self.show = Some(show);
        let mut go = Going { was, second, arrives, wears, brings, side };
        if self.runs_on(g, &mut go, calc.unwrap_or(f32::INFINITY)) {
            return Some(go);
        }
        self.six_finish(g, go.was);
        None
    }
    /// Lets it go on until then; false once it is over.
    fn runs_on(&mut self, g: &mut Game, go: &mut Going, until: f32) -> bool {
        while let Some(t) = self.show.as_ref().map(|s| s.t) {
            if t >= go.arrives {
                if let Some(s) = go.second.take() {
                    g.se_side(s, go.side);
                }
            }
            if t >= until {
                return true;
            }
            if t >= go.brings {
                // (the looks alone; it is done for good with the numbers)
                go.brings = f32::INFINITY;
                for (t, c) in &mut self.coming {
                    std::mem::swap(&mut self.units[*t].cond, c);
                }
                self.come = !self.coming.is_empty();
            }
            if let Some((by, had)) = &mut go.wears {
                let u = &self.units[*by];
                let s = u.hero.and_then(|h| self.sheets.get(h)?.as_ref()).filter(|_| *had != u.pose);
                if let (Some(s), Some(&(x, y, w, h))) = (s, s.and_then(|s| s.rects.get(u.pose))) {
                    *had = u.pose;
                    let pic = {
                        let mut m = Img::new(w, h);
                        m.part(&s.img, (x, y, w, h), 0, 0, O);
                        m
                    };
                    if let Some(show) = &mut self.show {
                        show.wear(&pic);
                    }
                }
            }
            self.pause(g, 0.001);
        }
        false
    }
    /// Takes back what was only shown of a move, before it is really done.
    pub(super) fn six_unshow(&mut self) {
        for (t, c) in std::mem::take(&mut self.coming) {
            if self.come {
                self.units[t].cond = c;
            }
        }
        self.come = false;
    }
    pub(super) fn effect_rest(&mut self, g: &mut Game, mut go: Going) {
        self.runs_on(g, &mut go, f32::INFINITY);
        self.six_finish(g, go.was);
    }
}
