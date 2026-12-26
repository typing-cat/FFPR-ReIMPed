//! Commands for tunes and sounds.
use super::*;

impl Game {
    pub(super) fn play_tune(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        // A place to start from: from the top again even if it
        // is playing (the place itself isn't sought).
        if r[1] > 0.0 {
            self.mixer().lock().unwrap().music_id = 0;
        }
        self.music_with(i[0], r[0]);
    }
    pub(super) fn pause_tune(&mut self, op: &Op) {
        let i = &op.i;
        let m = self.mixer();
        if i[1] != 0 {
            m.lock().unwrap().push();
        } else {
            self.unpause_music();
        }
    }
    /// Waits until the tune has played this many seconds (FFVI's
    /// opera and ending are cut to the music).  Without sound the
    /// same time passes on the scene's own clock.
    pub(super) fn wait_for_tune(&mut self, op: &Op) {
        let r = &op.r;
        let mx = self.mixer();
        let played = move || {
            let m = mx.lock().unwrap();
            m.played as f32 / m.rate.max(1) as f32
        };
        let p0 = played();
        let mut t = 0.0;
        loop {
            // The sound card's count when it plays, else the
            // time since the tune began.
            let p = played();
            let heard = if p > p0 || t < 0.25 && p > 0.0 { p } else { self.time - self.music_began };
            if heard >= r[0] || t > r[0] || self.probe.contains_key("tunes") {
                break;
            }
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
    pub(super) fn sync_tune(&mut self) {
        let mut t = 0.0;
        while !self.mixer().lock().unwrap().music_done() && t < 9.0 {
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
    /// The place's own sound (FFVI's wind on the cliff), round and
    /// round at the sound's own volume until StopEnvSe.
    pub(super) fn play_place_sound(&mut self, op: &Op) {
        let i = &op.i;
        self.mixer().lock().unwrap().stop_se(ENV_SE, 0.02);
        self.se_tag(i[0], ENV_SE, true);
    }
    pub(super) fn sync_sound(&mut self) {
        let mut t = 0.0;
        while self.mixer().lock().unwrap().se_busy(0) && t < 5.0 {
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
}
