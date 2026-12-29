//! Where one can walk, and the steps there.
use super::*;

impl Game {
    /// Whether a walker of the party is in a forest of the world map, where
    /// the lower part of its figure shows through the trees.
    pub(super) fn in_trees(&self, e: &Ent) -> bool {
        let Some(m) = self.f.map.as_ref().filter(|m| m.world) else { return false };
        if self.s.ride != 1 {
            return false;
        }
        let Some((x, y)) = m.norm(e.x.round() as i32, e.y.round() as i32) else { return false };
        FOREST.contains(&m.terrain_at(x, y))
    }
    /// What sort of ground the party stands on (world map only).
    pub fn terrain(&self) -> i32 {
        self.map().terrain_at(self.s.at.x, self.s.at.y)
    }
    pub fn can_step(&self, dir: usize) -> Step {
        self.can_step_from((self.s.at.x, self.s.at.y), dir)
    }
    /// Whether the party, standing on a tile, could step off it one way.
    pub(super) fn can_step_from(&self, from: (i32, i32), dir: usize) -> Step {
        let m = self.map();
        let Some((nx, ny)) = m.norm(from.0 + DX[dir], from.1 + DY[dir]) else { return Step::No };
        if m.world {
            let t = m.terrain_at(nx, ny);
            let free = |r: i32| !m.blocked_for(nx, ny, r) && !self.gate_closed(from, (nx, ny), r, dir);
            // What each way of travel may cross and where it may be left.
            let over = |r: i32| self.d.i("transportation_group", self.d.i("transportation", self.transport(r), "transportation_group_id"), &type_col(t)) == 1;
            let landing = |r: i32| self.d.i("landing_group", self.d.i("transportation", self.transport(r), "landing_group_id"), &type_col2(t)) == 1;
            return match self.s.ride {
                3 if self.d.ways.walks_docks || over(3) => Step::Go,
                3 => Step::No,
                // The chocobo goes where its group of ground allows, and
                // never where a ship or the party alone couldn't land.
                5 => {
                    // Edges shut to walkers alone stay open to it (FFV's
                    // meteor lets Boko onto its trail, not Bartz on foot).
                    let open = !m.blocked_for(nx, ny, 1) && !self.gate_closed(from, (nx, ny), 5, dir);
                    if open && over(5) && !self.someone_at(nx, ny, -1) {
                        Step::Go
                    } else {
                        Step::No
                    }
                }
                4 => {
                    if free(4) && over(4) {
                        Step::Go
                    } else if landing(4) {
                        if t == 10 {
                            if self.s.canoe {
                                Step::Ride(2)
                            } else {
                                Step::No
                            }
                        } else {
                            Step::Ride(1)
                        }
                    } else {
                        Step::No
                    }
                }
                _ => {
                    if self.s.ship == Some((nx, ny)) {
                        Step::Ride(4)
                    } else if self.s.chocobo == Some((nx, ny)) && (self.s.chocobo_map == 0 || self.s.chocobo_map == m.id) && self.s.ride == 1 {
                        Step::Ride(5)
                    } else if free(1) && over(1) && !self.someone_at(nx, ny, -1) {
                        if self.s.ride == 2 {
                            Step::Ride(1)
                        } else {
                            Step::Go
                        }
                    } else if self.s.canoe && free(2) && over(2) {
                        if self.s.ride == 1 {
                            Step::Ride(2)
                        } else {
                            Step::Go
                        }
                    } else {
                        Step::No
                    }
                }
            };
        }
        if m.step_blocked(from.0, from.1, dir, self.man().layer) || self.someone_at(nx, ny, -1) || self.edge_shut(from, (nx, ny), dir) {
            return Step::No;
        }
        Step::Go
    }
    /// Walls a scene adds in towns and dungeons (object kind 19): FFVI's
    /// Magitek armor keeps to Narshe's lane, over the guards' ambushes
    /// (ev_e_0003, "魔導アーマー時コリジョン"); fires and fallen walls close
    /// ways.  Kinds 0 and 1 close the whole tile, the others the sides
    /// `edge` names; a list of ways of travel limits whom they stop (none:
    /// everyone).
    fn edge_shut(&self, from: (i32, i32), to: (i32, i32), dir: usize) -> bool {
        let layer = self.man().layer;
        let many = self.map().walls.iter().filter(|w| !w.is_empty()).count() > 1;
        let ride = if self.s.armor > 0 {
            self.s.armor
        } else if self.s.ride == 5 && self.s.mount > 0 {
            self.s.mount
        } else {
            1
        };
        // A whole closed tile only keeps people out; one standing on it
        // (put there by a scene) can still leave.
        let shut = |x: i32, y: i32, side: usize, whole: bool| {
            self.f.ents.iter().any(|e| {
                let t = e.obj.i("collision_type") as u8;
                e.obj.kind() == 19
                    && e.alpha_to > 0.0
                    && (e.layer == layer || !many)
                    && e.covers(x, y)
                    && blocks_ride(e.obj.s("target_transportation_ids"), ride)
                    && if t <= 1 { whole } else { crate::world::map::edge(t, side) }
            })
        };
        shut(to.0, to.1, (dir + 2) % 4, true) || shut(from.0, from.1, dir, false)
    }
    /// Castle sides and the canal: edges closed to some ways of travel.
    fn gate_closed(&self, from: (i32, i32), to: (i32, i32), ride: i32, dir: usize) -> bool {
        // The map's lists name the chocobo by its own number (FFV's Boko is 3).
        let ride = if ride == 5 && self.s.mount > 0 { self.s.mount } else { ride };
        let shut = |x: i32, y: i32, side: usize| {
            self.f.ents.iter().any(|e| {
                e.obj.kind() == 19
                    && e.alpha_to > 0.0
                    && e.covers(x, y)
                    && blocks_ride(e.obj.s("target_transportation_ids"), ride)
                    && crate::world::map::edge(e.obj.i("collision_type") as u8, side)
            })
        };
        shut(to.0, to.1, (dir + 2) % 4) || shut(from.0, from.1, dir)
    }
    /// Whether the party can cut across to the tile diagonally ahead.  Both
    /// ways round the corner must be open, so nobody slips between two walls,
    /// past a person, or changes vehicle on the slant.
    pub(super) fn can_slant(&self, side: usize, rise: usize) -> bool {
        let at = (self.s.at.x, self.s.at.y);
        let m = self.map();
        let goes = |from: (i32, i32), dir: usize| matches!(self.can_step_from(from, dir), Step::Go);
        let Some(to) = m.norm(at.0 + DX[side], at.1 + DY[rise]) else { return false };
        // Doorways and the ends of bridges only work when stepped on.
        let marks = |x: i32, y: i32| [4, 8].map(|k| self.f.ents.iter().any(|e| e.obj.kind() == k && e.covers(x, y)));
        let there = marks(to.0, to.1);
        [(side, rise), (rise, side)].iter().all(|&(a, b)| {
            let Some(mid) = m.norm(at.0 + DX[a], at.1 + DY[a]) else { return false };
            let passed = marks(mid.0, mid.1);
            goes(at, a) && goes(mid, b) && (0..2).all(|k| !passed[k] || there[k])
        })
    }
    /// The slant a step takes where it runs onto slanting stairs, if the way
    /// is free.
    pub fn up_stairs(&self, dir: usize) -> Option<(usize, usize)> {
        let (m, at, layer) = (self.map(), (self.s.at.x, self.s.at.y), self.man().layer);
        if m.world {
            return None;
        }
        let (s, r) = m.stairs(at.0, at.1, dir, layer)?;
        let to = (at.0 + DX[s], at.1 + DY[r]);
        (!m.wall(to.0, to.1, layer) && !self.someone_at(to.0, to.1, -1)).then_some((s, r))
    }
    /// Which way to go when two arrows are held and the slant is closed:
    /// along the wall, the way the party was already going if both are open.
    pub(super) fn along(&self, side: usize, rise: usize) -> usize {
        let open = |d: usize| matches!(self.can_step(d), Step::Go) || self.up_stairs(d).is_some();
        match (open(side), open(rise)) {
            (true, true) if self.s.at.dir as usize == rise => rise,
            (false, true) => rise,
            _ => side,
        }
    }
    pub fn step_secs(&self) -> f32 {
        match self.s.ride {
            3 => AIRSHIP,
            4 => SHIP,
            // The chocobo runs about twice as fast as walking (original FFV:
            // 11 tiles in 1.5 s held).
            5 => FAST,
            _ => {
                let usual = if self.settings.fast { FAST } else { WALK };
                // FFVI's Sprint Shoes: twice the walking speed.
                // FFV's Sprint (the Thief's own, or set): the same.
                let sprint = self.s.party.iter().any(|c| c.wears(&self.d, crate::rules::relic::SPRINT_SHOES) > 0)
                    || self.s.party.first().is_some_and(|c| c.has_support(&self.d, crate::screens::jobs::sup::SPRINT));
                let hurry = !self.d.is_world(self.s.at.map) && self.held(pad::BACK) != self.settings.run || sprint;
                if hurry {
                    usual / 2.0
                } else {
                    usual
                }
            }
        }
    }
    /// One step; on a slant `dir` is the sideways half (and the way the party
    /// faces) and `rise` the up or down half.
    pub(super) fn walk(&mut self, dir: usize, rise: Option<usize>) -> crate::script::Flow {
        use crate::script::Flow;
        let (mut dir, mut rise) = match rise {
            None => self.up_stairs(dir).map_or((dir, None), |(s, r)| (s, Some(r))),
            r => (dir, r),
        };
        let (mut x, mut y) = (self.s.at.x + DX[dir], self.s.at.y + DY[dir] + rise.map_or(0, |r| DY[r]));
        self.f.men[0].dir = dir as u8;
        self.f.men[0].forced = false;
        self.s.at.dir = dir as u8;
        let step = if rise.is_some() { Step::Go } else { self.can_step(dir) };
        if let Step::No = step {
            self.f.men[0].t = 0.0;
            // Walking into a foe of the split-party fights starts it too.
            if let Some(e) = self.f.ents.iter().find(|e| e.obj.i("action_id") == 9 && e.at(x, y)) {
                self.f.met = Some((e.obj.i("script_id"), self.s.slot.max(1) as i32 - 1));
                return Flow::Go;
            }
            // Whoever stands on slanting stairs is leaned on along them.
            let (m, at) = (self.map(), (self.s.at.x, self.s.at.y));
            let slant = if m.world { None } else { m.stairs(at.0, at.1, dir, self.man().layer) };
            let to = slant.map_or((x, y), |(s, r)| (at.0 + DX[s], at.1 + DY[r]));
            let shut = slant.is_none() && (m.step_blocked(at.0, at.1, dir, self.man().layer) || self.edge_shut(at, to, dir));
            if m.world || shut || !self.push_aside(to.0, to.1, dir) {
                return Flow::Go;
            }
            // They have changed places.
            (x, y) = to;
            if let Some((s, r)) = slant {
                (dir, rise) = (s, Some(r));
            }
        }
        self.f.on_switch = self.switch_here();
        let secs = self.step_secs();
        let from = (self.s.at.x, self.s.at.y);
        if let Step::Ride(r) = step {
            if self.s.ride == 4 {
                self.s.ship = Some(from);
            }
            self.s.ride = r;
        }
        self.f.busy_steps = 2;
        match rise {
            Some(r) => self.f.men[0].go_slant(dir, r, secs),
            None => self.f.men[0].go(dir, 1.0, secs),
        }
        if let Some(m) = &mut self.f.men[0].mv {
            m.keyed = true;
        }
        // The legs keep up with the ground.
        self.f.men[0].pace = (WALK / secs).clamp(1.0, 3.0);
        self.f.asked = 0;
        loop {
            self.field_update();
            if self.f.men[0].mv.is_none() {
                break;
            }
            self.show_field();
            self.end_frame();
            self.f.asked |= self.p.hit;
        }
        self.f.men[0].pace = 1.0;
        self.f.busy_steps -= 1;
        let m = self.map();
        let (nx, ny) = m.norm(x, y).unwrap_or((x, y));
        (self.s.at.x, self.s.at.y) = (nx, ny);
        (self.f.men[0].x, self.f.men[0].y) = (nx as f32, ny as f32);
        let shown = self.frame;
        let r = self.stepped();
        // The step's last picture leads straight into the next step.
        if matches!(r, Flow::Go) && self.frame == shown {
            self.show_field();
            self.end_frame();
            self.f.asked |= self.p.hit;
            self.f.fresh = true;
        }
        r
    }
}

pub enum Step {
    No,
    Go,
    Ride(i32),
}
