//! Commands that speak and ask.
use super::*;

impl Game {
    pub(super) fn tag(&mut self, op: &Op) {
        if op.s[0] == "ITEM_N" {
            self.f.blanks.item = crate::data::strip(self.d.msg(&op.s[1]));
        }
    }
    pub(super) fn message(&mut self, run: &mut Run, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        self.trace_msg = op.s[0].clone();
        crate::base::trace::event("msg", &op.s[0]);
        if op.name == "MsgFunfare" {
            let m = self.mixer();
            m.lock().unwrap().hold_tune(PLACE, 0.0);
            let tune = if i[2] > 0 { i[2] } else { self.d.ways.sleep_tune };
            if tune > 0 {
                self.music_at(OTHER, tune, 0.0, 0.0);
            }
            self.say_key(&op.s[0]);
            self.end_tune(OTHER, 0.5);
            m.lock().unwrap().tune_goes_on(PLACE, 0.5);
        } else {
            let next = run.code.ops.get(run.pc).is_some_and(|o| o.name == "Select");
            let t = self.d.msg(&op.s[0]).to_string();
            let w = self.d.speaker(&op.s[0]).map(|s| s.to_string());
            // First number 3: no window (FFVI's narration). The time:
            // 0 waits for the button; below 0 the message stays up while
            // the scene goes on, until MsgClose; above 0 it closes by
            // itself after that many seconds.
            let bare = i[0] == 3;
            self.msg_at = i[1].clamp(0, 2);
            self.f.msg_left = 0.0;
            if r[0] < 0.0 {
                let page = self.pages(&t).into_iter().next().unwrap_or_default();
                self.f.open_msg = Some((w, page, bare, 0.0));
            } else if r[0] > 0.0 {
                // The words carry their own timing: each part up to
                // <AUTO_P> is a page of its own, shown for its
                // <WAITnn> (hex). Fitted to FFVI's opening in the
                // original (driver, 2026-12-23): WAIT08 2.4 s,
                // WAIT10 4.2 s, WAIT18 6.2 s. Parts without a wait
                // stay as long as their words take to read.
                let parts: Vec<&str> = t.split("<AUTO_P>").filter(|p| !p.replace("\\n", "").trim().is_empty()).collect();
                let mut total = 0.0;
                let n_parts = parts.len();
                for (k, part) in parts.into_iter().enumerate() {
                    let wait = part.find("<WAIT").and_then(|a| u32::from_str_radix(part[a + 5..].split('>').next().unwrap_or(""), 16).ok()).unwrap_or(0);
                    let n = part.chars().filter(|c| *c != '\n').count() as f32;
                    let mut secs = if bare {
                        0.0
                    } else if wait > 0 && wait < 0xff {
                        0.45 + 0.24 * wait as f32
                    } else {
                        (1.2 + 0.065 * n).clamp(2.4, 6.4)
                    };
                    // The last page holds until the script's own time.
                    if k + 1 == n_parts {
                        secs = secs.max(r[0] - total);
                    }
                    total += secs;
                    let page = self.pages(part).into_iter().next().unwrap_or_default();
                    self.f.open_msg = Some((w.clone(), page, bare, 0.0));
                    self.wait(secs);
                }
                if n_parts == 0 {
                    self.wait(r[0]);
                }
                self.f.open_msg = None;
            } else {
                self.answers_next = next;
                self.say_as(&t, w.as_deref(), bare);
                self.answers_next = false;
            }
            if !next {
                self.f.last_page = None;
            }
        }
    }
    pub(super) fn select(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        // FFVI's questions bring their own answers, two to six.
        let words: Vec<String> = op.s.iter().filter(|s| self.d.has_msg(s)).map(|s| self.fill_text(self.d.msg(s))).collect();
        self.question = Some((format!("{} {}", self.trace_script, run.pc), words.len().max(2), 0));
        // (the third number: the run.answer first pointed at)
        run.answer = self.pick_answer(&words, i[2].max(0) as usize) as i32;
        self.question = None;
    }
    pub(super) fn wait_for_key_or_tune(&mut self) {
        let until = self.time + 30.0;
        while !self.skipping && self.time < until && !self.hit(crate::device::platform::OK) {
            self.field_frame();
            self.end_frame();
        }
    }
    pub(super) fn wait_for_key(&mut self) {
        while !self.hit(crate::device::platform::OK) {
            self.field_frame();
            self.end_frame();
        }
    }
}
