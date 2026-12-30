//! How FFVI's heroes come into a fight, stand and step
//! (`FF6BattlePlayerAnimatorBase`; MECHANICS, "How FFVI's heroes move").
use super::arms::{grip, Arm};
use super::*;

const WALK: [&str; 4] = ["WalkL_00", "WalkL_01", "WalkL_02", "WalkL_01"];
const STEP: f32 = 0.1;
/// The effect that brings a foe in (`PlayInbattleEffect` names them): the
/// first Ultros out of the water, the later one and the Skull Dragon out of the
/// ground, Opinicus Fish out of the falls. On the stage three more of the later
/// Ultros wait out of sight; only the one in the fifth place comes.
pub(super) fn arrival(d: &Data, monster: i32, place: i32) -> come::Way {
    match monster {
        _ if d.ways.battle != Rules::Six => come::Way::Slide,
        301 => come::Way::Effect(1037),
        302 if place == 4 => come::Way::Effect(1193),
        302 => come::Way::Unseen,
        338 => come::Way::Effect(1164),
        341 | 342 => come::Way::Effect(1036),
        _ => come::Way::Slide,
    }
}
/// Each hero's own entrance, an effect that moves and poses them
/// (`battle_effect_asset`); Terra and Leo walk in.
fn entrance(cid: i32, opening: u8, turned: bool) -> Option<i32> {
    match cid {
        2..=13 => Some(998 + cid),
        // Umaro's depends on the room there is.
        14 => Some(match (opening, turned) {
            (six_places::BACK, _) | (six_places::SIDE, true) => 1040,
            (six_places::PINCER, false) => 1038,
            (six_places::PINCER, true) => 1039,
            _ => 1012,
        }),
        _ => None,
    }
}
/// A strike (logs of tests/cases/ff6/strike-*): the hop at the foe and its
/// height, how long it takes, how long the hero stays there, and when the
/// damage shows after the hop's beginning.
const HOP: (f32, f32) = (24.0, 8.0);
const HOP_SECS: f32 = 0.125;
const HOP_PARTS: i32 = 8;
const STAY: f32 = 0.54;
const SHOWS: f32 = 1.05;
/// Between a number showing and the next blow of the same attack.
pub(super) const NEXT_BLOW: f32 = 0.15;
/// Before it the hero stands at ease for a moment.
const EASE: f32 = 0.28;
/// From a foe's second flash to its blow.
pub(super) const AIM_SECS: f32 = 0.22;
/// How long a hero holds the arms up before a move that isn't magic (logs of
/// tests/cases/ff6/do-blitz and do-bushido).
pub(super) const ARMS_UP: f32 = 1.17;
/// Being hit: the picture stays until the damage shows, the body gives way
/// two dots at first.
const REEL: f32 = 0.95;
const GIVE: (f32, f32) = (2.0, 0.07);

