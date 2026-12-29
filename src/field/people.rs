//! The people on a map: how they are dressed, wander and follow their routes.
use super::*;

/// The places on a map whose tiles change with an event: doors, bridges,
/// floors that come and go.
pub(super) struct Regions<'a> {
    pub(super) of: &'a HashMap<(i32, i32), i32>,
    pub(super) open: &'a HashSet<i32>,
    pub(super) backward: &'a HashSet<i32>,
    pub(super) opened_at: &'a HashMap<i32, f32>,
    pub(super) cued: &'a HashMap<i32, f32>,
    pub(super) now: f32,
}

impl Regions<'_> {
    /// How far the tile at `p` is into its animation: milliseconds, `HELD`
    /// and below for the part of the whole it is held at, -1 for no region.
    pub(super) fn ms(&self, p: (i32, i32)) -> i32 {
        let Some(r) = self.of.get(&p) else { return -1 };
        if let Some(part) = self.cued.get(r) {
            return crate::map::HELD - (part * 1_000_000.0).round() as i32;
        }
        let back = self.backward.contains(r);
        if self.open.contains(r) == back {
            0
        } else if back {
            1_000_000
        } else {
            self.opened_at.get(r).map_or(1_000_000, |t| ((self.now - t) * 1000.0) as i32 + 1)
        }
    }
}

