//! The weapon in a hand or in the air: which picture, turned how, held where
//! (`equipment_asset_posture`; `LoadWeaponAsset.GetPositioningByType`,
//! `BattleWeapon.UpdatePosition`; MECHANICS, "Battle animation").
use super::*;
use crate::draw::gfx::Img;

/// Row of `equipment_asset_posture`: how a kind of weapon is held, raised (1)
/// or brought down (2); some have only the first.
fn posture(d: &Data, kind: i32, shake: i32) -> Option<i32> {
    let t = d.t("equipment_asset_posture");
    let of = |n: i32| t.ids.iter().copied().find(|&r| t.i(r, "equipment_asset_type_id") == kind && t.i(r, "shake_type_id") == n);
    of(shake).or_else(|| of(1))
}
/// Where it is held then, forward of the hero's foot and up.
pub(super) fn grip(d: &Data, kind: i32, shake: i32) -> Option<(i32, i32)> {
    let t = d.t("equipment_asset_posture");
    posture(d, kind, shake).map(|r| (t.i(r, "x_position"), t.i(r, "y_position")))
}
/// The three pictures a blade leaves behind as it comes down, first to last:
/// where their middles are from where the weapon is held, and how they are
/// turned (`AfterImage1` to `3` of the fighter's prefab). All turn with the
/// weapon's own posture. In these places the blade is behind who holds it.
const GHOSTS: [(f32, f32, i32); 3] = [(24.0, -2.0, -50), (23.0, 6.0, -30), (20.0, 12.0, -15)];
/// By how much of a step each comes early and goes late.
const LAP: f32 = 0.25;
/// A weapon drawn somewhere: its picture, turned, and where its corner is.
pub(super) struct Arm {
    img: Img,
    x: i32,
    y: i32,
    flip: bool,
    /// Behind who holds it.
    pub(super) behind: bool,
}
impl Arm {
    /// Picture `n` of a weapon's sheet, turned by `angle` degrees (against the
    /// clock) about the point `at`. `corner` says which of its points that is
    /// (`BattleUtility.GetPositionBySprite`): 1 to 3 the right side from top
    /// to bottom, 4 to 6 the middle, 7 to 9 the left side.
    pub(super) fn new(s: &Sheet, n: i32, angle: i32, corner: i32, at: (f32, f32), flip: bool) -> Option<Arm> {
        let &part = s.rects.get(&format!("Default_{n:02}")).or_else(|| s.rects.get("Default_00"))?;
        Some(Arm::turned(s, part, angle, corner, at, flip))
    }
    fn turned(s: &Sheet, (x, y, w, h): (i32, i32, i32, i32), angle: i32, corner: i32, at: (f32, f32), flip: bool) -> Arm {
        // The point turned about, from the picture's upper left.
        let (col, row) = ((corner.clamp(1, 9) - 1) / 3, (corner.clamp(1, 9) - 1) % 3);
        let p = (w as f32 * (1.0 - col as f32 * 0.5), h as f32 * row as f32 * 0.5);
        let (sin, cos) = match angle.rem_euclid(360) {
            0 => (0.0, 1.0),
            90 => (1.0, 0.0),
            180 => (0.0, -1.0),
            270 => (-1.0, 0.0),
            a => (a as f32).to_radians().sin_cos(),
        };
        // The box that holds it when turned, from that point.
        let ends = [(0, 0), (w, 0), (0, h), (w, h)].map(|c| {
            let (dx, dy) = (c.0 as f32 - p.0, c.1 as f32 - p.1);
            (dx * cos + dy * sin, dy * cos - dx * sin)
        });
        let least = |f: fn(&(f32, f32)) -> f32| ends.iter().map(f).fold(f32::MAX, f32::min).floor();
        let most = |f: fn(&(f32, f32)) -> f32| ends.iter().map(f).fold(f32::MIN, f32::max).ceil();
        let (left, top) = (least(|e| e.0), least(|e| e.1));
        let mut img = Img::new((most(|e| e.0) - left) as i32, (most(|e| e.1) - top) as i32);
        for py in 0..img.h {
            for px in 0..img.w {
                let (dx, dy) = (px as f32 + 0.5 + left, py as f32 + 0.5 + top);
                let (sx, sy) = ((p.0 + dx * cos - dy * sin).floor() as i32, (p.1 + dy * cos + dx * sin).floor() as i32);
                if (0..w).contains(&sx) && (0..h).contains(&sy) {
                    img.px[(py * img.w + px) as usize] = s.img.px[((y + sy) * s.img.w + x + sx) as usize];
                }
            }
        }
        let left = if flip { -left - img.w as f32 } else { left };
        Arm { x: (at.0 + left).round() as i32, y: (at.1 + top).round() as i32, img, flip, behind: false }
    }
    pub(super) fn draw(&self, lo: &mut Img) {
        lo.part(&self.img, (0, 0, self.img.w, self.img.h), self.x, self.y, Opt { flip: self.flip, ..O });
        crate::base::trace::body("weapon", 0, "Weapon", (self.x, self.y, self.img.w, self.img.h), 1.0, false);
    }
}
impl Battle {
    /// The weapon in fighter `i`'s hand, raised (1) or brought down (2), so many
    /// pictures on.
    pub(super) fn hold_arm(&mut self, g: &Game, i: usize, s: Option<&Sheet>, kind: i32, (shake, on): (i32, i32)) {
        self.arms.clear();
        let t = g.d.t("equipment_asset_posture");
        let (Some(s), Some(r)) = (s, posture(&g.d, kind, shake)) else { return };
        let u = &self.units[i];
        let n = t.i(r, "start_number") + on;
        let back = g.d.ways.reversed_bow.filter(|b| n >= b.0);
        let x = back.map_or(t.i(r, "x_position"), |b| b.1);
        let at = (u.x as f32 + u.shift + x as f32 * u.way(), (u.y - t.i(r, "y_position")) as f32);
        self.arms.extend(Arm::new(s, n, t.i(r, "rotation"), t.i(r, "position_type"), at, u.turn != back.is_some()));
    }
    /// The blade coming down with its pictures behind it, at share `f` of the
    /// way (`BattleWeapon.StartViewAfterImages`, `UpdateViewAfterImages`): the
    /// blade itself is always one place ahead of the last picture that came.
    pub(super) fn fan_arm(&mut self, g: &Game, i: usize, s: &Sheet, kind: i32, f: f32) {
        self.arms.clear();
        let t = g.d.t("equipment_asset_posture");
        let Some(r) = posture(&g.d, kind, 2) else { return };
        let u = &self.units[i];
        let (hx, hy, turn) = (t.i(r, "x_position") as f32, t.i(r, "y_position") as f32, t.i(r, "rotation"));
        let (sin, cos) = (turn as f32).to_radians().sin_cos();
        let place = |k: usize| {
            let (x, y, a) = GHOSTS[k];
            let (x, y) = (hx + x * cos - y * sin, hy + x * sin + y * cos);
            ((u.x as f32 + u.shift + x * u.way(), u.y as f32 - y), turn + a)
        };
        let now = f * (GHOSTS.len() + 1) as f32;
        let last = GHOSTS.len() - 1;
        let mut ahead = 0;
        for k in 0..GHOSTS.len() {
            let from = (k + 1) as f32 - LAP;
            let to = (k + 2) as f32 + if k < last { LAP } else { -LAP };
            if now < from {
                break;
            }
            ahead = k + 1;
            if let (true, Some(&part)) = (now < to, s.rects.get("AfterImage")) {
                let (at, a) = place(k);
                self.arms.push(Arm { behind: true, ..Arm::turned(s, part, a, 5, at, u.turn) });
            }
        }
        let n = t.i(r, "start_number");
        self.arms.extend(if ahead <= last {
            let (at, a) = place(ahead);
            Arm::new(s, n, a, 5, at, u.turn).map(|a| Arm { behind: true, ..a })
        } else {
            Arm::new(s, n, turn, t.i(r, "position_type"), (u.x as f32 + u.shift + hx * u.way(), u.y as f32 - hy), u.turn)
        });
    }
    /// How a weapon moves while it strikes: brought down once, or by its own
    /// list of postures and times (`weapon_animation_table`: FFV's bells).
    pub(super) fn strike_steps(d: &Data, kind: i32) -> Vec<(i32, f32)> {
        let n = |v: &serde_json::Value, k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
        let own = d.extra_rows("weapon_animation_table").find(|r| n(r, "equipment_asset_type_id") as i32 == kind);
        let own = own.and_then(|r| r["weapon_motion_list"].as_array());
        own.map_or(vec![(2, STRIKE_SECS)], |l| l.iter().map(|m| (n(m, "shake_type_id") as i32, n(m, "view_second"))).collect())
    }
}
