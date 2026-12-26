//! What one steps on, opens, reads and speaks to.
use super::*;

impl Game {
    /// Everything that can happen after a finished step.
    /// Plays what the map does by itself, and then whatever now lies under the
    /// party (`Current.ExecFootScriptFromGimmmick`: the floor is gone).
    pub(super) fn gimmick(&mut self, name: &str) -> crate::script::Flow {
        let map = self.s.at.map;
        let timer = self.s.timer.take();
        // (its script would set a timer for its next turn: ours comes round by itself)
        let flow = self.run_script(name, map);
        self.s.timer = timer;
        if !matches!(flow, crate::script::Flow::Go) || self.s.at.map != map {
            return flow;
        }
        let (x, y, layer) = (self.s.at.x, self.s.at.y, self.man().layer);
        let foot = self.f.ents.iter().find(|e| e.obj.kind() == 2 && e.alpha_to > 0.0 && e.layer == layer && !self.s.spent.contains(&(map, e.id)) && e.covers(x, y)).map(|e| e.obj.i("script_id"));
        match foot {
            Some(s) => {
                let name = self.d.s("script", s, "script_name").to_string();
                self.run_script(&name, map)
            }
            None => flow,
        }
    }
    /// The floor switch under the party (type 30: Phoenix Cave, Kefka's Tower).
    pub fn switch_here(&self) -> Option<i32> {
        let many = self.map().walls.iter().filter(|w| !w.is_empty()).count() > 1;
        let on = |e: &&Ent| e.obj.kind() == 30 && e.alpha_to > 0.0 && (e.layer == self.man().layer || !many) && e.covers(self.s.at.x, self.s.at.y);
        self.f.ents.iter().find(on).map(|e| e.id)
    }
    /// A floor switch plays one scene as a party steps on it and another as
    /// it steps off. A party that waits on one keeps it down.
    fn switches(&mut self) -> Option<crate::script::Flow> {
        let (before, now) = (self.f.on_switch.take(), self.switch_here());
        if before == now {
            return None;
        }
        let map = self.s.at.map;
        let mut done = None;
        for (id, key) in [(before, "leave_script_id"), (now, "script_id")] {
            let Some(e) = id.and_then(|id| self.f.ents.iter().find(|e| e.id == id && e.obj.kind() == 30)) else { continue };
            let name = self.d.s("script", e.obj.i(key), "script_name").to_string();
            if name.is_empty() || name == "None" {
                continue;
            }
            let flow = self.run_script(&name, map);
            let over = !matches!(flow, crate::script::Flow::Go) || self.s.at.map != map;
            done = Some(flow);
            if over {
                break;
            }
        }
        done
    }
    pub(super) fn stepped(&mut self) -> crate::script::Flow {
        let (x, y, map) = (self.s.at.x, self.s.at.y, self.s.at.map);
        self.s.steps += 1;
        if self.s.ride != 3 {
            let mut hurt = false;
            for c in &mut self.s.party {
                if c.cond.contains(&POISON()) && c.hp > 1 {
                    c.hp -= 1;
                    hurt = true;
                }
                // FFVI's Tintinnabulum: a little HP back with each step
                // (estimated: 1/32 of the maximum).
                if c.wears(&self.d, crate::rules::relic::TINTINNABULUM) > 0 && c.alive() {
                    c.hp = (c.hp + (c.mhp / 32).max(1)).min(c.mhp);
                }
            }
            if hurt && self.s.steps % 4 == 0 {
                self.f.flash = (0xff60c060, 0.25);
                self.se(912);
            }
        }
        if self.s.ride != 3 {
            // Ground that hurts, doors, stairs, exits and events.
            let layer = self.man().layer;
            if let Some(flow) = self.switches() {
                return flow;
            }
            // Events a scene has hidden don't fire (one-time triggers).
            let map_id = self.s.at.map;
            let spent = &self.s.spent;
            let here: Vec<Obj> = self.f.ents.iter().filter(|e| e.alpha_to > 0.0 && (e.obj.kind() != 2 || !spent.contains(&(map_id, e.id)))).filter(|e| matches!(e.obj.kind(), 2 | 3 | 4 | 8) && e.covers(x, y)).map(|e| e.obj.on(e.layer)).collect();
            // Doors of one-way regions fall shut behind the party.
            let mut go: Option<(i32, i32, i32)> = None;
            let many = self.map().walls.iter().filter(|w| !w.is_empty()).count() > 1;
            for o in here.iter().filter(|o| o.layer == layer || !many) {
                match o.kind() {
                    8 => {
                        let link = o.i("link_object_id");
                        if self.f.open.insert(link) {
                            self.se(o.i("se_id"));
                            self.wait(0.12);
                        }
                    }
                    4 => {
                        let l = o.i("layer").clamp(0, 2) as u8;
                        self.f.men[0].layer = l;
                        self.s.at.layer = l;
                        if l != 0 {
                            self.close_doors(x, y);
                        }
                    }
                    3 => go = Some((o.i("map_id"), o.i("point_id"), o.i("entity_id"))),
                    _ => {}
                }
            }
            // An event on a door's tile goes first: it takes the party
            // through itself (FFIV's Cecil's door leads to his room with the
            // offer to rest, sc_e_0005_2).
            // Some events wait for one way of travel: FFV's "Boko, wait here"
            // only for the chocobo (an empty list means any).
            let mount = self.s.mount;
            let ride = self.s.ride;
            let fits = |o: &Obj| {
                let ids = o.s("target_transportation_ids");
                let ids = ids.trim();
                let has = |n: i32| ids.split(',').any(|s| s.trim().parse() == Ok(n));
                ids.is_empty() || if ride == 5 { has(mount) } else if ride == 1 { has(1) } else { true }
            };
            if let Some(o) = here.iter().find(|o| o.kind() == 2 && (o.layer == layer || !many) && fits(o)) {
                let name = self.d.s("script", o.i("script_id"), "script_name").to_string();
                if !name.is_empty() && name != "None" {
                    return self.run_script(&name, map);
                }
            }
            if let Some((m, p, e)) = go {
                return self.travel(m, p, e);
            }
            if self.map().hurts(x, y) {
                self.se(5);
                self.f.flash = (0xffff4030, 0.3);
                for c in &mut self.s.party {
                    if c.hp > 1 {
                        c.hp -= 1;
                    }
                }
            }
        }
        self.veldt_music();
        self.encounter()
    }
    // ---- the action button ---------------------------------------------
    /// Whom or what OK would act on.
    pub fn ahead(&self) -> Option<usize> {
        let dir = self.man().dir as usize;
        let layer = self.man().layer;
        let (mut x, mut y) = (self.s.at.x + DX[dir], self.s.at.y + DY[dir]);
        // Talking across a counter, or through bars: from inside a relay
        // area, or facing one, the words reach past what is in between
        // (FFIV's Baron jail: the relay covers the corridor, the prisoners
        // stand a row beyond the bars).
        let relay = |x: i32, y: i32| self.f.ents.iter().any(|e| e.obj.kind() == 16 && e.covers(x, y)) || self.map().objs.iter().any(|o| o.kind() == 16 && o.covers(x, y));
        let someone = |x: i32, y: i32| self.f.ents.iter().any(|e| (e.obj.i("action_id") > 3 && e.obj.kind() != 16 || e.obj.i("action_id") >= 2 && matches!(e.obj.kind(), 6 | 17)) && e.alpha_to > 0.0 && e.at(x, y));
        let from_relay = relay(self.s.at.x, self.s.at.y);
        for k in 0..2 {
            if (relay(x, y) || from_relay && k == 0) && !someone(x, y) {
                x += DX[dir];
                y += DY[dir];
            }
        }
        let many = self.map().walls.iter().filter(|w| !w.is_empty()).count() > 1;
        let bit = [4, 8, 1, 2][dir];
        let hit = |e: &Ent, x: i32, y: i32| matches!(e.obj.kind(), 5 | 6 | 7 | 10 | 11 | 17) && e.obj.i("action_id") >= 2 && e.alpha_to > 0.0 && e.at(x, y) && (e.layer == layer || !many || e.obj.i("all_layers") != 0);
        let i = self.f.ents.iter().position(|e| hit(e, x, y)).or_else(|| self.f.ents.iter().position(|e| (!e.solid || e.obj.kind() == 5) && hit(e, self.s.at.x, self.s.at.y)));
        let e = &self.f.ents[i?];
        let want = e.obj.i("accept_action_direction");
        if want != 0 && want != 15 && e.solid && want & bit == 0 && want & (1 << dir) == 0 {
            return None;
        }
        i
    }
    pub(super) fn act(&mut self) -> crate::script::Flow {
        use crate::script::Flow;
        if self.d.is_world(self.s.at.map) {
            match self.s.ride {
                3 => {
                    if let Some(name) = self.lands_on(self.s.at.x, self.s.at.y) {
                        let map = self.s.at.map;
                        return self.run_script(&name, map);
                    }
                    self.land();
                    return Flow::Go;
                }
                // Off the chocobo: it waits where it was left.
                // FFVI has a scene for it: the rider jumps down, the bird cries
                // and runs off.
                5 if self.d.game == 6 => {
                    let map = self.s.at.map;
                    let flow = self.run_script("sc_e_cnlanding", map);
                    self.s.ride = 1;
                    let tune = self.field_music();
                    self.music(tune);
                    return flow;
                }
                5 => {
                    self.s.chocobo = Some((self.s.at.x, self.s.at.y));
                    self.s.chocobo_map = self.s.at.map;
                    self.s.ride = 1;
                    let tune = self.field_music();
                    self.music(tune);
                    return Flow::Go;
                }
                _ if self.s.airship == Some((self.s.at.x, self.s.at.y)) && !self.s.airship_hidden && (self.s.airship_map == 0 || self.s.airship_map == self.s.at.map) => {
                    self.se(941);
                    if self.six_view() {
                        // As sc_e_BJtakeoff: the ship rises without anyone in
                        // sight, then the view swings down from overhead.
                        self.f.men.iter_mut().for_each(|e| (e.alpha, e.alpha_to) = (0.0, 0.0));
                        self.f.fade.0 = 0xff000000;
                        while self.f.air < 1.0 {
                            self.f.air = (self.f.air + self.dt * 1.5).min(1.0);
                            if self.f.air > 0.4 {
                                self.f.fade_to = (1.0, 1.0 / 0.35);
                            }
                            self.field_frame();
                            self.end_frame();
                        }
                        self.fade_out(0xff000000, 0.05);
                        self.s.ride = 3;
                        (self.f.fly.up, self.f.fly.up_to, self.f.fly.tip, self.f.fly.alt) = (1.0, 1.0, 1.0, 0.0);
                        if let Some(e) = self.f.men.first_mut() {
                            (e.alpha, e.alpha_to) = (1.0, 1.0);
                        }
                        let tune = self.field_music();
                        self.music(tune);
                        // (sc_e_FAtakeoff does this for the Falcon)
                        if self.transport(3) == 5 && !self.s.flag(2, 216) {
                            self.set_events("ev_e_0964");
                            self.place_deathgaze();
                        }
                        self.swing(0.0);
                        return Flow::Go;
                    }
                    self.s.ride = 3;
                    while self.f.air < 1.0 {
                        self.f.air = (self.f.air + self.dt * 1.5).min(1.0);
                        self.field_frame();
                        self.end_frame();
                    }
                    return Flow::Go;
                }
                _ => {}
            }
        }
        let Some(i) = self.ahead() else { return Flow::Go };
        let dir = self.man().dir as usize;
        let o = self.f.ents[i].obj.clone();
        if matches!(o.kind(), 6 | 17) && o.i("idling") == 0 {
            self.f.ents[i].dir = ((dir + 2) % 4) as u8;
        }
        self.f.event = true;
        let script = self.d.s("script", o.i("script_id"), "script_name").to_string();
        let r = match o.i("action_id") {
            6 => self.open_box(&o, &script),
            8 => {
                self.shop(o.i("product_group_id"), o.s("message_key"), o.s("close_message_key"));
                Flow::Go
            }
            7 => {
                self.save_point();
                Flow::Go
            }
            2 if !script.is_empty() && script != "None" => {
                let map = self.s.at.map;
                self.run_script(&script, map)
            }
            _ if !o.s("message_key").is_empty() && o.s("message_key") != "None" => {
                self.say_key(o.s("message_key"));
                Flow::Go
            }
            _ if !script.is_empty() && script != "None" => {
                let map = self.s.at.map;
                self.run_script(&script, map)
            }
            _ => Flow::Go,
        };
        if let (Some(e), Flow::Go) = (self.f.ents.iter_mut().find(|e| e.obj.id == o.id && e.obj.name == o.name && matches!(e.obj.kind(), 6 | 17)), &r) {
            e.dir = dir_of_bits(o.i("direction"));
        }
        r
    }
    fn open_box(&mut self, o: &Obj, script: &str) -> crate::script::Flow {
        use crate::script::Flow;
        if self.box_open(o) {
            self.say_key("MSG_OTHER_14");
            return Flow::Go;
        }
        let link = o.i("link_object_id");
        if !script.is_empty() && script != "None" {
            self.f.pending_box = o.i("flag_id") + 1;
            self.f.blanks.item = self.d.plain_name(o.i("content_id"));
            let map = self.s.at.map;
            let r = self.run_script(script, map);
            if matches!(r, Flow::Go) && self.s.flag(5, o.i("flag_id")) {
                self.f.open.insert(link);
            }
            self.f.pending_box = 0;
            return r;
        }
        let (c, n) = (o.i("content_id"), o.i("content_num").max(1));
        if !self.s.give(c, n) {
            self.say_key("MSG_OTHER_13");
            return Flow::Go;
        }
        self.s.flags.insert((5, o.i("flag_id")));
        self.f.open.insert(link);
        self.se(if o.i("se_id") > 0 { o.i("se_id") } else { 909 });
        self.wait(0.25);
        self.f.blanks.item = self.d.plain_name(c);
        self.f.blanks.num = n;
        // The box's own words, else the game's usual ones (FFI names a
        // gil message on some item boxes, which it doesn't show).
        let gil = matches!(self.d.kind(c), Kind::Gil);
        let own = o.s("message_key");
        let key = if !own.is_empty() && own != "None" && (gil || own != "MSG_OTHER_12") { own.to_string() } else { self.d.found_key(gil).to_string() };
        self.say_key(&key);
        Flow::Go
    }
}
