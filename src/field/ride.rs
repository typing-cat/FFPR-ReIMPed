//! Chocobos, ships and airships: boarding, flying, landing.
use super::*;

/// Whether a wall object stops a way of travelling; a wall that names no
/// vehicle stops them all (MECHANICS.md, "Movement and camera").
pub(super) fn blocks_ride(ids: &str, ride: i32) -> bool {
    let ids = ids.trim();
    ids.is_empty() || ids.split(',').any(|s| s.trim().parse() == Ok(ride))
}

/// Seconds a tile for people who walk by themselves, by the data's number
/// (PropertyNpc.ConvertPropertyToData: 1 is the usual pace, 2, 4 and 8 a half,
/// a quarter and an eighth of it; FFVI's Jidoor measured 0.48 s for 2).
pub(super) fn own_pace(id: i32) -> f32 {
    crate::script::speed(match id {
        2 => 1,
        4 => 3,
        8 => 5,
        15 => 7,
        26 => 8,
        _ => 0,
    })
}

/// Scenes park people and craft just off the edge of a map until they are
/// needed (the soldiers beside the Red Wings' deck, the airships of the world
/// map); standing there they are not to be seen, even where the map wraps.
pub(super) fn parked(m: &Map, e: &Ent) -> bool {
    let (x, y) = (e.x.round(), e.y.round());
    // Not a wide, tall thing whose foot is just below the edge: it reaches in
    // (the table of FFVI's ending, map 584).
    let reaches = !m.wrap
        && e.obj.kind() == 10
        && y >= m.h as f32
        && y < m.h as f32 + 2.0
        && e.sheet.as_ref().is_some_and(|s| s.rects.values().any(|r| r.2 >= 160 && r.3 >= 48));
    e.mv.is_none() && !reaches && (x < 0.0 || y < 0.0 || x >= m.w as f32 || y >= m.h as f32)
}

