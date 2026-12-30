//! Commands for what the screen shows: fades, tints, the view, the map's look.
use super::*;
use crate::draw::wash::Wash;
use crate::note;

impl Game {
    /// FFVI stretches the map picture: to [w, h] in r2 seconds,
    /// about the point (r3, r4) given as fractions of the screen
    /// (our reading of the numbers; [1, 1, 0] puts it back).
    pub(super) fn stretch_map(&mut self, op: &Op) {
        let r = &op.r;
        let now = self.f.zoom.map_or((1.0, 1.0), |z| z.0);
        let to = (r[0].max(0.0), r[1].max(0.0));
        let far = (to.0 - now.0).abs().max((to.1 - now.1).abs());
        let rate = if r[2] > 0.0 { far / r[2] } else { f32::INFINITY };
        let now = if r[2] > 0.0 { now } else { to };
        self.f.zoom = Some((now, to, rate));
        self.f.zoom_at = (r[3].clamp(0.0, 1.0), r[4].clamp(0.0, 1.0));
    }
    pub(super) fn fade_out_line(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let (c, a) = rgba(i);
        self.f.fade.0 = c;
        let secs = r[0].abs().max(0.01);
        self.f.fade_to = (if a > 0.0 { a } else { 1.0 }, 1.0 / secs);
        if r[0] >= 0.0 {
            self.wait(r[0]);
            self.f.fade.1 = self.f.fade_to.0;
        }
    }
    pub(super) fn fade_in_line(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let secs = r[0].abs().max(0.01);
        if i[..4].iter().any(|&v| v != 0) && self.f.fade.1 > 0.0 {
            self.f.fade.0 = rgba(i).0;
        }
        self.f.fade_to = (0.0, 1.0 / secs);
        if r[0] >= 0.0 {
            self.wait(r[0]);
            self.f.fade.1 = 0.0;
        }
    }
    pub(super) fn color_fade(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let to = [i[0], i[1], i[2], i[3]].map(|v| v.clamp(0, 255) as f32 / 255.0);
        // In the sepia memory (FFIV's raid on Mysidia) the darkening,
        // flickers and light coming back around each attack play
        // BRISK times faster than the script says (owner's request);
        // the slashes and those who move keep their own pace.
        if (self.f.sepia || self.f.looks[1].1 > 0.0) && to[3] > 0.0 {
            self.f.brisk = BRISK;
        }
        let secs = if self.f.brisk > 1.0 { r[0].abs() / self.f.brisk } else { Wash::lasts(r[0]) };
        self.f.wash.times = i[4] == 1;
        self.f.wash.go(to, secs);
        // Less than no time: the script doesn't wait for it.
        if r[0] > 0.0 {
            self.wait(secs);
            self.f.wash.set(to);
        }
        if to[3] <= 0.0 {
            self.f.brisk = 1.0;
        }
    }
    pub(super) fn flash_line(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        self.f.flash = (rgba(i).0, 1.0);
        self.wait(r[0].abs().max(0.05));
    }
    pub(super) fn shake_line(&mut self, op: &Op) {
        // The attack itself (it starts with the shaking) keeps its pace.
        self.f.brisk = 1.0;
        shake(self, op);
    }
    /// The second number 1 tilts the camera there over a moment
    /// (the landing at Baron); a time after it is waited for.
    pub(super) fn change_view(&mut self, run: &mut Run, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let air = i[0] == 1;
        note!(trace: "change view {:?} at frame {}", &i[..2], self.frame);
        if i[1] == 1 && air != (self.f.bird && self.f.tilt_to < 1.0) {
            if air {
                self.set_bird(true);
                self.f.tilt = 1.0;
            } else {
                self.f.tilt_to = 1.0;
            }
        } else if i[1] != 1 {
            self.set_bird(air);
            self.f.fly.up = if air { 1.0 } else { 0.0 };
            self.f.from_above = !air;
        }
        // FFVI's march on Narshe looks so from the first picture.
        if air && run.code.ops.iter().any(|o| o.name == "SysCall" && o.s[0] == "スカイボックススクロール：OP") {
            self.march();
        }
        if r[0] > 0.0 {
            self.wait(r[0]);
        }
    }
    /// Which effect (see `Field::looks`); the second number is 0 to
    /// begin and 1 to end it, in r0 seconds.  Sepia tones the map
    /// and leaves the people in colour (FFIV's memory of the raid
    /// on Mysidia, FFVI's Locke remembering Rachel).
    pub(super) fn screen_effect(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let l = &mut self.f.looks[(i[0] & 3) as usize];
        // An end leads down from the full effect, however far its beginning
        // had come: the one straight after the other is a flash that dies
        // away (`ScreenEffectTask` goes from `Max` to `Min`; Terra waking).
        if i[1] != 0 && l.1 == 1.0 {
            l.0 = 1.0;
        }
        l.1 = if i[1] == 0 { 1.0 } else { 0.0 };
        if i[0] == 2 {
            // The wave starts at its strongest and dies away.
            *l = (1.0, 0.0, 1.0);
        }
        l.2 = if r[0] > 0.0 {
            1.0 / r[0]
        } else if i[0] == 2 {
            1.0
        } else {
            f32::INFINITY
        };
        if r[0] <= 0.0 && i[0] != 2 {
            l.0 = l.1;
        }
    }
    /// A setting of the map's water, from r0 to r1 in r2 seconds.
    pub(super) fn water_line(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let name = op.s[0].clone();
        self.f.waters.retain(|w| w.0 != i[0] || w.1 != name);
        self.f.waters.push((i[0], name, r[0], r[1], r[2], 0.0));
    }
    /// The area, the place, or "area – place" (MSG_LOCATION_STICK).
    pub(super) fn show_map_title(&mut self, op: &Op) {
        let names: Vec<&str> = op.s[..2].iter().filter(|s| self.d.has_msg(s)).map(|s| self.d.msg(s)).filter(|s| !s.is_empty()).collect();
        self.f.title = Some((names.join(" – "), 0.0)).filter(|t| !t.0.is_empty());
    }
    /// The colour round the map, red, green, blue.
    pub(super) fn backdrop_color(&mut self, op: &Op) {
        let i = &op.i;
        if let Some(m) = &self.f.map {
            m.backdrop.store(
                0xff000000 | (i[0].clamp(0, 255) as u32) << 16 | (i[1].clamp(0, 255) as u32) << 8 | i[2].clamp(0, 255) as u32,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }
    /// The sky of the view from the air: storm clouds, or the usual.
    pub(super) fn change_sky(&mut self, name: &str) {
        self.f.sky_dark = name == "暗雲スカイボックス";
        self.f.sky = None;
        if self.f.bird {
            self.set_bird(true);
        }
    }
    pub(super) fn sandstorm(&mut self) {
        if self.sheets.sand.is_none() {
            self.sheets.sand = crate::draw::gfx::Img::load(&self.dirs.data.join("map").join("far").join("bg_near_sandstorm.png"));
        }
        self.f.storm_to = 1.0;
    }
    /// The tents' roofs open round the party in 0.35 s, and close.
    pub(super) fn tent_roofs(&mut self, n: &str) {
        let to = if n.ends_with("なし") || n.ends_with("縮小") { 0.0 } else { 1.0 };
        let slow = n.ends_with("拡大") || n.ends_with("縮小");
        self.f.hole = (if slow { self.f.hole.0 } else { to }, to, 1.0 / 0.35);
    }
}
