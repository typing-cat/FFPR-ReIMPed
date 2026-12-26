//! What the field looks like: layers, people, rides, signs, the map paper.
use super::*;

/// The walking picture by the step: a stepping picture, then the standing
/// one (the animation's last), over and over while walking; the standing one
/// while standing. On every other step, starting with the first, FFVI's
/// sheets step with the other foot ("WalkB-S" beside "WalkB"); sheets
/// without those use the one animation throughout (anim logs: the march's
/// WalkB_01, 00, 02, 00 and the guards' WalkL_02, 01, 00, 01).
fn step_frame<'a>(s: &'a Sheet, key: &str, e: &Ent) -> Option<&'a crate::map::Frame> {
    let a = s.anims.get(key)?;
    // FFVI's sheets (the ones with "-S" animations) change picture every
    // 0.15 s of walking, whatever the pace (anim logs: the march's machines
    // 7.3 dots a picture at 0.33 s a tile, Biggs's and Wedge's 10 dots at
    // Narshe's gate, the guards' 9); the other games' every half tile.
    let half = if s.anims.contains_key(&format!("{key}-S")) { (e.walk_t / WALK_PICTURE) as i64 } else { (e.dist * 2.0 + 0.001).floor() as i64 };
    let a = if (half / 2) % 2 == 0 { s.anims.get(&format!("{key}-S")).unwrap_or(a) } else { a };
    let rest = a.frames.last()?;
    let walking = e.mv.is_some() || e.still < 0.05;
    if !walking || half % 2 == 1 {
        return Some(rest);
    }
    Some(a.frames.iter().find(|f| f.rect != rest.rect || f.flip != rest.flip).unwrap_or(&a.frames[0]))
}

/// Seconds each walking picture of FFVI shows (anim logs of the original).
const WALK_PICTURE: f32 = 0.15;

/// The standing picture of a walking animation (its last).
fn rest_frame<'a>(s: &'a Sheet, key: &str) -> Option<&'a crate::map::Frame> {
    s.anims.get(key).or_else(|| s.anims.get("Default"))?.frames.last()
}