impl Game {
    /// The ship's own movement and the camera's, one frame.
    pub(super) fn fly_on(&mut self, dt: f32) {
        if !self.six_view() {
            return;
        }
        if self.f.sky.is_none() {
            let on = self.f.bird;
            // (loads the sky; on foot its haze is seen too)
            self.set_bird(true);
            self.f.bird = on;
        }
        if let Some((t, show)) = &mut self.f.capital {
            if let Some(s) = show {
                s.borrow_mut().step(dt);
            }
            if let (Some(t), Some(sky)) = (t.as_mut(), self.f.sky.as_mut()) {
                *t += dt;
                Rc::make_mut(sky).risen = Some(crate::world::bird::CAPITAL.0 + crate::world::bird::CAPITAL.1 * *t);
            }
        }
        let aboard = self.s.ride == 3;
        self.f.fly.up_to = if self.f.bird || aboard { 1.0 } else { 0.0 };
        if self.s.ride == 5 && !self.f.bird {
            // A chocobo's two views change at once.
            self.f.fly.up_to = f32::from(self.saddled() as u8);
            self.f.fly.up = self.f.fly.up_to;
        }
        if self.f.fly.up <= 0.0 && self.f.fly.up_to <= 0.0 {
            self.f.fly = crate::world::flight::Flight::default();
        }
        if let Some((path, t)) = &mut self.f.path {
            *t += dt;
            let (at, look, done) = (path.at(*t), path.look(*t), *t >= path.secs());
            let f = &mut self.f.fly;
            let (turn, climb) = (at.2 - f.heading, at.3 - f.alt);
            (f.heading, f.alt, f.rise) = (at.2, at.3, at.4);
            match look {
                Some(look) => (f.look, f.bank) = (look, 0.0),
                None => f.lean(true, if turn.abs() > 4.0 * dt { turn } else { 0.0 }, if climb.abs() > 0.05 * dt { climb } else { 0.0 }, dt),
            }
            if done {
                self.f.path = None;
            }
            self.put_ship(at.0, at.1);
        }
        let (dx, dy) = self.f.fly.step(dt);
        if (dx, dy) != (0.0, 0.0) {
            if let Some(c) = &mut self.f.cam {
                *c = (c.0 + dx, c.1 + dy);
            }
            let at = self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y));
            self.put_ship(at.0 + dx, at.1 + dy);
        }
    }
    /// Off the airship, which waits here; esper Terra and the bird don't.
    pub fn leave_ship(&mut self) {
        if std::mem::take(&mut self.s.flown) == 0 {
            self.s.airship = Some((self.s.at.x, self.s.at.y));
            self.s.airship_map = self.s.at.map;
        }
        (self.s.ride, self.f.air) = (1, 0.0);
    }
    /// Has the ship, and the party in it, at a place on the map in tiles.
    pub fn put_ship(&mut self, x: f32, y: f32) {
        let Some(m) = self.f.map.clone() else { return };
        let (w, h) = (m.w as f32, m.h as f32);
        let (x, y) = if m.wrap { (x.rem_euclid(w), y.rem_euclid(h)) } else { (x, y) };
        if let Some(e) = self.f.men.first_mut() {
            (e.x, e.y, e.mv) = (x, y, None);
        }
        if let Some((tx, ty)) = m.norm(x.round() as i32, y.round() as i32) {
            (self.s.at.x, self.s.at.y) = (tx, ty);
        }
    }
    /// Turns the view from the air on or off; the sky is the map's own.
    pub fn set_bird(&mut self, on: bool) {
        self.f.bird = on;
        (self.f.tilt, self.f.tilt_to) = (0.0, 0.0);
        if on && self.f.sky.is_none() {
            let Some(m) = self.f.map.clone() else { return };
            let name = m.dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let skies = self.d.root.join("map").join("sky");
            if name.eq_ignore_ascii_case("map_10010_1") {
                self.capital_sky(&skies);
            } else if name.to_lowercase().starts_with("map_40006") {
                self.f.sky = crate::world::bird::Sky::mine(&skies).map(Rc::new);
            } else {
                self.f.sky = crate::world::bird::Sky::load(&skies, &name, self.f.sky_dark).or_else(|| crate::world::bird::Sky::night(&skies)).map(Rc::new);
            }
        }
    }
    /// Reads the pictures of the party's machine and the chocobo, if any.
    pub fn load_vehicles(&mut self) {
        for t in [self.s.armor, self.s.mount, self.s.airship_kind, self.s.flown] {
            self.load_ride(t);
        }
    }
    /// Reads the pictures of a machine or a chocobo someone rides.
    pub fn load_ride(&mut self, t: i32) {
        if t > 0 {
            let asset = self.d.i("transportation", t, "asset_id");
            let name = self.d.s("field_character_asset", asset, "asset_name").to_string();
            self.sheets.get(&name);
            if let Some(n) = name.strip_suffix("_c00") {
                self.sheets.get(&format!("{n}_c01"));
                self.sheets.get(&format!("{n}_c02"));
            }
        }
    }
    /// The game's own number (table `transportation`) of a way of travel.
    pub fn transport(&self, ride: i32) -> i32 {
        match ride {
            5 => self.s.mount,
            // FFVI's airships are 4 and 5, not 3.
            3 if self.s.flown > 0 => self.s.flown,
            3 if self.s.airship_kind > 0 => self.s.airship_kind,
            r => r,
        }
    }
    /// The picture of a machine someone rides, by its transportation number.
    pub(super) fn ride_sheet(&self, ride: i32) -> Option<&Sheet> {
        let asset = self.d.i("transportation", ride, "asset_id");
        self.sheets.peek(self.d.s("field_character_asset", asset, "asset_name"))
    }
    /// FFVI's airship under the player's hand: OK goes ahead, left and right
    /// turn it, down climbs and up sinks (as the original), BACK lands.
    pub(super) fn fly_by_hand(&mut self) -> crate::script::Flow {
        if self.hit(pad::BACK) {
            return self.act();
        }
        let way = |g: &Self, a: u32, b: u32| f32::from(g.held(a) as u8) - f32::from(g.held(b) as u8);
        let (left, higher) = (way(self, pad::LEFT, pad::RIGHT), way(self, pad::DOWN, pad::UP));
        let ahead = self.held(pad::OK);
        let dt = self.dt;
        let (dx, dy) = self.f.fly.steer(left, higher, ahead, dt);
        if ahead {
            let at = self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y));
            let cell = (self.s.at.x, self.s.at.y);
            self.put_ship(at.0 + dx, at.1 + dy);
            if cell != (self.s.at.x, self.s.at.y) {
                return self.met_in_the_sky(self.transport(3));
            }
        }
        crate::script::Flow::Go
    }
    /// Whether the airship may come down on a tile: by its ground, and clear
    /// of entrances and events.
    pub fn can_land(&self, x: i32, y: i32) -> bool {
        self.lands(3, x, y)
    }
    pub(super) fn lands(&self, ride: i32, x: i32, y: i32) -> bool {
        let t = self.map().terrain_at(x, y);
        self.d.i("landing_group", self.d.i("transportation", self.transport(ride), "landing_group_id"), &type_col2(t)) == 1
            && !self.f.ents.iter().any(|e| matches!(e.obj.kind(), 3 | 2) && e.covers(x, y))
    }
    /// The scene that takes the place of landing there: cells of kind 21, for
    /// the ships they name (`TransportationEvent.OnStartLanding`): FFII's
    /// Palamecia, FFIV's way underground, FFVI's Phoenix Cave and Kefka's Tower.
    pub fn lands_on(&self, x: i32, y: i32) -> Option<String> {
        let ship = self.transport(3);
        let names = |ids: &str| ids.trim().is_empty() || ids.split(',').any(|s| s.trim().parse() == Ok(ship));
        let e = self.f.ents.iter().find(|e| e.obj.kind() == 21 && e.alpha_to > 0.0 && e.covers(x, y) && names(e.obj.s("target_transportation_ids")))?;
        let name = self.d.s("script", e.obj.i("script_id"), "script_name");
        (!name.is_empty() && name != "None").then(|| name.to_string())
    }
    pub(super) fn land(&mut self) {
        let here = (self.s.at.x, self.s.at.y);
        if !self.can_land(here.0, here.1) {
            self.no_sound();
            return;
        }
        if self.six_view() {
            // As sc_e_BJlanding: it sinks, the view swings overhead into the
            // dark, and on foot again the ship comes down beside the party.
            while self.f.fly.alt > 0.0 {
                self.f.fly.alt = (self.f.fly.alt - crate::world::flight::SINK * self.dt).max(0.0);
                self.field_frame();
                self.end_frame();
            }
            self.put_ship(here.0 as f32, here.1 as f32);
            self.swing(1.0);
            self.leave_ship();
            self.f.fly = crate::world::flight::Flight::default();
            // The map comes anew, and its script picks tune and wind for those
            // on foot (sc_e_BJlanding_1).
            self.sounds_leave(self.s.at.map, false);
            self.field_sounds();
            let _ = self.map_script();
            self.f.men.iter_mut().for_each(|e| (e.alpha, e.alpha_to) = (0.0, 0.0));
            self.f.fade_to = (0.0, 1.0 / 0.7);
            let mut t = 0.0;
            while t < 1.0 {
                // (`BlackJackLandingSpriteMove`, eased out by the square)
                self.f.air = 120.0 / RISE * (1.0 - t) * (1.0 - t);
                self.field_frame();
                t += self.dt / 1.4;
                self.end_frame();
            }
            self.f.air = 0.0;
            if let Some(e) = self.f.men.first_mut() {
                (e.alpha, e.alpha_to, e.dir) = (1.0, 1.0, 2);
            }
            return;
        }
        while self.f.air > 0.0 {
            self.f.air = (self.f.air - self.dt * 1.5).max(0.0);
            self.field_frame();
            self.end_frame();
        }
        self.s.airship = Some(here);
        self.s.airship_map = self.s.at.map;
        self.s.ride = 1;
    }
    /// The second in which FFVI's view swings overhead into the dark (1), or
    /// out of it to the horizon (0).
    pub(super) fn swing(&mut self, to: f32) {
        self.f.fade.0 = 0xff000000;
        let mut t = 0.0;
        while t < 1.0 {
            t = (t + self.dt).min(1.0);
            self.f.fly.tip = if to > 0.0 { t } else { 1.0 - t };
            if to > 0.0 && t > 0.3 {
                self.f.fade_to = (1.0, 1.0 / 0.7);
            } else if to <= 0.0 {
                self.f.fade_to = (0.0, 1.0 / 0.7);
            }
            self.field_frame();
            self.end_frame();
        }
        if to > 0.0 {
            self.fade_out(0xff000000, 0.01);
        }
    }
}
