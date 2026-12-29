//! A fight put on hold (Resume Battle, Controls, Return to Title Screen), the
//! caption over the party's window and auto-battle's sign (cases
//! `fight-pause`, `fight-captions`; `BattleInfomationController.ShowKeyIcon`).

use super::*;
use crate::device::platform as pad;
use crate::draw::gfx::{self, WHITE, YELLOW};
use crate::game::ui::Key;
use crate::game::{Game, ToTitle, H, W};

/// How long the caption stands, in the fight's own time.
const CAPTION: f32 = 3.0;
/// The sign's turn from dark to light (measured: 2.4 s), its place and size.
const TURN: f32 = 2.4;
const SIGN: (i32, i32, i32) = (22, 22, 44);

/// The caption: at first auto-battle's button, later the pause's, each time
/// auto-battle is switched on.
pub struct Caption {
    left: f32,
    pause: bool,
    /// It comes with the first orders asked for.
    runs: bool,
    auto: bool,
}
impl Default for Caption {
    fn default() -> Self {
        Caption { left: CAPTION, pause: false, runs: false, auto: false }
    }
}

impl Battle {
    /// Drawn with the party's window.
    pub(super) fn captions(&mut self, g: &mut Game) {
        let c = &mut self.caption;
        if g.auto_battle && !c.auto && c.left <= 0.0 {
            (c.left, c.pause) = (CAPTION, true);
        }
        c.auto = g.auto_battle;
        c.runs |= self.active.is_some() || g.auto_battle;
        if c.runs {
            c.left -= g.dt * if g.auto_battle { 2.0 } else { 1.0 };
        }
        // Fights the story plays by itself offer no auto-battle switch.
        if !self.flags.contains(&AUTO) && c.runs && c.left > 0.0 {
            let t = g.d.msg(if c.pause { "MSG_SYSTEM_CS_0_036" } else { "MSG_CFG_INF_113" }).to_string();
            let key = if c.pause { Key::Mini } else { Key::X };
            let x = gfx::small(|| {
                let x = W - 16 - gfx::text_w(&t);
                g.hi.text(x, WIN_Y - 22, &t, WHITE);
                x
            });
            let w = g.key_cap(key, 0, -100);
            g.key_cap(key, x - w - 6, WIN_Y - 25);
        }
        if g.auto_battle {
            fast_sign(g);
        }
    }
    /// The fight on hold, over the picture last shown.
    pub(super) fn halt(&mut self, g: &mut Game) {
        let (keep, from) = (g.screen, g.time);
        let mut dark = g.hi.clone();
        dark.fade(0xff000000, 0.85);
        let head = g.d.msg("MSG_SYSTEM_CS_0_037").to_string();
        let items = [160, 42, 6].map(|n| g.d.msg(&format!("MSG_CFG_INF_{n:02}")).to_string());
        g.ok_sound();
        let mut sel = 0usize;
        loop {
            g.screen = "halt";
            // (the 2nd display may have come on meanwhile)
            self.below(g);
            g.hi.restore(&dark);
            g.hi.text_c(W / 2, 212, &head, WHITE);
            g.hi.window(110, WIN_Y, 424, 108);
            for (k, t) in items.iter().enumerate() {
                let y = WIN_Y + 15 + k as i32 * 27;
                g.hi.text(150, y, t, if k == sel { YELLOW } else { WHITE });
            }
            g.finger(146, WIN_Y + 15 + sel as i32 * 27);
            g.end_frame();
            let nav = g.nav();
            if nav & (pad::UP | pad::DOWN) != 0 {
                sel = (sel + if nav & pad::UP != 0 { 2 } else { 1 }) % 3;
                g.move_sound();
            }
            let done = g.hit(pad::BACK) || g.hit(pad::HALT);
            if done || g.hit(pad::OK) && sel == 0 {
                g.back_sound();
                break;
            }
            if g.hit(pad::OK) {
                g.ok_sound();
                if sel == 1 {
                    if self.controls(g, &dark) {
                        break;
                    }
                } else if g.ask_leave(106) {
                    std::panic::resume_unwind(Box::new(ToTitle));
                }
            }
        }
        g.p.hit = 0;
        g.screen = keep;
        self.story.held_up(g.time - from);
    }
    /// What the buttons do in a fight; true if the fight goes on at once.
    fn controls(&self, g: &mut Game, dark: &Img) -> bool {
        // (1 page by page, 2 the skipping of a turn: only with gauges)
        let mut rows: Vec<(Vec<Key>, Vec<String>)> = vec![(vec![Key::Mini], vec![g.d.msg("MSG_SYSTEM_CS_0_036").to_string()])];
        if g.d.ways.gauges {
            rows.push((vec![Key::Members], vec![g.t(1001)]));
        }
        rows.push((vec![Key::Prev], vec![g.t(118), g.t(120)]));
        rows.push((vec![Key::Next], vec![g.t(119), g.t(121)]));
        rows.push((vec![Key::X], vec![g.t(123)]));
        if g.d.ways.gauges {
            rows.push((vec![Key::Menu, Key::Prev, Key::Next], vec![g.t(1002)]));
        }
        loop {
            g.hi.restore(dark);
            let h = rows.len() as i32 * 50 + 24;
            let y0 = (H - h) / 2 - 24;
            g.hi.window(50, y0, 540, h);
            for (k, (keys, words)) in rows.iter().enumerate() {
                let y = y0 + 30 + k as i32 * 50;
                let gap = 12;
                let wide: i32 = keys.iter().map(|&k| g.key_cap(k, 0, -100) + gap).sum::<i32>() - gap;
                let mut x = 170 - wide / 2;
                for &key in keys {
                    x += g.key_cap(key, x, y - 3) + gap;
                }
                for (i, t) in words.iter().enumerate() {
                    g.hi.text(290, y + i as i32 * 20 - (words.len() as i32 - 1) * 10, t, WHITE);
                }
            }
            let foot = y0 + h + 10;
            let mut x = 360;
            for (key, word) in [(Key::Back, 2), (Key::Mini, 1)] {
                let t = g.t(word);
                x += g.key_cap(key, x, foot) + 6;
                g.hi.text(x, foot + 3, &t, WHITE);
                x += gfx::text_w(&t) + 16;
            }
            g.end_frame();
            if g.hit(pad::BACK) || g.hit(pad::OK) {
                g.back_sound();
                return false;
            }
            if g.hit(pad::HALT) {
                g.back_sound();
                return true;
            }
        }
    }
}

