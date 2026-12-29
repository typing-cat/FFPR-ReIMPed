//! The touch buttons: where they are, what they look like, and which of them
//! the fingers hold. `device/platform.rs` turns them into the buttons of a pad.
use crate::device::layout::Rect;
use crate::device::platform::{DOWN, LEFT, RIGHT, UP};
use crate::draw::gfx::{self, Img};

/// The buttons by their number on a pad (SDL's), and two of our own.
pub const A: u8 = 0;
pub const B: u8 = 1;
pub const X: u8 = 2;
pub const Y: u8 = 3;
pub const START: u8 = 6;
pub const L: u8 = 9;
pub const R: u8 = 10;
/// The game's own pause menu (on a pad: the right trigger).
pub const PAUSE: u8 = 100;
/// The four directions, as one.
pub const CROSS: u8 = 101;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub key: u8,
    pub at: Rect,
}
impl Button {
    pub fn word(&self) -> &'static str {
        match self.key {
            A => "A",
            B => "B",
            X => "X",
            Y => "Y",
            L => "L",
            R => "R",
            START => "Menu",
            PAUSE => "Pause",
            _ => "",
        }
    }
    fn round(&self) -> bool {
        self.at.w == self.at.h
    }
    /// How far off its middle a finger is: up to 1 it is on it.
    fn off(&self, (x, y): (i32, i32)) -> f32 {
        let dx = (x - self.at.x) as f32 - self.at.w as f32 / 2.0;
        let dy = (y - self.at.y) as f32 - self.at.h as f32 / 2.0;
        if self.round() {
            return dx.hypot(dy) / (self.at.w as f32 / 2.0);
        }
        (dx.abs() / (self.at.w as f32 / 2.0)).max(dy.abs() / (self.at.h as f32 / 2.0))
    }
}

/// How much larger or smaller the player's choice makes them (Small, Medium, Large).
const SIZES: [f32; 3] = [0.85, 1.0, 1.1];

/// The buttons in their room: below the displays of a phone held upright,
/// otherwise at both sides of the whole screen. (All shares `estimated`: a
/// thumb's reach on a phone.)
pub fn buttons(room: Rect, upright: bool, size: u8, xbox: bool) -> Vec<Button> {
    let (w, h) = (room.w as f32, room.h as f32);
    let s = SIZES[size.min(2) as usize];
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(room.x + x as i32, room.y + y as i32, w as i32, h as i32);
    let mut v = vec![];
    // `u`: what the cross and the four letters are measured by; their middles.
    let (u, cross, letters);
    if upright {
        let bar = 0.12 * w;
        u = (w * s).min((h - bar) / 0.41).max(1.0);
        let y = bar + (h - bar) / 2.0;
        (cross, letters) = ((0.22 * w, y), (0.78 * w, y));
        v.push(Button { key: L, at: at(0.03 * w, 0.02 * w, 0.22 * w, 0.085 * w) });
        v.push(Button { key: R, at: at(0.75 * w, 0.02 * w, 0.22 * w, 0.085 * w) });
        // (between the cross and the letters)
        let wide = 0.135 * w;
        let step = (0.12 * w).min((h - bar) / 2.0);
        for (k, key) in [START, PAUSE].into_iter().enumerate() {
            v.push(Button { key, at: at(0.4905 * w - wide / 2.0, y - step + k as f32 * step + (step - 0.075 * w) / 2.0, wide, 0.075 * w) });
        }
    } else {
        u = (h * s).min((w - 0.12 * h) / 0.9).max(1.0);
        let y = h - 0.05 * h - 0.22 * u;
        (cross, letters) = ((0.03 * h + 0.22 * u, y), (w - 0.03 * h - 0.22 * u, y));
        for (k, (l, r)) in [(L, R), (PAUSE, START)].into_iter().enumerate() {
            let y = (0.05 + k as f32 * 0.14) * h;
            v.push(Button { key: l, at: at(0.03 * h, y, 0.24 * h, 0.11 * h) });
            v.push(Button { key: r, at: at(w - 0.27 * h, y, 0.24 * h, 0.11 * h) });
        }
    }
    let one = |(x, y): (f32, f32), d: f32| at(x - d / 2.0, y - d / 2.0, d, d);
    let d = if upright { 0.37 } else { 0.44 } * u;
    v.push(Button { key: CROSS, at: one(cross, d) });
    let far = d * 0.315;
    // Bottom, right, left, top.
    let round = if xbox { [A, B, X, Y] } else { [B, A, Y, X] };
    for (key, (dx, dy)) in round.into_iter().zip([(0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)]) {
        v.push(Button { key, at: one((letters.0 + dx * far, letters.1 + dy * far), d * 0.42) });
    }
    v
}

