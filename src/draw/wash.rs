//! The colour over a map's tiles (`ColorFade`), as the original's
//! `ColorFilterEntity` moves it.

/// Red, green, blue and strength, each 0 to 1.
pub type Rgba = [f32; 4];

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Wash {
    pub now: Rgba,
    from: Rgba,
    to: Rgba,
    t: f32,
    secs: f32,
    /// The tiles are multiplied by the colour, whatever its strength.
    pub times: bool,
}
impl Wash {
    /// How long a fade of so many seconds takes: their square. The original
    /// divides by the seconds twice (`StateUpdateColorFade`, all six games;
    /// measured: 0.7 takes 0.49 s).
    pub fn lasts(secs: f32) -> f32 {
        secs * secs
    }
    /// Goes to a colour in so many real seconds.
    pub fn go(&mut self, to: Rgba, secs: f32) {
        (self.from, self.to, self.t, self.secs) = (self.now, to, 0.0, secs);
        if secs <= 0.0 {
            self.now = to;
        }
    }
    pub fn set(&mut self, c: Rgba) {
        self.go(c, 0.0);
    }
    pub fn step(&mut self, dt: f32) {
        if self.secs > 0.0 {
            self.t += dt;
            let k = (self.t / self.secs).min(1.0);
            self.now = [0, 1, 2, 3].map(|i| self.from[i] + (self.to[i] - self.from[i]) * k);
            if k >= 1.0 {
                self.secs = 0.0;
            }
        }
    }
    pub fn seen(&self) -> bool {
        if self.times {
            self.now[..3] != [1.0; 3]
        } else {
            self.now[3] > 0.0
        }
    }
    /// The colour as one number, and its strength.
    pub fn pair(&self) -> (u32, f32) {
        let n = self.now.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
        (0xff000000 | n[0] << 16 | n[1] << 8 | n[2], self.now[3])
    }
    /// One dot in this colour.
    pub fn dot(&self, p: u32) -> u32 {
        if self.times {
            let k = |i: usize, at: u32| (((p >> at & 255) * (self.now[i].clamp(0.0, 1.0) * 256.0).round() as u32) >> 8) << at;
            return 0xff000000 | k(0, 16) | k(1, 8) | k(2, 0);
        }
        let (c, a) = self.pair();
        let a = (a.clamp(0.0, 1.0) * 255.0) as u32;
        crate::draw::gfx::mix(p, c, a + (a >> 7))
    }
    /// Colours a picture, or only what differs from the one before.
    pub fn paint(&self, lo: &mut crate::draw::gfx::Img, before: Option<&crate::draw::gfx::Img>) {
        let (c, a) = self.pair();
        match before {
            _ if !self.seen() => {}
            _ if self.times => lo.multiply(before, [self.now[0], self.now[1], self.now[2]]),
            Some(b) => lo.fade_changed(b, c, a),
            None => lo.fade(c, a),
        }
    }
}
