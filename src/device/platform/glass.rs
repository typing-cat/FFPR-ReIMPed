//! Puts the pictures and the touch buttons on the glass.
use super::*;

impl Platform {
    pub(super) fn show_glass(&mut self, api: &Api, s: &mut Screen, px: &[u32], under: Option<(&[u32], bool)>) {
        let w = (px.len() / 480) as i32;
        if w != s.tex_w {
            Self::resize(api, s, w);
        }
        // SAFETY: the texture is as wide as px, 480 rows of 32-bit pixels
        unsafe {
            debug_assert_eq!(px.len(), (s.tex_w * 480) as usize);
            (api.UpdateTexture)(s.tex, std::ptr::null_mut(), px.as_ptr().cast(), s.tex_w * 4);
            let mut screen = (0, 0);
            (api.GetRendererOutputSize)(s.ren, &mut screen.0, &mut screen.1);
            let upright = phone() && screen.1 > screen.0;
            if upright != self.upright {
                // Turned: the settings for this direction.
                std::mem::swap(&mut self.display, &mut self.other);
                self.upright = upright;
            }
            let second = self.display.second();
            // (whoever plays with a pad or keys needs no buttons on the glass)
            let touch = phone() && self.touched;
            let free = layout::clear_of(covered(), upright, self.display.clear);
            let at = layout::places(&layout::Ask { screen, free, main_w: w, second, upright, touch });
            (self.places, self.glass_size) = (at, screen);
            #[cfg(target_os = "android")]
            if let (Some((px, _)), layout::Second::Apart) = (under, second) {
                crate::device::android::show_below(px, std::mem::take(&mut self.stale));
                self.tap = crate::device::android::tapped();
                self.lit = true;
            } else if std::mem::take(&mut self.lit) {
                crate::device::android::show_below(&[0; 640 * 480], true);
                self.stale = true;
            }
            (api.RenderClear)(s.ren);
            Self::show(api, s, 0, s.tex, w, &at.main);
            if let (Some((px, _)), Some(to)) = (under.filter(|u| u.0.len() == 640 * 480), at.second) {
                if s.under.is_null() {
                    s.under = (api.CreateTexture)(s.ren, 0x16362004, 1, 640, 480);
                    self.stale = true;
                }
                if !s.under.is_null() {
                    if std::mem::take(&mut self.stale) {
                        (api.UpdateTexture)(s.under, std::ptr::null_mut(), px.as_ptr().cast(), 640 * 4);
                    }
                    Self::show(api, s, 1, s.under, 640, &to);
                }
            }
            let moved = self.touch.place(at.touch, upright, self.display.touch, self.display.xbox);
            if moved {
                // (or a finger would press what has come under it)
                self.touch.let_go();
                self.held &= !std::mem::take(&mut self.fingers);
            }
            if moved || s.keys.len() != self.touch.buttons.len() {
                Self::draw_keys(api, s, &self.touch.buttons);
            }
            self.show_keys(api, s, upright);
            self.keep_glass(api, s, screen);
            (api.RenderPresent)(s.ren);
        }
    }
    /// The touch buttons; a pressed one shines.
    ///
    /// # Safety
    /// Only while the renderer is alive.
    unsafe fn show_keys(&self, api: &Api, s: &Screen, upright: bool) {
        let (dirs, down) = self.touch.held();
        for (b, &t) in self.touch.buttons.iter().zip(&s.keys) {
            let on = down.contains(&b.key) || b.key == touch::CROSS && dirs != 0;
            // (across they lie over the picture: see-through; estimated)
            (api.SetTextureAlphaMod)(
                t,
                if on {
                    255
                } else if upright {
                    235
                } else {
                    140
                },
            );
            (api.SetTextureColorMod)(t, 255, 255, if on { 110 } else { 255 });
            (api.RenderCopy)(s.ren, t, std::ptr::null(), &b.at);
        }
    }
    /// Tests: a picture of the whole glass every second (`FFPR_GLASS`).
    ///
    /// # Safety
    /// Only while the renderer is alive.
    unsafe fn keep_glass(&self, api: &Api, s: &Screen, screen: (i32, i32)) {
        if let Some((_, file)) = self.glass.as_ref().filter(|_| self.shown.is_multiple_of(60)) {
            let mut px = vec![0u32; (screen.0 * screen.1) as usize];
            (api.RenderReadPixels)(s.ren, std::ptr::null(), 0x16362004, px.as_mut_ptr().cast(), screen.0 * 4);
            let px = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
            let _ = crate::import::write_png(file, &crate::import::unity::Image { w: screen.0 as usize, h: screen.1 as usize, px });
        }
    }
}
