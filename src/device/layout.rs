//! Where things go on the glass: the main display, the 2nd display (always
//! drawn at 640x480) and the touch buttons, for a screen of any size.
//! Nothing here draws; `device/platform.rs` asks for the places each frame.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }
    /// The largest `w` by `h` shape inside, in the middle.
    pub fn fit(&self, w: i32, h: i32) -> Rect {
        let (sw, sh) = (self.w.max(1) as i64, self.h.max(1) as i64);
        let (w, h) = (w as i64, h as i64);
        let (fw, fh) = if w * sh > sw * h { (sw, (h * sw / w).max(1)) } else { ((w * sh / h).max(1), sh) };
        Rect::new(self.x + ((sw - fw) / 2) as i32, self.y + ((sh - fh) / 2) as i32, fw as i32, fh as i32)
    }
    pub fn has(&self, x: i32, y: i32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
}

/// Where the 2nd display is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Second {
    #[default]
    Off,
    Below,
    /// To the right; the main display is 4:3 then.
    Right,
    /// On another screen of the device: here all is as without it.
    Apart,
}

/// What there is to place, and on what.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    pub screen: (i32, i32),
    /// Kept free at the left, top, right and bottom: camera, status bar, a pad
    /// clipped onto the phone.
    pub free: (i32, i32, i32, i32),
    /// The main picture's width; it is 480 high.
    pub main_w: i32,
    pub second: Second,
    /// Touch buttons are wanted.
    pub touch: bool,
    /// A phone or tablet held upright: everything from the top down, each
    /// display as wide as the screen.
    pub upright: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Places {
    pub main: Rect,
    pub second: Option<Rect>,
    /// The touch buttons' room. Not upright it is the whole screen, and they
    /// show through at its sides.
    pub touch: Option<Rect>,
}

/// What stays free for what the camera and the system's bars cover. On its
/// side both ends keep the same, so the picture stays in the middle. Without
/// `camera` its end (the top, or either side) is used too.
pub fn clear_of(covered: (i32, i32, i32, i32), upright: bool, camera: bool) -> (i32, i32, i32, i32) {
    let (l, t, r, b) = match (covered, camera) {
        (c, true) => c,
        ((l, _, r, b), _) if upright => (l, 0, r, b),
        ((_, t, _, b), _) => (0, t, 0, b),
    };
    if upright {
        (l, t, r, b)
    } else {
        (l.max(r), t.max(b), l.max(r), t.max(b))
    }
}

/// A 2nd display narrower than this part of the screen can't be read (`estimated`).
const LEAST: f32 = 0.5;
/// The least room for the touch buttons, by the screen's width (`estimated`).
const BUTTONS: f32 = 0.55;

pub fn places(a: &Ask) -> Places {
    let (l, t, r, b) = a.free;
    let room = Rect::new(l, t, (a.screen.0 - l - r).max(1), (a.screen.1 - t - b).max(1));
    if a.upright {
        return upright(a, room);
    }
    let touch = a.touch.then_some(room);
    match a.second {
        Second::Off | Second::Apart => Places { main: room.fit(a.main_w, 480), second: None, touch },
        // Both at one scale, so their dots are the same size.
        Second::Below => {
            let all = room.fit(a.main_w.max(640), 960);
            let half = all.h / 2;
            let main = Rect::new(all.x, all.y, all.w, half).fit(a.main_w, 480);
            let second = Rect::new(all.x, all.y + half, all.w, half).fit(640, 480);
            Places { main, second: Some(second), touch }
        }
        Second::Right => {
            let all = room.fit(1280, 480);
            let half = all.w / 2;
            let part = |x| Rect::new(x, all.y, half, all.h).fit(640, 480);
            Places { main: part(all.x), second: Some(part(all.x + half)), touch }
        }
    }
}

