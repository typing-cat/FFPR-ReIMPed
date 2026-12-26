//! Stand-ins for the party in scenes, and FFVI's parties that stand about.
use super::*;

impl Game {
    /// The number of the party (from 1) that stands on a tile.
    pub(super) fn party_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.f.men.first().is_some_and(|m| m.at(x, y)) {
            return Some(self.s.slot.max(1));
        }
        self.f.ents.iter().find(|e| (PARTY - 9..PARTY).contains(&e.id) && e.at(x, y)).map(|e| (PARTY - e.id) as usize)
    }
    /// A scene's "member k" (-1001 and on) means someone of another party for
    /// a while: `picks` gives the place in `men`, the party and the member.
    /// Everyone stays on the map as a figure of their own.
    pub fn swap_cast(&mut self, picks: &[(usize, usize, usize)]) {
        self.end_cast();
        self.s.store_slot();
        let from = self.f.men[0].clone_place();
        for &(place, slot, member) in picks {
            let id = CAST - (slot * 10 + member) as i32;
            let mut e = match self.f.ents.iter().position(|e| e.id == id) {
                Some(k) => self.f.ents.remove(k),
                None => {
                    let mut e = Ent::blank(id);
                    (e.x, e.y, e.layer, e.dir) = from;
                    (e.alpha, e.alpha_to) = (0.0, 0.0);
                    if let Some(&cid) = self.s.slots.get(slot - 1).and_then(|s| s.0.get(member)) {
                        let job = self.job_of(cid);
                        e.sheet = self.member_field_sheet(cid, job);
                    }
                    e
                }
            };
            e.id = LEADER - place as i32;
            let mut own = std::mem::replace(&mut self.f.men[place], e);
            own.id = CAST - place as i32;
            self.f.ents.push(own);
            self.f.casts.push((place, id));
        }
    }
    /// The party's own people are "member k" again.
    pub fn end_cast(&mut self) {
        for (place, id) in std::mem::take(&mut self.f.casts) {
            let Some(k) = self.f.ents.iter().position(|e| e.id == CAST - place as i32) else { continue };
            let mut own = self.f.ents.remove(k);
            own.id = LEADER - place as i32;
            let mut e = std::mem::replace(&mut self.f.men[place], own);
            e.id = id;
            self.f.ents.push(e);
        }
    }
    /// The leaders of parties 2 and 3 as the story figures -16 and -15.
    pub fn dress_stand_ins(&mut self) {
        for (id, slot) in [(-16, 2), (-15, 3)] {
            let Some(cid) = self.s.slots.get(slot - 1).and_then(|s| s.0.first().copied()) else { continue };
            if self.f.ent(id).is_none() {
                self.spawn_actor(id);
            }
            let job = self.job_of(cid);
            let sheet = self.member_field_sheet(cid, job);
            if let Some(e) = self.f.ent(id) {
                e.sheet = sheet;
            }
        }
    }
    /// The scene is over: the other parties' people leave the map.
    pub fn clear_cast(&mut self) {
        self.end_cast();
        self.f.ents.retain(|e| !(CAST - 99..=CAST).contains(&e.id));
    }
    /// FFVI's party placement: where the scene left each other party's leader,
    /// or beside the way to Terra (13, 14) and (15, 14) in the moogles'
    /// defence (seen in the original), else where the party itself stands.
    pub fn place_parties(&mut self, what: &str) {
        let m = self.f.men[0].clone_place();
        let map = self.s.at.map;
        let here = crate::rules::Place { map, x: m.0.round() as i32, y: m.1.round() as i32, layer: m.2, dir: m.3 };
        self.s.slot = self.s.slot.max(1);
        for n in 1..=self.s.slots.len() {
            if n == self.s.slot {
                continue;
            }
            let mut at = here;
            if let Some(e) = self.f.ents.iter().find(|e| e.id == CAST - 10 * n as i32) {
                (at.x, at.y, at.layer, at.dir) = (e.tx(), e.ty(), e.layer, e.dir);
                if what == "瓦礫の塔" {
                    // Where their stand-ins came down.
                    if let Some(e) = self.f.ents.iter().find(|e| e.id == [-16, -15][(n - 2) & 1]) {
                        (at.x, at.y, at.layer, at.dir) = (e.tx(), e.ty(), here.layer, 2);
                    }
                }
            } else if what == "ティナ防衛戦" {
                (at.x, at.y) = (if n == 2 { 13 } else { 15 }, 14);
            }
            self.s.slots[n - 1].1 = Some(at);
        }
        self.s.at = here;
        self.s.store_slot();
    }
    /// FFVI: the parties not being played stand where they were left; talking
    /// to one plays sc_party.
    pub(super) fn show_parties(&mut self) {
        if self.d.game != 6 || self.s.slots.len() < 2 {
            return;
        }
        for n in 1..=self.s.slots.len() {
            let id = PARTY - n as i32;
            let (cids, at) = self.s.slots[n - 1].clone();
            let here = at.filter(|a| n != self.s.slot && !cids.is_empty() && a.map == self.s.at.map);
            let have = self.f.ents.iter().position(|e| e.id == id);
            // Not twice: while a scene has their people out, those are seen.
            let here = here.filter(|_| !self.f.ents.iter().any(|e| e.id == CAST - 10 * n as i32));
            match (here, have) {
                (Some(at), None) => {
                    let mut e = Ent::blank(id);
                    (e.x, e.y, e.layer, e.dir, e.solid) = (at.x as f32, at.y as f32, at.layer, at.dir, true);
                    let job = self.job_of(cids[0]);
                    e.sheet = self.member_field_sheet(cids[0], job);
                    let script = self.d.t("script").ids.iter().copied().find(|&k| self.d.s("script", k, "script_name") == "sc_party");
                    e.obj = Obj::person(2, script.unwrap_or(0));
                    self.f.ents.push(e);
                }
                (None, Some(k)) => {
                    self.f.ents.remove(k);
                }
                _ => {}
            }
        }
    }
}