/// How fast a thrown weapon flies, dots a second, and one quarter turn of it.
const FLIGHT: f32 = 300.0;
const TURN: f32 = 0.05;
/// How long the hero still stands there with it caught again.
const CAUGHT: f32 = 0.2;
/// How many cards or darts are thrown at once, how big one is, how long after
/// one another, and how long each sticks.
const PIECES: u32 = 3;
const PIECE: f32 = 16.0;
const APART: f32 = 0.033;
const STUCK: f32 = 0.067;
/// Ways of being used (`motion_type`), and where a rod's head is in its
/// picture.
/// (dice aren't seen in the hand, only thrown: `strikes-8`)
const DICE: i32 = 1;
const DARTS: i32 = 6;
const ROD: i32 = 8;
const ROD_HEAD: (f32, f32) = (0.3125, 0.75);
/// How long the Ultima Weapon at full strength takes to come down, with its
/// pictures behind it (half a strike's time: `UpdateHoppingAttack`).
const FAN_SECS: f32 = 0.25;
/// Below this damage its blade is short, and below that middling
/// (`DoEffectActFunction.ChangeUltimaWeaponSprite`).
const SHORT: i32 = 500;
const MIDDLING: i32 = 1000;
/// The arc a blade leaves in the air, by weapon and which of its pictures it
/// shows (`WeaponsTrailEffect`, `LoadUltimaWeaponEffect`).
fn trail(w: i32, look: i32) -> i32 {
    match w {
        ULTIMA => [0, 1129, 1124][look as usize],
        2 | 3 | 6 | 9 | 11..=13 | 16 | 18 | 21 | 23 | 39 | 40 | 42 | 43 | 46..=48 | 75 | 76 => 1117,
        4 | 5 | 10 | 22 | 45 | 66 => 1118,
        7 => 1119,
        8 | 15 | 41 => 1120,
        14 | 17 | 44 => 1121,
        63 | 65 | 77 => 1122,
        19 => 1123,
        20 => 1125,
        24 | 27 => 1126,
        25 | 50 => 1127,
        49 | 51 => 1128,
        26 | 28 | 29 | 52 => 1130,
        64 | 70 | 72 => 1131,
        53 => 1132,
        54 | 58 | 60 => 1133,
        55 => 1134,
        56 | 59 => 1135,
        57 => 1136,
        62 => 1137,
        67 | 68 | 79 | 89 => 1138,
        69 | 90 => 1139,
        81 | 86 | 87 => 1140,
        91 => 1141,
        71 | 82 => 1142,
        74 => 1143,
        80 => 1144,
        _ => 0,
    }
}
/// What a hero strikes with: its row, its sheet, how it is moved
/// (`motion_type`) and its hit effect.
struct Blade {
    row: i32,
    sheet: Option<Rc<Sheet>>,
    kind: i32,
    motion: i32,
    fx: i32,
    /// Which of its pictures it shows: the Ultima Weapon's are shorter when it
    /// does little.
    look: i32,
}
impl Blade {
    /// Whether it leaves pictures behind as it comes down.
    fn fans(&self) -> bool {
        self.row == ULTIMA && self.look == 0
    }
}
impl Battle {
    /// The picture of someone walking for `t` seconds.
    pub(super) fn six_walk(t: f32) -> &'static str {
        WALK[(t / STEP) as usize % 4]
    }
    /// Who has an entrance of their own isn't there until the walkers are.
    pub(super) fn six_own_way(&self, g: &Game, i: usize) -> Option<i32> {
        let u = &self.units[i];
        let cid = g.s.party.get(u.hero?)?.cid;
        // (in the armour everyone rides in)
        if self.mech.is_some() || !u.up() {
            None
        } else {
            entrance(cid, self.opening, u.turn)
        }
    }
    /// Whoever an effect brought in and is done stands in their place.
    pub(super) fn arrived(&mut self, who: &[(usize, i32)], home: &[(i32, i32)], all: bool) {
        for w in who {
            if all || !self.plays_on(&[*w]) {
                let u = &mut self.units[w.0];
                (u.x, u.y) = home[w.0];
                if u.hero.is_some() {
                    (u.pose, u.flip) = ("Default_00", false);
                }
            }
        }
    }
    /// How a hero stands who isn't doing anything.
    pub(super) fn six_rest(&self, g: &Game, i: usize) -> &'static str {
        // An order given and not yet carried out shows.
        if let (true, Some(h)) = (self.waits.contains(&i), self.units[i].hero) {
            let magic = if (g.time / 0.2) as i32 % 2 == 0 { "SkillReady_00" } else { "SkillReady_01" };
            // (`AnimStateController.SetAttackAnimByType`, by the ability's type)
            match self.last.get(h) {
                Some(Act::Attack(_) | Act::Steal { .. } | Act::Tool { .. } | Act::Sketch(_)) => return "Ready_00",
                Some(Act::Throw { content, .. }) if matches!(g.d.kind(*content), Kind::Weapon(_)) => return "Ready_00",
                Some(Act::Cast { ab, .. }) => match g.d.i("ability", *ab, "type_id") {
                    // Bushido, Blitz, Lore, Trance, Runic, Slot, Gil Toss, Leap
                    504 | 601 | 602 | 605 | 610 | 613..=615 => return "Ready_00",
                    // Revert, dances and their steps, Shock, Possess, Magitek, Rage, Control
                    603 | 604 | 606 | 612 | 616 | 618 | 619 | 637 | 638 => {}
                    _ => return magic,
                },
                _ => {}
            }
        }
        "Idle_00"
    }
    /// Victory: once round on the spot in 0.3 s, then cheering.
    pub(super) fn six_cheer(&self, g: &Game) -> Option<&'static str> {
        let t = g.time - self.won.filter(|_| self.rules == Rules::Six && self.mech.is_none())?;
        Some(if t < 0.3 {
            ["Win_00", "HandsUp_00", "WinR_00", "HandsUpB_00"][((t / 0.075) as usize).min(3)]
        } else {
            ["Win_00", "WalkL_01"][((t - 0.3) / 0.4) as usize % 2]
        })
    }
    /// How far a hero steps out to act: 16 before the front row's place.
    pub(super) fn six_step(&self, i: usize) -> f32 {
        let u = &self.units[i];
        -(16.0 + if u.six.back && !matches!(self.opening, six_places::PINCER | six_places::SIDE) { 11.0 } else { 0.0 }) * u.way()
    }
    /// The weapon in the hand, raised (1) or brought down (2).
    fn hold(&mut self, g: &Game, i: usize, b: &Blade, shake: i32) {
        if b.motion != DICE {
            self.hold_arm(g, i, b.sheet.as_deref(), b.kind, (shake, b.look));
        }
    }
    /// The blade `secs` seconds into coming down, with its pictures behind it.
    fn fan(&mut self, g: &Game, i: usize, b: &Blade, secs: f32) {
        if let Some(s) = &b.sheet {
            self.fan_arm(g, i, s, b.kind, secs / FAN_SECS);
        }
    }
    /// The rest of its way down, from `secs` on; answers when it was down.
    fn fan_down(&mut self, g: &mut Game, i: usize, b: &Blade, mut secs: f32) -> f32 {
        while secs < FAN_SECS {
            self.fan(g, i, b, secs);
            self.pause(g, 0.001);
            secs += g.dt * self.speed / 1.5;
        }
        secs
    }
    /// The hit's effect on the target.
    fn hit(&mut self, g: &mut Game, i: usize, t: usize, b: &Blade, h: &Hit) {
        if h.hits > 0 {
            if h.crit {
                self.critical(g, b.fx, i);
            }
            self.spark(g, b.fx, i, t);
            if let Some(s) = self.echoes.last_mut() {
                s.rolled(&h.pips);
            }
            // (a comrade hit by mistake)
            if self.units[t].hero.is_some() && t != i {
                self.units[t].pose = "Damage_00";
            }
        }
    }
    /// What the weapon leaves in the air: at the hero, a rod's at its head
    /// (`WeaponsTrailEffect.PlayEffect`). It stays with the hero through the
    /// rest of the hop (`weapons-moogles`): called again, it only moves on.
    fn arc(&mut self, g: &mut Game, i: usize, b: &Blade) {
        let Some(e) = g.effect(trail(b.row, b.look)) else { return };
        let mut at = self.spot(&g.d, i);
        if let (ROD, Some(&(_, _, w, h)), Some((x, y))) = (b.motion, b.sheet.as_ref().and_then(|s| s.rects.get("Default_00")), grip(&g.d, b.kind, 1)) {
            at.x += (x as f32 + ROD_HEAD.0 * w as f32) * self.units[i].way();
            at.y += y as f32 + ROD_HEAD.1 * h as f32;
            (at.w, at.h) = (0.0, 0.0);
        }
        match self.echoes.iter_mut().find(|s| s.plays(&e) && s.from == i) {
            Some(s) => s.stand(0, at, vec![at]),
            None => self.echoes.push(fx::Show::new(e, (i, at), &[(i, at)], self.units[i].turn, g.frame as u32 + 1)),
        }
    }
    /// A way of `HOP.0` dots there (or back) in `HOP_SECS`.
    fn hop(&mut self, g: &mut Game, i: usize, out: bool, mut each: impl FnMut(&mut Battle, &mut Game, f32)) {
        let (home, way) = (self.units[i].y, self.units[i].way());
        let far = if out { HOP.0 } else { self.units[i].shift.abs() };
        for k in 1..=HOP_PARTS {
            let f = k as f32 / HOP_PARTS as f32;
            self.units[i].shift = -far * if out { f } else { 1.0 - f } * way;
            self.units[i].y = home - if out { (HOP.1 * 4.0 * f * (1.0 - f)).round() as i32 } else { 0 };
            each(self, g, f);
            self.wait(g, HOP_SECS / HOP_PARTS as f32);
        }
    }
    /// Throws three cards or darts at `t`, one after the other, with the hit
    /// when the first arrives; each sticks for a moment in a picture of its
    /// own (`InitMultiThrowingWeapons`, `MultiThrowingWeapon.Update`; where
    /// they leave the hand is `estimated`).
    fn fling(&mut self, g: &mut Game, i: usize, t: usize, b: &Blade, h: &Hit) {
        let (u, v) = (&self.units[i], &self.units[t]);
        let (way, flip) = (u.way(), u.turn);
        let from = (u.x as f32 + u.shift - 8.0 * way, u.y as f32 - 12.0);
        let mid = v.x as f32;
        let (w, high) = (v.w as f32, v.h as f32);
        // The near side of the target, up to a quarter of its size off.
        let off = |n: u32| ((g.frame as u32).wrapping_mul(2_654_435_761) >> (n * 5) & 31) as f32 / 15.5 - 1.0;
        let to: Vec<(f32, f32)> = (0..PIECES)
            .map(|k| (mid + (w - PIECE) * 0.5 * way + off(2 * k) * w * 0.25, v.y as f32 - (high + PIECE) * 0.5 + off(2 * k + 1) * high * 0.25))
            .collect();
        let far: Vec<f32> = to.iter().map(|to| ((to.0 - from.0).hypot(to.1 - from.1) / FLIGHT).max(0.05)).collect();
        // (a dart's sheet has the pipe first)
        let first = if b.motion == DARTS { 1 } else { 0 };
        let end = (0..PIECES).map(|k| APART * k as f32 + far[k as usize]).fold(0.0, f32::max) + STUCK;
        let (mut now, mut hit) = (0.0, false);
        while now < end {
            self.arms.clear();
            for (k, (to, far)) in to.iter().zip(&far).enumerate() {
                let since = now - APART * k as f32;
                if !(0.0..far + STUCK).contains(&since) {
                    continue;
                }
                let f = (since / far).min(1.0);
                let at = (from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
                if let Some(s) = &b.sheet {
                    self.arms.extend(Arm::new(s, first + (f >= 1.0) as i32, 0, 5, at, flip));
                }
            }
            if now >= far[0] && !hit {
                hit = true;
                self.hit(g, i, t, b, h);
            }
            self.wait(g, 1.0 / 60.0);
            now += 1.0 / 60.0;
        }
        self.arms.clear();
    }
    /// A blade that flies at `t`, strikes and comes back
    /// (`InitThrowingToTarget`, `UpdateThrowingAttack`): from where it was held
    /// to the target's far edge, there under the straight way and back over
    /// it, by half of what both are high. Answers how long the way back took.
    fn throw_out(&mut self, g: &mut Game, i: usize, t: usize, b: &Blade, h: &Hit) -> f32 {
        let size = b.sheet.as_ref().and_then(|s| s.rects.get("Default_00")).map(|r| (r.2 as f32, r.3 as f32));
        let (Some((w, high)), Some(held)) = (size, grip(&g.d, b.kind, 1)) else {
            self.hit(g, i, t, b, h);
            return 0.0;
        };
        let (u, v) = (&self.units[i], &self.units[t]);
        let (way, flip) = (u.way(), u.turn);
        // (measured from the hero's foot, forward and up; the place aimed at
        // counts from the weapon's own and not from the hero's, as in the original)
        let foot = (u.x as f32 + u.shift, u.y as f32);
        let mid = v.x as f32;
        let half = ((v.w as f32 + w) * 0.5, (v.h as f32 + high) * 0.5);
        let a = (held.0 as f32, held.1 as f32);
        let z = ((mid - foot.0) * way - a.0 - half.0, foot.1 - v.y as f32 - a.1 + half.1);
        let far = ((z.0 - a.0).hypot(z.1 - a.1) / FLIGHT).max(0.05);
        let mut now = 0.0;
        for back in [false, true] {
            let (a, z, lift) = if back { (z, a, half.1) } else { (a, z, -half.1) };
            let mut k = 0.0;
            while k < far {
                let f = k / far;
                let at = (a.0 + (z.0 - a.0) * f, a.1 + (z.1 - a.1) * f + lift * 4.0 * f * (1.0 - f));
                self.arms.clear();
                if let Some(s) = &b.sheet {
                    let middle = (foot.0 + (at.0 + w * 0.5) * way, foot.1 - at.1 - high * 0.5);
                    self.arms.extend(Arm::new(s, 0, -90 * (now / TURN) as i32, 5, middle, flip));
                }
                self.wait(g, 1.0 / 60.0);
                k += 1.0 / 60.0;
                now += 1.0 / 60.0;
            }
            if !back {
                self.hit(g, i, t, b, h);
            }
        }
        self.arms.clear();
        far
    }
    /// A hero's plain attack on `t` until the damage shows: one hop, all the
    /// blows, and the way back (`UpdateHoppingAttack` and the others).
    pub(super) fn six_strike(&mut self, g: &mut Game, i: usize, t: usize, h: &Hit) {
        let mut blades: Vec<Blade> = Vec::new();
        let mut rows = self.six_arms(g, i);
        if rows.is_empty() {
            // (bare hands are a weapon too)
            rows.push(1);
        }
        for row in rows {
            let asset = g.d.i("weapon", row, "battle_equipment_asset_id");
            blades.push(Blade {
                row,
                sheet: g.sheets.get(g.d.s("battle_equipment_asset", asset, "asset_name")),
                kind: g.d.i("battle_equipment_asset", asset, "type_id"),
                motion: g.d.i("battle_equipment_asset", asset, "motion_type"),
                fx: g.d.i("weapon", row, "battle_effect_asset_id"),
                look: match h.dmg {
                    _ if row != ULTIMA => 0,
                    _ if h.hits == 0 => 2,
                    ..SHORT => 2,
                    SHORT..MIDDLING => 1,
                    _ => 0,
                },
            });
        }
        let (k, count) = self.blow;
        let hand = self.units[i].six.hand.min(blades.len() - 1);
        let b = &blades[hand];
        if k == 0 {
            self.wait(g, EASE);
        }
        let pose = |me: &mut Battle, p: &'static str| me.units[i].pose = p;
        // How long the hit has been there when the hero is home again.
        let mut since;
        let mut stays = false;
        if self.units[i].shift != 0.0 {
            // Another blow, on the spot.
            since = self.again(g, i, t, b, h, hand == 1);
        } else if b.motion == DICE {
            // Thrown from a step forward, where the hero stays until the
            // damage shows (tests/cases/ff6/strikes-8).
            self.step_out(g, i, true);
            pose(self, "RightAttack_00");
            self.wait(g, 0.05);
            pose(self, "WalkL_02");
            self.hit(g, i, t, b, h);
            self.wait(g, 0.117);
            pose(self, "Default_00");
            since = 0.117;
            stays = true;
        } else {
            // A swung weapon comes down in the middle of the hop, with its
            // hit and its trail; one that flies is held up all the way.
            let (swings, flies) = (b.motion == 2, matches!(b.motion, 4 | 9));
            let mut down = false;
            // (how long the blade has been coming down, if it fans out)
            let (fans, mut fan) = (b.fans(), 0.0);
            self.hop(g, i, true, |me, g, f| {
                me.units[i].pose = if (swings || flies) && f < 0.5 { "RightAttack_00" } else { "WalkL_02" };
                if swings || flies {
                    if fans && f >= 0.5 {
                        me.fan(g, i, b, fan);
                        fan += HOP_SECS / HOP_PARTS as f32;
                    } else {
                        me.hold(g, i, b, if swings && f >= 0.5 { 2 } else { 1 });
                    }
                }
                if swings && f >= 0.5 && !down {
                    down = true;
                    me.arc(g, i, b);
                    me.hit(g, i, t, b, h);
                } else if down {
                    me.arc(g, i, b);
                }
            });
            if fans {
                fan = self.fan_down(g, i, b, fan);
            }
            self.arms.clear();
            match b.motion {
                2 => {
                    self.wait(g, STAY - (fan - HOP_SECS * 0.5).max(0.0));
                    // (the number's time counts from the start of the hop: `strike-sword`)
                    since = HOP_SECS + STAY;
                }
                3 => {
                    // A spear is thrust: it shows its second picture with the hit.
                    self.hold(g, i, b, 1);
                    self.wait(g, 0.03);
                    self.hit(g, i, t, b, h);
                    self.hold_arm(g, i, b.sheet.as_deref(), b.kind, (1, 1));
                    self.wait(g, 0.27);
                    self.arms.clear();
                    self.wait(g, 0.2);
                    since = 0.47;
                }
                4 => {
                    self.arc(g, i, b);
                    since = self.throw_out(g, i, t, b, h) + CAUGHT;
                    self.wait(g, CAUGHT);
                }
                5 | DARTS => {
                    if b.motion == 5 {
                        // (the pictures: `battle_anim_alias_table`)
                        for k in 0..8 {
                            pose(self, ["HandsUp_00", "WinR_00", "HandsUpB_00", "Win_00"][k % 4]);
                            self.wait(g, 0.0625);
                        }
                        pose(self, "WalkL_02");
                    }
                    self.arc(g, i, b);
                    self.fling(g, i, t, b, h);
                    self.wait(g, CAUGHT);
                    since = CAUGHT;
                }
                7 => {
                    self.hit(g, i, t, b, h);
                    // (the fist jabs: `ChangePunchingWeaponView`)
                    for k in 0..20 {
                        self.hold(g, i, b, 1 + k % 2);
                        self.wait(g, 0.05);
                    }
                    self.arms.clear();
                    since = 1.0;
                }
                _ => {
                    // Rods, and what flies by its own effect.
                    if b.motion == ROD {
                        self.hold(g, i, b, 1);
                        self.arc(g, i, b);
                    }
                    self.hit(g, i, t, b, h);
                    let stay = if b.motion == ROD { 0.6 } else { 1.0 + CAUGHT };
                    self.wait(g, stay);
                    self.arms.clear();
                    since = stay;
                }
            }
        }
        if k + 1 >= count && !stays {
            since += if self.units[i].shift != 0.0 { HOP_SECS } else { 0.0 };
            self.six_home(g, i);
        }
        if self.units[i].shift == 0.0 {
            pose(self, "Default_00");
        }
        self.wait(g, (SHOWS - since).max(0.1));
        if self.units[t].hero.is_some() {
            self.units[t].pose = "Default_00";
        }
    }
    fn again(&mut self, g: &mut Game, i: usize, t: usize, b: &Blade, h: &Hit, left: bool) -> f32 {
        self.units[i].pose = if left { "LeftAttack_00" } else { "RightAttack_00" };
        self.hold(g, i, b, 1);
        self.wait(g, 0.2);
        self.units[i].pose = if left { "WalkL_00" } else { "WalkL_02" };
        self.hold(g, i, b, 2);
        self.arc(g, i, b);
        self.hit(g, i, t, b, h);
        let stay = if b.fans() {
            self.fan_down(g, i, b, 0.0)
        } else {
            self.wait(g, HOP_SECS);
            HOP_SECS
        };
        self.arms.clear();
        stay
    }
    /// Whoever still stands forward when the last blow's number shows (after
    /// throwing dice) walks back meanwhile.
    pub(super) fn six_back(&mut self, g: &mut Game, i: usize, more: bool) {
        if self.rules == Rules::Six && self.plain && !more && self.units[i].hero.is_some() && self.mech.is_none() && self.units[i].shift != 0.0 {
            self.step_out(g, i, false);
        }
    }
    /// Back to the hero's own place.
    pub(super) fn six_home(&mut self, g: &mut Game, i: usize) {
        if self.units[i].shift != 0.0 {
            self.hop(g, i, false, |me, _, f| me.units[i].pose = if f <= 0.5 { "WalkL_00" } else { "WalkL_01" });
            self.units[i].pose = "Default_00";
        }
    }
    /// Sets a hero's own moves going (`Battle::act_moves`); who takes part, and
    /// where they stood, for `six_finish`.
    pub(super) fn six_begin(&mut self, by: usize, at: &[usize], fx: i32, g: &Game) -> Vec<Stood> {
        let Some(e) = g.effect(fx) else { return vec![] };
        if e.deeds().is_empty() {
            return vec![];
        }
        let who: Vec<usize> = std::iter::once(by).chain(at.iter().copied().filter(|&t| t != by && self.units[t].hero.is_some())).collect();
        let was = who
            .iter()
            .map(|&k| {
                let u = &mut self.units[k];
                let old = Stood { k, x: u.x, y: u.y, shift: u.shift, home: self.story.home.get(k).copied().unwrap_or((u.x, u.y)) };
                // (the moves know of places, not of steps)
                u.x += u.shift as i32;
                u.shift = 0.0;
                if let Some(h) = self.story.home.get_mut(k) {
                    *h = self.leaps.filter(|_| k == by).unwrap_or((u.x, u.y));
                }
                old
            })
            .collect();
        self.act_moves(&e, by, at);
        was
    }
    /// The moves come to their end and everyone is back in place.
    pub(super) fn six_finish(&mut self, g: &mut Game, was: Vec<Stood>) {
        let who: Vec<(usize, i32)> = was.iter().map(|w| (w.k, 0)).collect();
        let mut t = 0.0;
        while t < 10.0 && self.plays_on(&who) {
            self.pause(g, 0.001);
            t += g.dt;
        }
        for Stood { k, x, y, shift, home } in was {
            self.story.plays_end(k);
            let u = &mut self.units[k];
            (u.x, u.y, u.shift, u.pose, u.flip) = (x, y, shift, "Default_00", false);
            if let Some(h) = self.story.home.get_mut(k) {
                *h = home;
            }
        }
    }
    /// A foe's blow that `t` keeps off, until "Miss" shows: a guard, and
    /// after a moment what stopped it (`guard_icon`: shield, cloak, blade; of
    /// several any, `estimated`).
    pub(super) fn six_guard(&mut self, g: &mut Game, t: usize) {
        let Some(h) = self.units[t].hero.filter(|_| !self.clad(t) && self.units[t].up()) else { return };
        let icons: Vec<i32> = g.s.party[h]
            .gear
            .iter()
            .map(|&c| match g.d.kind(c) {
                Kind::Weapon(w) => g.d.i("weapon", w, "guard_icon"),
                Kind::Armor(a) => g.d.i("armor", a, "guard_icon"),
                _ => 0,
            })
            .filter(|&n| n > 0)
            .collect();
        self.units[t].pose = "WalkL_00";
        self.wait(g, 0.17);
        if !icons.is_empty() {
            let n = icons[g.rng.range(0, icons.len() as i32 - 1) as usize];
            let name = g.d.s("battle_equipment_asset", n, "asset_name").to_string();
            let b = Blade { row: 0, sheet: g.sheets.get(&name), kind: g.d.i("battle_equipment_asset", n, "type_id"), motion: 0, fx: 0, look: 0 };
            self.hold(g, t, &b, 1);
        }
        self.wait(g, 0.5);
        self.arms.clear();
        self.units[t].pose = "Default_00";
    }
    /// A foe's blow on `t`, until the damage shows.
    pub(super) fn six_reel(&mut self, g: &mut Game, fx: i32, i: usize, t: usize) {
        self.spark(g, fx, i, t);
        let (was, way) = (self.units[t].shift, self.units[t].way());
        let hero = self.units[t].hero.is_some() && !self.clad(t);
        if hero {
            self.units[t].pose = "Damage_00";
            self.units[t].shift = was + GIVE.0 * way;
        }
        self.wait(g, GIVE.1);
        self.units[t].shift = was;
        self.wait(g, REEL - GIVE.1);
        if hero {
            self.units[t].pose = "Default_00";
        }
    }
}
