//! The 2nd display, 640x480 whatever the main one is (docs/ANDROID.md). While
//! the party walks it shows a live page, the menu's overview or the map, and
//! in a fight what `battle/below.rs` draws. The menu and the large map open
//! there: their pages draw on `Game::hi` as always, which is the 2nd picture
//! then, and the main one waits in `Second::above`.
use crate::device::layout;
use crate::device::platform as pad;
use crate::draw::gfx::{self, Img, CYAN, GREY, WHITE, YELLOW};
use crate::game::ui::BAR_Y;
use crate::game::{Game, H, W};
use crate::note;
use crate::world::minimap::{Chart, Paper, Signs};
use crate::world::worldmap::World;
use std::hash::{DefaultHasher, Hash, Hasher};

/// What lies behind its windows.
pub const GROUND: u32 = 0xff080a1c;
/// Its pages; the first two are those shown on the field.
pub const MENU: u8 = 0;
pub const MAP: u8 = 1;
const FIGHT: u8 = 2;
/// How long the game may lead the party before the page goes dark (estimated:
/// a door that opens by itself is no scene).
const LED: f32 = 0.5;
/// The world's picture on it.
const WORLD: i32 = 416;

#[derive(Default)]
pub struct Second {
    /// The live page, and as the brightness makes it.
    pub pic: Img,
    look: Vec<u32>,
    /// What the live page was drawn from.
    key: Option<u64>,
    /// It differs from the one shown last.
    fresh: bool,
    /// The menu or the large map is open, and would be here.
    pub open: bool,
    /// The main picture meanwhile, as it is and as the brightness makes it;
    /// and the field's middle at its own size (for the picture beside a save).
    pub above: Option<Img>,
    above_look: Vec<u32>,
    field: Img,
    /// A fight is on.
    pub fight: bool,
    /// What the player asked for (a talk, a chest) plays, begun at this map and place.
    pub talk: Option<(i32, i32, i32)>,
    /// For how long the game has led the party.
    led: f32,
    paper: Option<(Paper, Signs)>,
    /// The paper is read beside the game (30 ms), before a map needs it.
    reading: Option<std::thread::JoinHandle<Option<(Paper, Signs)>>>,
    asked: bool,
    world: Option<World>,
}

impl Game {
    pub fn second_on(&self) -> bool {
        self.p.second() != layout::Second::Off
    }
    /// The live page is the map, so the corner needs none.
    pub fn map_below(&self) -> bool {
        self.second_on() && self.p.display.page == MAP
    }
    /// The menu or the large map opens (on the 2nd display, if that is on).
    pub fn go_below(&mut self) {
        self.second.open = true;
        self.settle_below();
    }
    pub fn come_back(&mut self) {
        self.second.open = false;
        self.settle_below();
    }
    /// Puts `hi` where it belongs, also after the setting has changed.
    pub fn settle_below(&mut self) {
        let below = self.second.open && self.second_on();
        if below && self.second.above.is_none() {
            self.draw_field();
            let mut field = Img::new(W / 2, H / 2);
            field.part(&self.lo, ((self.lo.w - field.w) / 2, 0, field.w, field.h), 0, 0, gfx::O);
            self.lo = field.clone();
            self.second.field = field;
            self.second.above = Some(std::mem::replace(&mut self.hi, Img::zoned(W, H, W)));
        } else if let Some(hi) = self.second.above.take_if(|_| !below) {
            self.hi = hi;
            self.second.key = None;
            self.fit_screen();
        }
    }
    /// After the main display's shape has changed: the field above anew.
    pub fn reshape(&mut self) {
        if std::mem::take(&mut self.second.open) {
            self.settle_below();
            self.second.open = true;
        }
        if self.p.width() != self.main_w() {
            self.fit_screen();
        }
        self.settle_below();
    }
    /// The main picture's width as it is now.
    pub fn main_w(&self) -> i32 {
        self.second.above.as_ref().map_or(self.hi.w, |i| i.w)
    }
    /// What stays behind the menu's pages here.
    pub fn backdrop_below(&mut self) -> bool {
        if self.second.above.is_none() {
            return false;
        }
        self.hi.clear(GROUND);
        // (the bestiary draws on it)
        self.lo.restore(&self.second.field);
        true
    }
    /// Shows both displays.
    pub fn show_both(&mut self) {
        if self.second.above.is_some() {
            let mut look = std::mem::take(&mut self.second.above_look);
            let above = self.second.above.as_ref().unwrap();
            if !self.look_of(above, &mut look) {
                look.clear();
            }
            let main = if look.is_empty() { &above.px } else { &look };
            let under = if self.out.is_empty() { &self.hi.px } else { &self.out };
            self.p.present(main, Some((under, true)));
            self.second.above_look = look;
            return;
        }
        let main = if self.out.is_empty() { &self.hi.px } else { &self.out };
        let s = &mut self.second;
        let under = if s.look.is_empty() { &s.pic.px } else { &s.look };
        self.p.present(main, Some((under, std::mem::take(&mut s.fresh))));
    }
    /// The main display and the 2nd as they were last shown, for tests.
    pub fn both(&self) -> (&[u32], &[u32]) {
        let s = &self.second;
        let own = if s.look.is_empty() { &s.pic.px } else { &s.look };
        match &s.above {
            Some(i) => (if s.above_look.is_empty() { &i.px } else { &s.above_look }, self.picture()),
            None => (self.picture(), own),
        }
    }