/// FFVI's waiting parties are people with these numbers, less the party's own.
pub const PARTY: i32 = -3000;

/// Other parties' people out in a scene: less ten times the party's number and
/// the member's (party 0: the played party's own, while swapped out).
pub(super) const CAST: i32 = -4000;

/// Over how many dots a figure placed out of the original's view comes in to
/// where it really stands.
const ENTER_RAMP: f32 = 96.0;

/// Where a figure placed out of the original's 180-row view is drawn in our
/// taller one (`h` rows), given its tile's top row `y`: at the original's edge
/// it is at ours, and within ENTER_RAMP dots inside it is where it stands.
pub fn offstage_y(y: f32, h: i32) -> f32 {
    let spare = (h - 180) as f32 / 2.0;
    if spare <= 0.0 {
        return y;
    }
    let (top, bottom) = (spare, h as f32 - spare);
    // The figure's top (with a rider, 24 dots above its tile) at the lower
    // edge; its feet (the tile's foot) at the upper edge.
    let low = bottom + 24.0;
    let high = top - 16.0;
    if y > low - ENTER_RAMP {
        let k = (spare + ENTER_RAMP) / ENTER_RAMP;
        if y >= low {
            return y + spare;
        }
        return low + spare - (low - y) * k;
    }
    if y < high + ENTER_RAMP {
        let k = (spare + ENTER_RAMP) / ENTER_RAMP;
        if y <= high {
            return y - spare;
        }
        return high - spare + (y - high) * k;
    }
    y
}

/// Lays kept dots over the picture again.
pub(super) fn put_back(lo: &mut gfx::Img, dots: &[(usize, u32)]) {
    for &(at, c) in dots {
        lo.px[at] = c;
    }
}
