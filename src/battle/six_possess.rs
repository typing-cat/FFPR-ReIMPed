//! Possess, as FFVI shows it: a hero turns to light, flies into a foe, and both
//! are gone (`GhostActFunction`; tests/cases/ff6/possess).
use super::*;

/// How long the arms are up before, the flight takes, and the light fades.
const READY: f32 = 0.21;
const FLIGHT: f32 = 1.0;
const FADE: f32 = 0.5;
/// How deep the flight first dips, and how high it then swings: 15 dots, four
/// times what `s * (1 - s)` comes to at most.
const SWING: f32 = 60.0;
const WOOSH: i32 = 637;

/// A hero as light: who, how far from the place, how much has faded.
pub(super) struct Light {
    pub who: usize,
    pub off: (i32, i32),
    faded: f32,
}

/// Where the flight is after `t` (0 to 1) of the way `(dx, dy)`.
fn flight(way: (f32, f32), t: f32) -> (i32, i32) {
    let s = (t * 2.0).fract();
    let swing = SWING * s * (1.0 - s) * if t < 0.5 { 1.0 } else { -1.0 };
    ((way.0 * t).round() as i32, (way.1 * t + swing).round() as i32)
}

impl Light {
    /// The figure to be added to what is behind it: every colour times itself,
    /// less what has faded.
    pub fn of(&self, mut im: Img) -> Img {
        for p in &mut im.px {
            let one = |sh: u32| {
                let c = ((*p >> sh & 255) as f32 / 255.0 - self.faded).max(0.0);
                ((c * c * 255.0) as u32) << sh
            };
            *p = *p & 0xff000000 | one(16) | one(8) | one(0);
        }
        im
    }
}

impl Battle {
    pub(super) fn six_possess(&mut self, g: &mut Game, i: usize, target: usize, ab: i32) {
        self.step_out(g, i, true);
        self.banner = g.d.ability_name(ab);
        self.units[i].pose = "Win_00";
        self.wait(g, READY);
        self.units[i].pose = "Default_00";
        self.se_at(g, WOOSH, i);
        let (u, at) = (&self.units[i], &self.units[target]);
        let way = ((at.x - u.x) as f32 - u.shift, (at.y - u.y) as f32);
        let mut t = 0.0;
        while t < FLIGHT + FADE {
            self.light = Some(Light { who: i, off: flight(way, (t / FLIGHT).min(1.0)), faded: ((t - FLIGHT) / FADE).max(0.0) });
            self.draw(g);
            g.end_frame();
            t += g.dt;
        }
        self.light = None;
        self.banner.clear();
        // Both at a stroke, without a number.
        let u = &mut self.units[i];
        (u.gone, u.away, u.hp) = (true, true, 0);
        if let Some(a) = self.atb.get_mut(i) {
            *a = 0.0;
        }
        self.units[target].hp = 0;
        self.own_death(g, target);
        self.wait(g, POP_SECS);
    }
}

#[cfg(test)]
mod tests {
    use super::flight;
    /// As logged in the original, from (256, 157) to (128, 121).
    #[test]
    fn dips_and_swings() {
        for (x, y) in [(247, 162), (231, 164), (214, 158), (196, 144), (179, 126), (153, 114), (135, 117)] {
            let (dx, dy) = flight((-128.0, -36.0), (256 - x) as f32 / 128.0);
            assert!((256 + dx - x).abs() <= 1 && (157 + dy - y).abs() <= 1, "{x} {y}: {dx} {dy}");
        }
    }
}
