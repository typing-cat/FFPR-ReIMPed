//! Commands for tunes and sounds.
use super::*;
use crate::device::audio::How;

impl Game {
    /// PlayBGM: the tune, ?, the channel; faded in, from so many seconds in.
    pub(super) fn play_tune(&mut self, op: &Op) {
        self.music_at(channel(op.i[2]), op.i[0], op.r[0], op.r[1]);
    }
    /// PauseBGM: the channel; holds its tune (1) or lets it go on (0).
    pub(super) fn pause_tune(&mut self, op: &Op) {
        let ch = channel(op.i[0]);
        let m = self.mixer();
        if op.i[1] > 0 {
            m.lock().unwrap().hold_tune(ch, op.r[0]);
        } else {
            m.lock().unwrap().tune_goes_on(ch, op.r[0]);
        }
    }
    /// ReplayBgm: the place's tune once more from the top.
    pub(super) fn replay_tune(&mut self, fade: f32) {
        let was = self.mixer().lock().unwrap().tune(PLACE);
        self.end_tune(PLACE, 0.0);
        let tune = if was > 0 { was } else { self.field_music() };
        self.music_at(PLACE, tune, fade, 0.0);
    }
    /// PlaySE: the sound, ?, the variable it is stopped by; faded in, from
    /// so many seconds in.
    pub fn play_sound(&mut self, op: &Op) {
        self.se_how(op.i[0], op.i[2], How { fade: op.r[0], seek: op.r[1], side: 0.0 });
    }
    /// Waits until the tune has played this many seconds (FFVI's
    /// opera and ending are cut to the music).  Without sound the
    /// same time passes on the scene's own clock.
    pub(super) fn wait_for_tune(&mut self, op: &Op) {
        let r = &op.r;
        let mx = self.mixer();
        let ch = channel(op.i[0]);
        self.none_plays(ch);
        let played = move || mx.lock().unwrap().played(ch);
        let p0 = played();
        let mut t = 0.0;
        loop {
            // The sound card's count when it plays, else the
            // time since the tune began.
            let p = played();
            let heard = if p > p0 || t < 0.25 && p > 0.0 { p } else { self.time - self.music_began[ch] };
            if heard >= r[0] || t > r[0] || self.probe.contains_key("tunes") {
                break;
            }
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
    /// Until a tune that plays once is over. (Without sound the same time
    /// passes on the scene's clock.)
    pub(super) fn sync_tune(&mut self, ch: usize) {
        // (or until one just told to end has faded: Thamasa's sc_e_0551_1)
        if self.music_ends[ch] < self.time {
            self.none_plays(ch);
        }
        let mut t = 0.0;
        while !self.tune_over(ch) && t < TUNE_MOST {
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
    /// A scene waits for a tune that nobody began, or that was ended too soon
    /// (right only for a scene played by itself, without the one before it).
    fn none_plays(&self, ch: usize) {
        if crate::base::watch::on() && self.mixer().lock().unwrap().tune(ch) == 0 {
            crate::base::watch::odd("no tune", "the scene waits for one, and none plays".into());
        }
    }
    pub fn tune_over(&self, ch: usize) -> bool {
        let m = self.mixer();
        let m = m.lock().unwrap();
        m.tune_done(ch) || self.time > self.music_ends[ch] || m.tune_secs(ch).is_some_and(|s| self.time - self.music_began[ch] > s + 0.3)
    }
    /// The place's own sound (FFVI's wind on the cliff), round and
    /// round at the sound's own volume until StopEnvSe.
    pub(super) fn play_place_sound(&mut self, op: &Op) {
        self.place_sound(channel(op.i[2]), op.i[0], op.r[0]);
    }
    pub(super) fn sync_sound(&mut self, op: &Op) {
        let mut t = 0.0;
        while self.mixer().lock().unwrap().se_busy(op.i[0]) && t < 5.0 {
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
}
/// The longest a scene waits for a tune to end (one that goes round has none).
const TUNE_MOST: f32 = 40.0;
