//! FFVI's own on the field: its tilted world and airships, several parties,
//! the Veldt, Locke's disguise, the lights of Narshe's mine.
use super::draw::shadow;
use super::*;
use crate::script::Flow;

/// The arrows' pictures have 8 dots for one of theirs; ours gives each 3.
const ARROW: (i32, i32) = (8, 3);
/// Things on a world made neither for the view from the air nor to stand up in
/// it: the original films them with the map (Figaro Castle).
fn lies(e: &Ent) -> bool {
    // (an effect without a picture of its own is drawn as everywhere)
    e.sheet.is_some() && matches!(e.obj.kind(), 10 | 11) && e.obj.i("birdview_puppet") == 0 && e.obj.i("building") == 0
}

/// How far from the middle an arrow's row begins, in 1080 lines (its prefab).
const ARROW_FROM: f32 = 312.0;

impl Game {
    /// The arrows at a fork of the Serpent Trench. Along the chosen one a lit
    /// head runs outward (clip `select`: 0.0833, 0.0833 and 0.1 s).
    pub(super) fn fork_arrows(&mut self, right: bool, secs: f32) {
        let [idle, row, lit] = &self.f.arrows[..] else { return };
        let zone = self.hi.zone_w();
        let (from, own) = ((ARROW_FROM * 480.0 / 1080.0) as i32, |v: i32| v / ARROW.0 * ARROW.1);
        for side in [false, true] {
            let mut put = |p: &gfx::Img, off: i32| {
                let (w, h) = (own(p.w), own(p.h));
                let x = if side { zone / 2 + from + own(row.w) - off - w } else { zone / 2 - from - own(row.w) + off };
                self.hi.stretch(p, (0, 0, p.w, p.h), (x, 240 - h / 2, w, h), gfx::Opt { flip: side, ..gfx::O });
            };
            if side != right {
                put(idle, 0);
                continue;
            }
            put(row, 0);
            let t = secs % 0.2667;
            put(
                lit,
                own(if t < 0.0833 {
                    176
                } else if t < 0.1667 {
                    88
                } else {
                    0
                }),
            );
        }
    }
    /// FFVI: the clothes Locke took in South Figaro, a merchant's or a
    /// soldier's (ScenarioFlag1 52 and 53, until `sc_e_0077` clears them).
    pub fn disguise(&self, cid: i32) -> Option<&'static str> {
        match cid {
            2 if self.d.game == 6 && self.s.flag(1, 52) => Some("ff6_p025"),
            2 if self.d.game == 6 && self.s.flag(1, 53) => Some("ff6_p021_c01"),
            _ => None,
        }
    }
    /// FFVI's lights in Narshe's mine, caught with OK: whether the red one is
    /// on the tile ahead, half a tile off at most (Current.CheckShineRoute).
    pub fn light_caught(&self) -> bool {
        let man = self.man();
        let (dx, dy) = (DX[man.dir as usize] as f32, DY[man.dir as usize] as f32);
        self.f.ents.iter().find(|e| e.id == 16).is_some_and(|e| {
            let (ax, ay) = (e.x - man.x - dx, e.y - man.y - dy);
            if dx == 0.0 {
                ay == 0.0 && ax.abs() <= 0.5
            } else {
                ax == 0.0 && ay.abs() <= 0.5
            }
        })
    }
    /// FFVI: on foot on the Veldt (footings 31 and 32).
    pub fn on_veldt(&self) -> bool {
        self.d.game == 6 && self.s.ride == 1 && self.map().world && matches!(self.terrain(), 31 | 32)
    }
    /// The Veldt has its own tune (18); off it the world's is back.
    pub(super) fn veldt_music(&mut self) {
        if self.d.game != 6 || !self.map().world || self.s.ride != 1 {
            return;
        }
        let playing = self.mixer().lock().unwrap().tune(PLACE);
        if self.on_veldt() {
            if playing != 18 {
                self.music(18);
            }
        } else if playing == 18 {
            let tune = self.world_tune();
            self.music(tune);
        }
    }
    /// The Veldt's fights: each comes from the next group of formations met
    /// before, one of them at random.
    pub(super) fn veldt_party(&mut self) -> Option<i32> {
        let next = self.s.veldt_at + 1;
        let mut groups: Vec<(i32, Vec<i32>)> = self
            .d
            .misc_rows("beast_field_encount_table")
            .map(|g| {
                let met = g["party_table"].as_array().into_iter().flatten().filter(|p| self.s.veldt.contains(&(p["flag_index"].as_i64().unwrap_or(-1) as i32)));
                (g["group_id"].as_i64().unwrap_or(0) as i32, met.map(|p| p["monster_party_id"].as_i64().unwrap_or(0) as i32).collect::<Vec<i32>>())
            })
            .filter(|g| !g.1.is_empty())
            .collect();
        groups.sort_by_key(|g| g.0);
        let (at, list) = groups.iter().find(|g| g.0 >= next).or(groups.first())?.clone();
        self.s.veldt_at = at;
        Some(list[self.rng.range(0, list.len() as i32 - 1) as usize])
    }
    /// A formation met anywhere can be met on the Veldt from then on. Whether
    /// this one is new there.
    pub fn met(&mut self, party: i32) -> bool {
        let same = |v: &serde_json::Value| v.as_i64() == Some(party as i64);
        let new: Vec<i32> = self
            .d
            .misc_rows("beast_field_encount_table")
            .flat_map(|g| g["party_table"].as_array().into_iter().flatten())
            .filter(|p| same(&p["encount_target_party_id"]) || p["encount_target_other_ids"].as_array().into_iter().flatten().any(same))
            .filter_map(|p| p["flag_index"].as_i64().map(|k| k as i32))
            .collect();
        let before = self.s.veldt.len();
        self.s.veldt.extend(new);
        self.s.veldt.len() > before
    }
    /// The number of the party (from 1) that stands on a tile.
    pub(super) fn party_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.f.men.first().is_some_and(|m| m.at(x, y)) {
            return Some(self.s.slot.max(1));
        }
        self.f.ents.iter().find(|e| (PARTY - 9..PARTY).contains(&e.id) && e.at(x, y)).map(|e| (PARTY - e.id) as usize)
    }
    /// FFVI's party placement: where the scene left each other party's leader,
    /// or before Terra, at (13, 13) and (15, 13), in the moogles' defence
    /// (`Current.DisposeDefenseTina`; case `ff6/moogle-defence`), else where the party itself stands.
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
                (at.x, at.y) = (if n == 2 { 13 } else { 15 }, 13);
            }
            self.s.slots[n - 1].1 = Some(at);
        }
        if what == "瓦礫の塔" {
            // From here on the parties themselves stand there.
            self.f.ents.retain(|e| ![-16, -15].contains(&e.id));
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
    /// FFVI shows its worlds through a tilted camera, on foot and in the air.
    pub fn six_view(&self) -> bool {
        self.d.game == 6 && !self.f.march && (self.f.bird || self.f.map.as_ref().is_some_and(|m| m.world))
    }
    /// The world as FFVI shows it: ground and sky, then everyone on it, far
    /// ones first, and the ship over its shadow.
    pub(super) fn paint_six(&mut self, m: &Map) {
        let ms = (self.time * 1000.0) as u32;
        self.reveal_passage(m);
        let mut lo = std::mem::replace(&mut self.lo, gfx::Img::new(0, 0));
        let lens = self.f.fly.lens().sized(lo.h);
        let up = self.f.fly.up;
        let man = self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y));
        let ahead = self.f.fly.ahead();
        let out = if self.f.cam.is_some() {
            0.0
        } else if self.saddled() {
            crate::world::flight::BIRD_BEHIND
        } else {
            crate::world::flight::BEHIND * up
        };
        let north = crate::world::flight::AFOOT * (1.0 - up);
        let at = self.f.cam.unwrap_or(man);
        let mut at = (at.0 * 16.0 + 8.0 + ahead.0 * out, at.1 * 16.0 + 8.0 + ahead.1 * out - north);
        at.0 += self.shake.at.0 as f32;
        at.1 += self.shake.at.1 as f32;
        let regions = self.f.regions(self.time);
        let open = |x: i32, y: i32| m.norm(x, y).map_or(-1, |p| regions.ms(p));
        lens.paint(&mut lo, m, self.f.sky.as_deref(), at, crate::world::map::Moment { ms, time: self.time, rough: self.f.rough }, &open);
        let (w, h) = ((m.w * 16) as f32, (m.h * 16) as f32);
        let spot = |x: f32, y: f32| {
            let (mut dx, mut dy) = (x * 16.0 + 8.0 - at.0, y * 16.0 + 8.0 - at.1);
            if m.wrap {
                dx = (dx + w / 2.0).rem_euclid(w) - w / 2.0;
                dy = (dy + h / 2.0).rem_euclid(h) - h / 2.0;
            }
            (dx, dy)
        };
        // The castle is filmed with the map and so lies on the ground.
        for e in self.f.ents.iter().filter(|e| e.alpha > 0.0 && !e.on_screen() && !parked(m, e) && lies(e) && !self.f.bird) {
            let Some((s, f)) =
                e.sheet.as_ref().and_then(|s| Some((s, e.pick(s.anims.get(&e.anim).or_else(|| s.anims.get(e.facing())).or_else(|| s.any())?, e.t))))
            else {
                continue;
            };
            let (dx, dy) = spot(e.x, e.y);
            let o = Opt { flip: f.flip, alpha: (e.alpha * f.alpha * 256.0) as u32, ..O };
            lens.lay(&mut lo, &s.img, f.rect, (dx + f.ox, dy + 8.0 - f.oy), o, self.f.sky.as_deref());
        }
        if self.f.looks[1].0 > 0.0 || self.f.sepia {
            let plain = lo.px.clone();
            crate::draw::gfx::sepia(&mut lo);
            if !self.f.sepia && self.f.looks[1].0 < 1.0 {
                crate::draw::gfx::mix_in(&mut lo, &plain, 1.0 - self.f.looks[1].0);
            }
        }
        self.f.wash.paint(&mut lo, None);
        self.searchlights(&mut lo, &lens);
        let aboard = self.s.ride == 3;
        let mut v: Vec<(f32, bool, &Ent)> = Vec::new();
        for (e, man) in self.f.ents.iter().map(|e| (e, false)).chain(self.f.men.iter().rev().map(|e| (e, true))) {
            if e.alpha <= 0.0 || e.on_screen() || !man && (parked(m, e) || lies(e)) || man && aboard {
                continue;
            }
            // From the air only the figures made for that view are seen.
            if self.f.bird && !man && e.obj.kind() != 5 && e.obj.i("birdview_puppet") == 0 && e.obj.i("building") == 0 {
                continue;
            }
            let (dx, dy) = spot(e.x, e.y);
            v.push((lens.depth(dx, dy), man, e));
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (ride, (x, y)) in self.s.waiting(m.id) {
            if self.s.ride != ride {
                let (dx, dy) = spot(x as f32, y as f32);
                if let Some((sx, sy, _)) = lens.project(dx, dy, 0.0, lo.w) {
                    let mut e = Ent::blank(0);
                    e.dir = 3;
                    let air = if ride == 3 { self.f.air } else { 0.0 };
                    self.draw_vehicle(&mut lo, ride, &e, (sx - 8.0).round(), (sy - 16.0).round(), air);
                }
            }
        }
        for (_, man, e) in v {
            let (dx, dy) = spot(e.x, e.y);
            let wide = if m.world && e.obj.w > 1 { (e.obj.w - 1) as f32 * 8.0 } else { 0.0 };
            // (its people stand on the ground while nothing flies: case `chocobo-off`)
            let flies = e.obj.i("birdview_puppet") != 0 && !self.saddled() && (self.f.fly.hangs() > 0.0 || e.obj.kind() != 6);
            // Everyone stands in the middle of a tile, what is built on its lower edge.
            let building = e.obj.i("building") != 0;
            let foot = if building { 8.0 } else { 0.0 };
            let Some((sx, sy, k)) = lens.project(dx + wide, dy + foot, 0.0, lo.w) else { continue };
            if sx < -80.0 || sx > lo.w as f32 + 80.0 || sy < -80.0 || sy > lo.h as f32 + 80.0 {
                continue;
            }
            let mut o = Opt { alpha: (e.alpha * 256.0) as u32, ..O };
            // What stands in the mine fades into its haze.
            if let (true, Some(sky)) = (building, &self.f.sky) {
                o.tint = lens.haze(sky, lens.depth(dx, dy));
            }
            if !flies && !building && ((k - 1.0).abs() < 0.15 || e.sheet.is_none() || self.saddled() && (man || e.obj.i("birdview_puppet") != 0)) {
                let (x, y) = ((sx - 8.0).round(), (sy - 16.0).round());
                if man && e.id == LEADER && self.s.ride != 1 {
                    self.draw_ride(&mut lo, e, x, y);
                } else {
                    self.draw_ent(&mut lo, e, x, y, o);
                }
                continue;
            }
            let Some(s) = &e.sheet else { continue };
            let key = if e.forced && s.anims.contains_key(&e.anim) { e.anim.as_str() } else { e.facing() };
            let Some(a) = s.anims.get(key).or_else(|| s.anims.get("Default")).or_else(|| s.any()) else { continue };
            let f = e.pick(a, e.t);
            let (rx, ry, rw, rh) = f.rect;
            let (fw, fh) = ((rw as f32 * k).round() as i32, (rh as f32 * k).round() as i32);
            if flies {
                if let Some(&sh) = s.rects.get("Shadow_01") {
                    shadow(&mut lo, &lens, &s.img, sh, (dx, dy));
                }
                let Some((sx, sy, _)) = lens.project(dx, dy, self.f.fly.hangs().max(12.0), lo.w) else { continue };
                lo.stretch(
                    &s.img,
                    (rx, ry, rw, rh),
                    ((sx - fw as f32 / 2.0).round() as i32, (sy - fh as f32 / 2.0).round() as i32, fw, fh),
                    Opt { flip: f.flip, ..o },
                );
            } else {
                lo.stretch(
                    &s.img,
                    (rx, ry, rw, rh),
                    ((sx - fw as f32 / 2.0 + f.ox * k).round() as i32, (sy - fh as f32 - f.oy * k).round() as i32, fw, fh),
                    Opt { flip: f.flip, alpha: (o.alpha as f32 * f.alpha) as u32, ..o },
                );
            }
        }
        if aboard {
            self.draw_ship(&mut lo, &lens, spot(man.0, man.1));
        }
        self.looks_over(&mut lo);
        self.lo = lo;
    }
    /// The capital's searchlights, over the sky only.
    fn searchlights(&self, lo: &mut gfx::Img, lens: &crate::world::flight::Lens) {
        let Some((t, Some(show))) = &self.f.capital else { return };
        let mut scene = Scene::default();
        show.borrow().scene(0, &mut scene);
        // Filmed 512 dots square and shown 477 wide, sinking with the sky.
        let k = 476.9 / 512.0;
        let v = crate::world::bird::LIGHTS.0 + crate::world::bird::LIGHTS.1 * t.unwrap_or(0.0);
        for p in &mut scene.v {
            p.x = (p.x - fx::MIDDLE.0) * k + lo.w as f32 / 2.0;
            p.y = (p.y - fx::MIDDLE.1) * k + 135.3 + v * 476.9;
        }
        let from = (lens.horizon().clamp(0, lo.h) * lo.w) as usize;
        let ground = lo.px[from..].to_vec();
        crate::fx::paint::paint(&scene, lo, Some(&mut Vec::new()));
        lo.px[from..].copy_from_slice(&ground);
    }
    /// The ship from behind: it looks up, down and into its turns.
    fn draw_ship(&self, lo: &mut gfx::Img, lens: &crate::world::flight::Lens, (dx, dy): (f32, f32)) {
        let asset = self.d.i("transportation", self.transport(3), "asset_id");
        let Some(s) = self.sheets.peek(self.d.s("field_character_asset", asset, "asset_name")) else { return };
        let fly = &self.f.fly;
        if let Some(&sh) = s.rects.get("Shadow_01").or_else(|| s.rects.get("Shadow_00")) {
            shadow(lo, lens, &s.img, sh, (dx, dy));
        }
        let side = fly.bank.abs() > 2.0;
        let key = match (fly.look, side) {
            (l, true) if l < -6.0 => "LookUpL",
            (l, false) if l < -6.0 => "LookUp",
            (l, true) if l > 6.0 => "LookDownL",
            (l, false) if l > 6.0 => "LookDown",
            (_, true) => "LookLeft",
            _ => "Default",
        };
        let n = (self.time * 10.0) as i32 & 1;
        let Some(&(rx, ry, rw, rh)) =
            s.rects.get(&format!("{key}_{n:02}")).or_else(|| s.rects.get(&format!("Default_{n:02}"))).or_else(|| s.rects.get("Default_00"))
        else {
            return;
        };
        let Some((sx, sy, k)) = lens.project(dx, dy, fly.hangs(), lo.w) else { return };
        let (w, h) = ((rw as f32 * k).round() as i32, (rh as f32 * k).round() as i32);
        lo.stretch(
            &s.img,
            (rx, ry, rw, rh),
            ((sx - w as f32 / 2.0).round() as i32, (sy - h as f32 / 2.0).round() as i32, w, h),
            Opt { flip: fly.bank < 0.0 && side, ..O },
        );
    }
    /// Split into two or three parties (ScenarioFlag3 45).
    pub(super) fn many_parties(&self) -> bool {
        self.d.game == 6 && self.s.flag(3, 45)
    }
    /// Surrounded by the lights of Narshe's mine nobody walks.
    pub(super) fn among_lights(&self) -> bool {
        self.d.game == 6 && self.s.flag(3, 47)
    }
    /// The party key plays the next party, as the original's sc_sht_corps and
    /// sc_sht_corps_after do.
    pub(super) fn next_party(&mut self) -> Flow {
        // Their own steps: fade out, switch, the map's music, fade in.
        if let Some(n) = self.s.next_slot() {
            let map = self.s.at.map;
            self.fade_out(0xff000000, 0.35);
            self.switch_slot(n, false);
            self.field_sounds();
            if self.s.at.map != map {
                if let f @ (Flow::Title | Flow::Reload) = self.map_script() {
                    return f;
                }
            }
            self.fade_in(0.35);
            self.sync_place();
            self.autosave();
        }
        Flow::Go
    }
    /// In flight the menu button goes inside the ship (the pause menu has the
    /// main menu too).
    pub(super) fn go_aboard(&mut self) -> Flow {
        let name = if self.s.airship_kind == 5 { "sc_e_FAinboard" } else { "sc_e_BJinboard" };
        self.run_script(name, self.s.at.map)
    }
    /// A scene of its own: the rider jumps down, the bird cries and runs off.
    pub(super) fn off_chocobo(&mut self) -> Flow {
        let map = self.s.at.map;
        // (its end is the world's own script, which picks the tune)
        let flow = self.run_script("sc_e_cnlanding", map);
        (self.s.ride, self.sounded) = (1, 1);
        self.end_place_sound(OTHER, 0.0);
        flow
    }
    /// As sc_e_BJtakeoff: the ship rises without anyone in sight, then the view
    /// swings down from overhead.
    pub(super) fn take_off(&mut self) {
        self.f.men.iter_mut().for_each(|e| (e.alpha, e.alpha_to) = (0.0, 0.0));
        self.f.fade.0 = 0xff000000;
        self.wait(0.7);
        let mut t = 0.0;
        while t < 1.05 {
            // (`BlackJackTakeOffSpriteMove`, eased in and out by the square)
            let k: f32 = t / 1.05;
            let k = if k < 0.5 { 2.0 * k * k } else { 1.0 - 2.0 * (1.0 - k) * (1.0 - k) };
            self.f.air = 140.0 / RISE * k;
            if t >= 0.35 {
                self.f.fade_to = (1.0, 1.0 / 0.7);
            }
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
        self.fade_out(0xff000000, 0.05);
        self.s.ride = 3;
        (self.f.fly.up, self.f.fly.up_to, self.f.fly.tip, self.f.fly.alt) = (1.0, 1.0, 1.0, 0.0);
        if let Some(e) = self.f.men.first_mut() {
            (e.alpha, e.alpha_to) = (1.0, 1.0);
        }
        self.field_sounds();
        // (sc_e_FAtakeoff does this for the Falcon)
        if self.transport(3) == 5 && !self.s.flag(2, 216) {
            self.set_events("ev_e_0964");
            self.place_deathgaze();
        }
        self.swing(0.0);
    }
    /// After a lost fight: the leader alone, before the last save is offered.
    pub fn alone_in_the_dark(&mut self) -> Flow {
        for c in &mut self.s.party {
            c.cond.clear();
            c.hp = c.hp.max(1);
        }
        self.f.fade = (0xff000000, 1.0);
        self.enter_map(584, 1);
        self.f.title = None;
        // The scene asks to go on by itself ("コンティニュー表示").
        self.run_script("sc_e_0258_1", 584)
    }
    /// The capital by night, with its searchlights.
    pub(super) fn capital_sky(&mut self, skies: &std::path::Path) {
        self.f.sky = crate::world::bird::Sky::capital(skies).map(Rc::new);
        let film = self.fx.lock().unwrap().get("ef_ff6_e_017");
        let here = fx::Spot::default();
        self.f.capital = Some((None, film.map(|f| Rc::new(RefCell::new(Show::new(f, (0, here), &[(0, here)], false, 1))))));
    }
}
