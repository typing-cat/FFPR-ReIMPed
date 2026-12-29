//! FFVI's chocobo under the player's hand (MECHANICS.md, The chocobo).
use super::*;
use crate::script::Flow;

impl Game {
    /// Seen from behind the bird, not from above.
    pub(super) fn saddled(&self) -> bool {
        self.s.ride == 5 && self.d.ways.birds_seat && !self.f.from_above && self.six_view()
    }
    /// The picture of a bird ridden so: it leans into its turns.
    pub(super) fn bird_key(&self) -> &'static str {
        let fly = &self.f.fly;
        match fly.spin {
            s if s >= 0.4 => "LookLeft",
            s if s <= -0.4 => "LookRight",
            _ if fly.hop.2 > 0.0 => "Forward",
            _ => "RunDefault",
        }
    }
    /// Whether the rider may get off here: where the bird may stand, and
    /// clear of entrances and events (`FieldController.CanLand`).
    pub fn can_dismount(&self) -> bool {
        self.lands(5, self.s.at.x, self.s.at.y)
    }
    /// The buttons of a ride on the world: Cancel gets off, page up changes
    /// between the two views, and from behind OK goes ahead while left and
    /// right turn. None: the arrows walk it, as seen from above.
    pub(super) fn ride_bird(&mut self) -> Option<Flow> {
        let here = (self.s.at.x as f32, self.s.at.y as f32);
        if self.hit(pad::BACK) {
            if !self.can_dismount() {
                self.no_sound();
                return Some(Flow::Go);
            }
            self.put_ship(here.0, here.1);
            return Some(self.off_chocobo());
        }
        if self.hit(pad::PGUP) {
            self.move_sound();
            self.f.from_above = !self.f.from_above;
            self.f.fly = crate::world::flight::Flight::default();
            self.put_ship(here.0, here.1);
            self.head(0);
            return Some(Flow::Go);
        }
        if !self.saddled() {
            return None;
        }
        let left = f32::from(self.held(pad::LEFT) as u8) - f32::from(self.held(pad::RIGHT) as u8);
        let ahead = self.held(pad::OK) || self.held(pad::UP);
        let (dx, dy) = self.f.fly.run(left, ahead, self.dt);
        self.head([0, 3, 2, 1][((self.f.fly.heading + 45.0) / 90.0) as usize % 4]);
        Some(self.run_on(dx, dy))
    }
    fn head(&mut self, dir: u8) {
        self.s.at.dir = dir;
        if let Some(e) = self.f.men.first_mut() {
            e.dir = dir;
        }
    }
    /// So far on, in tiles; along a wall where one is in the way.
    fn run_on(&mut self, dx: f32, dy: f32) -> Flow {
        let Some(at) = self.f.men.first().map(|e| (e.x, e.y)) else { return Flow::Go };
        let from = (self.s.at.x, self.s.at.y);
        for (step, dir) in [((dx, 0.0), if dx > 0.0 { 1 } else { 3 }), ((0.0, dy), if dy > 0.0 { 2 } else { 0 })] {
            let now = self.f.men.first().map_or(at, |e| (e.x, e.y));
            let to = (now.0 + step.0, now.1 + step.1);
            let cell = |p: (f32, f32)| (p.0.round() as i32, p.1.round() as i32);
            if cell(to) == cell(now) || matches!(self.can_step_from((self.s.at.x, self.s.at.y), dir), Step::Go) {
                self.put_ship(to.0, to.1);
            }
        }
        if from == (self.s.at.x, self.s.at.y) {
            return Flow::Go;
        }
        self.stepped()
    }
}
