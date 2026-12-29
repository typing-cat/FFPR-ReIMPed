//! The small scenes of a story's fight: who walks, leaps, whirls and fades.
use super::story::KEFKA_STEP;
use super::*;
use crate::battle::story::Story;
use crate::draw::dye;
use crate::fx::Deed;

/// The pictures of `MotionType`, in its order.
pub(super) const MOTIONS: &[&str] = &[
    "Default_00",
    "Default_01",
    "Damage_00",
    "Down_00",
    "Dying_00",
    "LeftAttack_01",
    "LeftAttack_00",
    "Ready_00",
    "RightAttack_01",
    "RightAttack_00",
    "SkillReady_01",
    "SkillReady_00",
    "Win_00",
    "SkillActivate_00",
    "Spin_00",
    "Spin_01",
    "fingerUp",
    "FingerUp_00",
    "FingerUp_01",
    "HandsUp_00",
    "HandsUpB_00",
    "Laugh_00",
    "Laugh_01",
    "Surprise_00",
    "WalkB_00",
    "WalkL_00",
    "WalkL_01",
    "WalkL_02",
    "Idle_00",
    "Default_02",
    "DamageR_00",
    "DyingR_00",
    "LeftAttackR_00",
    "ReadyR_00",
    "WinR_00",
    "WalkB_01",
    "WalkB_02",
    "WalkR_00",
    "WalkR_01",
    "WalkR_02",
    "IdleR_00",
    "CloseEyes_00",
    "CloseEyesL_00",
    "CloseEyesR_00",
    "Fall_00",
    "LookLeft_00",
    "Wink_00",
    "LookDownB_00",
    "FallR_00",
    // (not in the original's list)
    "SurpriseR_00",
];

/// A hero's middle above the feet: half of 32, less 4.  Who is moved stands
/// this far under the point meant (`EffectReactionMoveCharaV2`; the logs of
/// tests/cases/ff6/do-steal, do-bushido and kefka-leo).
pub(super) const UNDER: f32 = 12.0;

/// An effect that moves someone about and has them take poses.
pub struct Play {
    pub(super) who: usize,
    /// Its picture parts, and the colours it gives.
    pub show: Option<fx::Show>,
    pub(super) t: f32,
    pub(super) deeds: Vec<Deed>,
    /// Where each move began, and that it has ended.
    pub(super) began: Vec<Option<(f32, f32)>>,
    pub(super) done: Vec<bool>,
    pub(super) target: Option<usize>,
    /// A hero's own move in a fight, not a scene's.
    pub(super) act: bool,
    /// 1, or -1 for the own move of one who faces the other way: it is
    /// mirrored, a scene's isn't (tests/cases/ff6/kefka-espers).
    pub(super) way: f32,
}
/// Phantom Rush (`EffectReactionMoveCharaVortex`): a tenth of a second to the
/// target's side, then round it on a circle that leans back by 60 degrees.
/// Its middle is half the target's height above its foot.
pub(super) fn whirl(t: f32, spin: f32, from: (f32, f32), foot: (f32, f32), tall: f32) -> (f32, f32) {
    // (beside it by the width of a hero's picture; a little before it)
    const BESIDE: f32 = 32.0;
    const BEFORE: f32 = -10.0;
    const GO: f32 = 0.1;
    let side = (foot.0 - BESIDE, foot.1 + UNDER);
    if t < GO {
        let k = (t / GO).max(0.0);
        return (from.0 + (side.0 - from.0) * k, from.1 + (side.1 - from.1) * k);
    }
    let d = [-BESIDE, -UNDER - tall * 0.5, BEFORE];
    let (s, c) = 60f32.to_radians().sin_cos();
    let axis = [0.0, -s, c];
    let (sa, ca) = ((t - GO) * spin * std::f32::consts::TAU).sin_cos();
    let along = axis[1] * d[1] + axis[2] * d[2];
    let x = d[0] * ca + (axis[1] * d[2] - axis[2] * d[1]) * sa;
    let y = d[1] * ca + axis[2] * d[0] * sa + axis[1] * along * (1.0 - ca);
    (foot.0 + x, foot.1 - tall * 0.5 - y)
}
impl Play {
    pub(super) fn busy(&self) -> bool {
        self.show.is_some() || self.done.iter().any(|d| !d)
    }
}

impl Story {
    /// Nobody moves `who` any longer.
    pub(super) fn plays_end(&mut self, who: usize) {
        self.plays.retain(|p| p.who != who);
    }
}

