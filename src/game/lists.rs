//! How a hand moves through lists: every page and battle window with a plain
//! list or two columns uses these, so all of them move and sound the same.
use super::Game;
use crate::device::platform as pad;

impl Game {
    /// Up and down in a list of `n`, from its ends round to the other.
    pub fn roll(&mut self, nav: u32, sel: &mut usize, n: usize) {
        if nav & pad::UP != 0 {
            *sel = (*sel + n - 1) % n;
            self.move_sound();
        }
        if nav & pad::DOWN != 0 {
            *sel = (*sel + 1) % n;
            self.move_sound();
        }
    }
    /// The same in a list with pages of `per` lines, which L and R turn. True
    /// if a page was turned.
    pub fn roll_pages(&mut self, nav: u32, sel: &mut usize, n: usize, per: usize) -> bool {
        let was = *sel;
        let mut turned = false;
        if nav & pad::UP != 0 {
            *sel = (*sel + n - 1) % n;
        } else if nav & pad::DOWN != 0 {
            *sel = (*sel + 1) % n;
        } else if self.hit(pad::PGUP) {
            *sel = sel.saturating_sub(per);
            turned = true;
        } else if self.hit(pad::PGDN) {
            *sel = (*sel + per).min(n - 1);
            turned = true;
        }
        if was != *sel {
            self.move_sound();
        }
        turned
    }
    /// Two columns of `n` in all; the hand stops at the edges.
    pub fn pairs(&mut self, nav: u32, sel: &mut usize, n: usize) {
        let was = *sel;
        if nav & pad::UP != 0 && *sel >= 2 {
            *sel -= 2;
        }
        if nav & pad::DOWN != 0 && *sel + 2 < n {
            *sel += 2;
        }
        if nav & (pad::LEFT | pad::RIGHT) != 0 && (*sel ^ 1) < n {
            *sel ^= 1;
        }
        if was != *sel {
            self.move_sound();
        }
    }
}
