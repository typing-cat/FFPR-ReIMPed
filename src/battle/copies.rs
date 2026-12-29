//! The copies a figure leaves behind on its way (`EffectReactionAfterimage`).
use super::*;
use crate::draw::gfx::O;

/// Who leaves them, how they looked when it began, where the last one was left.
pub(super) struct Trail {
    who: usize,
    pose: &'static str,
    last: (i32, i32),
    /// Where each stands and how long it has left, its fading counted in.
    left: Vec<(i32, i32, bool, f32)>,
}

impl Battle {
    /// `t`: how many at most, dots between them, how long they are left, their
    /// fading, their life before it, and how clear they are.
    pub(super) fn leave_copies(&mut self, g: &mut Game, i: usize, t: Option<[f32; 6]>) {
        let Some([most, apart, _, fading, life, clear]) = t else {
            self.trails.retain(|c| c.who != i);
            return;
        };
        let u = &self.units[i];
        let (at, flip) = ((u.x + u.shift as i32, u.y), u.flip != u.turn);
        let new = (at.0, at.1, flip, life + fading);
        let k = self.trails.iter().position(|c| c.who == i).unwrap_or_else(|| {
            // (every copy is taken from the picture it began with)
            self.trails.push(Trail { who: i, pose: u.pose, last: at, left: vec![new] });
            self.trails.len() - 1
        });
        let c = &mut self.trails[k];
        c.left.iter_mut().for_each(|q| q.3 -= g.dt * self.speed);
        c.left.retain(|q| q.3 > 0.0);
        let (x, y) = ((at.0 - c.last.0) as f32, (at.1 - c.last.1) as f32);
        if x.hypot(y) >= apart && (c.left.len() as f32) < most {
            c.last = at;
            c.left.push(new);
        }
        let Some(s) = form(&self.forms, u).or(u.hero.and_then(|h| self.sheets.get(h)?.as_ref())) else { return };
        let Some(&(sx, sy, w, h)) = s.rects.get(c.pose) else { return };
        for &(x, y, flip, left) in &c.left {
            let alpha = clear * if left < fading { left / fading } else { 1.0 };
            g.lo.part(&s.img, (sx, sy, w, h), x - w / 2, y - h, Opt { flip, alpha: (alpha.clamp(0.0, 1.0) * 256.0) as u32, ..O });
        }
    }
}
