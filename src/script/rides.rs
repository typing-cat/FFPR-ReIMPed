//! Commands for ships, chocobos and machines, and the flights of scenes.
use super::*;

impl Game {
    /// The view from the air flies by itself (FFVI's scenes):
    /// moves, turns and climbs are lined up, then begun together.
    /// A first number 1 gives where the change starts from.
    pub(super) fn flight_move(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let pace = SHIP_TILES[(i[0].max(0) as usize).min(4)];
        self.f.flights.go = Some((r[0].max(0.0), r[1] * pace, r[2] * pace));
    }
    pub(super) fn flight_turn(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let from = if i[0] == 1 { r[2] } else { self.f.fly.heading };
        self.f.flights.turn = Some((0.0, r[0].max(0.0), from, from + r[1]));
    }
    pub(super) fn flight_lift(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let from = if i[0] == 1 { r[2] / 2.0 } else { self.f.fly.rise };
        self.f.flights.lift = Some((0.0, r[0].max(0.0), from, r[1] / 2.0));
    }
    pub(super) fn flight_climb(&mut self, op: &Op) {
        let (i, r) = (&op.i, &op.r);
        let from = if i[0] == 1 { r[2] } else { self.f.fly.alt };
        self.f.flights.climb = Some((0.0, r[0].max(0.0), from, r[1]));
    }
    pub(super) fn start_flight(&mut self) {
        // Begun together; the scene goes on and waits by itself.
        let new = std::mem::take(&mut self.f.flights);
        let f = &mut self.f.fly;
        f.turn = new.turn.or(f.turn);
        f.climb = new.climb.or(f.climb);
        f.lift = new.lift.or(f.lift);
        f.go = new.go.or(f.go);
    }
    /// A vehicle put on the world map: transportation id, map,
    /// x, y. Only FFV's chocobo is followed so far (type 11).
    /// Type 11 is FFV's Boko, 9 the other games' chocobos (FFV's
    /// black one, which flies, apart).
    pub(super) fn set_chocobo(&mut self, op: &Op) {
        self.s.mount = op.i[0];
        self.s.chocobo = Some((op.i[2], op.i[3]));
        self.s.chocobo_map = op.i[1];
        self.load_vehicles();
    }
    /// FFVI's airships (type 8): where one is parked on a world map.
    pub(super) fn set_airship(&mut self, op: &Op) {
        self.s.set_vehicle = op.i[0];
        self.s.airship_kind = op.i[0];
        self.s.airship = Some((op.i[2], op.i[3]));
        self.s.airship_map = op.i[1];
        self.load_vehicles();
    }
    /// FFVI: the airship the party is aboard (4 Blackjack, 5 Falcon).
    pub(super) fn on_the_vehicle(&mut self, op: &Op) {
        self.s.airship_kind = op.i[0];
        self.load_vehicles();
    }
    /// The chocobo is left behind for good ("Boko, wait here").
    pub(super) fn lose_chocobo(&mut self) {
        self.s.mount = 0;
        self.s.chocobo = None;
        if self.s.ride == 5 {
            self.s.ride = 1;
        }
    }
    /// FFVI: the airship is gone until a scene sets it out again
    /// (Gau's joining only borrows it for a look at the land).
    pub(super) fn lose_airship(&mut self) {
        self.s.airship = None;
        self.s.airship_hidden = false;
    }
    /// The machine the party walks in is given up (FFVI's opening
    /// gives it up and takes it again at Narshe's gate).
    pub(super) fn lose_armor(&mut self, op: &Op) {
        if op.i[0] == self.s.armor {
            self.s.armor = 0;
        }
        self.f.men.iter_mut().filter(|e| e.ride == op.i[0]).for_each(|e| e.ride = 0);
    }
    /// Party members climb into the same machine (FFVI: Biggs
    /// and Wedge in their Magitek armor beside Terra).
    pub(super) fn ride_vehicle(&mut self, op: &Op) {
        let kind = self.d.i("transportation", op.i[0], "type_id");
        // FFVI's chocobos seat people and the party on any map.
        let bird = kind == 9 && self.d.ways.birds_seat;
        let armor = kind == 12;
        if bird {
            self.load_ride(op.i[0]);
        }
        if op.i[1] < -1000 && bird {
            (self.s.mount, self.s.ride) = (op.i[0], 5);
            self.f.from_above = false;
        } else if op.i[1] < -1000 && armor {
            self.s.armor = op.i[0];
            // Seated only: Biggs and Wedge show once a SetPos
            // places them (the original never shows them at
            // their resting spot on the cliff).
            self.load_vehicles();
        } else if op.i[1] < -1000 && op.i[0] == 1 {
            // Transportation 1 is on foot: out of the machine.
            self.s.armor = 0;
            self.f.men.iter_mut().for_each(|e| e.ride = 0);
        } else if op.i[1] != 0 {
            // People of the map climb in too: Biggs and Wedge
            // beside Terra at Narshe's gate ("The esper's gotta be
            // here"), drawn in their machines like the party.
            if armor {
                let asset = self.d.i("transportation", op.i[0], "asset_id");
                let name = self.d.s("field_character_asset", asset, "asset_name").to_string();
                self.sheets.get(&name);
            }
            let id = op.i[1];
            // Story actors (-N: character asset N) are made here
            // if no scene has used them yet; they stay unseen.
            if (-99..=-1).contains(&id) && self.f.ent(id).is_none() {
                self.spawn_actor(id);
            }
            if let Some(e) = self.f.ent(id) {
                e.ride = if armor || bird { op.i[0] } else { 0 };
            }
        }
    }
    /// The airship's flights to a destination, along the original's paths.
    pub(super) fn fly_to(&mut self, n: &str) {
        let to = n.trim_start_matches("飛空艇目的地移動：");
        if let Some(p) = crate::world::flight_paths::path(to) {
            self.f.path = Some((p, 0.0));
            while self.f.path.is_some() {
                self.field_frame();
                self.end_frame();
            }
        }
    }
    /// A stretch of the mine cart's way, which rides on until the script asks
    /// for its end.
    pub(super) fn ride_cart(&mut self, n: &str) {
        self.f.path = crate::world::flight_paths::path(n).map(|p| (p, 0.0));
    }
    /// Calls that seat the party on something or let it off; true if this was one.
    pub(super) fn ride_call(&mut self, name: &str) -> bool {
        // "Get on the vehicle: Magitek armor" (FFVI's opening).
        if name.starts_with("乗り物に乗る") && name.contains("魔導アーマー") {
            let v = self.s.set_vehicle;
            self.s.armor = if self.d.i("transportation", v, "type_id") == 12 { v } else { 6 };
            self.load_vehicles();
            return true;
        }
        if name.starts_with("乗り物から降りる") {
            self.s.armor = 0;
            self.f.men.iter_mut().for_each(|e| e.ride = 0);
            if self.s.ride == 5 {
                self.s.ride = 1;
                // The rider steps out on foot again (FFV hides him while
                // Boko stands in his place, then makes him jump off).
                if let Some(e) = self.f.ent(-1001) {
                    (e.alpha, e.alpha_to) = (1.0, 1.0);
                }
                // FFVI's runs off home once left.
                if self.d.ways.birds_seat {
                    self.s.chocobo = None;
                }
            }
            if self.d.ways.two_airships && self.s.ride == 3 {
                self.leave_ship();
            }
            return true;
        }
        // The leader shows on the bird by riding it.
        if name == "リーダーがチョコボに乗る" {
            return true;
        }
        // FFVI's airships: on board in the view from the air, and off again
        // where it then waits.
        if self.d.ways.two_airships
            && name.starts_with("乗り物に乗る")
            && ["ブラックジャック", "ファルコン", "トランスティナ", "鳥"].iter().any(|n| name.contains(n))
        {
            // Esper Terra and the bird that carries the letter fly likewise.
            self.s.flown = if name.contains("ティナ") {
                7
            } else if name.contains("鳥") {
                8
            } else {
                0
            };
            if self.s.flown == 0 {
                self.s.airship_kind = if name.contains("ファルコン") { 5 } else { 4 };
                // Flown once: from now on the wheel leaves the ship where it
                // waits, and asks where to go (`tests/cases/ff6/wheel.toml`).
                self.s.flags.insert((category("TreasureFlag4"), 131 + self.s.airship_kind));
            }
            self.load_vehicles();
            if self.d.is_world(self.s.at.map) {
                (self.s.ride, self.f.air) = (3, 1.0);
                if self.f.bird {
                    self.f.fly.up = 1.0;
                }
            }
            return true;
        }
        // "Get on the vehicle: chocobo" (FFV, Bartz on Boko at the start).
        if name.starts_with("乗り物に乗る") && name.contains("チョコボ") && self.s.chocobo.is_some() {
            self.s.ride = 5;
            self.f.from_above = false;
            // It stands where the scene put it; its rider is there too.
            if let Some((x, y)) = self.s.chocobo.filter(|_| self.d.ways.birds_seat && self.s.chocobo_map == self.s.at.map) {
                (self.s.at.x, self.s.at.y) = (x, y);
                if let Some(e) = self.f.men.first_mut() {
                    (e.x, e.y) = (x as f32, y as f32);
                }
            }
            return true;
        }
        false
    }
}