impl Battle {
    pub(super) fn plays_done(&mut self, g: &mut Game) {
        let mut t = 0.0;
        while t < 40.0 && self.story.plays.iter().any(Play::busy) {
            self.draw(g);
            g.end_frame();
            t += g.dt;
        }
    }
    /// Whether any of these is still moved by an effect.
    pub(super) fn plays_on(&self, who: &[(usize, i32)]) -> bool {
        self.story.plays.iter().any(|p| p.busy() && who.iter().any(|w| w.0 == p.who))
    }
    /// Someone the script names, fallen or not: a character by its number,
    /// a monster by its place.
    pub(super) fn named(&self, g: &Game, side: i32, who: i32) -> Option<usize> {
        if side == 1 {
            self.heroes().find(|&k| g.s.party.get(self.units[k].hero.unwrap()).is_some_and(|c| c.cid == who))
        } else if who <= 0 {
            self.foes_up().first().copied()
        } else {
            self.foes().find(|&k| self.units[k].place == who - 1)
        }
    }
    /// Starts an effect that moves and poses `who`.
    pub(super) fn play(&mut self, g: &mut Game, who: usize, id: i32, target: Option<usize>) {
        self.units[who].away = false;
        self.se_at(g, g.d.i("battle_effect_asset", id, "se_asset_id"), target.unwrap_or(who));
        let Some(e) = g.effect(id) else { return };
        let at = target.unwrap_or(who);
        let spots = [(at, self.spot(&g.d, at))];
        let show = fx::Show::new(e.clone(), (who, self.spot(&g.d, who)), &spots, false, g.frame as u32 + 1);
        let deeds = e.deeds();
        let n = deeds.len();
        // The newest has the say over the same one's looks.
        self.story.plays.retain(|p| p.who != who || p.show.is_some());
        self.story.plays.push(Play { who, show: Some(show), t: 0.0, deeds, began: vec![None; n], done: vec![false; n], target, act: false, way: 1.0 });
    }
    /// The moves and poses of a hero's own act, while its pictures are shown
    /// by `Battle::effect`: the hero's, and those of the heroes it is for.
    pub(super) fn act_moves(&mut self, e: &fx::Effect, by: usize, at: &[usize]) {
        let all = e.deeds();
        let mut parts: Vec<(usize, Vec<Deed>)> = vec![(by, all.iter().filter(|d| d.who == 3 || at == [by]).cloned().collect())];
        for &t in at.iter().filter(|&&t| t != by && self.units[t].hero.is_some()) {
            parts.push((t, all.iter().filter(|d| d.who == 0).cloned().collect()));
        }
        for (who, deeds) in parts.into_iter().filter(|p| !p.1.is_empty()) {
            let n = deeds.len();
            self.story.plays.push(Play {
                who,
                show: None,
                t: 0.0,
                deeds,
                began: vec![None; n],
                done: vec![false; n],
                target: at.first().copied(),
                act: true,
                way: self.units[who].way(),
            });
        }
    }
    /// A pose or a little act of `BattleAnimatorBase`'s, by its number.  The
    /// times are `estimated` but the laugh's (0.15 s a picture, as in
    /// ef_ff6_0460_kefka_003).
    pub(super) fn act_out(&mut self, who: usize, n: i32) {
        self.units[who].away = false;
        let steps: Vec<(f32, usize)> = match n {
            10 => vec![(0.0, 11)],
            17 => vec![(0.0, 13)],
            24 => vec![(0.0, 12)],
            62 => vec![(0.0, 19), (0.6, 0)],
            63 => (0..3).flat_map(|k| [(k as f32 * 0.5, 19), (k as f32 * 0.5 + 0.25, 0)]).collect(),
            64 => (0..16).map(|k| (k as f32 * 0.15, 21 + k % 2)).chain([(2.4, 0)]).collect(),
            65 | 66 => vec![(0.0, 19), (0.5, 0)],
            79 => vec![(0.0, 34)],
            83 => (0..2).flat_map(|k| [(k as f32 * 0.5, 19), (k as f32 * 0.5 + 0.25, 0)]).collect(),
            _ => vec![(0.0, 0)],
        };
        let deeds: Vec<Deed> = steps.into_iter().map(|(t, m)| Deed::pose(t, m)).collect();
        let n = deeds.len();
        self.story.plays.retain(|p| p.who != who || p.show.is_some());
        self.story.plays.push(Play { who, show: None, t: 0.0, deeds, began: vec![None; n], done: vec![false; n], target: None, act: false, way: 1.0 });
    }
    /// Has Kefka take these poses at their times: the first foe (sc_b_0460),
    /// or the one brought in (sc_b_0555).
    pub(super) fn kefka_acts(&mut self, who: Option<usize>, steps: Vec<(f32, &'static str)>) {
        let Some(who) = who else { return };
        let deeds: Vec<Deed> = steps.into_iter().filter_map(|(t, p)| MOTIONS.iter().position(|m| *m == p).map(|m| Deed::pose(t, m))).collect();
        let n = deeds.len();
        self.story.plays.retain(|p| p.who != who || p.show.is_some());
        self.story.plays.push(Play { who, show: None, t: 0.0, deeds, began: vec![None; n], done: vec![false; n], target: None, act: false, way: 1.0 });
    }
    /// Moves the scene's effects on.
    pub(super) fn play_story(&mut self, g: &Game, dt: f32) {
        if let Some(t) = &mut self.story.wags {
            *t += dt;
            let n = (*t / KEFKA_STEP) as i32;
            let kefka = self.foes().next();
            if let (true, Some(k)) = (n > 0, kefka) {
                self.units[k].pose = if n % 2 == 1 { "FingerUp_01" } else { "FingerUp_00" };
            }
        }
        if let Some((now, to)) = &mut self.story.party {
            // A second and a half either way (estimated from the pictures).
            *now += (*to - *now).clamp(-dt / 1.5, dt / 1.5);
            if *now >= 1.0 && *to >= 1.0 {
                self.story.party = None;
            }
        }
        let mut plays = std::mem::take(&mut self.story.plays);
        for p in &mut plays {
            if let Some(s) = &mut p.show {
                self.show_stands(g, s);
            }
            let over = p.show.as_mut().is_some_and(|s| !s.step(dt));
            if let Some(s) = &p.show {
                for i in 0..self.units.len() {
                    let c = s.leaves(i);
                    if c.is_some() || s.frees(i) {
                        self.story.worn.retain(|w| w.0 != i);
                    }
                    if let Some(c) = c {
                        self.story.worn.push((i, c));
                    }
                }
            }
            if over {
                // What the last end did to the sky stays (Kefka's).
                if p.target.is_some_and(|t| self.units[t].ends) {
                    self.story.dim = p.show.as_ref().map(|s| s.backdrop()).filter(|d| *d != dye::PLAIN);
                }
                p.show = None;
            }
            p.t += dt;
            for k in 0..p.deeds.len() {
                let d = &p.deeds[k];
                if p.done[k] || p.t < d.delay {
                    continue;
                }
                if let Some((m, flip)) = d.pose {
                    if p.began[k].is_none() {
                        p.began[k] = Some((0.0, 0.0));
                        self.units[p.who].pose = MOTIONS.get(m).copied().unwrap_or("Default_00");
                        self.units[p.who].flip = flip;
                    }
                }
                if let (true, Some(t)) = (d.dissolve, p.target) {
                    // The picture's dots go by themselves (`Show::melt`).
                    if p.t >= d.delay + d.time {
                        self.units[t].fade = 0.0;
                        self.units[t].hidden = !self.units[t].ends;
                    }
                }
                if let (Some(spin), Some(t)) = (d.whirl, p.target) {
                    let (x, y) = (self.units[p.who].x as f32, self.units[p.who].y as f32);
                    let from = *p.began[k].get_or_insert((x, y));
                    let u = &self.units[t];
                    let at = whirl(p.t - d.delay, spin, from, (u.x as f32, u.y as f32), u.h as f32);
                    let u = &mut self.units[p.who];
                    (u.x, u.y) = (at.0.round() as i32, at.1.round() as i32);
                }
                if let Some(go) = &d.go {
                    let u = &self.units[p.who];
                    let now = (u.x as f32 - fx::MIDDLE.0, fx::MIDDLE.1 - u.y as f32);
                    let start = *p.began[k].get_or_insert(now);
                    let place = |kind: i32, direct: [f32; 2], add: [f32; 2]| -> (f32, f32) {
                        let q = match kind {
                            1 => p.target.map_or(start, |t| {
                                let u = &self.units[t];
                                let up = match go.spot {
                                    _ if !p.act => 0.0,
                                    5 => u.h as f32 * 0.5 - UNDER,
                                    6 if six_hits::listed(&g.d, "battle_effect_center_bottom_to_center", u).is_some() => u.h as f32 * 0.5 - UNDER,
                                    _ => -UNDER,
                                };
                                (u.x as f32 - fx::MIDDLE.0, fx::MIDDLE.1 - u.y as f32 + up)
                            }),
                            2 => (direct[0], direct[1]),
                            3 => self.story.home.get(p.who).map_or(start, |h| (h.0 as f32 - fx::MIDDLE.0, fx::MIDDLE.1 - h.1 as f32)),
                            _ => start,
                        };
                        (q.0 + add[0] * p.way, q.1 + add[1])
                    };
                    let (a, mut b) = (place(go.from, go.a, go.a2), place(go.to, go.b, go.b2));
                    // The end is where the mover's middle comes to, not the feet.
                    let middle = |u: &Unit| if u.hero.is_some() { UNDER } else { u.h as f32 * 0.5 };
                    match (go.to, p.target) {
                        (2, _) => b.1 -= middle(u),
                        (1, Some(t)) if !p.act && go.spot == 5 => b.1 += middle(&self.units[t]) - middle(u),
                        _ => {}
                    }
                    let k = if d.time > 0.0 { ((p.t - d.delay) / d.time).min(1.0) } else { 1.0 };
                    let (x, y) = go.at(k, a, b);
                    let u = &mut self.units[p.who];
                    u.x = (x + fx::MIDDLE.0).round() as i32;
                    u.y = (fx::MIDDLE.1 - y).round() as i32;
                }
                p.done[k] = p.t >= d.delay + d.time;
            }
        }
        plays.retain(Play::busy);
        // One with an end of its own is gone when that is over.
        for i in 0..self.units.len() {
            if self.units[i].ends && !plays.iter().any(|p| p.target == Some(i)) {
                self.units[i].fade = 0.0;
            }
        }
        self.story.plays = plays;
    }
}