/// The directions for a finger on the cross. Two at once walk diagonally; in
/// lists one alone is meant, so its part of the round is the larger one.
fn directions(b: &Button, (x, y): (i32, i32)) -> u32 {
    let dx = (x - b.at.x) as f32 - b.at.w as f32 / 2.0;
    let dy = (y - b.at.y) as f32 - b.at.h as f32 / 2.0;
    if dx.hypot(dy) < b.at.w as f32 * 0.09 {
        return 0;
    }
    // (23 of each 90 degrees are a diagonal's: estimated)
    const SLOPE: f32 = 0.62;
    let mut d = 0;
    if dx.abs() > dy.abs() * SLOPE {
        d |= if dx > 0.0 { RIGHT } else { LEFT };
    }
    if dy.abs() > dx.abs() * SLOPE {
        d |= if dy > 0.0 { DOWN } else { UP };
    }
    d
}

struct Finger {
    id: i64,
    at: (i32, i32),
    /// It came down on the cross, and steers until it is lifted.
    steers: bool,
}

#[derive(Default)]
pub struct Touch {
    pub buttons: Vec<Button>,
    placed: Option<(Rect, bool, u8, bool)>,
    fingers: Vec<Finger>,
}
impl Touch {
    /// Places the buttons; true if they have moved.
    pub fn place(&mut self, room: Option<Rect>, upright: bool, size: u8, xbox: bool) -> bool {
        let now = room.map(|r| (r, upright, size, xbox));
        if now == self.placed {
            return false;
        }
        self.placed = now;
        self.buttons = room.map_or(vec![], |r| buttons(r, upright, size, xbox));
        true
    }
    /// The button at this point: a little beside one still counts.
    fn button(&self, at: (i32, i32)) -> Option<&Button> {
        self.buttons.iter().map(|b| (b.off(at), b)).filter(|(off, _)| *off < 1.25).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, b)| b)
    }
    /// A finger comes down; false if there is no button.
    pub fn down(&mut self, id: i64, at: (i32, i32)) -> bool {
        self.up(id);
        let Some(key) = self.button(at).map(|b| b.key) else { return false };
        self.fingers.push(Finger { id, at, steers: key == CROSS });
        true
    }
    pub fn moves(&mut self, id: i64, at: (i32, i32)) {
        if let Some(f) = self.fingers.iter_mut().find(|f| f.id == id) {
            f.at = at;
        }
    }
    pub fn up(&mut self, id: i64) {
        self.fingers.retain(|f| f.id != id);
    }
    pub fn let_go(&mut self) {
        self.fingers.clear();
    }
    /// The button this finger has come down on.
    pub fn key_of(&self, id: i64) -> Option<u8> {
        let f = self.fingers.iter().find(|f| f.id == id)?;
        self.button(f.at).map(|b| b.key)
    }
    /// The directions and the buttons held now.
    pub fn held(&self) -> (u32, Vec<u8>) {
        let (mut dirs, mut keys) = (0, vec![]);
        for f in &self.fingers {
            if f.steers {
                dirs |= self.buttons.iter().find(|b| b.key == CROSS).map_or(0, |b| directions(b, f.at));
            } else if let Some(b) = self.button(f.at).filter(|b| b.key != CROSS && !keys.contains(&b.key)) {
                keys.push(b.key);
            }
        }
        (dirs, keys)
    }
}

