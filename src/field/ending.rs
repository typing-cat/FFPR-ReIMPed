//! The staff roll and the names of the ending.
use super::*;

/// What the ending's cast name is doing (ED名前 FI, SO, SI, FO; AndYou表示).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EdStep {
    NameIn,
    NameOut,
    FullIn,
    FullOut,
    AndYou,
}

/// The staff roll's pace: pixels a second and between lines (estimated).
pub const ROLL_SPEED: f32 = 40.0;
pub const ROLL_LINE: f32 = 22.0;

/// How long a piece of the staff roll takes to rise off the top.
pub fn roll_secs(lines: usize) -> f32 {
    (crate::game::H as f32 + lines as f32 * ROLL_LINE + 20.0) / ROLL_SPEED
}

impl Game {
    /// The opening's staff names, one card at a time, centred near the top
    /// of the original's view. Timed on the original (driver, 2026-12-23):
    /// the first card 10.8 s after the fade-in begins, a new one every 4.8 s,
    /// each fading in and out over 0.6 s; role over name, bold.
    pub(super) fn draw_staff(&mut self) {
        let Some((cards, start)) = &self.f.staff else { return };
        let t = self.time - start - 10.8;
        if t < 0.0 {
            return;
        }
        let k = (t / 4.8) as usize;
        let Some(card) = cards.get(k) else { return };
        let local = t - k as f32 * 4.8;
        let a = (local / 0.6).min((4.8 - local) / 0.6).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let card = card.clone();
        let top = (crate::game::H - 360) / 2 + 34;
        for (i, (line, c)) in card.iter().enumerate() {
            let col = ((a * 255.0) as u32) << 24 | (c & 0xffffff);
            let x = (crate::game::W - gfx::text_w_k(line, gfx::MEDIUM)) / 2;
            let y = top + i as i32 * 16;
            // Bold: drawn twice, a dot apart.
            self.hi.text_m(x, y, line, col);
            self.hi.text_m(x + 1, y, line, col);
        }
    }
    /// The ending's pieces over the scene: a hero's face and name, and the
    /// staff roll rising from the bottom (sizes and pace estimated).
    /// The ending's cast: the hero's name with "as" under it fades in and
    /// sinks away, the full name rises and fades ("And You" just stands).
    /// Sizes, places and speeds from the original's `ending_scroll_message`
    /// and `EndingScrollMessageController` (1080 lines there, 480 here).
    fn draw_ed_name(&mut self, step: EdStep, cid: i32, t: f32) {
        let k = crate::game::H as f32 / 1080.0;
        let w = crate::game::W;
        let y = |up: f32| crate::game::H - (up * k).round() as i32;
        // 60 x 3 lines a second, 0.3 of the light a second.
        let moved = t * 180.0;
        let (sink, light) = match step {
            EdStep::NameIn => (0.0, (t * 0.3).min(1.0)),
            EdStep::NameOut if moved >= 270.0 => return,
            EdStep::NameOut => (moved, 1.0),
            EdStep::FullIn => ((276.0 - moved).max(0.0), 1.0),
            EdStep::FullOut => (0.0, (1.0 - t * 0.3).max(0.0)),
            EdStep::AndYou => (0.0, 1.0),
        };
        if light <= 0.0 {
            return;
        }
        let floor = y(54.0);
        let put = |g: &mut Game, name: &str, up: f32| {
            let Some(p) = g.art(name, 310, 44) else { return false };
            let top = y(up - sink) - 22;
            let h = (floor - top).clamp(0, 44);
            if h > 0 {
                g.hi.part(&p, (0, 0, 310, h), (w - 310) / 2, top, gfx::Opt { alpha: (light * 256.0) as u32, ..gfx::O });
            }
            true
        };
        match step {
            EdStep::NameIn | EdStep::NameOut => {
                put(self, "ending/ending_text_01", 264.0);
                let name = self.s.name_of(&self.d, cid);
                let col = ((light * 255.0) as u32) << 24 | 0xffffff;
                let x = (w - gfx::text_w_k(&name, gfx::MEDIUM)) / 2;
                let top = y(302.0 - sink) - 10;
                if top + 20 < floor {
                    self.hi.text_m(x, top, &name, col);
                    self.hi.text_m(x + 1, top, &name, col);
                }
            }
            EdStep::AndYou => {
                put(self, "ending/ending_text_02", 120.0);
            }
            _ => {
                let n = format!("ending/ending_name_p{cid:03}");
                let _ = put(self, &format!("{n}_en"), 264.0) || put(self, &n, 264.0);
            }
        }
    }
    pub(super) fn draw_ending(&mut self) {
        let (w, h) = (crate::game::W, crate::game::H);
        if let Some(cid) = self.f.face {
            self.face(cid, (w - 96) / 2, h / 2 - 130, 96);
        }
        if let Some((step, cid, t)) = self.f.ed_name {
            self.draw_ed_name(step, cid, t);
        }
        if let Some((lines, start)) = &self.f.roll {
            let rise = (self.time - start) * ROLL_SPEED;
            let lines = lines.clone();
            for (i, (line, c)) in lines.iter().enumerate() {
                let y = h as f32 + i as f32 * ROLL_LINE - rise;
                if line.is_empty() || y < -20.0 || y > h as f32 {
                    continue;
                }
                let x = (w - gfx::text_w_k(line, gfx::MEDIUM)) / 2;
                self.hi.text_m(x, y as i32, line, *c);
            }
        }
    }
}
