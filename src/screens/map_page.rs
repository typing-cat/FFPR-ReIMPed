//! The map on the whole screen: a town or cave on paper, which scrolls and
//! zooms, and the world with a list of the places visited. The same page and
//! tables in all six games (`ExpandMinimapController`, `GpsMenuController`;
//! MECHANICS.md, "Screen").
use crate::device::platform as pad;
use crate::draw::gfx::{Img, CYAN, WHITE, YELLOW};
use crate::game::ui::{Key, BAR_Y};
use crate::game::{Game, W};
use crate::world::map::Map;
use crate::world::minimap::{Chart, Paper, Signs};
use crate::world::worldmap::{self, World};

/// How far a held direction moves the paper: 5 dots of the place in each of
/// 60 frames.
const SCROLL: f32 = 300.0;
/// The list's window, the one below it and the map's: left, top, width, height.
const LIST: (i32, i32, i32, i32) = (8, 8, 262, 296);
const INFO: (i32, i32, i32, i32) = (8, 308, 262, 128);
const VIEW: (i32, i32, i32, i32) = (274, 8, 358, 428);
const SIDE: i32 = 344;
const ROW: i32 = 24;
const ROWS: usize = 11;

/// A line of the list: its name, where its hand points, and the place.
struct Spot {
    name: String,
    at: (f32, f32),
    area: i32,
}

/// Which page to go to, if not back to the field.
#[derive(PartialEq)]
enum Next {
    Field,
    Other,
}

impl Game {
    /// The large map, opened by its button.
    pub fn map_page(&mut self) {
        let Some(m) = self.f.map.clone() else { return };
        self.ok_sound();
        self.screen = "worldmap";
        self.go_below();
        let mut world = m.world;
        loop {
            let next = if world { self.world_page(&m) } else { self.paper_page(&m) };
            if next == Next::Field {
                break;
            }
            self.ok_sound();
            world = !world;
        }
        self.come_back();
        self.back_sound();
        self.screen = "field";
    }
    fn leaves(&self) -> bool {
        self.hit(pad::BACK) || self.hit(pad::MAP)
    }

    fn paper_page(&mut self, m: &Map) -> Next {
        let d = self.dirs.data.join("effect");
        let (Some(paper), signs) = (Paper::large(&d), Signs::load(&d, self.d.ways)) else { return Next::Field };
        let Some((at, dir)) = self.f.men.first().map(|e| ((e.x * 16.0 + 8.0, e.y * 16.0 + 8.0), e.dir)) else { return Next::Field };
        let mut chart = Chart::whole(m);
        let mut look = chart.held(&paper, m, at);
        // Drawn again only when something changed: the sheet is large.
        let mut drawn = None;
        loop {
            // (or the display it is on)
            let now = Some((look, chart.zoom, self.p.pad_used, self.main_w(), self.second.above.is_some()));
            if drawn != now {
                drawn = now;
                self.backdrop();
                chart.show(&mut self.hi, &paper, &signs, m, ((W - paper.w()) / 2, (BAR_Y - paper.side()) / 2), look, (at, Some(dir)));
                let zoom = self.t(if chart.zoom == 1 { 285 } else { 286 });
                self.bar(&[(Key::Menu, self.t(358)), (Key::Dirs, self.t(357)), (Key::Ok, zoom), (Key::Back, self.t(2))]);
            }
            // (the softened field behind it stays the one it opened on)
            self.veil_at = self.frame;
            self.end_frame();
            if self.leaves() {
                return Next::Field;
            }
            if self.hit(pad::MENU) {
                return Next::Other;
            }
            if self.hit(pad::OK) {
                self.ok_sound();
                chart.zoom = 3 - chart.zoom;
            }
            let step = |a, b| f32::from(i8::from(self.held(b)) - i8::from(self.held(a))) * SCROLL * self.dt;
            let to = (look.0 + step(pad::LEFT, pad::RIGHT), look.1 + step(pad::UP, pad::DOWN));
            look = chart.held(&paper, m, to);
        }
    }