/// A button's picture, as large as the button: white edge and letters on a
/// dark face, to be seen on snow as well as in a cave.
pub fn picture(b: &Button) -> Vec<u32> {
    let (w, h) = (b.at.w.max(1), b.at.h.max(1));
    let (fw, fh) = (w as f32, h as f32);
    let rim = (fw.min(fh) * 0.035).max(1.5);
    // How deep inside its edge a point lies (below 0: outside).
    let deep = |x: f32, y: f32| -> f32 {
        let (x, y) = (x - fw / 2.0, y - fh / 2.0);
        // a box with round corners
        let slab = |hw: f32, hh: f32, r: f32| {
            let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
            r - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)
        };
        if b.key == CROSS {
            let (long, thin, r) = (fw / 2.0, fw * 0.17, fw * 0.05);
            return slab(long, thin, r).max(slab(thin, long, r));
        }
        slab(fw / 2.0, fh / 2.0, fh / 2.0)
    };
    let mut px: Vec<u32> = (0..w * h)
        .map(|i| {
            let d = deep((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let edge = (rim - d + 1.0).clamp(0.0, 1.0);
            let ink = 0x28 + (edge * (255 - 0x28) as f32) as u32;
            (((d.clamp(0.0, 1.0) * (0.7 + 0.2 * edge) * 255.0) as u32) << 24) | (ink * 0x10101)
        })
        .collect();
    let word = b.word();
    if !word.is_empty() {
        let was = gfx::scale();
        gfx::set_scale(2);
        let (tw, th) = (gfx::text_w(word).max(1), 16);
        let mut t = Img::new(tw + 2, th + 6);
        t.clear(0xff000000);
        t.text(0, 0, word, gfx::WHITE);
        gfx::set_scale(was);
        // (what of it is drawn, exactly in the middle)
        let lit = |i: &usize| t.px[*i] & 0xff > 40;
        let on: Vec<(i32, i32)> = (0..t.px.len()).filter(lit).map(|i| (i as i32 % t.w, i as i32 / t.w)).collect();
        if let (Some(x0), Some(x1), Some(y0), Some(y1)) =
            (on.iter().map(|p| p.0).min(), on.iter().map(|p| p.0).max(), on.iter().map(|p| p.1).min(), on.iter().map(|p| p.1).max())
        {
            let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
            let k = (h * if b.round() { 45 } else { 55 } / 100 / ch).min(w * 80 / 100 / cw).max(1);
            let (left, top) = ((w - cw * k) / 2, (h - ch * k) / 2);
            for (x, y) in on {
                for i in 0..k * k {
                    let (px_, py) = (left + (x - x0) * k + i % k, top + (y - y0) * k + i / k);
                    if (0..w).contains(&px_) && (0..h).contains(&py) {
                        px[(py * w + px_) as usize] = 0xffffffff;
                    }
                }
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;
    fn middle(b: &Button) -> (i32, i32) {
        (b.at.x + b.at.w / 2, b.at.y + b.at.h / 2)
    }
    #[test]
    fn every_button_has_its_own_place() {
        for (room, upright) in [
            (Rect::new(0, 1730, 1080, 630), true),
            (Rect::new(0, 900, 1080, 594), true),
            (Rect::new(0, 900, 720, 1000), true),
            (Rect::new(96, 0, 2208, 1080), false),
            (Rect::new(0, 0, 1920, 1080), false),
            (Rect::new(0, 0, 1240, 1080), false),
        ] {
            for size in 0..3 {
                let v = buttons(room, upright, size, size == 0);
                assert_eq!(v.len(), 9);
                for (i, a) in v.iter().enumerate() {
                    assert!(
                        a.at.x >= room.x && a.at.y >= room.y && a.at.right() <= room.right() && a.at.bottom() <= room.bottom(),
                        "{a:?} leaves {room:?}, size {size}"
                    );
                    let mut t = Touch::default();
                    t.place(Some(room), upright, size, size == 0);
                    assert_eq!(t.button(middle(a)).unwrap().key, a.key);
                    for b in &v[i + 1..] {
                        let (p, q) = (middle(a), middle(b));
                        let far = ((p.0 - q.0) as f32).hypot((p.1 - q.1) as f32);
                        let free = a.at.right() <= b.at.x || b.at.right() <= a.at.x || a.at.bottom() <= b.at.y || b.at.bottom() <= a.at.y;
                        assert!(free || a.round() && b.round() && far >= (a.at.w + b.at.w) as f32 / 2.0, "{a:?} on {b:?} in {room:?}, size {size}");
                    }
                }
            }
        }
    }
    #[test]
    fn the_letters_lie_as_chosen() {
        for (xbox, [bottom, right, left, top]) in [(false, [B, A, Y, X]), (true, [A, B, X, Y])] {
            let v = buttons(Rect::new(0, 1730, 1080, 630), true, 1, xbox);
            let at = |k: u8| middle(v.iter().find(|b| b.key == k).unwrap());
            assert!(at(bottom).1 > at(top).1 && at(right).0 > at(left).0 && at(bottom).0 == at(top).0);
        }
    }
    #[test]
    fn fingers_steer_and_press_at_once() {
        let mut t = Touch::default();
        t.place(Some(Rect::new(0, 1730, 1080, 630)), true, 1, false);
        let at = |t: &Touch, k: u8| middle(t.buttons.iter().find(|b| b.key == k).unwrap());
        let (c, b) = (at(&t, CROSS), at(&t, B));
        assert!(t.down(1, (c.0 + 100, c.1)) && t.down(2, b));
        assert_eq!(t.held(), (RIGHT, vec![B]));
        t.moves(1, (c.0 + 90, c.1 - 90));
        assert_eq!(t.held().0, RIGHT | UP);
        // Off the cross it still steers.
        t.moves(1, (c.0, c.1 + 600));
        assert_eq!(t.held().0, DOWN);
        t.up(1);
        assert_eq!(t.held(), (0, vec![B]));
        assert!(!t.down(3, (540, 100)));
    }
}
