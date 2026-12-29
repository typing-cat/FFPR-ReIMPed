//! How a beaten foe leaves the fight: the same code in all six games
//! (`BattleEnemyAnimatorBase.DownStart`, `NormalDownUpdate`), chosen by the
//! monster's `disappear_type_id`:
//! 1 crumbles in a second; 2 shakes and sinks as it crumbles for ten;
//! 3 has an effect of its own; 4 slides off to the left; 5 is 2 after the
//! ground has flashed twice.
use super::*;
use crate::draw::dye;

/// From a number's first dot to the fall (recorded at 30 frames a second, FFVI: 0.95).
const AFTER_NUMBER: f32 = 0.95;
/// Without a number: only the wait that follows one (its last 0.14 s).
const AFTER_BLOW: f32 = 0.14;
const SECS: f32 = 1.0;
const GREAT_SECS: f32 = 10.0;
/// Two of FFVI's take longer (`NormalDownUpdate` names them).
const SLOW: [i32; 2] = [296, 297];
const SLOW_SECS: f32 = 35.0;
/// A great foe is this far to one side, then to the other, in this time.
const SHAKE: (f32, f32) = (1.0, 0.2);
/// Off to the left: this far, 0.7 of the way in a second.
const SLIDE: (f32, f32) = (300.0, 0.7);
/// What a falling foe looks like: the green taken out (`_DissovleColor`).
pub const DYE: dye::Dye = dye::Dye { mul: [1.0, 0.0, 1.0, 1.0], ..dye::PLAIN };
/// Which dots go first, for figures up to 128 dots and for larger ones
/// (`EntityMeshRenderer.SetDisovleTex`).
const PICTURES: [&str; 2] = ["monster_dithering_tex_128_custom", "monster_dithering_tex_256_custom"];
pub type Dots = Vec<Img>;
pub fn dots(d: &Data) -> Dots {
    pictures(d, &PICTURES)
}
pub fn pictures(d: &Data, names: &[&str]) -> Dots {
    names.iter().filter_map(|n| Img::load(&crate::base::games::resolve(&d.root.join("effect").join(format!("{n}.png"))))).collect()
}
/// Takes away the dots that have gone when `left` is left: one dot of the
/// picture to one of the figure, middle on middle. Brighter ones go first.
pub fn crumble(im: &mut Img, dots: &Dots, left: f32) {
    let Some(by) = dots.iter().find(|p| p.w >= im.w && p.h >= im.h).or(dots.last()) else { return };
    let (dx, dy, w) = ((by.w - im.w).div_euclid(2), (by.h - im.h).div_euclid(2), im.w);
    let left = left * 255.0;
    for (i, p) in im.px.iter_mut().enumerate() {
        let (x, y) = ((i as i32 % w + dx).rem_euclid(by.w), (i as i32 / w + dy).rem_euclid(by.h));
        if (by.px[(y * by.w + x) as usize] >> 16 & 255) as f32 - 1.0 >= left {
            *p = 0;
        }
    }
}

#[derive(Clone, Default)]
pub struct Fall {
    /// `disappear_type_id`.
    pub kind: i32,
    /// How long it takes to go.
    secs: f32,
    /// Seconds since it was beaten, and since a number was last shown on it.
    beaten: f32,
    pub number: f32,
    /// The ground has begun to flash for it.
    flash: bool,
    /// Seconds since it began to go.
    pub(super) t: Option<f32>,
}
/// How a falling foe is drawn: what is left of it, how far aside and down.
pub struct Going {
    pub left: f32,
    pub aside: f32,
    pub down: f32,
    pub dye: Option<dye::Dye>,
}
impl Fall {
    pub fn of(d: &Data, monster: i32) -> Fall {
        let kind = d.i("monster", monster, "disappear_type_id");
        let secs = match kind {
            2 | 5 if d.ways.battle == Rules::Six && SLOW.contains(&monster) => SLOW_SECS,
            2 | 5 => GREAT_SECS,
            4 => 1.0 / SLIDE.1,
            _ => SECS,
        };
        Fall { kind, secs, number: f32::MAX, ..Fall::default() }
    }
    pub fn going(&self, h: i32) -> Option<Going> {
        let t = self.t?;
        let part = (t / self.secs).min(1.0);
        Some(match self.kind {
            4 => Going { left: 1.0, aside: -SLIDE.0 * part, down: 0.0, dye: None },
            2 | 5 => {
                let side = if (t / SHAKE.1).fract() < 0.5 { SHAKE.0 } else { -SHAKE.0 };
                Going { left: 1.0 - part, aside: side, down: (h as f32 / 2.0 * part).floor(), dye: Some(DYE) }
            }
            _ => Going { left: 1.0 - part, aside: 0.0, down: 0.0, dye: Some(DYE) },
        })
    }
}