impl Game {
    /// The picture of the party member who leads.
    pub fn leader_sheet(&mut self, who: usize) -> Option<Rc<Sheet>> {
        let c = self.s.party.get(who)?;
        let (cid, job) = (c.cid, c.job);
        self.member_field_sheet(cid, job)
    }
    /// Whose picture the leader has, for the tours.
    pub fn leader_wears(&mut self) -> String {
        let own = self.leader_sheet(0);
        match (self.f.men.first().and_then(|e| e.sheet.clone()), own) {
            (None, _) => "nothing".into(),
            (Some(a), Some(b)) if a.img.px == b.img.px => "their own".into(),
            (Some(a), _) => {
                let of = (0..self.s.party.len()).find(|&k| self.leader_sheet(k).is_some_and(|s| s.img.px == a.img.px));
                format!(
                    "{} instead of {:?}'s",
                    of.map_or("a stranger's".into(), |k| format!("{}'s", self.s.party[k].cid)),
                    self.s.party.iter().map(|c| c.cid).collect::<Vec<_>>()
                )
            }
        }
    }
    /// Which story actors are the party's own figures: those that the misc file
    /// calls of the corps, while their hero is in the party
    /// (`FieldController.GetResidentPartyEntityId`, the same in all six games).
    pub fn cast_actors(&mut self) {
        let party = &self.s.party;
        if !self.f.actors_of.is_empty() && self.f.actors_of.iter().copied().eq(party.iter().map(|c| c.cid)) {
            return;
        }
        let of: Vec<i32> = party.iter().map(|c| c.cid).collect();
        // Someone left: everyone else keeps their own figure, with its place and
        // level, and the leader is whoever comes next (`GetPickupCharacterIndex`
        // passes over the empty place; Celes in the Magitek Factory).
        let mut moved = false;
        let was = &self.f.actors_of;
        let stay: Vec<usize> = (0..was.len()).filter(|&k| of.contains(&was[k])).collect();
        if self.f.casts.is_empty()
            && stay.len() < was.len()
            && !stay.is_empty()
            && was.len() <= self.f.men.len()
            && stay.iter().zip(&of).all(|(&k, c)| was[k] == *c)
        {
            let mut men: Vec<Option<Ent>> = std::mem::take(&mut self.f.men).into_iter().map(Some).collect();
            let rest = (0..men.len()).filter(|k| !stay.contains(k));
            let order: Vec<usize> = stay.iter().copied().chain(rest).collect();
            self.f.men = order.iter().filter_map(|&k| men[k].take()).collect();
            for (k, e) in self.f.men.iter_mut().enumerate() {
                e.id = LEADER - k as i32;
            }
            moved = true;
        }
        let own = |x: &serde_json::Value| {
            let n = |k: &str| x[k].as_i64().unwrap_or(0) as i32;
            let k = party.iter().position(|c| c.cid == n("character_id"))?;
            (x["is_corps"] == true).then(|| (-n("asset_id"), k))
        };
        self.f.actors = self.d.misc["resident_characters"].as_array().into_iter().flatten().filter_map(own).collect();
        self.f.actors_of = of;
        // (`rebuild_men` gave them their pictures before they moved up)
        for k in 0..if moved { self.f.men.len() } else { 0 } {
            self.f.men[k].sheet = self.leader_sheet(k);
        }
    }
    /// A story actor: entity -N wears character asset N (FFIV and on).
    pub fn spawn_actor(&mut self, id: i32) {
        let fid = self.d.i("character_asset", -id, "field_character_asset_id");
        let name = self.d.s("field_character_asset", fid, "asset_name").to_string();
        if name.is_empty() {
            return;
        }
        let mut e = Ent::blank(id);
        e.sheet = self.sheets.get(&name);
        let m = self.man();
        (e.x, e.y, e.layer, e.dir) = (m.x, m.y, m.layer, m.dir);
        (e.alpha, e.alpha_to) = (0.0, 0.0);
        self.f.ents.push(e);
    }
    pub fn job_sheet(&mut self, job: i32) -> Option<Rc<Sheet>> {
        self.member_field_sheet(1, job)
    }
    pub fn member_field_sheet(&mut self, cid: i32, job: i32) -> Option<Rc<Sheet>> {
        if let Some(s) = self.disguise(cid).and_then(|p| self.sheets.get(&format!("mo_{p}"))) {
            return Some(s);
        }
        let fid = self.d.char_asset(cid, job).map_or(job, |i| self.d.i("character_asset", i, "field_character_asset_id"));
        let name = self.d.s("field_character_asset", fid, "asset_name").to_string();
        self.sheets.get(&name)
    }
    pub fn dress(&mut self, e: &mut Ent, asset: i32) {
        let n = self.d.s("mapobject", asset, "asset_name").to_string();
        if n.starts_with("ef_") {
            e.fx = if e.obj.i("play_on_awake") != 0 { "lasting" } else { "spark" };
            e.film = self.fx.lock().unwrap().get(&n.to_lowercase());
            e.show = None;
        } else {
            e.sheet = self.sheets.get(&n);
        }
    }
    pub(super) fn add_ents(&mut self, objs: &[Obj]) {
        for o in objs {
            // Doors, exits and the like stay part of the map; the rest can act.
            // (-1: without a number, like FFVI's save point stars; the numbers
            // below 0 here are the story's actors)
            let mut e = Ent::blank(o.i("entity_id").max(0));
            (e.x, e.y, e.layer, e.dir) = (o.x as f32, o.y as f32, o.layer, dir_of_bits(o.i("direction")));
            e.obj = o.clone();
            match o.kind() {
                5 | 6 | 7 | 10 | 11 | 17 => {
                    self.dress(&mut e, o.i("asset_id"));
                    if o.kind() == 6 && o.i("asset_id") == 0 && o.i("entity_id") > 0 {
                        // No picture of its own: the hero who leads (FFV's
                        // Bartz by the campfire, FFVI's fallen Terra).
                        e.sheet = self.leader_sheet(0);
                    }
                    if e.sheet.is_some() {
                        e.nudge = o.off;
                    }
                    e.solid = o.i("collision") != 0 || matches!(o.kind(), 6 | 17) && !o.no("collision");
                    e.pause = route_wait(o.i("move_interval_id")) * self.rng.range(80, 120) as f32 / 100.0;
                    e.over = o.i("front") != 0;
                    e.repeat = -1;
                }
                _ => {}
            }
            self.f.ents.push(e);
        }
    }
    /// People who walk by themselves: some stroll about inside their own area
    /// (move type 2), some follow a line drawn on the map (3). Each step is
    /// followed by the data's pause, 0.8 to 1.2 times as long. Type 1 stays put.
    pub(super) fn wander(&mut self) {
        let Some(m) = self.f.map.clone() else { return };
        for i in 0..self.f.ents.len() {
            let e = &self.f.ents[i];
            let kind = e.obj.i("move_type");
            if e.mv.is_some()
                || e.home.is_some()
                || e.push > 0.0
                || !matches!(kind, 2 | 3)
                || !matches!(e.obj.kind(), 6 | 17)
                || e.alpha_to <= 0.0
                || self.f.met.is_some()
            {
                continue;
            }
            // Someone a scene has set walking goes that way only.
            if self.f.routes.iter().any(|r| r.0.moves(e.id)) {
                continue;
            }
            self.f.ents[i].idle += self.dt;
            if self.f.ents[i].idle < self.f.ents[i].pause {
                continue;
            }
            if if kind == 3 { !self.f.lines_held && self.follow_route(&m, i) } else { self.stroll(&m, i) } {
                let wait = route_wait(self.f.ents[i].obj.i("move_interval_id"));
                self.f.ents[i].idle = 0.0;
                self.f.ents[i].pause = wait * self.rng.range(80, 120) as f32 / 100.0;
            }
        }
    }
    /// A step to a free tile beside, inside the person's area; false if none
    /// is free.
    fn stroll(&mut self, m: &Map, i: usize) -> bool {
        let e = &self.f.ents[i];
        let (at, layer, area) = ((e.tx(), e.ty()), e.layer, e.obj.i("link_object_id"));
        // Their area is on the map, or among the scene's own objects
        // (FFIV's prisoners in Baron's cells, set with the jail's entities).
        let mut ways: Vec<usize> = (0..4)
            .filter(|&d| {
                let (x, y) = (at.0 + DX[d], at.1 + DY[d]);
                m.objs.iter().chain(self.f.ents.iter().map(|e| &e.obj)).any(|o| o.kind() == 13 && o.i("object_id") == area && o.covers(x, y))
                    && !m.wall(x, y, layer)
                    && !self.someone_at(x, y, i as i32)
                    && !self.f.men[0].at(x, y)
                    && !m.objs.iter().any(|o| matches!(o.kind(), 3 | 4 | 8 | 2) && o.covers(x, y))
            })
            .collect();
        if ways.is_empty() {
            return false;
        }
        let d = ways.swap_remove(self.rng.range(0, ways.len() as i32 - 1) as usize);
        let e = &mut self.f.ents[i];
        e.dir = d as u8;
        e.go(d, 1.0, own_pace(e.obj.i("move_speed_id")));
        true
    }
    /// The next tile of a person's route: round and round a closed line, there
    /// and back along an open one.  A foe (action 9) that comes upon a party,
    /// or in a defence to the end of the route, starts its script.
    fn follow_route(&mut self, m: &Map, i: usize) -> bool {
        let e = &self.f.ents[i];
        let is_line = |o: &Obj| o.kind() == 14 && o.i("object_id") == e.obj.i("link_object_id");
        // A scene may have moved the line (the lights in Narshe's mine).
        let line = self
            .f
            .ents
            .iter()
            .find(|l| is_line(&l.obj))
            .map(|l| (&l.obj, l.tx() - l.obj.x, l.ty() - l.obj.y))
            .or_else(|| m.objs.iter().find(|o| is_line(o)).map(|o| (o, 0, 0)));
        let Some((line, sx, sy)) = line else { return false };
        let tiles = line.tiles();
        let (x, y, script) = (e.tx(), e.ty(), e.obj.i("script_id"));
        let foe = e.obj.i("action_id") == 9;
        // (Vector's soldiers go up and down lines of the same kind)
        let defence = self.s.flag(3, 41);
        let mut back = e.back;
        let n = tiles.len();
        let next = match tiles.iter().position(|t| (t.0 + sx, t.1 + sy) == (x, y)) {
            None => 0,
            Some(k) if line.ring => (k + 1) % n,
            Some(k) if !back && k + 1 >= n && foe && defence => {
                self.f.met = Some((script, 3));
                return true;
            }
            Some(k) => {
                back = if back { k > 0 } else { k + 1 >= n };
                if back {
                    k.saturating_sub(1)
                } else {
                    (k + 1).min(n - 1)
                }
            }
        };
        let Some(&(tx, ty)) = tiles.get(next) else { return false };
        let (dx, dy) = (tx + sx - x, ty + sy - y);
        if (dx, dy) == (0, 0) {
            return false;
        }
        let d = match (dx, dy) {
            (_, 1..) => 2,
            (_, ..=-1) => 0,
            (1.., _) => 1,
            _ => 3,
        };
        let (nx, ny) = (x + DX[d], y + DY[d]);
        let party = self.party_at(nx, ny);
        let e = &self.f.ents[i];
        let taken = e.solid && (party.is_some() || self.someone_at(nx, ny, i as i32));
        let e = &mut self.f.ents[i];
        e.back = back;
        if !e.obj.no("turn_around") {
            e.dir = d as u8;
        }
        if let (Some(p), true) = (party, foe) {
            self.f.met = Some((script, p as i32 - 1));
        } else if !taken {
            e.go(d, 1.0, own_pace(e.obj.i("move_speed_id")));
        }
        !taken
    }
    /// The leader's character number of the waiting party faced; 0 for none.
    pub fn party_ahead(&self) -> i32 {
        let d = self.man().dir as usize & 3;
        let n = self.party_at(self.s.at.x + DX[d], self.s.at.y + DY[d]);
        n.and_then(|n| self.s.slots.get(n - 1)).and_then(|s| s.0.first().copied()).unwrap_or(0)
    }
    pub(super) fn job_of(&self, cid: i32) -> i32 {
        self.s.reserve.iter().chain(&self.s.party).find(|c| c.cid == cid).map_or_else(|| self.d.i("character_status", cid, "job_id"), |c| c.job)
    }
    pub(super) fn someone_at(&self, x: i32, y: i32, not: i32) -> bool {
        let lay = self.f.men.first().map_or(2, |m| m.layer);
        let walls = &self.map().walls;
        let one = walls.iter().filter(|w| !w.is_empty()).count() < 2;
        // On the rafters (upper walls alone) those down on the stage aren't
        // in the way.
        let rafters = one && !walls[2].is_empty();
        self.f.ents.iter().enumerate().any(|(i, e)| {
            let met = e.layer == lay || one && !(rafters && e.layer == 0 && e.obj.kind() == 6);
            // (whoever makes way keeps their place: nobody slips in, recorded)
            i as i32 != not && e.solid && (e.at(x, y) || e.home == Some((x, y))) && (not >= 0 || met)
        })
    }
    pub fn rebuild_men(&mut self) {
        self.end_cast();
        for i in 0..self.f.men.len() {
            self.f.men[i].sheet = self.leader_sheet(i);
        }
    }
}

/// Column names of the two terrain tables.
pub fn type_col(t: i32) -> String {
    if t <= 3 {
        format!("type{t}")
    } else {
        format!("type_{t}")
    }
}

pub(super) fn type_col2(t: i32) -> String {
    type_col(t)
}

/// Seconds between two steps of someone who walks about, by move_interval_id.
fn route_wait(id: i32) -> f32 {
    match id {
        1 => 3.15,
        2 => 1.575,
        3 => 6.3,
        4 => 9.45,
        5 => 0.1,
        6 => 0.2,
        _ => 0.0,
    }
}
