//! Coming to a map: loading it, its events and script, doors and ways back.
use super::*;

impl Game {
    /// A map as the player wants to see it.
    pub fn load_map(&self, id: i32) -> Result<Map, String> {
        let mut m = Map::load(&self.d, id)?;
        m.tone(self.d.ways.snes_tones && !self.settings.first_tones);
        Ok(m)
    }
    /// Loads a map and stands the party on one of its entry points.
    pub fn enter_map(&mut self, map: i32, point: i32) {
        // Off the world on a chocobo: it waits at the entrance.
        let (from, to) = (self.d.is_world(self.s.at.map), self.d.is_world(map));
        if self.s.ride == 5 && !to && from {
            self.s.chocobo = Some((self.s.at.x, self.s.at.y));
            self.s.chocobo_map = self.s.at.map;
            self.s.ride = 1;
        }
        // Inside the airship: it waits where it was flown.
        if self.s.ride == 3 && !to && from {
            self.leave_ship();
        }
        let m = match &self.f.map {
            Some(m) if m.id == map => m.clone(),
            _ => Rc::new(self.load_map(map).unwrap_or_else(|e| panic!("{e}"))),
        };
        let (mut x, mut y, mut dir, mut layer) = (m.w / 2, m.h / 2, 2, 2);
        let found = m
            .objs
            .iter()
            .find(|o| o.kind() == 0 && o.name.starts_with("PointIn") && o.i("object_id") == point)
            .or_else(|| m.objs.iter().find(|o| o.kind() == 0 && o.i("object_id") == point && point != 0));
        self.f.title = None;
        if let Some(o) = found {
            (x, y, layer) = (o.x, o.y, o.layer);
            dir = dir_of_bits(o.i("direction"));
            self.f.title = self.arrival_name(map, o.i("title_type"), o.s("title_id"));
        } else if to {
            (x, y) = self.world_exit(point).unwrap_or((145, 157));
        }
        self.s.events.clear();
        self.put_on_map(m, Place { map, x, y, layer, dir });
    }
    /// What arriving at a place shows (`FieldMap.MapShowTitle`): 1 "area –
    /// part", 2 the area, 3 the part; 4 to 6 nothing.
    fn arrival_name(&self, map: i32, kind: i32, part: &str) -> Option<(String, f32)> {
        let area = if matches!(kind, 1 | 2) { self.area_name(map) } else { String::new() };
        let part = if matches!(kind, 1 | 3) && self.d.has_msg(part) { self.d.msg(part) } else { "" };
        let t = [area.as_str(), part].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" – ");
        Some((t, 0.0)).filter(|t| !t.0.is_empty())
    }
    fn world_exit(&self, _point: i32) -> Option<(i32, i32)> {
        None
    }
    pub fn put_on_map(&mut self, m: Rc<Map>, at: Place) {
        let new = self.s.at.map != at.map || self.f.men.is_empty();
        // An area's own numbers last until its area is left: FFVI's mine cart
        // and Serpent Trench tell with them which stretch they are on.
        let area = |g: &Self, id: i32| g.d.i("map", id, "area_id");
        let same_area = self.f.map.as_ref().is_some_and(|o| area(self, o.id) == area(self, at.map));
        let area_vars = if same_area { self.f.area_vars } else { Default::default() };
        if new && self.d.is_world(self.s.at.map) {
            self.s.world_at = Some((self.s.at.map, self.s.at.x, self.s.at.y));
        }
        self.s.at = at;
        let title = self.f.title.take();
        let fade = self.f.fade;
        let blanks = std::mem::take(&mut self.f.blanks);
        let walked = if new { 0 } else { self.f.walked };
        if new {
            (0..3).for_each(|n| m.tune_water(n, None, 0));
        }
        self.f = Field { map: Some(m.clone()), title, fade, blanks, walked, need: 0, area_vars, hole: (1.0, 1.0, 0.0), ..Field::default() };
        self.f.fade_to = (fade.1, 1000.0);
        // Still aboard the airship: the view from it from the start.
        if self.s.ride == 3 {
            (self.f.fly.up, self.f.fly.up_to, self.f.fly.alt) = (1.0, 1.0, 1.0);
        }
        self.mixer().lock().unwrap().echoes = self.d.i("map", at.map, "reverb_flag") == 1;
        self.roll_steps();
        self.load_vehicles();
        if m.world {
            // The canoe, the airships and the ship are drawn from these.
            for ride in 2..=5 {
                let asset = self.d.i("transportation", ride, "asset_id");
                let name = self.d.s("field_character_asset", asset, "asset_name").to_string();
                self.sheets.get(&name);
            }
        }
        for who in 0..5 {
            let mut e = Ent::blank(LEADER - who as i32);
            (e.x, e.y, e.layer, e.dir) = (at.x as f32, at.y as f32, at.layer, at.dir);
            e.sheet = self.leader_sheet(who);
            if who > 0 {
                (e.alpha, e.alpha_to) = (0.0, 0.0);
            }
            self.f.men.push(e);
        }
        for o in m.objs.iter().filter(|o| o.kind() == 1) {
            for y in o.y..o.y + o.h.max(1) {
                for x in o.x..o.x + o.w.max(1) {
                    self.f.region_of.insert((x, y), o.region());
                    if o.i("reverse") != 0 {
                        self.f.backward.insert(o.region());
                    }
                }
            }
        }
        for o in m.objs.iter().filter(|o| o.kind() == 7) {
            if self.box_open(o) {
                self.f.open.insert(o.i("link_object_id"));
            }
        }
        self.f.roof = if self.d.ways.roofs && at.layer == 0 { 0.0 } else { 1.0 };
        let objs = m.objs.clone();
        self.add_ents(&objs);
        let rt: Vec<(i32, i32)> = {
            let t = self.d.t("resident_mapobject");
            t.ids.iter().map(|&i| (t.i(i, "entity_id"), t.i(i, "mapobject_id"))).collect()
        };
        for (id, asset) in rt {
            let mut e = Ent::blank(id);
            (e.x, e.y, e.alpha, e.alpha_to) = (-99.0, -99.0, 0.0, 0.0);
            self.dress(&mut e, asset);
            self.f.ents.push(e);
        }
        for n in self.s.events.clone() {
            let o = read_objs(&m.dir.join(format!("{}.json", n.to_lowercase())));
            self.add_ents(&o);
        }
    }
    /// Switches a set of the map's people and things on. Sets add up until the
    /// map is left (`FieldController.SetEventEntityGroup`; tried in the
    /// originals of FFI and FFV): what should go, a scene hides itself, and whom
    /// it hid stays hidden when the set is asked for again (`camp-sabin`).
    pub fn set_events(&mut self, name: &str) {
        let m = self.map();
        let o = read_objs(&m.dir.join(format!("{}.json", name.to_lowercase())));
        let ids: Vec<i32> = o.iter().map(|o| o.i("entity_id")).collect();
        // Its triggers are live again.
        let here = self.s.at.map;
        self.s.spent.retain(|s| s.0 != here || !ids.contains(&s.1));
        if self.s.events.iter().any(|n| n == name) {
            // Tiles that start a scene work again: a turning statue of FFVI's
            // map 524 hides and asks for its own each time (inferred from the data).
            for e in self.f.ents.iter_mut().filter(|e| e.obj.kind() == 2 && ids.contains(&e.id)) {
                (e.alpha, e.alpha_to) = (1.0, 1.0);
            }
            return;
        }
        self.f.ents.retain(|e| !ids.contains(&e.id) || e.id == 0);
        self.add_ents(&o);
        self.s.events.push(name.to_string());
        // Event layers can bring their own triggers with them.
        for o in o.iter().filter(|o| o.kind() == 1) {
            for y in o.y..o.y + o.h.max(1) {
                for x in o.x..o.x + o.w.max(1) {
                    self.f.region_of.insert((x, y), o.region());
                    if o.i("reverse") != 0 {
                        self.f.backward.insert(o.region());
                    }
                }
            }
        }
        for o in o.iter().filter(|o| o.kind() == 7) {
            if self.box_open(o) {
                self.f.open.insert(o.i("link_object_id"));
            }
        }
    }
    pub fn box_open(&self, o: &Obj) -> bool {
        self.s.flag(5, o.i("flag_id"))
    }
    pub(super) fn close_doors(&mut self, x: i32, y: i32) {
        let m = self.map();
        let shut: Vec<i32> = m.objs.iter().filter(|o| o.kind() == 1 && o.i("reverse") != 0 && !o.covers(x, y)).map(|o| o.region()).collect();
        let before = self.f.open.len();
        self.f.open.retain(|o| !shut.contains(o));
        // Doors fall shut without a sound: their map entries name none.
        let _ = before;
    }
    /// The usual way through a door: fade, load, arrive, run the map's script.
    pub fn travel(&mut self, map: i32, point: i32, gate: i32) -> crate::script::Flow {
        // No sound of its own: doors play the one their map entry names, and
        // map scripts play any others themselves.
        self.sounds_leave(map, false);
        self.fade_out(0xff000000, 0.25);
        self.remember_way(map, point, gate);
        self.arrive(map, point)
    }
    /// Teleport and Exit retrace the stairs taken since leaving the world.
    fn remember_way(&mut self, map: i32, point: i32, gate: i32) {
        if self.d.is_world(map) {
            self.s.telepo.clear();
            return;
        }
        let here = self.s.at.map;
        if let Some(p) = self.s.telepo.iter().position(|t| t[0] == map) {
            self.s.telepo.truncate(p);
            return;
        }
        // The map tells which entry point belongs to the stairs just taken.
        let m = self.map();
        let point_of = |id: i32| m.objs.iter().find(|o| o.kind() == 0 && o.i("entity_id") == id).map(|o| o.i("object_id"));
        let back = m.objs.iter().find(|o| o.kind() == 20 && o.i("goto_entity_id") == gate).and_then(|o| point_of(o.i("pointin_entity_id")));
        let Some(back) = back else { return };
        self.s.telepo.push([here, back, map, point]);
    }
    /// Puts the party on a map whose screen is still dark, then shows it.
    pub fn arrive(&mut self, map: i32, point: i32) -> crate::script::Flow {
        self.s.ride = 1;
        self.enter_map(map, point);
        self.field_sounds();
        self.autosave();
        let r = self.map_script();
        if let crate::script::Flow::Go = r {
            if self.f.fade.1 > 0.0 {
                self.fade_in(0.25);
            }
        }
        r
    }
    pub fn map_script(&mut self) -> crate::script::Flow {
        let map = self.s.at.map;
        let n = self.d.s("map_script", self.d.i("map", map, "script_id"), "script_name").to_string();
        if n.is_empty() || n == "None" {
            return crate::script::Flow::Go;
        }
        self.run_script(&n, map)
    }
    pub fn fade_out(&mut self, color: u32, secs: f32) {
        self.f.fade.0 = color;
        self.f.fade_to = (1.0, 1.0 / secs.max(0.01));
        while self.f.fade.1 < 1.0 {
            self.field_frame();
            self.end_frame();
        }
    }
    pub fn fade_in(&mut self, secs: f32) {
        self.f.fade_to = (0.0, 1.0 / secs.max(0.01));
        while self.f.fade.1 > 0.0 {
            self.field_frame();
            self.end_frame();
        }
    }
}
