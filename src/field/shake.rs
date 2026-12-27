//! The shaking picture (`Shaker`, `External.Misc.Shake`; cases `shake`, `scene-moves`).

/// How far each kind goes, across and down, in dots: weak, then strong.
const FAR: [(f32, f32); 6] = [(2.0, 0.0), (4.0, 1.0), (0.0, 2.0), (1.0, 4.0), (2.0, 2.0), (4.0, 4.0)];

/// It goes on until something stops it: past the end of its scene, over a
/// change of map, while the player walks.
pub struct Shake {
    far: (f32, f32),
    /// Seconds between two jumps, 0 when all is still.
    every: f32,
    passed: f32,
    turn: (f32, f32),
    /// Dots off the place, now.
    pub at: (i32, i32),
    /// Starts anew after a fight.
    again: Option<((f32, f32), f32)>,
    /// Its own dice: how a picture shakes must not change what a fight brings.
    dice: u32,
}

impl Default for Shake {
    fn default() -> Shake {
        Shake { far: (0.0, 0.0), every: 0.0, passed: 0.0, turn: (0.0, 0.0), at: (0, 0), again: None, dice: 0x9e37_79b9 }
    }
}

impl Shake {
    /// A scene's order: on or off, kind (across, down, both), strength (0, 1),
    /// whether it starts anew after a fight; how much slower.
    pub fn order(&mut self, i: &[i32], slower: f32) {
        self.again = None;
        if i[0] == 0 {
            return self.stop();
        }
        let far = FAR[(i[1] * 2 + i[2]).clamp(0, 5) as usize];
        let every = 0.03333 / (i[2] + 1).max(1) as f32 * if slower > 0.0 { slower } else { 1.0 };
        self.start(far, every);
        if i[3] != 0 {
            self.again = Some((far, every));
        }
    }
    fn start(&mut self, far: (f32, f32), every: f32) {
        (self.far, self.every, self.passed, self.turn, self.at) = (far, every, 0.0, (0.0, 0.0), (0, 0));
    }
    pub fn stop(&mut self) {
        (self.every, self.at) = (0.0, (0, 0));
    }
    /// Back from a fight, which ends every shake.
    pub fn after_fight(&mut self) {
        self.stop();
        if let Some((far, every)) = self.again {
            self.start(far, every);
        }
    }
    pub fn run(&mut self, dt: f32) {
        if self.every <= 0.0 {
            return;
        }
        self.passed += dt;
        if self.passed > self.every {
            self.passed = 0.0;
            self.turn = (self.next(self.turn.0), self.next(self.turn.1));
            self.at = ((self.far.0 * self.turn.0).round() as i32, (self.far.1 * self.turn.1).round() as i32);
        }
    }
    /// The next turn goes the other way: up to 1 from below the middle, down
    /// to -1 from above it.
    fn next(&mut self, now: f32) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        let part = (self.dice >> 8) as f32 / (1 << 24) as f32;
        let to = if now <= 0.0 { 1.0 } else { -1.0 };
        now + (to - now) * part
    }
}