    /// Draws on the 2nd picture as if it were the main one, if `key` says
    /// that something has changed.
    pub fn draw_below(&mut self, key: impl Hash, draw: impl FnOnce(&mut Game)) {
        let mut h = DefaultHasher::new();
        (key, self.settings.brightness, self.settings.classic, self.p.display.page).hash(&mut h);
        let key = Some(h.finish());
        if self.second.key == key {
            return;
        }
        self.second.key = key;
        let mut pic = std::mem::take(&mut self.second.pic);
        if pic.w != W {
            pic = Img::zoned(W, H, W);
        }
        std::mem::swap(&mut self.hi, &mut pic);
        let shown = self.shown.clone();
        gfx::small(|| {
            self.hi.clear(GROUND);
            draw(self);
        });
        self.shown = shown;
        std::mem::swap(&mut self.hi, &mut pic);
        let mut look = std::mem::take(&mut self.second.look);
        if !self.look_of(&pic, &mut look) {
            look.clear();
        }
        (self.second.pic, self.second.look, self.second.fresh) = (pic, look, true);
    }
    /// Which page is up: *Menu · Map · Battle* along the bottom, those that
    /// can't be chosen now in grey.
    pub fn tabs(&mut self, page: u8) {
        let w = (W - 16) / 3;
        for (k, t) in ["Menu", "Map", "Battle"].into_iter().enumerate() {
            let x = 8 + k as i32 * w;
            self.hi.window(x, BAR_Y, w, 32);
            let can = (k as u8 == FIGHT) == (page == FIGHT);
            let ink = if k as u8 == page {
                YELLOW
            } else if can {
                WHITE
            } else {
                GREY
            };
            self.hi.text_c(x + w / 2, BAR_Y + 8, t, ink);
        }
    }

