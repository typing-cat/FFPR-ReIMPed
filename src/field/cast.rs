//! Stand-ins for the party in scenes, and FFVI's parties that stand about.
use super::*;

impl Game {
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