/// Two arrows on a violet plate: it grows lighter while a frame closes in on
/// it, then starts anew.
fn fast_sign(g: &mut Game) {
    let u = (g.time / TURN).fract();
    let (x, y, s) = SIGN;
    let plate = |g: &mut Game, by: i32, c: u32| {
        g.hi.fill(x - by + 2, y - by, s + 2 * by - 4, 2, c);
        g.hi.fill(x - by, y - by + 2, s + 2 * by, s + 2 * by - 4, c);
        g.hi.fill(x - by + 2, y + s + by - 2, s + 2 * by - 4, 2, c);
    };
    let far = ((0.67 - u) * 15.0).ceil() as i32;
    if u > 0.08 && far > 0 {
        plate(g, far, ((60.0 + 130.0 * u) as u32) << 24 | 0x9490d8);
    }
    let tone = |a: u32, b: u32| gfx::mix(a, b, (u * 256.0) as u32) | 0xf0000000;
    plate(g, 0, tone(0x5038a8, 0x6c54d0));
    plate(g, -2, tone(0x7c78e8, 0xa098ff));
    plate(g, -4, tone(0x5a3cb4, 0x8c7cf8));
    for ax in [x + 11, x + 25] {
        for k in 0..10 {
            g.hi.fill(ax + k, y + 12 + k, 1, 20 - 2 * k, 0xffc8c8f8);
        }
    }
}