fn upright(a: &Ask, room: Rect) -> Places {
    let buttons = if a.touch { (room.w as f32 * BUTTONS) as i32 } else { 0 };
    // The game comes first: it gets what the buttons leave.
    let high = (room.w * 480 / a.main_w).min((room.h - buttons).max(room.h / 3));
    let mut main = Rect::new(room.x, room.y, room.w, high).fit(a.main_w, 480);
    main.y = room.y;
    let left = room.bottom() - main.bottom();
    let second = (!matches!(a.second, Second::Off | Second::Apart)).then(|| {
        let high = (left - buttons).clamp(1, room.w * 480 / 640);
        Rect::new(room.x, main.bottom(), room.w, high).fit(640, 480)
    });
    let second = second.filter(|s| s.w as f32 >= room.w as f32 * LEAST);
    let top = second.map_or(main.bottom(), |s| s.bottom());
    let touch = a.touch.then(|| Rect::new(room.x, top, room.w, room.bottom() - top));
    Places { main, second, touch }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(a: Rect, b: Rect) -> bool {
        a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y
    }
    /// Without a 2nd display and touch it is what SDL's own logical size did.
    #[test]
    fn alone_it_fills_the_screen() {
        let one = |w, h, main_w| places(&Ask { screen: (w, h), main_w, ..Default::default() }).main;
        assert_eq!(one(640, 480, 640), Rect::new(0, 0, 640, 480));
        assert_eq!(one(1280, 720, 640), Rect::new(160, 0, 960, 720));
        assert_eq!(one(1920, 1200, 854), Rect::new(0, 60, 1920, 1079));
        assert_eq!(one(640, 480, 854), Rect::new(0, 60, 640, 359));
    }
    #[test]
    fn nothing_overlaps_or_leaves_the_room() {
        for screen in
            [(640, 480), (854, 960), (1280, 480), (1280, 720), (1080, 1920), (1920, 1080), (1080, 2400), (2400, 1080), (1240, 1080), (1600, 2560), (720, 720)]
        {
            for free in [(0, 0, 0, 0), (0, 110, 0, 40), (110, 0, 0, 40), (0, 110, 0, 700)] {
                for main_w in crate::device::platform::WIDTHS {
                    for second in [Second::Off, Second::Below, Second::Right] {
                        for touch in [false, true] {
                            for upright in [false, true] {
                                if screen.1 - free.1 - free.3 < 240 || upright && screen.1 <= screen.0 {
                                    continue;
                                }
                                let a = Ask { screen, free, main_w, second, touch, upright };
                                let p = places(&a);
                                let room = Rect::new(free.0, free.1, (screen.0 - free.0 - free.2).max(1), (screen.1 - free.1 - free.3).max(1));
                                for r in [Some(p.main), p.second, p.touch].into_iter().flatten() {
                                    assert!(r.x >= room.x && r.y >= room.y && r.right() <= room.right() && r.bottom() <= room.bottom(), "{a:?} {p:?}");
                                }
                                assert!(p.second.is_none_or(|s| apart(s, p.main)), "{a:?} {p:?}");
                                if upright {
                                    assert!(p.touch.is_none_or(|t| apart(t, p.main) && p.second.is_none_or(|s| apart(s, t))), "{a:?} {p:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn the_picture_starts_below_the_camera() {
        let covered = (0, 96, 0, 40);
        let up = places(&Ask { screen: (1080, 2400), free: clear_of(covered, true, true), main_w: 640, upright: true, ..Ask::default() });
        assert_eq!(up.main.y, 96);
        // Lying down, the camera is at one end: the picture stays in the middle.
        let down = places(&Ask { screen: (2400, 1080), free: clear_of((96, 0, 0, 0), false, true), main_w: 852, ..Ask::default() });
        assert!((down.main.x - (2400 - down.main.right())).abs() <= 1);
        assert!(down.main.x >= 96);
        // Or over it, if the player likes that better.
        let up = places(&Ask { screen: (1080, 2400), free: clear_of(covered, true, false), main_w: 640, upright: true, ..Ask::default() });
        assert_eq!(up.main.y, 0);
        assert_eq!(clear_of((96, 0, 0, 40), false, false), (0, 40, 0, 40));
    }
    #[test]
    fn a_tall_phone_has_room_for_all_three() {
        let p = places(&Ask { screen: (1080, 2400), free: (0, 110, 0, 40), main_w: 640, second: Second::Below, touch: true, upright: true });
        assert_eq!(p.main, Rect::new(0, 110, 1080, 810));
        let (s, t) = (p.second.unwrap(), p.touch.unwrap());
        assert_eq!((s.w, s.h), (1080, 810));
        assert_eq!((t.y, t.h), (1730, 630));
    }
    /// The 2nd display keeps its size whatever the main one's shape.
    #[test]
    fn a_wider_main_display_leaves_the_second_alone() {
        let with = |main_w| places(&Ask { screen: (1080, 2400), main_w, second: Second::Below, upright: true, ..Default::default() }).second.unwrap();
        assert_eq!((with(640).w, with(640).h), (with(854).w, with(854).h));
    }
    #[test]
    fn a_short_phone_gives_up_the_second_first() {
        let p = places(&Ask { screen: (1080, 1500), main_w: 640, second: Second::Below, touch: true, upright: true, ..Default::default() });
        assert_eq!((p.main.w, p.second), (1080, None));
    }
}