    fn world_page(&mut self, m: &Map) -> Next {
        let effect = self.dirs.data.join("effect");
        let row = worldmap::shown(&self.d, &self.s, m);
        let Some(world) = World::whole(&self.d, &effect, row, SIDE) else { return Next::Field };
        let area = if m.world { 0 } else { self.d.i("map", m.id, "area_id") };
        let party = world.party(&self.d, &self.s, m, area);
        // From the air or on foot it points where the leader looks; inside a
        // place up the map (`GpsPlayerMonitor.GetDirection`).
        let dir = if m.world { self.f.men.first().map_or(2, |e| e.dir) } else { 0 };
        let spots = self.spots(&world, party);
        let pics = shop_pictures(self);
        let mut sel = spots.iter().position(|s| area > 0 && s.area == area).unwrap_or(0);
        let mut top = 0;
        loop {
            top = top.clamp((sel + 1).saturating_sub(ROWS), sel);
            self.backdrop();
            for (x, y, w, h) in [LIST, INFO, VIEW] {
                self.hi.window(x, y, w, h);
            }
            for (i, s) in spots.iter().enumerate().skip(top).take(ROWS) {
                let (x, y) = (LIST.0 + 38, LIST.1 + 14 + (i - top) as i32 * ROW);
                let name = self.fit(&s.name, LIST.2 - 48);
                self.hi.text(x, y, &name, if i == sel { YELLOW } else { WHITE });
                if i == sel {
                    self.hand(x - 4, y, false);
                }
            }
            let (x, y) = (VIEW.0 + (VIEW.2 - SIDE) / 2, VIEW.1 + (VIEW.3 - SIDE) / 2);
            self.hi.fill(x - 1, y - 1, SIDE + 2, SIDE + 2, 0xff101020);
            world.show(&mut self.hi, &self.d, &self.s, (x, y), party.map(|p| (p, dir)));
            if let Some(s) = spots.get(sel) {
                if s.area > 0 {
                    self.about_place(s, &pics);
                }
                let on = |v: f32| (v * SIDE as f32).round() as i32;
                self.hand(x + on(s.at.0) - 5, y + on(s.at.1) - 8, false);
            }
            let mut keys = vec![(Key::Pages, self.t(104))];
            if !m.world {
                keys.push((Key::Menu, self.t(358)));
            }
            keys.push((Key::Back, self.t(2)));
            self.bar(&keys);
            self.end_frame();
            if self.leaves() {
                return Next::Field;
            }
            if !m.world && self.hit(pad::MENU) {
                return Next::Other;
            }
            let (nav, n) = (self.nav(), spots.len());
            if n < 2 {
                continue;
            }
            let was = sel;
            if nav & (pad::UP | pad::LEFT) != 0 {
                sel = (sel + n - 1) % n;
            }
            if nav & (pad::DOWN | pad::RIGHT) != 0 {
                sel = (sel + 1) % n;
            }
            if self.hit(pad::PGUP) {
                sel = sel.saturating_sub(ROWS);
            }
            if self.hit(pad::PGDN) {
                sel = (sel + ROWS).min(n - 1);
            }
            if sel != was {
                self.move_sound();
            }
        }
    }
    /// "Current Location", the vehicles that wait, then the places visited
    /// (`GpsMenuListController.UpdateView`).
    fn spots(&self, world: &World, party: Option<(f32, f32)>) -> Vec<Spot> {
        let mut v = vec![];
        if let Some(at) = party {
            v.push(Spot { name: self.t(228), at, area: 0 });
        }
        for (ride, at) in world.vehicles(&self.d, &self.s) {
            v.push(Spot { name: self.vehicle_name(ride), at, area: 0 });
        }
        for p in world.points(&self.d, &self.s, true) {
            let area = self.d.i("gps_point", p, "area_id");
            let name = self.d.s("area", area, "area_name");
            if area > 0 && self.d.has_msg(name) {
                v.push(Spot { name: self.fill_text(self.d.msg(name)), at: worldmap::place(&self.d, p), area });
            }
        }
        v
    }
    /// What the vehicle that waits as `ride` is called. Where a game has
    /// several of a kind and we don't keep which one it is, just "Airship".
    fn vehicle_name(&self, ride: i32) -> String {
        let name = |id: i32| self.d.s("transportation", id, "message_id");
        let known = match ride {
            3 => self.s.airship_kind,
            5 => self.s.mount,
            _ => 0,
        };
        if known > 0 && self.d.has_msg(name(known)) {
            return self.d.msg(name(known)).to_string();
        }
        let kinds: &[i32] = match ride {
            3 => &[3, 8],
            4 => &[2],
            _ => &[9],
        };
        let all = &self.d.t("transportation").ids;
        let mut names: Vec<&str> =
            all.iter().filter(|&&i| kinds.contains(&self.d.i("transportation", i, "type_id"))).map(|&i| name(i)).filter(|n| self.d.has_msg(n)).collect();
        names.dedup();
        match names[..] {
            [one] => self.d.msg(one).to_string(),
            _ => self.t(if ride == 4 { 229 } else { 230 }),
        }
    }
    /// The window below the list: shops, chests and things lying about.
    fn about_place(&mut self, s: &Spot, pics: &[Option<Img>]) {
        let (x, y, w) = (INFO.0 + 14, INFO.1 + 12, INFO.2 - 28);
        let name = self.fit(&s.name, w);
        self.hi.text(x, y, &name, WHITE);
        self.hi.fill(x, y + 18, w, 1, WHITE);
        let shops = self.d.t("shop_sign").ids.clone();
        let mut at = x;
        for (n, pic) in pics.iter().enumerate() {
            let sign = |i: &&i32| {
                self.d.i("shop_sign", **i, "gps_area_id") == s.area
                    && self.d.ways.signs.get(self.d.i("shop_sign", **i, "sign_type") as usize) == Some(&(n as i32 + 1))
            };
            let open = |i: &i32| {
                let (a, b) = (self.d.i("shop_sign", *i, "display_start"), self.d.i("shop_sign", *i, "display_end"));
                (a <= 0 || worldmap::flag(&self.s, a)) && (b <= 0 || !worldmap::flag(&self.s, b))
            };
            if let Some(p) = pic.as_ref().filter(|_| shops.iter().filter(sign).any(open)) {
                self.hi.blit(p, at, y + 27);
                at += 26;
            }
        }
        for (i, (kind, word)) in [(1, 208), (2, 209)].into_iter().enumerate() {
            let (have, all) = self.found_in(s.area, kind);
            let (y, word) = (y + 52 + i as i32 * 24, self.t(word));
            self.hi.text(x, y, &word, CYAN);
            self.hi.text_r(x + w - 30, y, &format!("{have}/"), WHITE);
            self.hi.text_r(x + w, y, &all.to_string(), WHITE);
        }
    }
    /// How many chests (1) or hidden things (2) of a place are taken, and
    /// how many there are (treasure_box.csv).
    fn found_in(&self, area: i32, kind: i32) -> (usize, usize) {
        let t = |i: &i32, c| self.d.i("treasure_box", *i, c);
        let of: Vec<i32> =
            self.d.t("treasure_box").ids.iter().filter(|i| t(i, "gps_area_id") == area && t(i, "treasure_type") == kind).map(|i| t(i, "flag")).collect();
        (of.iter().filter(|f| self.s.flag(5, **f)).count(), of.len())
    }
}

/// The shops' signs in the order the page shows them.
fn shop_pictures(g: &Game) -> Vec<Option<Img>> {
    let d = g.dirs.data.join("effect");
    (1..=7).map(|n| Img::load(&d.join(crate::world::minimap::shop_file(g.d.ways, n)))).collect()
}