impl Battle {
    /// Moves the beaten foes on by `dt` seconds.
    pub(super) fn falls(&mut self, g: &mut Game, dt: f32) {
        for i in 0..self.units.len() {
            let u = &mut self.units[i];
            if u.hero.is_some() || u.ends || u.away {
                continue;
            }
            u.fall.number += dt;
            if u.up() || u.hidden || u.gone {
                (u.fall.beaten, u.fall.flash, u.fall.t) = (0.0, false, None);
                continue;
            }
            if u.fade <= 0.0 {
                continue;
            }
            u.fall.beaten += dt;
            if let Some(t) = u.fall.t.as_mut() {
                *t += dt;
                if *t >= u.fall.secs {
                    u.fade = 0.0;
                }
                continue;
            }
            if u.fall.beaten < AFTER_BLOW || u.fall.number < AFTER_NUMBER {
                continue;
            }
            let kind = u.fall.kind;
            if kind == 5 && self.ground_flashes(g, i) {
                continue;
            }
            self.units[i].fall.t = Some(0.0);
            self.fall_sound(
                g,
                i,
                match kind {
                    2 | 5 => g.d.constant("SOUND_WHEN_DISAPPEAR_2", 16),
                    4 => 17,
                    _ => g.d.constant("SOUND_WHEN_DISAPPEAR_1", 15),
                },
            );
        }
    }
    /// Foes falling together sound once.
    pub(super) fn fall_sound(&mut self, g: &mut Game, i: usize, id: i32) {
        if self.death_at != (g.time, id) {
            self.death_at = (g.time, id);
            self.se_at(g, id, i);
        }
    }
    /// The flashes before a boss goes: begun once, and whether they still last.
    fn ground_flashes(&mut self, g: &mut Game, i: usize) -> bool {
        let Some(id) =
            g.d.t("battle_effect_asset").ids.iter().copied().find(|&k| g.d.s("battle_effect_asset", k, "asset_name").eq_ignore_ascii_case("ef_ff0_bossend"))
        else {
            return false;
        };
        let Some(e) = g.effect(id) else { return false };
        if self.units[i].fall.flash {
            return self.echoes.iter().any(|s| s.plays(&e));
        }
        self.units[i].fall.flash = true;
        self.se_at(g, g.d.i("battle_effect_asset", id, "se_asset_id"), i);
        let show = fx::Show::new(e, (i, self.spot(&g.d, i)), &[(i, self.spot(&g.d, i))], false, g.frame as u32 + 1);
        self.echoes.push(show);
        true
    }
    /// The effect a foe of kind 3 ends with; FFVI names its own in the code
    /// (`PlayDisappearEffect`).
    pub(super) fn own_end(&self, d: &Data, t: usize) -> i32 {
        match (d.ways.battle, self.units[t].monster) {
            _ if self.units[t].fall.kind != 3 => 0,
            (Rules::Six, 128) => 1238,
            (Rules::Six, 161) => 1163,
            (Rules::Six, 256) => 1043,
            (Rules::Six, 299) => 1041,
            _ => d.constant("LAST_BOSS_DOWN_EFFECT_ID", 0),
        }
    }
    /// The fight isn't over before the last foe has gone
    /// (`WaitBattleEndEnemyDisappear`).
    pub(super) fn falls_done(&mut self, g: &mut Game) {
        let mut t = 0.0;
        while t < 120.0 && self.units.iter().any(|u| u.hero.is_none() && !u.up() && !(u.gone || u.away || u.hidden || u.ends) && u.fade > 0.0) {
            self.pause(g, 0.01);
            t += g.dt;
        }
    }
}
