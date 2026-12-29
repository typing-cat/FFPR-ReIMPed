//! How a foe comes into the fight (`BattleEnemyAnimatorBase.InBattleMoveSetting`),
//! by the monster's `in_type_id`.
use super::*;
use crate::draw::dye;

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    /// 1: stands there from the start (so does 9, FFV's: the original's list ends at 8).
    There,
    /// 2: slides in from the side by half a screen.
    Slide,
    /// 4: drops from above in the same time.
    Drop,
    /// 5: its dots come at random, those at the top first.
    Dots,
    /// 6: a boss, built up from the ground and out of the dark.
    Boss,
    /// 7: hidden until an effect of its own brings it.
    Effect(i32),
    /// 8: FFVI's last ones but Kefka, built up from the ground.
    Ground,
    /// Isn't seen until the fight's script says so.
    Unseen,
}
/// Slides and drops: 1.3 of the way in 0.375 s.
const SPEED: f32 = 1.3 / 0.375;
const SIDE: f32 = 160.0;
const HEIGHT: f32 = 105.0;
/// How dark a boss is at first.
const DARK: f32 = 0.15;
/// The pictures whose darker dots come first, by way.
const BOSS: [&str; 2] = ["dither_boss_128", "dither_boss_256"];
const GROUND: [&str; 1] = ["FF6_Dissotex02"];

impl Way {
    pub fn of(d: &Data, monster: i32, place: i32) -> Way {
        match d.i("monster", monster, "in_type_id") {
            1 | 9 => Way::There,
            4 => Way::Drop,
            5 => Way::Dots,
            6 => Way::Boss,
            7 => six_poses::arrival(d, monster, place),
            8 => Way::Ground,
            _ => Way::Slide,
        }
    }
    /// How far to the left and up it still is after `t` seconds.
    pub fn away(self, t: f32) -> (f32, f32) {
        let left = 1.0 - (t * SPEED).min(1.0);
        match self {
            Way::Slide => (left * SIDE, 0.0),
            Way::Drop => (0.0, left * HEIGHT),
            _ => (0.0, 0.0),
        }
    }
    /// Comes into view where it stands.
    pub fn grows(self) -> bool {
        matches!(self, Way::Dots | Way::Boss | Way::Ground)
    }
    /// Seconds it takes.
    pub fn secs(self) -> f32 {
        match self {
            Way::There | Way::Unseen | Way::Effect(_) => 0.0,
            Way::Slide | Way::Drop => 1.0 / SPEED,
            Way::Dots | Way::Ground | Way::Boss => 1.0,
        }
    }
}
/// The pictures that say which dots of a growing figure come first.
pub struct Growth {
    boss: fall::Dots,
    ground: fall::Dots,
}
impl Growth {
    pub fn new(d: &Data) -> Growth {
        Growth { boss: fall::pictures(d, &BOSS), ground: fall::pictures(d, &GROUND) }
    }
    /// A foe's picture (or its shadow) `t` seconds after it began to grow.
    pub fn show(&self, im: &Img, way: Way, t: f32, dots: &fall::Dots) -> Img {
        let grey = if way == Way::Boss { (DARK + (1.0 - DARK) * t * 128.0 / im.h.max(1) as f32).min(1.0) } else { 1.0 };
        let mut out = im.dyed(0, 0, im.w, im.h, &dye::Dye { mul: [grey, grey, grey, 1.0], ..dye::PLAIN });
        let by = match way {
            Way::Boss => &self.boss,
            Way::Ground => &self.ground,
            _ => dots,
        };
        fall::crumble(&mut out, by, t.min(1.0));
        out
    }
}