impl Game {
    pub(super) fn show_field(&mut self) {
        self.draw_field();
        self.draw_staff();
        self.draw_ending();
        if self.f.fight_windows {
            crate::battle::windows_only(self);
        }
        self.skip_sign();
        if let Some((who, lines, bare, shown)) = self.f.open_msg.take() {
            self.draw_message_as(who.as_deref(), &lines, shown as usize, bare);
            self.f.open_msg = Some((who, lines, bare, shown + 1.5));
            if self.f.msg_left > 0.0 {
                self.f.msg_left -= self.dt;
                if self.f.msg_left <= 0.0 {
                    self.f.open_msg = None;
                }
            }
        }
        if self.screen == "walk" && !self.f.event && !self.f.no_ui && self.f.fade.1 <= 0.0 {
            self.hud();
        }
        if let Some((t, _)) = self.s.timer.as_ref().filter(|_| !self.s.timer_hidden) {
            let s = t.max(0.0) as i32;
            let txt = format!("{:02}:{:02}", s / 60, s % 60);
            self.hi.window(crate::game::W - 120, 12, 108, 36);
            self.hi.text_c(crate::game::W - 66, 22, &txt, crate::gfx::WHITE);
        }
    }
    pub fn camera(&self) -> (i32, i32) {
        // The view stays with the party's own leader while a scene moves others.
        let own = self.f.casts.iter().any(|c| c.0 == 0).then(|| self.f.ents.iter().find(|e| e.id == CAST)).flatten();
        let (x, y) = self.f.cam.unwrap_or_else(|| own.or(self.f.men.first()).map_or((0.0, 0.0), |m| (m.x, m.y)));
        let (mut cx, mut cy) = ((x * 16.0).round() as i32 + 8 - self.lo.w / 2, (y * 16.0).round() as i32 + 8 - self.lo.h / 2);
        // FFVI looks one tile above whoever it follows (read off its camera;
        // the other five games look straight at them).
        if self.d.game == 6 {
            cy -= 16;
        }
        // The view stops at the edges of a place, and the party walks on alone.
        if let Some(m) = self.f.map.as_ref().filter(|m| !m.wrap) {
            let stop = |c: i32, from: i32, spare: i32| from * 16 + if spare <= 0 { spare / 2 } else { (c - from * 16).clamp(0, spare) };
            let (l, t, w, h) = m.range;
            (cx, cy) = (stop(cx, l, w * 16 - self.lo.w), stop(cy, t, h * 16 - self.lo.h));
        }
        if self.f.shake.0 > 0.0 {
            let a = self.f.shake.0;
            let k = (self.time * 40.0).sin() * a;
            if self.f.shake.1 > 0.0 {
                cx += k as i32;
            } else {
                cy += k as i32;
            }
        }
        (cx, cy)
    }
    /// Keeps the effects that are in view going.
    pub(super) fn play_effects(&mut self) {
        let (dt, seed) = (self.dt, self.frame as u32);
        let (cx, cy) = self.camera();
        let size = self.f.map.as_ref().filter(|m| m.wrap).map(|m| ((m.w * 16) as f32, (m.h * 16) as f32));
        let march = self.f.march;
        for (i, e) in self.f.ents.iter_mut().enumerate() {
            let Some(film) = &e.film else { continue };
            let (mut x, mut y) = (e.x * 16.0 - cx as f32, e.y * 16.0 - cy as f32);
            if let Some((w, h)) = size {
                x = (x + w / 2.0).rem_euclid(w) - w / 2.0;
                y = (y + h / 2.0).rem_euclid(h) - h / 2.0;
            }
            let r = film.reach.max(64.0);
            let near = e.on_screen() || march || ((-r..self.lo.w as f32 + r).contains(&x) && (-r..self.lo.h as f32 + r).contains(&y));
            if !near || e.alpha <= 0.0 || (e.fx == "spark" && !e.forced) {
                continue;
            }
            let here = fx::Spot { x: 0.0, y: 0.0, w: 0.0, h: 0.0, ..fx::Spot::default() };
            let show = e.show.get_or_insert_with(|| Rc::new(RefCell::new(Show::new(film.clone(), (0, here), &[(0, here)], false, seed.wrapping_mul(31) + i as u32))));
            let on = show.borrow_mut().step(dt);
            if !on && e.fx == "spark" && e.repeat > 0 {
                e.forced = false;
            }
        }
        self.film_near();
    }
    /// Films the effects that lie over the whole map as near pictures.
    fn film_near(&mut self) {
        let Some(m) = self.f.map.clone() else { return };
        if !m.near.iter().any(|n| n.film > 0) {
            return;
        }
        if self.f.films.is_empty() {
            let here = fx::Spot::default();
            let mut store = self.fx.lock().unwrap();
            self.f.films = m
                .near
                .iter()
                .map(|n| {
                    let fx = (n.film > 0).then(|| store.get(self.d.s("mapobject", n.film, "asset_name")))??;
                    let mut show = Show::new(fx, (0, here), &[(0, here)], false, self.frame as u32);
                    // Mist is there already when the party arrives.
                    (0..80).for_each(|_| _ = show.step(0.1));
                    Some((show, gfx::Img::new(512, 512)))
                })
                .collect();
        }
        let mut films = std::mem::take(&mut self.f.films);
        let mut scene = fx::Scene { sheet: true, ..Default::default() };
        for (i, f) in films.iter_mut().enumerate() {
            let (Some((show, sheet)), true) = (f, self.near_on(&m, i)) else { continue };
            show.step(self.dt);
            show.scene(0, &mut scene);
            for v in &mut scene.v {
                (v.x, v.y) = (v.x + 256.0 - fx::MIDDLE.0, v.y + 256.0 - fx::MIDDLE.1);
            }
            sheet.px.fill(0);
            crate::fx_paint::paint(&scene, sheet, None);
        }
        self.f.films = films;
    }
    /// Whether one of the map's near pictures shows now.
    fn near_on(&self, m: &crate::map::Map, i: usize) -> bool {
        self.f.near.get(i).copied().flatten().unwrap_or(m.near[i].on)
    }
    /// The field as it looks right now, `w` by `h` dots around the same middle,
    /// with or without the party.
    pub fn field_shot(&mut self, w: i32, h: i32, party: bool) -> gfx::Img {
        let keep = std::mem::replace(&mut self.lo, gfx::Img::new(w, h));
        self.lo.clear(0xff000000);
        let men = if party { vec![] } else { std::mem::take(&mut self.f.men) };
        if !party {
            // The view stays where the party is.
            let cam = self.f.cam;
            self.f.cam = cam.or(men.first().map(|m| (m.x, m.y)));
            self.paint_field();
            self.f.cam = cam;
            self.f.men = men;
        } else {
            self.paint_field();
        }
        std::mem::replace(&mut self.lo, keep)
    }
    /// The party's figure alone, on foot or in whatever it rides.
    pub fn draw_leader(&self, lo: &mut gfx::Img) {
        let (cx, cy) = self.camera();
        // The same middle, whatever the size of the picture.
        let (cx, cy) = (cx + (self.lo.w - lo.zone_w()) / 2, cy + (self.lo.h - lo.h) / 2);
        let Some(e) = self.f.men.first().filter(|e| e.alpha > 0.0) else { return };
        let (x, y) = (e.x * 16.0 - cx as f32, e.y * 16.0 - cy as f32);
        if self.s.ride != 1 && (self.d.is_world(self.s.at.map) || self.s.ride == 5) {
            self.draw_ride(lo, e, x, y);
        } else {
            self.draw_ent(lo, e, x, y, O);
        }
    }
    pub fn draw_field(&mut self) {
        if self.blind {
            return;
        }
        if self.f.map.is_none() {
            self.hi.clear(0xff000000);
            return;
        }
        self.paint_field();
        self.lo.double_to(&mut self.hi);
        if let Some((t, at)) = self.f.title.clone() {
            // Titles can name a hero by tag ("(CECIL)'s Quarters").
            let t = self.fill_text(&t);
            let w = gfx::text_w(&t) + 60;
            if at > 0.2 {
                self.hi.window((gw() - w) / 2, 40, w, 42);
                self.hi.text_c(320, 54, &t, gfx::WHITE);
            }
        }
        if self.f.flash.1 > 0.0 {
            self.hi.fade(self.f.flash.0, self.f.flash.1);
        }
        if self.f.fade.1 > 0.0 {
            self.hi.fade(self.f.fade.0, self.f.fade.1);
        }
    }
    /// FFVI shows its worlds through a tilted camera, on foot and in the air.
    pub fn six_view(&self) -> bool {
        self.d.game == 6 && !self.f.march && (self.f.bird || self.f.map.as_ref().is_some_and(|m| m.world))
    }
    /// The world as FFVI shows it: ground and sky, then everyone on it, far
    /// ones first, and the ship over its shadow.
    fn paint_six(&mut self, m: &Map) {
        let ms = (self.time * 1000.0) as u32;
        self.reveal_passage(m);
        let mut lo = std::mem::replace(&mut self.lo, gfx::Img::new(0, 0));
        let lens = self.f.fly.lens();
        let up = self.f.fly.up;
        let man = self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y));
        let ahead = self.f.fly.ahead();
        let out = if self.f.cam.is_some() { 0.0 } else { crate::flight::BEHIND * up };
        let north = crate::flight::AFOOT * (1.0 - up);
        let at = self.f.cam.unwrap_or(man);
        let mut at = (at.0 * 16.0 + 8.0 + ahead.0 * out, at.1 * 16.0 + 8.0 + ahead.1 * out - north);
        if self.f.shake.0 > 0.0 {
            let k = (self.time * 40.0).sin() * self.f.shake.0;
            if self.f.shake.1 > 0.0 { at.0 += k } else { at.1 += k }
        }
        let regions = self.f.regions(self.time);
        let open = |x: i32, y: i32| m.norm(x, y).map_or(-1, |p| regions.ms(p));
        lens.paint(&mut lo, m, self.f.sky.as_deref(), at, ms, self.time, self.f.rough, &open);
        if self.f.looks[1].0 > 0.0 || self.f.sepia {
            let plain = lo.px.clone();
            crate::gfx::sepia(&mut lo);
            if !self.f.sepia && self.f.looks[1].0 < 1.0 {
                crate::gfx::mix_in(&mut lo, &plain, 1.0 - self.f.looks[1].0);
            }
        }
        if self.f.wash.1 > 0.0 {
            lo.fade(self.f.wash.0, self.f.wash.1);
        }
        self.searchlights(&mut lo, &lens);
        let (w, h) = ((m.w * 16) as f32, (m.h * 16) as f32);
        let spot = |x: f32, y: f32| {
            let (mut dx, mut dy) = (x * 16.0 + 8.0 - at.0, y * 16.0 + 8.0 - at.1);
            if m.wrap {
                dx = (dx + w / 2.0).rem_euclid(w) - w / 2.0;
                dy = (dy + h / 2.0).rem_euclid(h) - h / 2.0;
            }
            (dx, dy)
        };
        // Where figures stand in their tile, from its middle.
        let stand = 8.0 + (crate::flight::FEET - crate::flight::AFOOT - 8.0) * (1.0 - up);
        let aboard = self.s.ride == 3;
        let mut v: Vec<(f32, bool, &Ent)> = Vec::new();
        for (e, man) in self.f.ents.iter().map(|e| (e, false)).chain(self.f.men.iter().rev().map(|e| (e, true))) {
            if e.alpha <= 0.0 || e.on_screen() || !man && parked(m, e) || man && aboard {
                continue;
            }
            // From the air only the figures made for that view are seen.
            if self.f.bird && !man && e.obj.kind() != 5 && e.obj.i("birdview_puppet") == 0 {
                continue;
            }
            let (dx, dy) = spot(e.x, e.y);
            v.push((lens.depth(dx, dy), man, e));
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let here = |w: i32| w == 0 || w == m.id;
        let airship = self.s.airship.filter(|_| !self.s.airship_hidden && here(self.s.airship_map));
        let chocobo = self.s.chocobo.filter(|_| here(self.s.chocobo_map));
        for (ride, p) in [(4, self.s.ship), (3, airship), (5, chocobo)] {
            if let (Some((x, y)), true) = (p, self.s.ride != ride) {
                let (dx, dy) = spot(x as f32, y as f32);
                if let Some((sx, sy, _)) = lens.project(dx, dy + stand, 0.0, lo.w) {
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
            let flies = e.obj.i("birdview_puppet") != 0;
            let foot = if flies { 0.0 } else { stand };
            let Some((sx, sy, k)) = lens.project(dx + wide, dy + foot, 0.0, lo.w) else { continue };
            if sx < -80.0 || sx > lo.w as f32 + 80.0 || sy < -80.0 || sy > lo.h as f32 + 80.0 {
                continue;
            }
            let o = Opt { alpha: (e.alpha * 256.0) as u32, ..O };
            if !flies && ((k - 1.0).abs() < 0.15 || e.sheet.is_none()) {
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
                lo.stretch(&s.img, rx, ry, rw, rh, (sx - fw as f32 / 2.0).round() as i32, (sy - fh as f32 / 2.0).round() as i32, fw, fh, Opt { flip: f.flip, ..o });
            } else {
                lo.stretch(&s.img, rx, ry, rw, rh, (sx - fw as f32 / 2.0 + f.ox * k).round() as i32, (sy - fh as f32 - f.oy * k).round() as i32, fw, fh, Opt { flip: f.flip, alpha: (o.alpha as f32 * f.alpha) as u32, ..o });
            }
        }
        if aboard {
            self.draw_ship(&mut lo, &lens, spot(man.0, man.1));
        }
        if self.f.mono {
            crate::gfx::grey(&mut lo);
        }
        if self.f.looks[3].0 > 0.0 {
            crate::gfx::ripple(&mut lo, self.time, self.f.looks[3].0);
        }
        if self.f.dizzy {
            crate::gfx::sway(&mut lo, self.time);
        }
        if let Some((now, _, _)) = self.f.zoom {
            crate::gfx::stretch(&mut lo, now.0, now.1, self.f.zoom_at);
        }
        self.lo = lo;
    }
    /// The capital's searchlights, over the sky only.
    fn searchlights(&self, lo: &mut gfx::Img, lens: &crate::flight::Lens) {
        let Some((t, Some(show))) = &self.f.capital else { return };
        let mut scene = Scene::default();
        show.borrow().scene(0, &mut scene);
        // Filmed 512 dots square and shown 477 wide, sinking with the sky.
        let k = 476.9 / 512.0;
        let v = crate::bird::LIGHTS.0 + crate::bird::LIGHTS.1 * t.unwrap_or(0.0);
        for p in &mut scene.v {
            p.x = (p.x - fx::MIDDLE.0) * k + lo.w as f32 / 2.0;
            p.y = (p.y - fx::MIDDLE.1) * k + 135.3 + v * 476.9;
        }
        let from = (lens.horizon().clamp(0, lo.h) * lo.w) as usize;
        let ground = lo.px[from..].to_vec();
        crate::fx_paint::paint(&scene, lo, Some(&mut Vec::new()));
        lo.px[from..].copy_from_slice(&ground);
    }
    /// The ship from behind: it looks up, down and into its turns.
    fn draw_ship(&self, lo: &mut gfx::Img, lens: &crate::flight::Lens, (dx, dy): (f32, f32)) {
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
        let Some(&(rx, ry, rw, rh)) = s.rects.get(&format!("{key}_{n:02}")).or_else(|| s.rects.get(&format!("Default_{n:02}"))).or_else(|| s.rects.get("Default_00")) else { return };
        let Some((sx, sy, k)) = lens.project(dx, dy, fly.hangs(), lo.w) else { return };
        let (w, h) = ((rw as f32 * k).round() as i32, (rh as f32 * k).round() as i32);
        lo.stretch(&s.img, rx, ry, rw, rh, (sx - w as f32 / 2.0).round() as i32, (sy - h as f32 / 2.0).round() as i32, w, h, Opt { flip: fly.bank < 0.0 && side, ..O });
    }
    /// The map seen from the air: ground and sky, then whoever is about,
    /// farther ones first; those that fly (birdview puppets) float above
    /// their shadows.
    fn paint_bird(&mut self, m: &Map) {
        let at = self.f.cam.unwrap_or_else(|| self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y)));
        let at = (at.0 * 16.0 + 8.0, at.1 * 16.0 + 8.0);
        let ms = (self.time * 1000.0) as u32;
        self.reveal_passage(&m);
        let mut lo = std::mem::replace(&mut self.lo, gfx::Img::new(0, 0));
        let view = if self.f.march { crate::bird::View::march() } else { crate::bird::View::new(self.f.tilt) };
        // Changing grounds (the mountain opened to the underworld) as on the flat map.
        let regions = self.f.regions(self.time);
        let open = |x: i32, y: i32| m.norm(x, y).map_or(-1, |p| regions.ms(p));
        crate::bird::paint(&mut lo, &view, m, self.f.sky.as_deref(), at, ms, self.time, self.f.rough, &open);
        // Tilting down, flyers come down to the ground and to their size on the flat map.
        let low = 1.0 - view.tilt();
        let (w, h) = ((m.w * 16) as f32, (m.h * 16) as f32);
        let mut v: Vec<(f32, &Ent)> = Vec::new();
        // Only the flyers made for this view, the party and the buildings
        // that stand on the map (castles, towers) are seen from up here.
        let march = self.f.march;
        let shown = |e: &&Ent| e.alpha > 0.0 && !e.on_screen() && e.sheet.is_some() && (e.id < -1000 || e.obj.kind() == 5 || e.obj.i("birdview_puppet") != 0 && !parked(m, e));
        for e in self.f.ents.iter().chain(self.f.men.iter()).filter(shown) {
            let (mut dx, mut dy) = (e.x * 16.0 + 8.0 - at.0, e.y * 16.0 + 8.0 - at.1);
            if m.wrap {
                dx = (dx + w / 2.0).rem_euclid(w) - w / 2.0;
                dy = (dy + h / 2.0).rem_euclid(h) - h / 2.0;
            }
            v.push((dy, e));
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, e) in v {
            let (mut dx, mut dy) = (e.x * 16.0 + 8.0 - at.0, e.y * 16.0 + 8.0 - at.1);
            if m.wrap {
                dx = (dx + w / 2.0).rem_euclid(w) - w / 2.0;
                dy = (dy + h / 2.0).rem_euclid(h) - h / 2.0;
            }
            let Some((sx, sy, k)) = view.project(dx, dy, lo.w) else { continue };
            let Some(s) = &e.sheet else { continue };
            // The march's walkers keep to the ground.
            let flies = e.obj.i("birdview_puppet") != 0 && !march;
            let size = k * if flies { 1.0 - (1.0 - crate::bird::FLYER_SIZE) * low } else if march { crate::bird::MARCH_SIZE } else { 1.0 };
            let o = Opt { alpha: (e.alpha * 256.0) as u32, ..O };
            if flies {
                if let Some(&(rx, ry, rw, rh)) = s.rects.get("Shadow_01") {
                    let (sw, sh) = ((rw as f32 * size).round() as i32, (rh as f32 * size).round() as i32);
                    // The flat map shows no shadows under them.
                    lo.stretch(&s.img, rx, ry, rw, rh, (sx - sw as f32 / 2.0).round() as i32, (sy - sh as f32 / 2.0).round() as i32, sw, sh, Opt { alpha: (o.alpha as f32 / 2.0 * low) as u32, ..O });
                }
            }
            let key = if e.forced && s.anims.contains_key(&e.anim) { e.anim.as_str() } else { e.facing() };
            let Some(a) = s.anims.get(key).or_else(|| s.anims.get("Default")).or_else(|| s.any()) else { continue };
            let f = e.pick(a, e.t);
            let (rx, ry, rw, rh) = f.rect;
            let (fw, fh) = ((rw as f32 * size).round() as i32, (rh as f32 * size).round() as i32);
            let lift = if flies { crate::bird::FLIGHT * k * low } else { 0.0 };
            // Flyers are centred on their spot in the air; walkers stand on theirs.
            let foot = if flies { fh as f32 / 2.0 } else { fh as f32 };
            let (mut x, mut y) = (sx - fw as f32 / 2.0 + f.ox * size, sy - foot - lift - f.oy * size);
            // Tilting down, everyone moves over to where the flat map stands
            // them (feet on the tile's lower edge, castles in the middle of the
            // ground they cover), so nothing jumps when the flat map takes over.
            let e_ = view.tilt();
            if e_ > 0.0 {
                let wide = if m.world && e.obj.w > 1 { (e.obj.w - 1) as f32 * 8.0 } else { 0.0 };
                if let Some((fx_, fy_, _)) = view.project(dx + wide, dy + 8.0, lo.w) {
                    let (x1, y1) = (fx_ - fw as f32 / 2.0 + f.ox * size, fy_ - fh as f32 - f.oy * size);
                    (x, y) = (x + (x1 - x) * e_, y + (y1 - y) * e_);
                }
            }
            lo.stretch(&s.img, rx, ry, rw, rh, x.round() as i32, y.round() as i32, fw, fh, Opt { flip: f.flip, alpha: (o.alpha as f32 * f.alpha) as u32, ..o });
        }
        // The falling snow of the march lies over the whole view: its film
        // (128 dots across) stretched to the screen's width.
        if march {
            for e in self.f.ents.iter().filter(|e| e.film.is_some() && e.obj.i("birdview_puppet") != 0 && e.alpha > 0.0) {
                let Some(show) = e.show.as_ref() else { continue };
                let mut scene = Scene::default();
                show.borrow().scene(0, &mut scene);
                let k = lo.w as f32 / (2.0 * FX_REACH);
                for v in &mut scene.v {
                    v.x = (v.x - fx::MIDDLE.0) * k + lo.w as f32 / 2.0;
                    v.y = (v.y - fx::MIDDLE.1) * k + lo.h as f32 / 2.0;
                    v.c[3] *= e.alpha;
                }
                crate::fx_paint::paint_veiled(&scene, &mut lo);
            }
        }
        if self.f.wash.1 > 0.0 {
            lo.fade(self.f.wash.0, self.f.wash.1);
        }
        self.lo = lo;
    }
    /// Which hidden passage the party leader stands in, for the map to show.
    fn reveal_passage(&self, m: &Map) {
        let p = self.f.men.first().map_or(0, |e| m.passage_at(e.x.round() as i32, e.y.round() as i32));
        m.reveal.store(p, std::sync::atomic::Ordering::Relaxed);
    }
    fn paint_field(&mut self) {
        let Some(m) = self.f.map.clone() else { return };
        if self.six_view() {
            return self.paint_six(&m);
        }
        if self.f.bird {
            return self.paint_bird(&m);
        }
        let (cx, cy) = self.camera();
        let ms = (self.time * 1000.0) as u32;
        let mut lo = std::mem::replace(&mut self.lo, gfx::Img::new(0, 0));
        self.reveal_passage(&m);
        let (hidden, only) = (self.f.far_hidden, self.f.far_only);
        m.draw_far(&mut lo, cx, cy, self.time, self.f.rough, self.f.far_shift, &|p| !hidden && only.map_or(p.on, |n| n == p.n));
        let regions = self.f.regions(self.time);
        let open = |x: i32, y: i32| m.norm(x, y).map_or(-1, |p| regions.ms(p));
        let wash = self.f.wash;
        let toned = if self.f.sepia { 1.0 } else { self.f.looks[1].0 };
        if toned > 0.0 {
            // The map alone, toned, then everyone on it in colour.
            for n in 0..4 {
                m.draw_slid(&mut lo, n, cx, cy, ms, &open, &self.f.slides[n]);
            }
            if toned < 1.0 {
                let plain = lo.px.clone();
                crate::gfx::sepia(&mut lo);
                crate::gfx::mix_in(&mut lo, &plain, 1.0 - toned);
            } else {
                crate::gfx::sepia(&mut lo);
            }
            if wash.1 > 0.0 {
                lo.fade(wash.0, wash.1);
            }
            for layer in [0, 1, 2, 9] {
                self.draw_ents(&mut lo, cx, cy, layer);
            }
            self.lo = lo;
            return;
        }
        // A colour wash (ColorFade) tints the map only: in FFII's opening the
        // fires and people stay bright on the darkened, then red, village.
        let washed = |lo: &mut gfx::Img, draw: &dyn Fn(&mut gfx::Img)| {
            if wash.1 > 0.0 {
                let before = lo.clone();
                draw(lo);
                lo.fade_changed(&before, wash.0, wash.1);
            } else {
                draw(lo);
            }
        };
        m.draw_slid(&mut lo, 0, cx, cy, ms, &open, &self.f.slides[0]);
        m.draw_passages(&mut lo, 2, cx, cy, ms, true);
        m.draw_passages(&mut lo, 3, cx, cy, ms, true);
        if wash.1 > 0.0 {
            lo.fade(wash.0, wash.1);
        }
        self.draw_ents(&mut lo, cx, cy, 0);
        let mut heads = Vec::new();
        self.heads(&lo, cx, cy, 0, &mut heads);
        washed(&mut lo, &|l| m.draw_slid(l, 1, cx, cy, ms, &open, &self.f.slides[1]));
        heads.retain(|&(at, _)| !m.solid_dot(1, at as i32 % lo.w + cx, at as i32 / lo.w + cy, ms, &open, &self.f.slides[1]));
        put_back(&mut lo, &heads);
        self.draw_ents(&mut lo, cx, cy, 1);
        if self.f.roof >= 1.0 {
            // Heads stand out over the tiles above that aren't wholly solid.
            let over = |lo: &mut gfx::Img, heads: &mut Vec<(usize, u32)>, n: usize| {
                heads.retain(|&(at, _)| !m.solid_dot(n, at as i32 % lo.w + cx, at as i32 / lo.w + cy, ms, &open, &self.f.slides[n]));
                put_back(lo, heads);
            };
            self.heads(&lo, cx, cy, 1, &mut heads);
            washed(&mut lo, &|l| m.draw_slid(l, 2, cx, cy, ms, &open, &self.f.slides[2]));
            over(&mut lo, &mut heads, 2);
            self.draw_ents(&mut lo, cx, cy, 2);
            self.heads(&lo, cx, cy, 2, &mut heads);
            washed(&mut lo, &|l| m.draw_slid(l, 3, cx, cy, ms, &open, &self.f.slides[3]));
            over(&mut lo, &mut heads, 3);
        } else if self.f.roof > 0.0 {
            let mut up = lo.clone();
            washed(&mut up, &|l| {
                m.draw_slid(l, 2, cx, cy, ms, &open, &self.f.slides[2]);
                m.draw_slid(l, 3, cx, cy, ms, &open, &self.f.slides[3]);
            });
            let a = (self.f.roof * 256.0) as u32;
            lo.part(&up, 0, 0, up.w, up.h, 0, 0, Opt { alpha: a, ..O });
        }
        if self.f.roof < 1.0 {
            washed(&mut lo, &|l| {
                m.draw_passages(l, 2, cx, cy, ms, false);
                m.draw_passages(l, 3, cx, cy, ms, false);
            });
        }
        self.draw_ents(&mut lo, cx, cy, 9);
        if self.f.storm > 0.0 {
            washed(&mut lo, &|l| self.draw_storm(l));
        }
        let mid = ((lo.w / 2 - 8) as f32, (lo.h / 2 - 8) as f32);
        for e in self.f.ents.iter().filter(|e| e.on_screen()) {
            self.draw_ent(&mut lo, e, mid.0, mid.1, O);
        }
        for (i, n) in m.near.iter().enumerate() {
            if self.near_on(&m, i) {
                let e = self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y));
                // The middle of the light goes with the feet (FFV), in FFVI 18
                // dots over the tile's middle (measured, maps 328 and 539).
                let up = if self.d.game == 6 { 18.0 } else { FEET[usize::from(self.d.game).min(6)] };
                let at = (e.0 * 16.0 + 8.0 - cx as f32, e.1 * 16.0 + 8.0 - up - cy as f32);
                m.draw_pane(&mut lo, n, cx, cy, self.time, (0.0, 0.0), Some((at, self.f.hole.0)), self.f.films.get(i).and_then(|f| Some(&f.as_ref()?.1)));
            }
        }
        self.draw_sign(&mut lo, cx, cy);
        if self.f.mono {
            crate::gfx::grey(&mut lo);
        }
        if self.f.looks[3].0 > 0.0 {
            crate::gfx::ripple(&mut lo, self.time, self.f.looks[3].0);
        }
        if self.f.dizzy {
            crate::gfx::sway(&mut lo, self.time);
        }
        if let Some((now, _, _)) = self.f.zoom {
            crate::gfx::stretch(&mut lo, now.0, now.1, self.f.zoom_at);
        }
        self.lo = lo;
    }
    /// Shows or takes away one of the map's near pictures.
    pub fn show_near(&mut self, n: u8, on: bool) {
        let Some(m) = &self.f.map else { return };
        for (i, _) in m.near.iter().enumerate().filter(|x| x.1.n == n) {
            if let Some(k) = self.f.near.get_mut(i) {
                *k = Some(on);
            }
        }
    }
    /// Two sheets of blown sand pass over the picture at different speeds.
    fn draw_storm(&self, lo: &mut gfx::Img) {
        let Some(s) = self.sheets.sand.as_ref() else { return };
        for (vx, vy, a) in [(150.0, 46.0, 150.0), (260.0, 82.0, 100.0)] {
            let (ox, oy) = ((self.time * vx) as i32 % s.w, (self.time * vy) as i32 % s.h);
            let mut y = oy - s.h;
            while y < lo.h {
                let mut x = ox - s.w;
                while x < lo.w {
                    lo.part(s, 0, 0, s.w, s.h, x, y, Opt { alpha: (self.f.storm * a) as u32, ..O });
                    x += s.w;
                }
                y += s.h;
            }
        }
    }
    /// The map on paper in the corner of towns and caves.
    fn paper_map(&mut self, m: &Map) {
        use crate::minimap::{Chart, Paper, Signs};
        if self.paper.is_none() {
            let d = self.dirs.data.join("effect");
            self.paper = Paper::small(&d).map(|p| (p, Signs::load(&d)));
        }
        let Some((paper, signs)) = &self.paper else { return };
        let c = self.f.chart.get_or_insert_with(|| Chart::small(m));
        let e = &self.f.men[0];
        let at = (e.x * 16.0 + 8.0, e.y * 16.0 + 8.0);
        c.show(&mut self.hi, paper, signs, m, (gw() - 18 - paper.side(), 18), at, Some(e.dir));
    }
    /// The small map and the hint in the corner, while walking about.
    fn hud(&mut self) {
        if self.settings.minimap && self.s.ride != 0 {
            let m = self.map();
            if !m.world {
                self.paper_map(&m);
            } else {
                let s = self.f.small.get_or_insert_with(|| m.small(132));
                let (x, y) = (gw() - 18 - s.img.w, 18);
                self.hi.blit(&s.img, x, y);
                let (px, py) = s.spot(self.s.at.x, self.s.at.y, s.img.w, s.img.h);
                let (px, py) = (x + px, y + py);
                // Aboard FFVI's airship it points where that heads.
                let dir = if self.s.ride == 3 && self.six_view() { [0u8, 3, 2, 1][(self.f.fly.heading / 90.0).round() as usize % 4] } else { self.f.men[0].dir };
                self.hi.tri(px, py, 6, dir, 0xff400808);
                self.hi.tri(px, py, 5, dir, 0xffff2020);
            }
        }
        let t = self.d.msg("MSG_SYSTEM_CS_0_036").to_string();
        let x = gw() - 20 - gfx::text_w(&t);
        // In flight the way down stands below it (FFVI: "Disembark").
        let up = if self.s.ride == 3 && self.six_view() { 24 } else { 0 };
        self.hi.text(x, 444 - up, &t, gfx::WHITE);
        self.key_cap(crate::ui::Key::Pause, x - 34, 441 - up);
        if up > 0 {
            let t = self.d.msg("MSG_SYSTEM_435").to_string();
            let x = x.min(gw() - 20 - gfx::text_w(&t));
            // Measured out of sight first: a keyboard's cap is wider.
            let w = self.key_cap(crate::ui::Key::Back, -400, 441);
            self.hi.text(x, 444, &t, gfx::WHITE);
            self.key_cap(crate::ui::Key::Back, x - 13 - w, 441);
        }
    }
    /// The dots where the head of someone on this layer shows, with their
    /// colour. The original draws people in two parts, and the upper one (all
    /// but the lowest rows of the picture) comes after the nearly solid tiles
    /// of the layers above: a head before the desk or the chair's back behind
    /// it.  Dots kept from lower layers go where someone here covers them.
    fn heads(&self, lo: &gfx::Img, cx: i32, cy: i32, layer: u8, dots: &mut Vec<(usize, u32)>) {
        let m = self.f.map.as_ref().unwrap();
        for (e, man, x, y) in self.placed(lo, cx, cy, layer) {
            let Some(s) = &e.sheet else { continue };
            let person = man || matches!(e.obj.kind(), 6 | 17);
            let rides = e.ride > 0 || man && (self.s.ride != 1 || self.s.armor > 0);
            if e.offstage || e.film.is_some() || rides {
                continue;
            }
            let Some(f) = self.frame_of(e, s) else { continue };
            let (rx, ry, w, h) = f.rect;
            if rx < 0 || ry < 0 || rx + w > s.img.w || ry + h > s.img.h {
                continue;
            }
            let px = (x + f.ox).round() as i32 + (16 - w) / 2 + lo.ox;
            let py = (y - e.lift() - f.oy).round() as i32 + 16 - h;
            let head = if person { h - m.body_rows(self.d.game, h) } else { 0 };
            let here = (py * lo.w, (py + h) * lo.w);
            // Whoever stands in front covers the heads behind.
            dots.retain(|&(at, _)| {
                let (at, (a, b)) = (at as i32, here);
                if at < a || at >= b {
                    return true;
                }
                let (dx, dy) = (at % lo.w - px, at / lo.w - py);
                dx < 0 || dx >= w || {
                    let sx = if f.flip { w - 1 - dx } else { dx };
                    s.img.px[((ry + dy) * s.img.w + rx + sx) as usize] >> 24 == 0
                }
            });
            for dy in (-py).max(0)..head.min(lo.h - py) {
                for dx in (-px).max(0)..w.min(lo.w - px) {
                    let sx = if f.flip { w - 1 - dx } else { dx };
                    if s.img.px[((ry + dy) * s.img.w + rx + sx) as usize] >> 24 != 0 {
                        let at = ((py + dy) * lo.w + px + dx) as usize;
                        dots.push((at, lo.px[at]));
                    }
                }
            }
        }
    }
    fn draw_ents(&self, lo: &mut gfx::Img, cx: i32, cy: i32, layer: u8) {
        let m = self.f.map.as_ref().unwrap();
        for (e, man, x, y) in self.placed(lo, cx, cy, layer) {
            let o = Opt { alpha: (e.alpha * 256.0) as u32, ..O };
            if man && e.id == LEADER && self.s.ride != 1 && (m.world || self.s.ride == 5) {
                self.draw_ride(lo, e, x, y);
                continue;
            }
            self.draw_ent(lo, e, x, y, o);
        }
        if layer == 2 && m.world {
            // The ship and the airship wait where they were left.
            let here = |w: i32| w == 0 || w == m.id;
            let airship = self.s.airship.filter(|_| !self.s.airship_hidden && here(self.s.airship_map));
            let chocobo = self.s.chocobo.filter(|_| here(self.s.chocobo_map));
            for (ride, p) in [(4, self.s.ship), (3, airship), (5, chocobo)] {
                if let (Some((sx, sy)), true) = (p, self.s.ride != ride) {
                    let mut e = Ent::blank(0);
                    (e.x, e.y, e.dir) = (sx as f32, sy as f32, 3);
                    let (w, h) = (m.w * 16, m.h * 16);
                    let x = (sx * 16 - cx + w / 2).rem_euclid(w) - w / 2;
                    let y = (sy * 16 - cy + h / 2).rem_euclid(h) - h / 2;
                    self.draw_vehicle(lo, ride, &e, x as f32, y as f32, 0.0);
                }
            }
        }
    }
    /// The picture of the machine the party walks in, if any.
    fn armor_sheet(&self) -> Option<&Sheet> {
        let asset = self.d.i("transportation", self.s.armor, "asset_id");
        self.sheets.peek(self.d.s("field_character_asset", asset, "asset_name"))
    }
    /// The two halves of a chocobo with a rider: the bird, and what of it
    /// lies in front of the rider (FFVI's c01 and c02).
    fn bird_sheets(&self, ride: i32) -> Option<(&Sheet, &Sheet)> {
        if self.d.i("transportation", ride, "type_id") != 9 {
            return None;
        }
        let asset = self.d.i("transportation", ride, "asset_id");
        let n = self.d.s("field_character_asset", asset, "asset_name").strip_suffix("_c00")?;
        Some((self.sheets.peek(&format!("{n}_c01"))?, self.sheets.peek(&format!("{n}_c02"))?))
    }
    fn draw_ride(&self, lo: &mut gfx::Img, e: &Ent, x: f32, y: f32) {
        if self.s.ride == 5 && self.bird_sheets(self.s.mount).is_some() {
            return self.draw_ent(lo, e, x, y, O);
        }
        self.draw_vehicle(lo, self.s.ride, e, x, y, self.f.air);
    }
    fn draw_vehicle(&self, lo: &mut gfx::Img, ride: i32, e: &Ent, x: f32, y: f32, air: f32) {
        let ride = self.transport(ride);
        let asset = self.d.i("transportation", ride, "asset_id");
        let name = self.d.s("field_character_asset", asset, "asset_name");
        let Some(s) = self.sheets.peek(name) else { return };
        let key = ["WalkB", "WalkR", "Default", "WalkL"][e.dir as usize & 3];
        let Some(a) = s.anims.get(key).or_else(|| s.anims.get("Default")) else { return };
        if air > 0.0 {
            if let Some(sh) = s.rects.get("Shadow_00") {
                lo.part(&s.img, sh.0, sh.1, sh.2, sh.3, x as i32 + (16 - sh.2) / 2, y as i32 + 16 - sh.3, Opt { alpha: 140, ..O });
            } else {
                lo.fill(x as i32 + 2, y as i32 + 10, 12, 4, 0x60000000);
            }
        }
        draw_frame(lo, s, a.frame(self.time, -1), x, y - air * 24.0, O);
    }
    fn draw_ent(&self, lo: &mut gfx::Img, e: &Ent, x: f32, y: f32, o: Opt) {
        match e.fx {
            "lasting" | "spark" => {
                let Some(show) = e.show.as_ref().filter(|_| e.alpha > 0.0) else { return };
                let mut scene = Scene::default();
                show.borrow().scene(0, &mut scene);
                let (dx, dy) = (x + e.obj.off.0 + 8.0 - fx::MIDDLE.0, y + e.obj.off.1 + 8.0 - fx::MIDDLE.1);
                let mut at = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for v in &mut scene.v {
                    v.x += dx;
                    v.y += dy;
                    v.c[3] *= e.alpha;
                    at = [at[0].min(v.x), at[1].min(v.y), at[2].max(v.x), at[3].max(v.y)];
                }
                // Painted on a sheet of its own first, as parts of an effect can
                // wipe out others; only as large as it has to be. The original
                // films each map effect with a camera of its own onto a
                // 128x128 picture (ortho size 64), so nothing of it reaches
                // farther than 64 dots from its spot.
                let (cx, cy) = (x + e.obj.off.0 + 8.0, y + e.obj.off.1 + 8.0);
                let reach = e.film.as_ref().map_or(0.0, |f| f.reach);
                let reach = if reach > 0.0 { reach } else { FX_REACH };
                let at = [at[0].max(cx - reach), at[1].max(cy - reach), at[2].min(cx + reach), at[3].min(cy + reach)];
                let (x0, y0) = (at[0].max(0.0) as i32, at[1].max(0.0) as i32);
                let (x1, y1) = (at[2].min(lo.w as f32).ceil() as i32, at[3].min(lo.h as f32).ceil() as i32);
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                for v in &mut scene.v {
                    v.x -= x0 as f32;
                    v.y -= y0 as f32;
                }
                let mut spot = gfx::Img::new(x1 - x0, y1 - y0);
                let rows = |y: i32| ((y0 + y) * lo.w + x0) as usize..((y0 + y) * lo.w + x1) as usize;
                for (y, r) in spot.px.chunks_mut((x1 - x0) as usize).enumerate() {
                    r.copy_from_slice(&lo.px[rows(y as i32)]);
                }
                crate::fx_paint::paint(&scene, &mut spot, Some(&mut Vec::new()));
                for (y, r) in spot.px.chunks((x1 - x0) as usize).enumerate() {
                    let at = rows(y as i32);
                    lo.px[at].copy_from_slice(r);
                }
                return;
            }
            _ => {}
        }
        let Some(s) = &e.sheet else { return };
        // In a hop the feet leave their shadow (the original's shadow_mo).
        let up = e.lift();
        if up.abs() >= 1.0 && (e.id < 0 || matches!(e.obj.kind(), 6 | 17)) {
            let (px, py) = (x.round() as i32, y.round() as i32);
            for (dx, w, dy) in [(5, 6, 14), (4, 8, 15)] {
                lo.fill(px + dx, py + dy, w, 1, 0x80000000);
            }
        }
        let y = y - up;
        // Placed out of the original's 320×180 view: our view is taller, so
        // what waits just below (or above) the original's edge would show.
        // Until first wholly in, such a figure is drawn as far out again as
        // our extra rows, coming in over the last tiles: it enters at our
        // edge as it enters at the original's (FFVI's riders below the cliff).
        if e.offstage {
            let y = offstage_y(y, lo.h);
            if y - 40.0 > lo.h as f32 || y + 16.0 < 0.0 {
                return;
            }
            self.draw_sheet(lo, e, s, x, y, o);
            return;
        }
        self.draw_sheet(lo, e, s, x, y, o);
    }
    /// The picture someone shows now.
    fn frame_of<'a>(&self, e: &Ent, s: &'a Sheet) -> Option<&'a crate::map::Frame> {
        let key = if e.forced && s.anims.contains_key(&e.anim) { e.anim.as_str() } else { e.facing() };
        let Some(a) = s.anims.get(key).or_else(|| s.anims.get("Default")).or_else(|| s.any()) else { return None };
        let speed = if e.forced && e.cycle > 0.0 { a.cycle / e.cycle } else { 1.0 };
        let man = e.id < -1000;
        // Walkers change their picture with the step itself (anim logs of
        // the original): a stepping picture for the first half of each tile,
        // the standing one for the other half and while standing; FFVI
        // steps with the other foot on every second tile (its "-S"
        // animations), starting with that one. The party stands on the
        // standing picture, and in FFVI everyone (no one with a walking pair
        // steps in place there); elsewhere those whose data says so (`idling`,
        // and all of move type 1) step in place.
        let stands = man || matches!(e.obj.kind(), 6 | 17) && e.obj.i("move_type") != 1 && e.obj.i("idling") == 0;
        let stepper = !e.forced && (stands || e.mv.is_some() || (self.d.game == 6 && s.anims.contains_key("WalkB-S")));
        Some(match stepper.then(|| step_frame(s, key, e)).flatten() {
            Some(f) => f,
            None => {
                let t = if man && e.mv.is_none() && !e.forced { 0.0 } else { e.t * speed };
                e.pick(a, t)
            }
        })
    }
    fn draw_sheet(&self, lo: &mut gfx::Img, e: &Ent, s: &Sheet, x: f32, y: f32, o: Opt) {
        let man = e.id < -1000;
        let Some(f) = self.frame_of(e, s) else { return };
        let ride = if man && self.s.ride == 5 { self.s.mount } else if man { self.s.armor } else { e.ride };
        if let Some((bird, front)) = self.bird_sheets(ride) {
            // On a chocobo: the bird, the rider's upper part 13 dots up, then
            // the bird's front in the same picture (frame log of the guards in
            // Figaro Castle: FieldRideOnEntity, RideOnCharacterVisual,
            // OverlayVisual).  The rider keeps still, whatever the bird does.
            let k = if bird.anims.contains_key(e.facing()) { e.facing() } else { "Default" };
            let Some(af) = step_frame(bird, k, e).or_else(|| rest_frame(bird, k)) else { return };
            draw_frame(lo, bird, af, x, y, o);
            self.trace_frame(e, "chocobo", af, x, y, o.alpha);
            let rf = rest_frame(s, e.facing()).unwrap_or(f);
            let (rx, ry, w, h) = rf.rect;
            let px = (x + rf.ox).round() as i32 + (16 - w) / 2;
            let py = (y - rf.oy).round() as i32 + 16 - h - 13;
            lo.part(&s.img, rx, ry, w, (h - 8).max(0), px, py, Opt { flip: rf.flip != o.flip, alpha: (o.alpha as f32 * rf.alpha) as u32, ..o });
            self.trace_rect(e, "rider", rf, (px, py, w, h - 8), o.alpha);
            if let Some(ff) = step_frame(front, k, e).or_else(|| rest_frame(front, k)) {
                draw_frame(lo, front, ff, x, y, o);
            }
            return;
        }
        let arm = (ride > 0 && self.d.i("transportation", ride, "type_id") == 12).then(|| self.ride_sheet(ride)).flatten();
        if let Some(arm) = arm {
            // In Magitek armor: the machine, then the rider 14 dots up with
            // the lowest 8 rows inside it (matched dot for dot against the
            // original at Narshe). The rider shows its back while the machine
            // walks away, a riding picture in step with it sideways, and its
            // standing picture facing down (anim logs of the original's
            // march: RideOnCharacterVisual WalkB_00, RideL_00/01).
            let k = if arm.anims.contains_key(e.facing()) { e.facing() } else { "Default" };
            if let Some(af) = step_frame(arm, k, e) {
                draw_frame(lo, arm, af, x, y, o);
                self.trace_frame(e, "armor", af, x, y, o.alpha);
            }
            let side = matches!(e.dir & 3, 1 | 3);
            let rf = if e.forced {
                f
            } else if let Some(r) = s.anims.get(if e.dir & 3 == 1 { "RideR" } else { "RideL" }).filter(|r| side && r.frames.len() >= 2) {
                let half = (e.walk_t / WALK_PICTURE) as i64;
                &r.frames[if (e.mv.is_some() || e.still < 0.05) && half % 2 == 0 { 0 } else { 1 }]
            } else {
                rest_frame(s, e.facing()).unwrap_or(f)
            };
            let (rx, ry, w, h) = rf.rect;
            let px = (x + rf.ox).round() as i32 + (16 - w) / 2;
            let py = (y - rf.oy).round() as i32 + 16 - h - 14;
            lo.part(&s.img, rx, ry, w, (h - 8).max(0), px, py, Opt { flip: rf.flip != o.flip, alpha: (o.alpha as f32 * rf.alpha) as u32, ..o });
            self.trace_rect(e, "rider", rf, (px, py, w, h - 8), o.alpha);
        } else if man && self.in_trees(e) {
            draw_frame_in_trees(lo, s, f, x, y, o);
            self.trace_frame(e, "body", f, x, y, o.alpha);
        } else {
            draw_frame(lo, s, f, x, y, o);
            self.trace_frame(e, "body", f, x, y, o.alpha);
        }
        if man && self.s.party.get((LEADER - e.id) as usize).is_some_and(|c| c.cond.contains(&STONE())) {
            draw_frame(lo, s, f, x, y, Opt { tint: (0xff808080, 200), ..o });
        }
    }
    /// Lays the scenes' water settings over the map's own.
    pub(super) fn tune_water(&mut self) {
        if self.f.waters.is_empty() {
            return;
        }
        let Some(m) = self.f.map.clone() else { return };
        for w in &mut self.f.waters {
            w.5 += self.dt;
        }
        for n in 0..3 {
            let (mut look, mut up) = (m.look(n), 0.0);
            for (layer, name, a, b, secs, t) in &self.f.waters {
                if *layer == -1 || *layer == n as i32 {
                    let k = if *secs > 0.0 { (t / secs).min(1.0) } else { 1.0 };
                    let v = a + (b - a) * k;
                    if name == "_WaterOffsetY" {
                        up = v;
                    } else if let Some(l) = &mut look {
                        l.set(name, v);
                    }
                }
            }
            m.tune_water(n, look, up.round() as i32);
        }
    }
    /// Notes a figure drawn as `draw_frame` places it, for the frame log.
    fn trace_frame(&self, e: &Ent, part: &str, f: &crate::map::Frame, x: f32, y: f32, alpha: u32) {
        if crate::trace::on() {
            let (_, _, w, h) = f.rect;
            let px = (x + f.ox).round() as i32 + (16 - w) / 2;
            let py = (y - f.oy).round() as i32 + 16 - h;
            self.trace_rect(e, part, f, (px, py, w, h), alpha);
        }
    }
    fn trace_rect(&self, e: &Ent, part: &str, f: &crate::map::Frame, r: (i32, i32, i32, i32), alpha: u32) {
        if crate::trace::on() {
            let who = if e.id == LEADER { "player" } else if e.id < -1000 { "man" } else { "npc" };
            crate::trace::spr(e.id, &format!("{who}/{part}"), &f.name, r, (e.x * 16.0, e.y * 16.0), alpha as f32 / 256.0 * f.alpha, e.layer, f.flip);
        }
    }
    // ---- steps ----------------------------------------------------------
    pub(super) fn roll_steps(&mut self) {
        let (a, b) = (self.d.i("map", self.s.at.map, "required_steps_min"), self.d.i("map", self.s.at.map, "required_steps_max"));
        self.f.need = self.rng.range(a, b);
        self.f.walked = 0;
    }
    /// The sign over whom or what OK would act on: which picture, how many
    /// pictures it has and how long each stays, from the map's data.
    fn draw_sign(&self, lo: &mut gfx::Img, cx: i32, cy: i32) {
        if !self.f.free || self.f.men[0].mv.is_some() {
            return;
        }
        let Some(e) = self.ahead().map(|i| &self.f.ents[i]) else { return };
        let person = matches!(e.obj.kind(), 6 | 17);
        let (n, steps, rate): (usize, &[i32], f32) = match e.obj.i("interactive_icon_type") {
            0 if !person => return,
            0 | 1 => (0, &[0, 1, 2, 3], 3.0),
            2 => (1, &[0, 1], 2.0),
            3 => (2, &[0, 1], 2.0),
            7 => (4, &[0, 1, 2], 3.0),
            8 => (5, &[6, 6, 7, 0, 1, 2, 3, 4, 5, 6, 5, 6], 11.0),
            _ => (3, &[6, 6, 7, 0, 1, 2, 3, 4, 5, 6, 5, 6], 11.0),
        };
        let Some(Some(p)) = self.signs.get(n) else { return };
        let k = steps[(self.time * rate) as usize % steps.len()];
        let x = (e.x * 16.0) as i32 - cx + 7 + e.obj.i("interactive_icon_h_offset");
        // FFI to FFV give people an offset of 12 too but don't use it (seen in
        // all five).
        let up = if person && self.d.game != 6 { 0 } else { e.obj.i("interactive_icon_v_offset") };
        let y = (e.y * 16.0) as i32 - cy - 12 - up;
        lo.part(p, k * 17, 0, 17, 15, x, y, O);
    }
}

/// A flyer's shadow, lying on the ground.
fn shadow(lo: &mut gfx::Img, lens: &crate::flight::Lens, s: &gfx::Img, (rx, ry, rw, rh): (i32, i32, i32, i32), (dx, dy): (f32, f32)) {
    let u = lens.depth(dx, dy);
    let (Some((x, y, k)), Some(a), Some(b)) = (lens.project(dx, dy, 0.0, lo.w), lens.place(u + 4.0, 0.0, 0.0, lo.w), lens.place(u - 4.0, 0.0, 0.0, lo.w)) else { return };
    let (w, h) = ((rw as f32 * k).round() as i32, ((b.1 - a.1) * rh as f32 / 8.0).round() as i32);
    lo.stretch(s, rx, ry, rw, rh, (x - w as f32 / 2.0).round() as i32, (y - h as f32 / 2.0).round() as i32, w, h, Opt { alpha: 140, ..O });
}
