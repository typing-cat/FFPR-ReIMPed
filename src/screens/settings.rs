//! The settings page and the Boost page behind it.

use crate::data::ways::Screens;
use crate::device::platform as pad;
use crate::draw::gfx::{self, WHITE, YELLOW};
use crate::game::ui::{Key, LW, RW, RX};
use crate::game::Game;

/// The picture brightness is set by.
const SAMPLE: (i32, i32) = (148, 74);

/// The lines of the settings page.
#[derive(Clone, Copy, PartialEq)]
enum Row {
    Master,
    Bgm,
    Se,
    Type,
    Run,
    Fast,
    Encounters,
    Exp,
    Gil,
    Ap,
    Minimap,
    Tones,
    Foes,
    BattleMode,
    BattleSpeed,
    BattleWords,
    CursorMemory,
    KeepAuto,
    ReEquip,
    Shape,
    Window,
    Second,
    Page,
    Touch,
    Letters,
    Shake,
    Camera,
    Brightness,
    Classic,
    Boost,
    Gamepad,
    Keyboard,
    Bestiary,
    SavesOut,
    SavesIn,
    Speed,
    ToTitle,
    Quit,
}

fn row_height(r: Row) -> i32 {
    if r == Row::Brightness {
        36 + SAMPLE.1 + 8
    } else {
        36
    }
}
impl Game {
    // ---- settings ---------------------------------------------------------
    /// The settings, in the original's order for FFVI (case `settings`);
    /// ours besides: walking speed, encounters, experience and gil, the
    /// screen's shape and window.
    fn settings_rows(&self, playing: bool) -> Vec<Row> {
        use Row::*;
        let picture = [Master, Bgm, Se, Type, Brightness, Classic];
        let mut v = if self.d.ways.screens == Screens::Six {
            let mut v = vec![BattleMode, BattleSpeed, BattleWords, CursorMemory, KeepAuto, Run, ReEquip];
            v.extend(picture);
            v
        } else {
            let mut v = picture.to_vec();
            v.extend([Run, BattleSpeed]);
            if self.d.ways.gauges {
                v.push(BattleMode);
            }
            // (only games whose data times the speeches have this one)
            if self.d.misc["battle_description_message_speed"].as_array().is_some_and(|a| !a.is_empty()) {
                v.push(BattleWords);
            }
            v.extend([CursorMemory, KeepAuto]);
            v
        };
        v.extend([Fast, Minimap, Shape, Window, Second, Page, Foes, Boost, Gamepad, Keyboard]);
        if self.d.ways.snes_tones {
            let at = v.iter().position(|r| *r == Shape).unwrap();
            v.insert(at, Tones);
        }
        if pad::phone() {
            v.retain(|r| *r != Window);
            let at = v.iter().position(|r| *r == Page).unwrap() + 1;
            v.splice(at..at, [Touch, Letters, Shake, Camera]);
        }
        if self.p.small_screen() {
            v.retain(|r| !matches!(r, Second | Page));
        }
        if pad::PHONE {
            v.extend([SavesOut, SavesIn]);
        }
        if !playing && self.can_measure {
            v.push(Speed);
        }
        if playing && self.d.ways.screens == Screens::Six {
            v.push(Bestiary);
        }
        if playing {
            v.extend([ToTitle, Quit]);
        }
        v
    }
    /// The Boost page's lines; V and VI also have one for what jobs or
    /// magicite earn (`MSG_SYSTEM_CS_<game>_001`).
    fn boosts(&self) -> Vec<Row> {
        let mut v = vec![Row::Encounters, Row::Exp, Row::Gil];
        if self.d.ways.gauges && self.d.has_msg(&self.own_boost(1)) {
            v.push(Row::Ap);
        }
        v
    }
    fn own_boost(&self, n: i32) -> String {
        format!("MSG_SYSTEM_CS_{}_{n:03}", self.d.game)
    }
    /// A setting's name, value, slider position and what it does.
    fn setting(&self, row: Row) -> (String, String, Option<(i32, i32)>, String) {
        let o = &self.settings;
        let cs = |n: i32| self.d.msg(&format!("MSG_SYSTEM_CS_0_{n:03}")).to_string();
        let cf = |n: i32| self.d.msg(&format!("MSG_CFG_INF_{n:02}")).to_string();
        let on = |b: bool| cf(if b { 43 } else { 44 });
        let boost = |k: i32| cs(10 + k.clamp(0, 4));
        let gauges = self.d.ways.gauges;
        let key = self.p.binds.key_of(15);
        match row {
            Row::Master => (cf(13), o.master.to_string(), Some((o.master, 100)), cf(100)),
            Row::Brightness => (cf(11), o.brightness.to_string(), Some((o.brightness, 100)), cf(99)),
            Row::Classic => (cf(153), cf(if o.classic { 157 } else { 156 }), None, cf(158)),
            Row::Boost => (cs(5), String::new(), None, cs(6)),
            Row::Ap => (self.d.msg(&self.own_boost(1)).to_string(), boost(o.ap), None, self.d.msg(&self.own_boost(2)).to_string()),
            Row::Gamepad => (cf(18), String::new(), None, cf(104)),
            Row::Keyboard => (cf(28), String::new(), None, cf(105)),
            Row::Bestiary => (self.own(283), String::new(), None, self.own(474)),
            Row::Quit => (cf(7), String::new(), None, cf(107)),
            Row::Bgm => (cf(14), o.bgm.to_string(), Some((o.bgm, 10)), cf(101)),
            Row::Se => (cf(15), o.se.to_string(), Some((o.se, 10)), cf(102)),
            Row::Type => (cf(16), cf(if o.first_tunes { 73 } else { 74 }), None, cf(103)),
            Row::Run => (cs(25), cs(if o.run { 28 } else { 27 }), None, cs(26)),
            Row::Fast => ("Walking Speed".into(), cf(if o.fast { 51 } else { 50 }), None, "How fast the party walks. Fast is twice as quick.".into()),
            Row::Encounters => (cs(7), on(o.encounters), None, cs(15)),
            Row::Exp => (cs(8), boost(o.exp), None, cs(16)),
            Row::Gil => (cs(9), boost(o.gil), None, cs(17)),
            Row::Minimap => (cf(115).split(" On").next().unwrap_or("").to_string(), on(o.minimap), None, String::new()),
            Row::Tones => (
                "World Colors".into(),
                if o.first_tones { "Original" } else { "SNES" }.into(),
                None,
                "SNES: the world map in darker colors, near those of the SNES game. Original: as bright as in the Pixel Remaster.".into(),
            ),
            Row::BattleSpeed if gauges => (cf(136), cf(48 + o.atb_speed.clamp(0, 4)), None, cf(143)),
            Row::BattleSpeed => (format!("{} Speed", self.t(379)), cf([49, 50, 51][o.battle_speed.clamp(0, 2) as usize]), None, String::new()),
            Row::BattleMode => (cf(135), cf(if o.atb_active { 139 } else { 138 }), None, format!("{} {}", cf(140), cf(if o.atb_active { 142 } else { 141 }))),
            Row::BattleWords => (cf(137), cf(48 + o.battle_words.clamp(0, 4)), None, cf(144)),
            Row::CursorMemory => (cf(2), on(o.cursor_memory), None, cf(95)),
            Row::KeepAuto => (cf(3), on(o.keep_auto), None, cf(96)),
            Row::ReEquip => {
                let what = self.d.msg(if o.re_equip_none { "MSG_SYSTEM_186" } else { "MSG_SYSTEM_184" });
                (cf(149), what.to_string(), None, cf(if o.re_equip_none { 152 } else { 151 }))
            }
            Row::Shape => {
                let disp = self.p.display;
                let shape = ["4:3", "3:2", "16:9"][(disp.size as usize).min(2)];
                (cf(94), format!("{}x480", disp.width()), None, format!("The screen's shape, now {shape}. Menus and battles stay in the middle."))
            }
            Row::Window => {
                // "Borderless Windowed" is too long for the space; its first word does.
                let mut kind = cf([67, 68, 66][(self.p.display.window as usize).min(2)]);
                if gfx::text_w(&kind) > 150 {
                    kind = kind.split_whitespace().next().unwrap_or("").to_string();
                }
                (cf(93), kind, None, "Double-click a borderless window to fill the screen.".into())
            }
            Row::Second => {
                if pad::other_screen() {
                    return ("2nd Display".into(), on(self.p.display.apart), None, "Shows the menu, the map or the fight on the device's other screen.".into());
                }
                let what = ["Off", "Below", "Right"][self.p.display.second.min(2) as usize];
                (
                    "2nd Display".into(),
                    what.into(),
                    None,
                    "Shows the menu, the map or the fight beside the game. On the right, the game itself is 640x480.".into(),
                )
            }
            Row::Page => {
                let what = ["Menu", "Map"][self.p.display.page.min(1) as usize];
                (
                    "2nd Display Shows".into(),
                    what.into(),
                    None,
                    format!(
                        "While walking about; {} changes it too, or a click. Fights show their own page.",
                        if self.p.on_glass() {
                            "a tap on its lower edge"
                        } else if self.p.pad_used {
                            "the right stick, pressed,"
                        } else {
                            &key
                        }
                    ),
                )
            }
            Row::Foes => (
                "Foe Details".into(),
                if o.foes_kept { "After Libra" } else { "Always" }.into(),
                None,
                "What the 2nd display tells of foes in a fight: everything, or only what Libra has shown.".into(),
            ),
            Row::Touch => (
                "Touch Buttons".into(),
                ["Small", "Medium", "Large"][self.p.display.touch.min(2) as usize].into(),
                None,
                "Kept for each way of holding the phone, like the screen's shape and the 2nd display.".into(),
            ),
            Row::Letters => (
                "Button Layout".into(),
                ["Nintendo", "Xbox"][self.p.display.xbox as usize].into(),
                None,
                "Nintendo: A at the right, B at the bottom. Xbox: A at the bottom, B at the right.".into(),
            ),
            Row::Shake => ("Vibration".into(), on(self.p.display.shake), None, "A short shake for each touch button pressed.".into()),
            Row::Camera => (
                "Camera".into(),
                ["Draw Over It", "Keep Clear"][self.p.display.clear as usize].into(),
                None,
                "Keep Clear: the picture begins below or beside the camera. Draw Over It: at the very edge, which leaves more room at the other end.".into(),
            ),
            Row::SavesOut => ("Export Saves".into(), String::new(), None, "Writes all saves to a file. Uninstalling the app deletes them.".into()),
            Row::SavesIn => ("Import Saves".into(), String::new(), None, "Takes saves back from such a file.".into()),
            Row::Speed => ("Speed Test".into(), String::new(), None, "Visits the heaviest places by itself and shows how fast this device draws them.".into()),
            Row::ToTitle => (cf(6), String::new(), None, cf(106)),
        }
    }
    /// The map takes on the colours chosen.
    pub fn tone_map(&mut self) {
        let on = self.d.ways.snes_tones && !self.settings.first_tones;
        // (nobody else holds it while the settings are open)
        if let Some(m) = self.f.map.as_mut().and_then(std::rc::Rc::get_mut) {
            m.tone(on);
        }
    }
    fn change_setting(&mut self, row: Row, step: i32) {
        let o = &mut self.settings;
        match row {
            Row::Master => o.master = (o.master + step).clamp(0, 100),
            Row::Brightness => o.brightness = (o.brightness + step).clamp(0, 100),
            Row::Classic => o.classic = !o.classic,
            Row::Ap => o.ap = (o.ap + step).rem_euclid(5),
            Row::Bgm => o.bgm = (o.bgm + step).clamp(0, 10),
            Row::Se => o.se = (o.se + step).clamp(0, 10),
            Row::Type => {
                o.first_tunes = !o.first_tunes;
                self.other_tunes();
            }
            Row::Run => o.run = !o.run,
            Row::Fast => o.fast = !o.fast,
            Row::Encounters => o.encounters = !o.encounters,
            Row::Exp => o.exp = (o.exp + step).rem_euclid(5),
            Row::Gil => o.gil = (o.gil + step).rem_euclid(5),
            Row::Minimap => o.minimap = !o.minimap,
            Row::Tones => {
                o.first_tones = !o.first_tones;
                self.tone_map();
            }
            Row::Foes => o.foes_kept = !o.foes_kept,
            Row::BattleSpeed if self.d.ways.gauges => o.atb_speed = (o.atb_speed + step).rem_euclid(5),
            Row::BattleSpeed => o.battle_speed = (o.battle_speed + step).rem_euclid(3),
            Row::BattleMode => o.atb_active = !o.atb_active,
            Row::BattleWords => o.battle_words = (o.battle_words + step).rem_euclid(5),
            Row::CursorMemory => o.cursor_memory = !o.cursor_memory,
            Row::KeepAuto => o.keep_auto = !o.keep_auto,
            Row::ReEquip => o.re_equip_none = !o.re_equip_none,
            Row::Shape | Row::Window | Row::Second | Row::Page | Row::Touch | Row::Letters | Row::Shake | Row::Camera => {
                let mut d = self.p.display;
                let turn = |v: u8, n: i32| (v as i32 + step).rem_euclid(n) as u8;
                match row {
                    Row::Shape => d.size = turn(d.size, 3),
                    Row::Window => d.window = turn(d.window, 3),
                    Row::Second if pad::other_screen() => d.apart = !d.apart,
                    // (a phone has room for it on one side only)
                    Row::Second if pad::phone() => {
                        d.second = if d.second > 0 {
                            0
                        } else if self.p.upright {
                            1
                        } else {
                            2
                        }
                    }
                    Row::Second => d.second = turn(d.second, 3),
                    Row::Touch => d.touch = turn(d.touch, 3),
                    Row::Letters => d.xbox = !d.xbox,
                    Row::Shake => d.shake = !d.shake,
                    Row::Camera => d.clear = !d.clear,
                    _ => d.page = turn(d.page, 2),
                }
                self.p.set_display(d);
            }
            Row::Boost | Row::Gamepad | Row::Keyboard | Row::Bestiary | Row::SavesOut | Row::SavesIn | Row::Speed | Row::ToTitle | Row::Quit => {}
        }
    }
    /// The settings; true to go back to the title screen.
    pub fn config(&mut self) -> bool {
        let rows = self.settings_rows(self.f.map.is_some());
        let title = self.settings_page(&rows, None);
        crate::screens::save::save_options(&self.dirs.saves, &self.settings);
        title
    }
    /// What stands left of the settings: FFVI keeps the menu's commands
    /// (case `settings`).
    pub fn page_side(&mut self) {
        if self.f.map.is_some() && self.d.ways.screens == Screens::Six {
            self.left_column(5, true);
        } else {
            self.hi.window(8, 8, LW, 36);
            let t = self.t(47);
            self.hi.text_c(8 + LW / 2, 19, &t, WHITE);
        }
    }
    /// How large a picture of the menus is.
    fn art_size(&mut self, name: &str) -> (i32, i32) {
        let file = self.dirs.data.join("ui").join(format!("{name}.png"));
        *self.art_sizes.entry(name.to_string()).or_insert_with(|| gfx::Img::load(&file).map_or((0, 0), |i| (i.w, i.h)))
    }
    /// One page of settings (`title`: a page behind the first one).
    fn settings_page(&mut self, rows: &[Row], title: Option<&str>) -> bool {
        self.screen = "config";
        let n = rows.len();
        let (mut sel, mut top) = (0usize, 0usize);
        let y0 = if title.is_some() { 48 } else { 8 };
        let tall = 356 - y0;
        let fits = |from: usize| {
            let mut left = tall - 24;
            rows[from..]
                .iter()
                .take_while(|&&r| {
                    left -= row_height(r);
                    left >= 0
                })
                .count()
        };
        loop {
            top = top.min(sel);
            while top + fits(top) <= sel {
                top += 1;
            }
            let per = fits(top);
            self.draw_settings(rows, title, sel, (top, per), tall);
            self.end_frame();
            let nav = self.nav();
            let back = self.hit(pad::PGUP);
            if self.roll_pages(nav, &mut sel, n, per) {
                top = if back { top.saturating_sub(per) } else { (top + per).min(n - 1) };
                while !back && top > 0 && top - 1 + fits(top - 1) >= n {
                    top -= 1;
                }
            }
            let row = rows[sel];
            match row {
                Row::Boost | Row::Gamepad | Row::Keyboard | Row::Bestiary | Row::SavesOut | Row::SavesIn | Row::Speed | Row::ToTitle | Row::Quit => {
                    if self.hit(pad::OK) {
                        self.ok_sound();
                        if let Some(done) = self.open_row(row) {
                            return done;
                        }
                        // (what closed the page behind doesn't close this one)
                        continue;
                    }
                }
                _ => {
                    let step = if nav & pad::RIGHT != 0 {
                        1
                    } else if nav & pad::LEFT != 0 {
                        -1
                    } else {
                        0
                    };
                    let slides = matches!(row, Row::Master | Row::Bgm | Row::Se | Row::Brightness);
                    if step != 0 || title.is_none() && !slides && self.hit(pad::OK) {
                        self.change_setting(row, if step == 0 { 1 } else { step });
                        self.volumes();
                        self.move_sound();
                    }
                }
            }
            if self.hit(pad::BACK) {
                self.back_sound();
                return false;
            }
        }
    }
    fn draw_settings(&mut self, rows: &[Row], title: Option<&str>, sel: usize, (top, per): (usize, usize), tall: i32) {
        let (n, y0) = (rows.len(), 356 - tall);
        self.backdrop();
        self.page_side();
        if let Some(t) = title {
            self.hi.window(RX, 8, RW, 36);
            self.hi.text_c(RX + RW / 2, 19, t, WHITE);
        }
        self.hi.window(RX, y0, RW, tall);
        let mut y = y0 + 16;
        for (k, &row) in rows.iter().enumerate().skip(top).take(per) {
            let (a, b, slide, about) = self.setting(row);
            self.hi.text(RX + 44, y, &a, if k == sel { YELLOW } else { WHITE });
            if let Some((v, most)) = slide {
                self.slider(RX + 262, y + 2, 120, v, most);
                self.hi.text_r(RX + RW - 20, y, &b, WHITE);
            } else if !b.is_empty() {
                self.hi.text_c(RX + 339, y, &b, WHITE);
                self.hi.tri(RX + 262, y + 7, 7, 3, WHITE);
                self.hi.tri(RX + RW - 26, y + 7, 7, 1, WHITE);
            }
            if row == Row::Brightness {
                self.bright_sample(y + 28);
            }
            if k == sel {
                self.info_box(&about);
                self.hand(RX + 40, y, false);
            }
            y += row_height(row);
        }
        self.scroll_marks(RX, y0, RW, tall, top, per, n);
        // (behind the first page OK does nothing: case `settings-pages`)
        if title.is_some() {
            let mut keys = vec![(Key::Back, self.t(2))];
            if self.in_menu {
                keys.insert(0, (Key::Menu, self.t(105)));
            }
            self.bar(&keys);
        } else {
            let scroll = self.t(104);
            self.bar_ok(if n > per { vec![(Key::Pages, scroll)] } else { vec![] }.as_slice());
        }
    }
    /// The picture that shows how bright it is, on black and on white.
    fn bright_sample(&mut self, y: i32) {
        let sample = format!("ui_ff{}_config_brightnessimage01", self.d.game);
        let size = self.art_size(&sample);
        let half = SAMPLE.0 / 2;
        for (k, ground) in [0xff000000, WHITE].into_iter().enumerate() {
            let x = RX + 262 + k as i32 * half;
            self.hi.fill(x, y, half, SAMPLE.1, ground);
            let (w, h) = (size.0 / 3, size.1 / 3);
            self.put_art(&sample, x + (half - w) / 2, y + (SAMPLE.1 - h) / 2, w, h);
        }
    }
    /// What lies behind a row; `Some` if this page is over too.
    fn open_row(&mut self, row: Row) -> Option<bool> {
        match row {
            Row::Boost => {
                let (rows, t) = (self.boosts(), self.setting(row).0);
                self.settings_page(&rows, Some(&t));
                if self.shut_menu > 0 {
                    return Some(false);
                }
            }
            Row::Gamepad | Row::Keyboard => {
                self.button_page(row == Row::Keyboard, false);
                if self.shut_menu > 0 {
                    return Some(false);
                }
                self.screen = "config";
            }
            Row::Bestiary => {
                self.bestiary();
                if self.shut_menu > 0 {
                    return Some(false);
                }
                self.screen = "config";
            }
            #[cfg(target_os = "android")]
            Row::SavesOut => crate::device::android::saves(&mut self.p, crate::device::android::SAVES_OUT),
            #[cfg(target_os = "android")]
            Row::SavesIn => {
                crate::screens::save::save_options(&self.dirs.saves, &self.settings);
                crate::device::android::saves(&mut self.p, crate::device::android::SAVES_IN);
                self.settings = crate::screens::save::load_options(&self.dirs.saves);
                self.volumes();
                self.tone_map();
            }
            Row::Speed if self.ask_over("This takes a minute and a half. Back stops it. Start?", false) => {
                crate::screens::save::save_options(&self.dirs.saves, &self.settings);
                std::panic::resume_unwind(Box::new(crate::game::SpeedTest));
            }
            Row::ToTitle if self.ask_leave(106) => return Some(true),
            Row::Quit if self.ask_leave(107) => {
                self.p.quit = true;
                return Some(false);
            }
            _ => {}
        }
        None
    }
    /// Whether to go back to the title (106) or quit (107).
    pub fn ask_leave(&mut self, words: i32) -> bool {
        let q = self.d.msg(&format!("MSG_CFG_INF_{words}")).to_string();
        let q = format!("{q} {}", self.d.msg("MSG_CFG_INF_132"));
        self.ask_over(&q, false)
    }
}