    /// Counts how long the game has had the party in its hands: any scene, but
    /// a talk the player began only once it moves them, the view or the light.
    fn count_led(&mut self) {
        let f = &self.f;
        let still = |(map, x, y): (i32, i32, i32)| {
            let there = f.men.first().is_some_and(|e| (e.x, e.y) == (x as f32, y as f32) && e.alpha_to > 0.0);
            self.s.at.map == map && there && f.cam.is_none() && f.fade.1 <= 0.0 && f.men.iter().skip(1).all(|e| e.alpha_to <= 0.0)
        };
        let before = self.second.led;
        let led = if !f.event || before == 0.0 && self.second.talk.is_some_and(still) { 0.0 } else { before + self.dt };
        if (before > LED) != (led > LED) {
            note!(trace: "2nd display {} for {} {}", if led > LED { "dark" } else { "on again" }, self.trace_script, self.at_op);
        }
        self.second.led = led;
    }
    /// The page while no fight and no menu is on; dark while a scene plays.
    pub fn live_page(&mut self) {
        if self.second.fight || self.second.above.is_some() {
            return;
        }
        self.count_led();
        if self.second.led > LED {
            return self.draw_below("dark", |g| g.hi.clear(0xff000000));
        }
        let Some(m) = self.f.map.clone().filter(|_| !self.f.men.is_empty()) else {
            return self.draw_below(0, |_| ());
        };
        let page = self.p.display.page.min(MAP);
        let at = (self.s.at.map, self.p.pad_used);
        if page == MENU {
            let who = |c: &crate::rules::Char, h: &mut DefaultHasher| {
                (c.cid, c.job, &c.name, c.hp, c.mhp, c.mp, c.mmp).hash(h);
                (c.lv, c.exp, c.charges, &c.cond, c.slot, c.back).hash(h);
            };
            let mut h = DefaultHasher::new();
            self.s.party.iter().for_each(|c| who(c, &mut h));
            (self.s.gil, self.s.steps, self.s.secs as i64 / 60, &self.s.corps, self.s.jobs.is_empty(), self.may_save()).hash(&mut h);
            self.s.kills.len().hash(&mut h);
            return self.draw_below((at, h.finish()), |g| {
                g.party_panel(None);
                // (a shop's own column stays in the shop)
                let shop = g.shop_side.take();
                // (no hand: nothing is chosen here)
                g.left_column_row(usize::MAX, false);
                g.shop_side = shop;
                g.tabs(MENU);
            });
        }
        if !std::mem::replace(&mut self.second.asked, true) {
            let (d, ways) = (self.dirs.data.join("effect"), self.d.ways);
            self.second.reading = Some(std::thread::spawn(move || Paper::large(&d).map(|p| (p.quick(), Signs::load(&d, ways)))));
        }
        let e = &self.f.men[0];
        let dots = (e.x * 16.0 + 8.0, e.y * 16.0 + 8.0);
        if m.world {
            let health: Vec<_> = self.s.party.iter().map(|c| (c.cid, c.hp, c.mhp)).collect();
            // (once a second for what the story puts on it)
            let key = (at, self.s.at.x, self.s.at.y, self.map_heading(), self.s.ride, self.s.secs as i64, self.s.gil, health);
            return self.draw_below(key, |g| g.world_below(&m));
        }
        let dir = e.dir;
        if let Some(r) = self.second.reading.take() {
            self.second.paper = r.join().ok().flatten();
        }
        let Some((paper, signs)) = self.second.paper.take() else {
            return self.draw_below(at, |g| g.tabs(MAP));
        };
        let mut chart = self.f.whole.take().unwrap_or_else(|| Chart::begun(&m));
        let look = chart.held(&paper, &m, dots);
        if chart.grow(&paper, &m, look) {
            self.second.key = None;
        }
        // (every other dot: a step moves one in each picture)
        let key = (at, (dots.0 / 2.0).round() as i32, (dots.1 / 2.0).round() as i32, dir);
        self.draw_below(key, |g| {
            chart.show(&mut g.hi, &paper, &signs, &m, ((W - paper.w()) / 2, (BAR_Y - paper.side()) / 2), look, (dots, Some(dir)));
            g.tabs(MAP);
        });
        (self.second.paper, self.f.whole) = (Some((paper, signs)), Some(chart));
    }
    fn world_below(&mut self, m: &crate::world::map::Map) {
        let row = crate::world::worldmap::row(&self.d, &self.s, m.id);
        if self.second.world.as_ref().is_none_or(|w| w.row != row) {
            self.second.world = World::whole(&self.d, &self.dirs.data.join("effect"), row, WORLD);
        }
        const SIDE: i32 = 8 + WORLD + 12;
        self.hi.window(8, 8, WORLD + 8, WORLD + 8);
        if let Some(w) = &self.second.world {
            let party = w.party(&self.d, &self.s, m, 0).map(|p| (p, self.map_heading()));
            w.show(&mut self.hi, &self.d, &self.s, (12, 12), party);
        }
        let width = W - 8 - SIDE;
        self.hi.window(SIDE, 8, width, WORLD + 8);
        let name = self.place_name(m.id);
        for (k, l) in gfx::wrap(&name, width - 28).iter().enumerate() {
            self.hi.text(SIDE + 14, 24 + k as i32 * 22, l, WHITE);
        }
        for (k, c) in self.s.party.clone().iter().enumerate() {
            let y = 80 + k as i32 * 50;
            self.hi.text(SIDE + 14, y, &c.name, WHITE);
            let ink = if c.hp == 0 {
                gfx::RED
            } else if self.d.near_death(c.hp, c.mhp) {
                YELLOW
            } else {
                WHITE
            };
            let hp = self.t(53);
            self.hi.text(SIDE + 24, y + 20, &hp, CYAN);
            self.hi.text_r(W - 78, y + 20, &c.hp.to_string(), ink);
            self.hi.text(W - 74, y + 20, "/", WHITE);
            self.hi.text_r(W - 22, y + 20, &c.mhp.to_string(), WHITE);
        }
        let t = self.s.secs as i64;
        let (time, gil) = (self.t(51), self.t(50));
        for (y, a, b) in [(360, time, format!("{:02}:{:02}", t / 3600, t / 60 % 60)), (388, gil, self.s.gil.to_string())] {
            self.hi.text(SIDE + 14, y, &a, CYAN);
            self.hi.text_r(W - 22, y, &b, WHITE);
        }
        self.tabs(MAP);
    }

    /// The button that turns its page, and taps on it.
    pub fn second_buttons(&mut self) {
        let tap = self.p.tap.take();
        if !self.second_on() || self.second.above.is_some() || self.second.fight || self.second.led > LED || self.f.map.is_none() {
            return;
        }
        let page = self.p.display.page.min(MAP);
        let tab = tap.filter(|t| t.1 >= BAR_Y).map(|t| (t.0 / (W / 3)) as u8);
        let to = if self.p.hit & pad::PAGE != 0 { 1 - page } else { tab.filter(|&t| t <= MAP).unwrap_or(page) };
        if to != page {
            self.p.set_display(pad::Display { page: to, ..self.p.display });
            self.move_sound();
        } else if tap.is_some() && tab.is_none() && self.screen == "walk" {
            // A tap on the page opens the whole of it.
            self.p.hit |= if page == MENU { pad::MENU } else { pad::MAP };
        }
    }
}
