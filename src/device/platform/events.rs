//! What SDL tells: keys, pads, sticks, fingers, the window.
use super::*;

impl Platform {
    pub(super) fn read_events(&mut self, api: &Api) {
        let mut e = [0u64; 16];
        // SAFETY: the event buffer is larger than SDL_Event (56 bytes)
        while unsafe { (api.PollEvent)(e.as_mut_ptr().cast()) } != 0 {
            // SAFETY: the same 128 bytes
            let b = unsafe { std::slice::from_raw_parts(e.as_ptr() as *const u8, 128) };
            if !self.event(api, b) {
                break;
            }
        }
    }
    /// One event; false if the rest can wait (the program goes to the background).
    fn event(&mut self, api: &Api, b: &[u8]) -> bool {
        let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        match u(0) {
            0x100 => self.quit = true,
            0x104 => {
                (self.away, self.leaving) = (true, true);
                (self.held, self.stick, self.fingers) = (0, 0, 0);
                self.touch.let_go();
                return false;
            }
            0x106 => self.away = false,
            // Android took the pictures away: they are made anew.
            0x2001 => {
                if let Some(s) = &mut self.scr {
                    (s.tex_w, s.under) = (0, std::ptr::null_mut());
                    s.large = [(std::ptr::null_mut(), 0, 0); 2];
                    s.keys.clear();
                }
            }
            t @ (0x300 | 0x301) => self.key_event(api, b, t == 0x300),
            // A double click on a borderless window fills the screen, and
            // another gives the window back.
            0x400 if !phone() && self.display.second() != layout::Second::Off => {
                if self.arrow == 0 {
                    // SAFETY: only shows the arrow
                    unsafe { (api.ShowCursor)(1) };
                }
                self.arrow = 180;
            }
            // On a phone fingers press the buttons; elsewhere, for tests, the mouse.
            t @ (0x700..=0x702) if PHONE => {
                let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
                let id = i64::from_le_bytes(b[16..24].try_into().unwrap());
                let at = ((f(24) * self.glass_size.0 as f32) as i32, (f(28) * self.glass_size.1 as f32) as i32);
                self.finger(t - 0x700, id, at);
            }
            t @ (0x401 | 0x402) if phone() && b[16] == 1 => self.finger(t - 0x401, 0, (u(20) as i32, u(24) as i32)),
            0x400 if phone() => self.finger(2, 0, (u(20) as i32, u(24) as i32)),
            // (SDL makes a finger the mouse too)
            0x401 if b[16] == 1 && self.places.second.is_some_and(|r| r.has(u(20) as i32, u(24) as i32)) => {
                let r = self.places.second.unwrap();
                self.tap = Some(((u(20) as i32 - r.x) * 640 / r.w, (u(24) as i32 - r.y) * 480 / r.h));
            }
            0x401 if b[16] == 1 && b[18] == 2 && self.display.window == BORDERLESS => {
                if let Some(s) = &mut self.scr {
                    s.full = !s.full;
                    // SAFETY: window is alive
                    unsafe { (api.SetWindowFullscreen)(s.win, if s.full { 0x1001 } else { 0 }) };
                }
            }
            t @ (0x651 | 0x652) => {
                if t == 0x651 && self.listens {
                    self.heard.get_or_insert((false, b[12] as u32));
                    return true;
                }
                let k = self.pad_button(b[12]);
                (self.pad_used, self.touched) = (true, false);
                self.set(k, t == 0x651);
            }
            t @ (0x603 | 0x604) if self.raw.contains(&(u(8) as i32)) => {
                if t == 0x603 && self.listens {
                    self.heard.get_or_insert((false, b[12] as u32));
                    return true;
                }
                let n = b[12] as u32;
                let k = if n < 4 { self.binds.letter(n) } else { [PGUP, PGDN, MINI | HALT, MENU | HALT].get(n as usize - 4).copied().unwrap_or(0) };
                (self.pad_used, self.touched) = (true, false);
                self.set(k, t == 0x603);
            }
            0x602 if self.raw.contains(&(u(8) as i32)) => {
                if phone() && b[13] != 0 {
                    (self.pad_used, self.touched) = (true, false);
                }
                for d in [UP, RIGHT, DOWN, LEFT] {
                    self.set(d, b[13] as u32 & d != 0);
                }
            }
            t @ (0x650 | 0x600) if t == 0x650 || self.raw.contains(&(u(8) as i32)) => self.stick_event(b, t == 0x650),
            t @ (0x653 | 0x605) => {
                let i = u(8) as c_int;
                // SAFETY: index from SDL's own event
                if unsafe { (api.IsGameController)(i) } != 0 || t == 0x605 {
                    unsafe { self.open_pad(api, i) };
                }
            }
            // (without touch buttons a tap only answers messages)
            0x700 => self.tapped = true,
            // A pad is gone: nobody lets go of what it held.
            0x654 | 0x606 => {
                (self.held, self.stick, self.touched) = (self.fingers, 0, phone());
                self.pad_used |= phone();
                self.raw.retain(|&i| i != u(8) as i32);
            }
            _ => {}
        }
        true
    }
    fn key_event(&mut self, api: &Api, b: &[u8], on: bool) {
        let (sc, md) = (u32::from_le_bytes(b[16..20].try_into().unwrap()), b[24] as u32 | (b[25] as u32) << 8);
        if on && b[13] == 0 && (sc == 68 || sc == 40 && md & 0x300 != 0) {
            if let Some(s) = &mut self.scr {
                s.full = !s.full;
                // SAFETY: window is alive
                unsafe { (api.SetWindowFullscreen)(s.win, if s.full { 0x1001 } else { 0 }) };
            }
            return;
        }
        if on && b[13] == 0 && self.listens {
            self.heard.get_or_insert((true, sc));
            return;
        }
        // (a key held down says so again and again)
        if on && b[13] != 0 {
            return;
        }
        if let Some(k) = self.binds.key(sc) {
            // (Android's Back is no keyboard)
            if sc != 270 {
                (self.pad_used, self.touched) = (false, false);
            }
            self.set(k, on);
        }
    }
    /// A stick or trigger moved, of a pad SDL knows (`pad`) or another.
    fn stick_event(&mut self, b: &[u8], pad: bool) {
        let (ax, v) = (b[12], i16::from_le_bytes([b[16], b[17]]));
        // (a worn stick's small drift doesn't count)
        if phone() && (v > 14000 || ax < 2 && v < -14000) {
            (self.pad_used, self.touched) = (true, false);
        }
        if pad && ax >= 4 {
            // The triggers: left turns pages, right pauses.
            self.set(if ax == 4 { PGUP } else { PAUSE | PGDN }, v > 14000);
        }
        if ax < 2 {
            let (n, p) = if ax == 0 { (LEFT, RIGHT) } else { (UP, DOWN) };
            for (d, on) in [(n, v < -14000), (p, v > 14000)] {
                if on || self.stick & d != 0 {
                    self.set(d, on);
                    self.stick = if on { self.stick | d } else { self.stick & !d };
                }
            }
        }
    }
}
